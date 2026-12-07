// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Preview tab's host duties, the renumber dialogs and their `bulk` card
//! and the GUI purge step.
//!
//! **The Preview tab.** [`ShellModel::sync_preview`] runs at the end of every dispatch and after the window changed the
//! layout: a new card (by [`crate::preview::card_key`]) fetches its lists once (`Session::preview_entities`, counted) and
//! shows the tab; a card whose tab was closed is cancelled; when the last card is applied or cancelled, a tab the cards
//! opened closes and a tab the user opened by hand stays. The card itself stays the property grid's state and its
//! `card` describe line is unchanged.
//!
//! **The renumber dialogs** build `page.renumber` and `numbering.renumber` with explicit values (UUIDs, never
//! references), preview them through the host's path and open the `bulk` card; Apply commits one transaction through
//! [`ShellModel::commit`] (headless one command-log line, so `--record` replays it). Like the creation dialogs,
//! a dialog opens only in the window, when the action lacks its required parameter (`start`, `scheme`);
//! headless the step fails naming it.
//!
//! **The purge step** lists `Session::purge_preview`'s files in a confirmation and commits `project.assets.purge` with
//! exactly the listed hashes from the GUI origin. The command is `HumanOnly`: headless the action refuses.

use ew_api::output::Uuid;
use ew_api::{AnyCommand, PurgeError, Submit};
use serde_json::{Map, Value, json};

use super::forms::{FormDialog, FormField};
use super::navigation::bump;
use super::tools::Kept;
use super::{Dialog, Mode, Outcome, ShellModel, failed, string_param};
use crate::layout::PaneKind;
use crate::preview::{PreviewPane, WireChange, XrefChange, card_key};
use crate::properties::{Card, CardOrigin, PendingEdit};
use crate::strings;
use crate::strings::Key;
use crate::tools::PreviewState;
use crate::{count_key, key};

/// The words a boolean field of a renumber dialog offers.
pub(super) const BOOL_CHOICES: &[&str] = &["false", "true"];

/// The scopes of Renumber devices.
pub(super) const DEVICE_SCOPES: &[&str] = &["project", "page", "selection"];

/// The schemes of `numbering.renumber` (its `scheme` schema).
pub(super) const SCHEMES: &[&str] = &["page_based"];

/// The most file names the purge confirmation lists before "and `<n>` more".
pub const PURGE_LISTED: usize = 20;

/// A whole-number parameter: a number or its decimal text; `Ok(None)` when absent or empty.
pub(super) fn uint_param(p: &Map<String, Value>, name: &str) -> Result<Option<u32>, Outcome> {
    match p.get(name) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(n)) => n
            .as_u64()
            .and_then(|v| u32::try_from(v).ok())
            .map(Some)
            .ok_or_else(|| failed(key!("error-bad-param"), &[name])),
        Some(Value::String(s)) if s.trim().is_empty() => Ok(None),
        Some(Value::String(s)) => s
            .trim()
            .parse::<u32>()
            .map(Some)
            .map_err(|_| failed(key!("error-bad-param"), &[name])),
        Some(_) => Err(failed(key!("error-bad-param"), &[name])),
    }
}

/// A boolean parameter: a JSON boolean or the dialog's `true` / `false`; `default` when absent or empty.
pub(super) fn bool_text_param(p: &Map<String, Value>, name: &str, default: bool) -> Result<bool, Outcome> {
    match p.get(name) {
        None | Some(Value::Null) => Ok(default),
        Some(Value::Bool(b)) => Ok(*b),
        Some(Value::String(s)) => match s.trim() {
            "" => Ok(default),
            "true" => Ok(true),
            "false" => Ok(false),
            _ => Err(failed(key!("error-bad-param"), &[name])),
        },
        Some(_) => Err(failed(key!("error-bad-param"), &[name])),
    }
}

/// The leading number of a folio (`101` of `101.1`).
fn folio_number(folio: &str) -> Option<u32> {
    let digits: String = folio.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

/// The text of a purge refusal in the window's language: its keyed text, which names no path.
fn purge_reason(e: &PurgeError) -> String {
    super::tools::rejected_words("", Some(&ew_api::purge_refusal(e)))
}

impl ShellModel {
    // -----------------------------------------------------------------------------------------------------------
    // The Preview tab

    /// The Preview tab's lists of the open card.
    pub fn preview_pane(&self) -> &PreviewPane {
        &self.preview
    }

    /// The Preview tab's summary line of the open card: its records, tags, cross-reference texts and pages
    /// (zero counts left out), or `None` without a card. The window paints it under the tab's header; the text interface
    /// prints it for a bulk or table card, which has no inline card of its own.
    pub fn preview_summary(&self) -> Option<String> {
        let card = self.props.card()?;
        // A route card's summary is its plan's lead, and so is an Arrange and route card's.
        if let crate::properties::CardOrigin::Route { lead, .. } = &card.origin {
            return Some(lead.clone());
        }
        if let crate::properties::CardOrigin::Arrange(a) = &card.origin {
            return Some(a.lead.clone());
        }
        if let crate::properties::CardOrigin::Cabinet(c) = &card.origin {
            return Some(c.lead.clone());
        }
        if let crate::properties::CardOrigin::PageCopy { lead, .. } = &card.origin {
            return Some(lead.clone());
        }
        if let crate::properties::CardOrigin::Wires(w) = &card.origin {
            return Some(w.lead.clone());
        }
        // A Save of his parts that the project holds: what Apply saves, every part by its number, and the copies of
        // this project that change with them; nothing is saved before it.
        if let crate::properties::CardOrigin::Part(p) = &card.origin
            && !p.saves.is_empty()
        {
            return Some(crate::preview::part_save_lead(p));
        }
        // A card with a lead (Move to page's) says what it does, then what its count of items is made of.
        if let crate::properties::CardOrigin::Bulk { lead: Some(lead), .. } = &card.origin {
            let made_of = crate::preview::records_made_of(self.preview.entities());
            return Some(format!("{lead} \u{b7} {made_of}"));
        }
        let records = card.preview.result.as_ref().map_or(0, |p| p.diff().len());
        // A count of one takes the singular ("1 item · 1 page"); a count of none is left out ("0
        // cross-reference texts"), the records always said.
        Some(crate::preview::counted(
            &[
                (count_key!("preview-records"), records),
                (count_key!("preview-tags-count"), self.preview.tags().len()),
                (count_key!("preview-xrefs-count"), self.preview.xrefs().len()),
                (count_key!("preview-pages-count"), self.preview.pages().len()),
            ],
            " \u{b7} ",
        ))
    }

    /// Whether the Preview tab is in the layout.
    pub fn preview_shown(&self) -> bool {
        self.panes.layout.panes().contains(&PaneKind::Preview)
    }

    /// The Preview tab follows the card (module documentation): a new card fetches its lists and shows the tab; a card
    /// whose tab was closed is cancelled; no card forgets the lists and, when the card chain opened the tab, closes it
    /// (a tab the user opened by hand stays; a fitted, untouched view refits to the freed space).
    pub(super) fn sync_preview(&mut self) {
        let Some(key) = self.props.card().map(card_key) else {
            let close = self.preview.key.is_some() && self.preview.opened_by_card;
            self.preview.clear();
            if close && self.preview_shown() {
                let layout = self.panes.layout.without(PaneKind::Preview);
                self.replace_layout(layout);
            }
            return;
        };
        if self.preview.key.as_ref() == Some(&key) {
            if !self.preview_shown() {
                // The tab was closed with the card pending: the card is cancelled.
                self.props.card = None;
                self.preview.clear();
            }
            return;
        }
        // A card following another (a paste choice's update card) keeps who opened the tab.
        let opened_by_card = if self.preview.key.is_some() {
            self.preview.opened_by_card
        } else {
            !self.preview_shown()
        };
        self.fetch_preview_lists();
        self.preview.key = Some(key);
        self.preview.opened_by_card = opened_by_card;
        let layout = self
            .panes
            .layout
            .with_bottom(PaneKind::Preview)
            .showing(PaneKind::Preview);
        self.replace_layout(layout);
    }

    /// The open card's lists: its records (one `Session::preview_entities`), its tag and cross-reference changes in
    /// display order, the folios of its affected pages.
    fn fetch_preview_lists(&mut self) {
        self.preview.clear();
        let rows = self.page_rows().to_vec();
        let calls = &self.calls;
        let (Some(project), Some(card)) = (&self.project, self.props.card.as_ref()) else {
            return;
        };
        let Ok(preview) = &card.preview.result else {
            return;
        };
        bump(calls, |c| c.preview_entities += 1);
        self.preview.entities = project.session.preview_entities(preview);
        // A copy of pages says first what it leaves out and what continues outside it; a move what stays; an update
        // what changes.
        self.preview.notices = match &card.origin {
            CardOrigin::PageCopy { rows, .. } => rows
                .iter()
                .map(|words| crate::preview::PreviewNotice {
                    words: words.clone(),
                    change: None,
                    under: false,
                })
                .collect(),
            CardOrigin::Bulk { rows, .. } => rows.clone(),
            CardOrigin::Wires(w) => w
                .lines
                .iter()
                .map(|words| crate::preview::PreviewNotice {
                    words: words.clone(),
                    change: None,
                    under: false,
                })
                .collect(),
            _ => Vec::new(),
        };
        self.preview
            .notices
            .extend(super::tools::preview_notices(&preview.outcome().notices));
        let position = |page: Uuid| rows.iter().position(|r| r.id == page);
        let mut pages: Vec<usize> = preview
            .affected_pages()
            .iter()
            .filter_map(|p| position(p.as_uuid()))
            .collect();
        pages.sort_unstable();
        // A page whose folio the card changes is named by both folios, read from the candidate model.
        let after = project.session.preview_folios(preview);
        self.preview.pages = pages
            .into_iter()
            .map(|i| {
                let folio = rows[i].folio.clone();
                let new = after
                    .iter()
                    .find(|(id, _)| *id == rows[i].id)
                    .map(|(_, f)| f.clone())
                    .filter(|f| *f != folio);
                (folio, new)
            })
            .collect();
        let mut tags: Vec<(String, String)> = card
            .preview
            .derived
            .tags
            .iter()
            .map(|t| (t.before.clone(), t.after.clone()))
            .collect();
        tags.sort_by(|a, b| crate::shell::natural_cmp(&a.0, &b.0).then_with(|| a.cmp(b)));
        self.preview.tags = tags;
        // A text's page and its folio as the card leaves them: a representation the card makes (the interruption points
        // of a move) and a page it makes (Move to page's new page) are in the candidate only, and a row read from the
        // model as it stands had nothing before its colon.
        let (q, candidate) = (
            project.session.query(),
            project.session.query_over(preview.candidate()),
        );
        let mut xrefs: Vec<(usize, XrefChange)> = card
            .preview
            .derived
            .xrefs
            .iter()
            .map(|x| {
                let page = candidate
                    .reps()
                    .get(x.key)
                    .or_else(|| q.reps().get(x.key))
                    .map(|r| r.page.as_uuid());
                let at = page.and_then(|p| after.iter().position(|(id, _)| *id == p));
                // A page the card takes away keeps the folio it had.
                let folio = at
                    .map(|i| after[i].1.clone())
                    .or_else(|| page.and_then(position).map(|i| rows[i].folio.clone()))
                    .unwrap_or_default();
                (
                    at.unwrap_or(usize::MAX),
                    XrefChange {
                        folio,
                        before: x.before.clone(),
                        after: x.after.clone(),
                    },
                )
            })
            .collect();
        xrefs.sort_by(|a, b| {
            a.0.cmp(&b.0)
                .then_with(|| crate::shell::natural_cmp(&a.1.before, &b.1.before))
                .then_with(|| a.1.before.cmp(&b.1.before))
                .then_with(|| a.1.after.cmp(&b.1.after))
        });
        self.preview.xrefs = xrefs.into_iter().map(|(_, x)| x).collect();
        // Each with the wire's two ends, so that a person knows which wire a number is on (doc 08 §5.4).
        let changes = &card.preview.derived.wires;
        let keys: Vec<Uuid> = changes.iter().map(|w| w.key.as_uuid()).collect();
        let ends = if keys.is_empty() {
            Vec::new()
        } else {
            project.session.preview_wire_ends(preview, &keys)
        };
        let mut wires: Vec<WireChange> = changes
            .iter()
            .zip(ends)
            .map(|(w, ends)| WireChange {
                before: w.before.clone(),
                after: w.after.clone(),
                ends: ends
                    .map(|[a, b]| strings::format(key!("preview-wire-ends"), &[&a, &b]))
                    .unwrap_or_default(),
            })
            .collect();
        // In the order of the new numbers (doc 08 §5.4).
        wires.sort_by(|a, b| crate::shell::natural_cmp(&a.after, &b.after).then_with(|| a.cmp(b)));
        self.preview.wires = wires;
    }

    /// `preview.show {on?}`: shows or closes the Preview tab; closing it with a card pending cancels the card.
    pub(crate) fn act_preview_show(&mut self, p: &Map<String, Value>) -> Outcome {
        let shown = self.preview_shown();
        let want = or_return!(super::jobs::bool_param(p, "on", !shown));
        let layout = if want {
            self.panes
                .layout
                .with_bottom(PaneKind::Preview)
                .showing(PaneKind::Preview)
        } else {
            self.panes.layout.without(PaneKind::Preview)
        };
        self.replace_layout(layout);
        Outcome::Done
    }

    // -----------------------------------------------------------------------------------------------------------
    // The bulk card

    /// Previews the `Bulk` command `name` with `params` through the host's path and shows its `bulk` card; a refused
    /// preview opens no card and is the outcome's message.
    pub(super) fn preview_bulk(&mut self, name: &str, params: Value) -> Outcome {
        self.preview_host_card(name, params, key!("reason-bulk"))
    }

    /// Previews the command `name` that a host action built (a renumber dialog, Draw ▸ Bond) and shows its card with
    /// the reason `reason`; Apply goes through [`ShellModel::apply_bulk_card`]. A refused preview opens no card and is
    /// the outcome's message.
    pub(super) fn preview_host_card(&mut self, name: &str, params: Value, reason: Key<'static>) -> Outcome {
        let origin = CardOrigin::Bulk {
            rows: Vec::new(),
            lead: None,
        };
        self.preview_host_card_as(name, params, reason, origin)
    }

    /// A value of the company standard set in its own form (Colour profile, Wire cross-sections, Numbering): committed
    /// at once when its whole effect is that value (the project record alone, no tag, cross-reference text or wire
    /// number changes), as a Properties row is; else its card, which names what else changes.
    pub(super) fn set_standard(&mut self, name: &str, params: Value, reason: Key<'static>) -> Outcome {
        let out = self.preview_host_card(name, params, reason);
        let alone = self.props.card().is_some_and(|c| {
            c.changes <= 1
                && c.preview.derived.is_empty()
                && c.preview
                    .result
                    .as_ref()
                    .is_ok_and(|p| p.outcome().notices.is_empty())
        });
        match self.props.card.take() {
            Some(card) if out == Outcome::Done && alone => self.apply_bulk_card(card),
            card => {
                self.props.card = card;
                out
            }
        }
    }

    /// [`ShellModel::preview_host_card`] with the card's origin (the part card).
    pub(super) fn preview_host_card_as(
        &mut self,
        name: &str,
        params: Value,
        reason: Key<'static>,
        origin: CardOrigin,
    ) -> Outcome {
        self.open_host_card(name, params, reason, origin, false)
    }

    /// The bulk card of a renumber dialog, which leads with the tags it changes.
    fn preview_renumber(&mut self, name: &str, params: Value) -> Outcome {
        let origin = CardOrigin::Bulk {
            rows: Vec::new(),
            lead: None,
        };
        self.open_host_card(name, params, key!("reason-bulk"), origin, true)
    }

    /// [`ShellModel::preview_host_card_as`], the card leading with its Tags list where `tags_first`.
    fn open_host_card(
        &mut self,
        name: &str,
        params: Value,
        reason: Key<'static>,
        origin: CardOrigin,
        tags_first: bool,
    ) -> Outcome {
        let Some(rev) = self.revision() else {
            return Outcome::refused(key!("reason-no-project"));
        };
        let cmd = AnyCommand {
            name: name.to_owned(),
            params: params.clone(),
        };
        let submit = Submit::from(super::ShellModel::origin_of(
            self.mode,
            self.person,
            &self.origin_file,
        ));
        let calls = &self.calls;
        let Some(project) = &mut self.project else {
            return Outcome::Done;
        };
        bump(calls, |c| c.preview_with += 1);
        let preview = match project.session.preview_with(&cmd, submit) {
            Ok(p) => p,
            // A refusal in the window's language, as every command error shows
            Err(e) => return super::tools::command_failed(&e, &cmd.params),
        };
        let derived = project.session.derived_diff(&preview);
        let changes = preview.diff().len();
        let edit = PendingEdit::for_command(name, params.clone());
        self.props.card = Some(Card {
            preview: PreviewState {
                base_rev: rev,
                command: params,
                name: name.to_owned(),
                result: Ok(preview),
                derived,
            },
            edit,
            targets: changes,
            changes,
            reason,
            origin,
            tags_first,
        });
        Outcome::Done
    }

    /// Apply on a bulk card: a fresh card commits one transaction; a stale one previews the same parameters again and
    /// shows a fresh card (a second Apply), as the reorder card does.
    pub(super) fn apply_bulk_card(&mut self, card: Card) -> Outcome {
        let Some(rev) = self.revision() else {
            return Outcome::Done;
        };
        if let Err(message) = &card.preview.result {
            let message = message.clone();
            self.props.card = Some(card);
            return Outcome::Failed { message };
        }
        if card.preview.base_rev == rev {
            let toast = self
                .plc_addressing_toast(&card)
                .or_else(|| self.page_copy_toast(&card))
                .or_else(|| self.libraries_update_toast(&card));
            let moved_to = self.moved_to(&card);
            let Card { preview, edit, .. } = card;
            let out = self.commit(edit.name.clone(), edit.params.clone(), Kept::Card(preview, None));
            if out == Outcome::Done
                && let Some(text) = toast
            {
                self.notify(text, true);
            }
            if out == Outcome::Done
                && let Some(folio) = moved_to
            {
                let _ = self.dispatch("page.goto", &json!({ "folio": folio }));
            }
            return out;
        }
        self.open_host_card(
            &card.edit.name,
            card.edit.params,
            card.reason,
            card.origin,
            card.tags_first,
        )
    }

    /// Completion toast after `library.update` applies, counting how many copies were updated.
    fn libraries_update_toast(&self, card: &Card) -> Option<String> {
        if card.edit.name != "library.update" {
            return None;
        }
        let preview = card.preview.result.as_ref().ok()?;
        let count = preview.diff().changes.len().max(1);
        Some(strings::format_count(
            crate::count_key!("toast-libraries-updated"),
            count,
        ))
    }

    /// What Apply of a PLC addressing card did, as its toast says it (after Freeze addresses it says
    /// that they were frozen): Freeze addresses counts the channel addresses it made manual and names
    /// the configuration project, Re-address counts the addresses that moved; `None` for another card.
    fn plc_addressing_toast(&self, card: &Card) -> Option<String> {
        let preview = card.preview.result.as_ref().ok()?;
        match card.edit.name.as_str() {
            "plc.freeze" => {
                let frozen = preview
                    .diff()
                    .changes
                    .iter()
                    .filter(|c| c.key.0.name() == "channel")
                    .count();
                let cfg = card.edit.params.get("config_project").and_then(Value::as_str)?;
                let name = self
                    .project_session()?
                    .plc_config_projects()
                    .into_iter()
                    .find(|(id, _)| id.to_string() == cfg)?
                    .1;
                Some(strings::format(
                    key!("toast-plc-freeze"),
                    &[
                        &strings::format_count(count_key!("plc-count-addresses"), frozen),
                        &name,
                    ],
                ))
            }
            "plc.readdress" => Some(strings::format(
                key!("toast-plc-readdress"),
                &[&strings::format_count(
                    count_key!("plc-count-addresses"),
                    preview.outcome().notices.len(),
                )],
            )),
            _ => None,
        }
    }

    // -----------------------------------------------------------------------------------------------------------
    // The renumber dialogs

    /// The section a renumber of pages starts from: the current page's section number, else `front`.
    fn current_section_text(&self) -> String {
        self.current_page()
            .and_then(|p| self.row_index(p))
            .and_then(|i| self.page_rows()[i].section.as_ref().map(|s| s.0.to_string()))
            .unwrap_or_else(|| "front".to_owned())
    }

    /// The page records of section `section` (`front`: of no section), in page order, without generated pages and the
    /// section's divider.
    fn section_pages(&self, section: &str) -> Result<Vec<(Uuid, String)>, Outcome> {
        let number = match section {
            "front" => None,
            text => Some(
                text.parse::<u32>()
                    .map_err(|_| failed(key!("error-bad-param"), &["section"]))?,
            ),
        };
        let pages: Vec<(Uuid, String)> = self
            .page_rows()
            .iter()
            // A section's divider page holds the range's first folio and keeps it (the renumber's own pages follow).
            .filter(|r| {
                !r.generated
                    && r.kind != ew_api::PageType::SectionDivider
                    && r.section.as_ref().map(|s| s.0) == number
            })
            .map(|r| (r.id, r.folio.clone()))
            .collect();
        if pages.is_empty() {
            return Err(match number {
                Some(_) => failed(key!("error-no-section"), &[section]),
                None => failed(key!("error-no-front-matter"), &[]),
            });
        }
        Ok(pages)
    }

    /// `pages.renumber {section?, start?, step?, keep_gaps?}` (Page, Renumber pages…): `page.renumber` of a section's
    /// pages (`front`: the pages of no section) from `start`, opening the `bulk` card. Without `start` the window opens
    /// the dialog (Section, Start, Step, Keep gaps); headless the step fails.
    pub(crate) fn act_pages_renumber(&mut self, p: &Map<String, Value>) -> Outcome {
        const ACTION: &str = "pages.renumber";
        let section = match string_param(p, "section") {
            Err(e) => return e,
            Ok(Some(s)) if !s.trim().is_empty() => s.trim().to_owned(),
            Ok(_) => self.current_section_text(),
        };
        let start = match uint_param(p, "start") {
            Err(e) => return self.form_done(ACTION, e),
            Ok(s) => s,
        };
        let Some(start) = start else {
            if self.mode == Mode::Headless || self.in_form_of(ACTION) {
                let out = Outcome::Failed {
                    message: self.missing_text("start"),
                };
                return self.form_done(ACTION, out);
            }
            let first = self
                .section_pages(&section)
                .ok()
                .and_then(|pages| pages.first().and_then(|(_, f)| folio_number(f)))
                .map(|n| n.to_string())
                .unwrap_or_default();
            let form = FormDialog {
                action: ACTION,
                title_key: key!("renumber-pages-title"),
                ok_key: key!("dialog-renumber"),
                fields: vec![
                    FormField {
                        label: None,
                        name: "section".into(),
                        label_key: key!("form-renumber-section"),
                        choices: &super::choices::NONE,
                        options: Vec::new(),
                        value: section,
                    },
                    FormField {
                        label: None,
                        name: "start".into(),
                        label_key: key!("form-start"),
                        choices: &super::choices::NONE,
                        options: Vec::new(),
                        value: first,
                    },
                    FormField {
                        label: None,
                        name: "step".into(),
                        label_key: key!("form-step"),
                        choices: &super::choices::NONE,
                        options: Vec::new(),
                        value: "1".to_owned(),
                    },
                    FormField {
                        label: None,
                        name: "keep_gaps".into(),
                        label_key: key!("form-keep-gaps"),
                        choices: &super::choices::BOOL,
                        options: Vec::new(),
                        value: "false".to_owned(),
                    },
                ],
                error: None,
                table: None,
            };
            return self.open_dialog(Dialog::Form(form));
        };
        let out = self.renumber_pages(&section, start, p);
        self.form_done(ACTION, out)
    }

    /// The `page.renumber` of [`ShellModel::act_pages_renumber`] once its start is known.
    fn renumber_pages(&mut self, section: &str, start: u32, p: &Map<String, Value>) -> Outcome {
        let step = match uint_param(p, "step") {
            Err(e) => return e,
            Ok(s) => s.unwrap_or(1),
        };
        let keep_gaps = or_return!(bool_text_param(p, "keep_gaps", false));
        let pages = or_return!(self.section_pages(section));
        let scope = if section == "front" {
            json!({ "pages": pages.iter().map(|(id, _)| id.to_string()).collect::<Vec<_>>() })
        } else {
            let number: u16 = section.parse().unwrap_or(u16::MAX);
            let id = self.project.as_ref().and_then(|pr| {
                pr.session
                    .query()
                    .sections()
                    .iter()
                    .find(|(_, s)| s.number == number)
                    .map(|(id, _)| id.as_uuid().to_string())
            });
            let Some(id) = id else {
                return failed(key!("error-no-section"), &[section]);
            };
            json!({ "section": id })
        };
        self.preview_renumber(
            "page.renumber",
            json!({ "scope": scope, "start": start, "step": step, "keep_gaps": keep_gaps }),
        )
    }

    /// `devices.renumber {scope?, scheme?, include_frozen?, only_nonconforming?}` (Tools, Renumber devices…):
    /// `numbering.renumber` of the project, the current page or the selected devices, opening the `bulk` card. Without
    /// `scheme` the window opens the dialog (Scope, Scheme, Include frozen tags, Only non-conforming tags); headless the
    /// step fails.
    pub(crate) fn act_devices_renumber(&mut self, p: &Map<String, Value>) -> Outcome {
        const ACTION: &str = "devices.renumber";
        let scope = match string_param(p, "scope") {
            Err(e) => return e,
            Ok(Some(s)) if !s.trim().is_empty() => s.trim().to_owned(),
            Ok(_) => "project".to_owned(),
        };
        let scheme = match string_param(p, "scheme") {
            Err(e) => return e,
            Ok(s) => s.map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned),
        };
        let Some(scheme) = scheme else {
            if self.mode == Mode::Headless || self.in_form_of(ACTION) {
                // Headless, the refusal names the schemes it takes.
                let message = if self.in_form_of(ACTION) {
                    self.missing_text("scheme")
                } else {
                    strings::format(
                        key!("error-missing-param-choices"),
                        &["scheme", &SCHEMES.join(", ")],
                    )
                };
                let out = Outcome::Failed { message };
                return self.form_done(ACTION, out);
            }
            let field = |name: &'static str, label_key, choices, value: &str| FormField {
                label: None,
                name: name.into(),
                label_key,
                choices,
                options: Vec::new(),
                value: value.to_owned(),
            };
            let form = FormDialog {
                action: ACTION,
                title_key: key!("renumber-devices-title"),
                ok_key: key!("dialog-renumber"),
                fields: vec![
                    field(
                        "scope",
                        key!("form-scope"),
                        &super::choices::DEVICE_SCOPES,
                        &scope,
                    ),
                    field(
                        "scheme",
                        key!("form-scheme"),
                        &super::choices::SCHEMES,
                        SCHEMES[0],
                    ),
                    field(
                        "include_frozen",
                        key!("form-include-frozen"),
                        &super::choices::BOOL,
                        "false",
                    ),
                    field(
                        "only_nonconforming",
                        key!("form-only-nonconforming"),
                        &super::choices::BOOL,
                        "true",
                    ),
                ],
                error: None,
                table: None,
            };
            return self.open_dialog(Dialog::Form(form));
        };
        let out = self.renumber_devices(&scope, &scheme, p);
        self.form_done(ACTION, out)
    }

    /// The `numbering.renumber` of [`ShellModel::act_devices_renumber`] once its scheme is known.
    fn renumber_devices(&mut self, scope: &str, scheme: &str, p: &Map<String, Value>) -> Outcome {
        if !SCHEMES.contains(&scheme) {
            return failed(key!("error-bad-param"), &["scheme"]);
        }
        let include_frozen = or_return!(bool_text_param(p, "include_frozen", false));
        let only = or_return!(bool_text_param(p, "only_nonconforming", true));
        let scope = match scope {
            "project" => json!("project"),
            "page" => {
                let page = self
                    .current_page()
                    .and_then(|p| self.row_index(p))
                    .map(|i| &self.page_rows()[i])
                    .filter(|r| !r.generated);
                match page {
                    Some(r) => json!({ "pages": [r.id.to_string()] }),
                    None => {
                        return Outcome::refused(key!("reason-no-page"));
                    }
                }
            }
            "selection" => {
                let devices = self.selected_devices();
                if devices.is_empty() {
                    return Outcome::refused(key!("reason-no-devices-selected"));
                }
                json!({ "selection": devices })
            }
            _ => return failed(key!("error-bad-param"), &["scope"]),
        };
        self.preview_renumber(
            "numbering.renumber",
            json!({
                "scope": scope,
                "scheme": scheme,
                "include_frozen": include_frozen,
                "options": { "only_nonconforming": only },
            }),
        )
    }

    /// `wires.renumber {scope?, include_frozen?}` (Draw ▸ Connect ▸ Wire numbers ▸ Renumber wires…, doc 08 §5.4):
    /// `numbering.renumber_wires` in its card at once, no dialog: on the selected wires where wires are selected, else on
    /// the page on show. The card's scope and tick run it again with the one they change (an open card keeps the
    /// other); the card says when a released revision stands behind the project and when the pages print the
    /// potentials' codes, and counts the numbers that change and stay.
    pub(crate) fn act_wires_renumber(&mut self, p: &Map<String, Value>) -> Outcome {
        let open = self.props.card().and_then(|c| match &c.origin {
            CardOrigin::Wires(w) => Some((w.scope, w.include_frozen)),
            _ => None,
        });
        let selected = self.selected_wires();
        let page = self
            .current_page()
            .and_then(|p| self.row_index(p))
            .map(|i| &self.page_rows()[i])
            .filter(|r| !r.generated)
            .map(|r| (r.id, r.folio.clone()));
        let scope: &'static str = match string_param(p, "scope") {
            Err(e) => return e,
            Ok(Some("selection")) => "selection",
            Ok(Some("page")) => "page",
            Ok(Some("project")) => "project",
            Ok(Some(s)) if !s.trim().is_empty() => return failed(key!("error-bad-param"), &["scope"]),
            Ok(_) => match open {
                Some((scope, _)) => scope,
                None if !selected.is_empty() => "selection",
                None if page.is_some() => "page",
                None => "project",
            },
        };
        let include_frozen = or_return!(bool_text_param(p, "include_frozen", open.is_some_and(|(_, f)| f)));
        let scope_json = match (scope, &page) {
            ("selection", _) if selected.is_empty() => {
                return Outcome::refused(key!("reason-no-wires-selected"));
            }
            ("selection", _) => {
                json!({ "selection": selected.iter().map(Uuid::to_string).collect::<Vec<_>>() })
            }
            ("page", Some((id, _))) => json!({ "pages": [id.to_string()] }),
            ("page", None) => return Outcome::refused(key!("reason-no-page")),
            _ => json!("project"),
        };
        let params = json!({ "scope": scope_json, "include_frozen": include_frozen });
        let mut lines = Vec::new();
        if let Some(label) = self.released_labels().last() {
            lines.push(strings::format(key!("wires-renumber-released"), &[label]));
        }
        if self.wire_numbering_per_potential() {
            lines.push(strings::text(key!("wires-renumber-per-potential")).to_owned());
        }
        let card = crate::properties::WiresCard {
            scope,
            selected,
            page,
            include_frozen,
            lines,
            lead: String::new(),
        };
        let out = self.preview_host_card_as(
            "numbering.renumber_wires",
            params,
            key!("reason-bulk"),
            CardOrigin::Wires(Box::new(card)),
        );
        // The lead counts what the plan changes: the numbers, the rows of the wire list and the wire markers.
        let lead = self.props.card().and_then(|c| {
            let preview = c.preview.result.as_ref().ok()?;
            let (in_scope, changed, markers) =
                self.project.as_ref()?.session.renumber_wires_counts(preview)?;
            Some(strings::format_counts(
                count_key!("wires-renumber-lead"),
                &[changed, in_scope, in_scope.saturating_sub(changed), markers],
                &[],
            ))
        });
        if let (Some(lead), Some(CardOrigin::Wires(w))) =
            (lead, self.props.card.as_mut().map(|c| &mut c.origin))
        {
            w.lead = lead;
        }
        out
    }

    // -----------------------------------------------------------------------------------------------------------
    // The purge step

    /// `project.purge_assets {confirm?}` (Tools, Purge unused images…): without `confirm` the confirmation lists
    /// `Session::purge_preview`'s image files; with it `project.assets.purge` of exactly those files is committed from
    /// the GUI origin (its own marker line enters the history), and without an open confirmation it refuses. An empty
    /// plan refuses; headless the action refuses (`HumanOnly`).
    pub(crate) fn act_purge_assets(&mut self, p: &Map<String, Value>) -> Outcome {
        if self.mode == Mode::Headless {
            return Outcome::refused(key!("reason-human-only"));
        }
        let confirm = or_return!(super::jobs::bool_param(p, "confirm", false));
        let project = or_return!(crate::shell::gated(&self.project));
        if !confirm {
            let plan = match project.session.purge_preview() {
                Ok(plan) => plan,
                Err(e) => return failed(key!("error-purge"), &[&purge_reason(&e)]),
            };
            if plan.remove.is_empty() {
                return Outcome::refused(key!("reason-nothing-to-purge"));
            }
            let files = plan
                .remove
                .iter()
                .map(|f| {
                    let path = f.path.as_str();
                    path.rsplit('/').next().unwrap_or(path).to_owned()
                })
                .collect();
            let assets = plan.remove.iter().map(|f| f.sha256.to_string()).collect();
            return self.open_dialog(Dialog::ConfirmPurge { files, assets });
        }
        // The purge's origin is judged per submission like the revision steps'. A
        // window no person drives (the visual driver) opens and frames the confirmation, but its confirm is refused,
        // and the purge commits from `self.origin()`, never a hard-coded GUI origin.
        if !self.person {
            return Outcome::refused(key!("reason-human-only"));
        }
        // `confirm` purges exactly the files the open confirmation lists; without it nothing is purged (an empty
        // `project.assets.purge` would remove every purgeable file unconfirmed).
        let Some(Dialog::ConfirmPurge { assets, .. }) = &self.dialog else {
            return Outcome::refused(key!("reason-no-purge-dialog"));
        };
        let cmd = AnyCommand {
            name: "project.assets.purge".to_owned(),
            params: json!({ "assets": assets }),
        };
        let origin = self.origin();
        let calls = &self.calls;
        let Some(project) = &mut self.project else {
            return Outcome::Done;
        };
        bump(calls, |c| c.preview_with += 1);
        let result = project
            .session
            .preview_with(&cmd, Submit::from(origin))
            .and_then(|preview| {
                bump(calls, |c| c.commit += 1);
                project.session.commit(preview)
            });
        match result {
            Ok(_) => {
                if matches!(self.dialog, Some(Dialog::ConfirmPurge { .. })) {
                    self.dialog = None;
                }
                Outcome::Done
            }
            Err(e) => failed(key!("error-purge"), &[&e.to_string()]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parameters_read_numbers_and_dialog_texts() {
        let p = json!({"a": 3, "b": "7", "c": " ", "d": -1, "t": "true", "f": false, "x": "maybe"});
        let p = p.as_object().unwrap();
        assert_eq!(uint_param(p, "a"), Ok(Some(3)));
        assert_eq!(uint_param(p, "b"), Ok(Some(7)));
        assert_eq!(uint_param(p, "c"), Ok(None));
        assert_eq!(uint_param(p, "none"), Ok(None));
        assert!(uint_param(p, "d").is_err());
        assert_eq!(bool_text_param(p, "t", false), Ok(true));
        assert_eq!(bool_text_param(p, "f", true), Ok(false));
        assert_eq!(bool_text_param(p, "none", true), Ok(true));
        assert!(bool_text_param(p, "x", true).is_err());
        assert_eq!(folio_number("101.1"), Some(101));
        assert_eq!(folio_number("A"), None);
    }

    /// The stale purge refusal has a form for one image, in both languages; the count decides.
    #[test]
    fn the_stale_purge_refusal_counts_its_images() {
        let stale = |n: u8| PurgeError::Stale((0..n).map(|i| ew_api::Sha256([i; 32])).collect());
        assert_eq!(
            purge_reason(&stale(1)),
            "1 of the listed images can no longer be purged; preview again; nothing was removed"
        );
        assert_eq!(
            purge_reason(&stale(2)),
            "2 of the listed images can no longer be purged; preview again; nothing was removed"
        );
        assert!(strings::set_locale("nl"));
        let dutch = (purge_reason(&stale(1)), purge_reason(&stale(2)));
        assert!(strings::set_locale("en"));
        assert_eq!(
            dutch,
            (
                "1 van de vermelde afbeeldingen kan niet meer worden opgeruimd; bekijk het voorbeeld opnieuw; er is \
                 niets verwijderd"
                    .to_owned(),
                "2 van de vermelde afbeeldingen kunnen niet meer worden opgeruimd; bekijk het voorbeeld opnieuw; er \
                 is niets verwijderd"
                    .to_owned()
            )
        );
    }
}
