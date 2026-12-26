// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The history panel's host duties and context restore (doc 16 §8.1, FR-UI-023).
//!
//! **The panel** fetches `Session::history_view` once per (project session, revision) while it is open
//! ([`Frame::sync_history`], counted) and none while it is closed. `history.row` moves its row cursor over the
//! entries (newest first, as shown), `history.undo_to` undoes or redoes to an entry, `history.changes` opens Show changes
//! (the entry's records, `Session::history_entities`). Entries are numbered from 1 (oldest kept) as the describe text
//! prints them; Undo to here on entry `n` leaves the history's cursor at `n` (entry `n` is the state `now`).
//!
//! **Context restore.** [`Frame::take_context`] runs before every action; [`Frame::keep_contexts`] after it
//! keeps that context under the revision of every history entry the action committed (same project session only).
//! Undo and redo record the revision of the step they cross and the pages it changed; [`Whole::restore_context`]
//! then opens that step's page in the focused tab as a jump (one back-history entry), sets its viewport (a fitted view
//! fits again) and selects the items of its selection that still exist (`select.set`'s resolution), or, where the step
//! was made from a page it did not change, keeps the page on show when the step changed it and else opens the first
//! page it changed.

use ew_api::output::PageRow;
use ew_dl::EntityRef;
use serde_json::{Map, Value};

use super::navigation::bump;
use super::{Outcome, failed};
use crate::key;
use crate::layout::PaneKind;
use crate::shell::Frame;
use crate::shell::whole::Whole;
use crate::undo_history::{HistoryContext, HistoryPane};

/// An integer parameter (`step`): `Ok(None)` when absent.
fn int_param(p: &Map<String, Value>, name: &str) -> Result<Option<i64>, Outcome> {
    match p.get(name) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v
            .as_i64()
            .map(Some)
            .ok_or_else(|| failed(key!("error-bad-param"), &[name])),
    }
}

/// An entry number parameter (from 1): `Ok(None)` when absent.
fn entry_param(p: &Map<String, Value>) -> Result<Option<usize>, Outcome> {
    match p.get("entry") {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v
            .as_u64()
            .and_then(|n| usize::try_from(n).ok())
            .filter(|n| *n >= 1)
            .map(Some)
            .ok_or_else(|| failed(key!("error-bad-param"), &["entry"])),
    }
}

impl Frame {
    // -----------------------------------------------------------------------------------------------------------
    // Getters

    /// The history panel's state.
    pub fn history_pane(&self) -> &HistoryPane {
        &self.history
    }

    /// Whether the history panel is in the layout.
    pub fn history_shown(&self) -> bool {
        self.panes.layout.panes().contains(&PaneKind::History)
    }

    /// Annotates the history entry committed at `rev` with the origin text the panel shows instead of `Session`'s
    /// (`quick fix EW-CORE-023`); view state, cleared with the project.
    pub fn note_history_origin(&mut self, rev: u64, text: &str) {
        self.history.origins.insert(rev, text.to_owned());
    }

    // -----------------------------------------------------------------------------------------------------------
    // The panel

    /// The panel follows the revision while it is open (one `Session::history_view` per project session and revision)
    /// and forgets its view while it is closed.
    pub(super) fn sync_history(&mut self) {
        let key = self.project.as_ref().map(|p| (p.epoch, p.session.world().rev.0));
        let Some((epoch, rev)) = key.filter(|_| self.history_shown()) else {
            self.history.view = None;
            self.history.changes = None;
            return;
        };
        if self
            .history
            .view
            .as_ref()
            .is_some_and(|(e, r, _)| *e == epoch && *r == rev)
        {
            return;
        }
        let Some(project) = &self.project else { return };
        bump(&self.calls, |c| c.history_view += 1);
        let view = project.session.history_view();
        if self.history.row.is_some_and(|i| i >= view.rows.len()) {
            self.history.row = view.rows.len().checked_sub(1);
        }
        self.history.view = Some((epoch, rev, view));
    }

    /// What the undo steps committed after revision `since` changed, in words, oldest first: each
    /// step's title with the folios its changes touch ("Draw wire on 101"), the text protocol's answer to a step.
    pub fn changes_since(&self, since: u64) -> Vec<String> {
        let Some(project) = &self.project else {
            return Vec::new();
        };
        let view = project.session.history_view();
        view.rows[..view.cursor.min(view.rows.len())]
            .iter()
            .filter(|r| r.step && r.rev > since)
            .map(|r| {
                let title = HistoryPane::label_words(r);
                if r.pages.is_empty() {
                    title
                } else {
                    crate::strings::format(key!("history-changed-on"), &[&title, &r.pages.join(", ")])
                }
            })
            .collect()
    }

    /// `history.show {on?}` (Edit, History): opens or closes the panel in the bottom dock.
    pub(crate) fn act_history_show(&mut self, p: &Map<String, Value>) -> Outcome {
        let shown = self.history_shown();
        let want = or_return!(super::jobs::bool_param(p, "on", !shown));
        let layout = if want {
            self.panes
                .layout
                .with_bottom(PaneKind::History)
                .showing(PaneKind::History)
        } else {
            self.panes.layout.without(PaneKind::History)
        };
        self.replace_layout(layout);
        Outcome::Done
    }

    /// Whether any pane of the bottom dock is on show (`view.bottom_dock`'s checked state).
    pub fn bottom_dock_shown(&self) -> bool {
        self.panes
            .layout
            .panes()
            .iter()
            .any(|p| PaneKind::BOTTOM.contains(p))
    }
}

impl Whole {
    /// `view.bottom_dock {on?}` (doc 16a §5.7, Ctrl+J; a toggle without `on`): closing closes every bottom pane
    /// through its own action and remembers them; opening reopens the remembered panes, or Messages, and leaves the
    /// keyboard where it is.
    pub(crate) fn act_bottom_dock(&mut self, p: &Map<String, Value>) -> Outcome {
        let shown = self.bottom_dock_shown();
        let want = or_return!(super::jobs::bool_param(p, "on", !shown));
        if want == shown {
            return Outcome::Done;
        }
        let toggle = |pane: PaneKind, on: bool| -> Option<(&'static str, Value)> {
            let flag = serde_json::json!({ "on": on });
            match pane {
                PaneKind::Find if on => Some(("find.open", Value::Null)),
                PaneKind::Find => Some(("find.close", Value::Null)),
                PaneKind::Jobs => Some(("jobs.show", flag)),
                PaneKind::Navigator(crate::navigators::NavKind::Messages) => Some(("messages.show", flag)),
                PaneKind::Preview => Some(("preview.show", flag)),
                PaneKind::History => Some(("history.show", flag)),
                PaneKind::Glossary => Some(("help.glossary", flag)),
                // The bottom dock's other tables (the PLC grid, Tubes, Media).
                PaneKind::Navigator(kind) => Some((
                    "navigator.show",
                    serde_json::json!({ "kind": kind.word(), "on": on }),
                )),
                _ => None,
            }
        };
        let panes: Vec<PaneKind> = if want {
            let mut kept = std::mem::take(&mut self.panes.bottom_closed);
            if kept.is_empty() {
                kept.push(PaneKind::Navigator(crate::navigators::NavKind::Messages));
            }
            kept
        } else {
            let open: Vec<PaneKind> = self
                .panes
                .layout
                .panes()
                .into_iter()
                .filter(|p| PaneKind::BOTTOM.contains(p))
                .collect();
            self.panes.bottom_closed.clone_from(&open);
            open
        };
        let keys = self.focus;
        for pane in panes {
            if let Some((action, params)) = toggle(pane, want) {
                // A pane that cannot open now (Preview without a card) stays closed; the others still open.
                let _ = self.dispatch(action, &params);
            }
        }
        if want {
            // The dock coming back is a toggle (doc 16 §4.4): the keyboard stays where it was, though the panes' own
            // commands, each naming its pane, give it to theirs.
            self.focus = keys;
        }
        Outcome::Done
    }
}

impl Frame {
    /// The number of entries of the open project's history.
    fn history_len(&self) -> usize {
        self.project
            .as_ref()
            .map_or(0, |p| p.session.history().entries().len())
    }

    /// `history.row {step?, to?}`: moves the row cursor `step` rows down the list (to older entries; negative: up), or
    /// to the `first` (newest) or `last` (oldest) entry, clamped. Without a cursor a step starts at the `now` entry.
    pub(crate) fn act_history_row(&mut self, p: &Map<String, Value>) -> Outcome {
        let len = self.history_len();
        if len == 0 {
            return Outcome::refused(key!("reason-undo-history-empty"));
        }
        let to = or_return!(super::string_param(p, "to"));
        let step = or_return!(int_param(p, "step"));
        let index = match (to, step) {
            (Some("first"), None) => len - 1,
            (Some("last"), None) => 0,
            (None, Some(step)) => {
                let cursor = self.project.as_ref().map_or(0, |p| p.session.history().cursor());
                let from = self.history.row.unwrap_or(cursor.saturating_sub(1).min(len - 1));
                // Down the list is toward older entries: a smaller index.
                let moved = i64::try_from(from).unwrap_or(0).saturating_sub(step);
                usize::try_from(moved.clamp(0, i64::try_from(len - 1).unwrap_or(0))).unwrap_or(0)
            }
            (None, None) => return failed(key!("error-missing-param"), &["step"]),
            _ => return failed(key!("error-bad-param"), &["to"]),
        };
        self.history.row = Some(index);
        Outcome::Done
    }

    /// The entry index of `history.undo_to`'s or `history.changes`' `entry` (from 1), else the row cursor's.
    fn history_entry(&self, p: &Map<String, Value>) -> Result<usize, Outcome> {
        let len = self.history_len();
        match entry_param(p)? {
            Some(n) if n <= len => Ok(n - 1),
            Some(n) => Err(failed(
                key!("error-unknown-entry"),
                &[&n.to_string(), &len.to_string()],
            )),
            None => self
                .history
                .row
                .filter(|i| *i < len)
                .ok_or_else(|| failed(key!("error-missing-param"), &["entry"])),
        }
    }
}

impl Whole {
    /// `history.undo_to {entry?}` (Undo to here; Enter on a row): undoes while the history's cursor is above the
    /// entry's number, or redoes while it is below; stops at the first refusal (a barrier, a `HumanOnly` step from a
    /// script) with its reason. Only the last step crossed restores its context.
    pub(crate) fn act_history_undo_to(&mut self, p: &Map<String, Value>) -> Outcome {
        let index = or_return!(self.history_entry(p));
        let target = index + 1;
        self.history.quiet = true;
        self.history.crossed = None;
        let mut out = Outcome::Done;
        let cursor_now = |m: &Whole| m.project.as_ref().map(|p| p.session.history().cursor());
        // One direction only: a step of several entries may carry the cursor past the target, and the walk ends there.
        let down = cursor_now(self).is_some_and(|c| c > target);
        while let Some(cursor) = cursor_now(self).filter(|c| if down { *c > target } else { *c < target }) {
            let step = if down { self.act_undo() } else { self.act_redo() };
            let after = self.project.as_ref().map(|p| p.session.history().cursor());
            if step != Outcome::Done || after == Some(cursor) {
                out = step;
                break;
            }
        }
        self.history.quiet = false;
        if let Some((rev, pages)) = self.history.crossed.take() {
            self.restore_context(rev, &pages);
        }
        out
    }
}

impl Frame {
    /// `history.changes {entry?}` (Show changes): the entry's records with their labels and changed members, in a
    /// popup that Escape closes.
    pub(crate) fn act_history_changes(&mut self, p: &Map<String, Value>) -> Outcome {
        let index = or_return!(self.history_entry(p));
        let project = or_return!(crate::shell::gated(&self.project));
        let records = project.session.history_entities(index);
        self.history.changes = Some((index, records));
        Outcome::Done
    }

    // -----------------------------------------------------------------------------------------------------------
    // Context restore

    /// The context of an action about to run: the focused tab's page and viewport and the window selection; `None`
    /// without a project or a canvas.
    pub(super) fn take_context(&self) -> Option<(u64, u64, HistoryContext)> {
        let project = self.project.as_ref()?;
        let area = self.area.as_ref()?;
        let tab = area.current();
        let viewport = tab.canvas.as_ref()?.viewport();
        Some((
            project.epoch,
            project.session.world().rev.0,
            HistoryContext {
                page: tab.page,
                viewport,
                selection: self.tools.selection.items.clone(),
                decks: self.tools.selection.decks.clone(),
            },
        ))
    }

    /// Keeps `before` (taken before the action) under the revision of every history entry the action committed in the
    /// same project session.
    pub(super) fn keep_contexts(&mut self, before: Option<(u64, u64, HistoryContext)>) {
        let Some((epoch, rev, context)) = before else {
            return;
        };
        let Some(project) = self.project.as_ref().filter(|p| p.epoch == epoch) else {
            return;
        };
        let new: Vec<u64> = project
            .session
            .history()
            .entries()
            .iter()
            .map(|e| e.rev().0)
            .filter(|r| *r > rev)
            .collect();
        for r in new {
            self.history.keep_context(r, context.clone());
        }
    }
}

impl Whole {
    /// After an Undo or a Redo of history entry `index`: what it took back or did again and where
    /// ([`HistoryPane::pages_words`]), in a toast
    /// ("Undone: Draw wire on 101"), with Go to page when no page it changed is the one on show (an Undo with a
    /// box on the pointer took back a step on another page, and nothing said so). `drew` are the pages it touched
    /// before it was stepped (an Undo takes away what it drew there); the pages it touches after it join them. The
    /// history panel's walk says nothing step by step, nor a toast's Undo of the step the toast names.
    pub(super) fn say_history_step(&mut self, index: usize, redo: bool, drew: Vec<String>) {
        if self.history.quiet || self.history.unsaid {
            return;
        }
        let Some(project) = &self.project else { return };
        let view = project.session.history_view();
        let Some(row) = view.rows.get(index) else { return };
        let title = HistoryPane::label_words(row);
        let pages = self.step_pages(index, drew);
        let what = if pages.is_empty() {
            title
        } else {
            crate::strings::format(
                key!("history-changed-on"),
                &[&title, &HistoryPane::pages_words(&pages)],
            )
        };
        let words = if redo {
            key!("history-redone")
        } else {
            key!("history-undone")
        };
        let text = crate::strings::format(words, &[&what]);
        let here = self.current_folio().map(str::to_owned);
        let elsewhere = pages
            .first()
            .filter(|_| here.as_ref().is_none_or(|h| !pages.contains(h)))
            .and_then(|f| PageRow::by_folio(self.page_rows(), f).map(|r| r.id));
        match elsewhere {
            Some(page) => {
                let go_to = self.go_to_offer(page);
                self.notify_offer(text, go_to);
            }
            None => self.notify_with(text, "edit", false),
        }
    }
}

impl Whole {
    /// After an undo or redo that crossed `step` (the revision it was committed at and the folios of the pages it
    /// changed): shows the page it changed ([`Self::restore_context`]), unless Undo to here walks (it shows the last
    /// step's only).
    pub(super) fn crossed_step(&mut self, step: Option<(u64, Vec<String>)>) {
        if step.is_some() {
            self.history.crossed = step;
        }
        if !self.history.quiet
            && let Some((rev, pages)) = self.history.crossed.take()
        {
            self.restore_context(rev, &pages);
        }
    }
}

impl Frame {
    /// The folios of the pages history entry `index` changed: `drew`, those it touched before it was stepped (an Undo
    /// takes away what it drew there), then those it touches after.
    pub(super) fn step_pages(&self, index: usize, drew: Vec<String>) -> Vec<String> {
        let mut pages = drew;
        let Some(project) = &self.project else {
            return pages;
        };
        if let Some(row) = project.session.history_view().rows.get(index) {
            for folio in &row.pages {
                if !pages.contains(folio) {
                    pages.push(folio.clone());
                }
            }
        }
        pages
    }
}

impl Whole {
    /// After an undo or redo of the step committed at `rev`, which changed the pages `pages` (folios): the page the step
    /// changed is shown. The context kept under `rev` comes back (the page as a jump if it still exists, its viewport,
    /// and the items of its selection that still exist) when its page is one the step changed, or no page the step
    /// changed exists (it changed none, or the Undo of a new page took it away); else the page on show
    /// stays when the step changed it, and the first page the step changed opens as a jump when it did not (a change
    /// made on page 1 from page 5, by a quick fix or in Properties, showed page 5). Nothing without a
    /// kept context: the toast offers Go to page.
    pub(super) fn restore_context(&mut self, rev: u64, pages: &[String]) {
        let Some(context) = self.history.contexts.get(&rev).cloned() else {
            return;
        };
        let folio = |s: &Self, page| s.row_index(page).map(|i| s.page_rows()[i].folio.clone());
        let changed = pages
            .iter()
            .find_map(|f| PageRow::by_folio(self.page_rows(), f).map(crate::canvas::PageId::of));
        let made_on = |s: &Self, page| folio(s, page).is_some_and(|f| pages.contains(&f));
        let here = self.current_page().is_some_and(|p| made_on(self, p));
        // Where it was made, when that is a page it changed or no page it changed is left.
        let back = changed.is_none() || made_on(self, context.page);
        if let Some(g) = self.area.as_ref().map(|a| a.focused) {
            match changed {
                _ if back && self.row_index(context.page).is_some() => {
                    self.restore_location(g, context.page, context.viewport);
                }
                // The page on show is one it changed: it stays.
                _ if here => {}
                Some(page) => self.jump_to(g, page),
                None => {}
            }
        }
        let Some(project) = &self.project else { return };
        let items: Vec<EntityRef> = context
            .selection
            .into_iter()
            .filter(|e| project.session.can_be_picked(e.0))
            .collect();
        let decks: std::collections::BTreeMap<_, _> = context
            .decks
            .into_iter()
            .filter(|(d, _)| project.session.can_be_picked(*d))
            .collect();
        if (items != self.tools.selection.items || decks != self.tools.selection.decks)
            && self
                .tools
                .selection
                .apply_with_decks(&crate::tools::SelectionChange::Replace(items), decks)
        {
            self.announce_selection();
        }
    }
}
