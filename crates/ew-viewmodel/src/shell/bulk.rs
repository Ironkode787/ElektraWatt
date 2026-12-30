// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Preview tab's host duties, the renumber dialogs and their `bulk` card
//! and the GUI purge step.
//!
//! **The Preview tab.** [`Frame::sync_preview`] runs at the end of every dispatch and after the window changed the
//! layout: a new card (by [`crate::preview::card_key`]) fetches its lists once (`Session::preview_entities`, counted) and
//! shows the tab; a card whose tab was closed is cancelled; when the last card is applied or cancelled, a tab the cards
//! opened closes and a tab the user opened by hand stays. The card itself stays the property grid's state and its
//! `card` describe line is unchanged.
//!
//! **The renumber dialogs** build `page.renumber` and `numbering.renumber` with explicit values (UUIDs, never
//! references), preview them through the host's path and open the `bulk` card; Apply commits one transaction through
//! `Whole::commit` (headless one command-log line, so `--record` replays it). Like the creation dialogs,
//! a dialog opens only in the window, when the action lacks its required parameter (`start`, `scheme`);
//! headless the step fails naming it.
//!
//! **The purge step** lists `Session::purge_preview`'s files in a confirmation and commits `project.assets.purge` with
//! exactly the listed hashes from the GUI origin. The command is `HumanOnly`: headless the action refuses.

use ew_api::commands::{
    Command as _, ConnectSensors, DeleteSelection, DeviceScope, FixAll, FreezeAddresses, MergeStructureNodes,
    MoveLayoutSpace, NumberingScheme, OccupancyParam, PageScope, Readdress, RenumberDevices, RenumberOptions,
    RenumberPages, RenumberWires, SetPositions, UpdateLibraryCopies, WireScope,
};
use ew_api::output::{Id, Uuid};
use ew_api::{DerivedChange, DynCommand, PurgeError, Submit};
use serde_json::{Map, Value, json};

use super::forms::{FormDialog, FormField};
use super::navigation::bump;
use super::tools::Kept;
use super::{Dialog, Mode, Outcome, failed, string_param};
use crate::layout::PaneKind;
use crate::preview::{PreviewPane, WireChange, XrefChange, card_key};
use crate::properties::{Card, PendingEdit};
use crate::shell::CardOrigin;
use crate::shell::Frame;
use crate::shell::whole::Whole;
use crate::strings;
use crate::strings::Key;
use crate::tools::PreviewState;
use crate::{count_key, key};
use ew_api::commands::PurgeAssets;

/// The words a boolean field of a renumber dialog offers.
pub(super) const BOOL_CHOICES: &[&str] = &["false", "true"];

/// The scopes of Renumber devices.
pub(super) const DEVICE_SCOPES: &[&str] = &["project", "page", "selection"];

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
    super::tools::rejected_words(&ew_api::purge_refusal(e))
}

impl Frame {
    // -----------------------------------------------------------------------------------------------------------
    // The Preview tab

    /// The Preview tab's lists of the open card.
    pub fn preview_pane(&self) -> &PreviewPane {
        &self.preview
    }
}

impl Whole {
    /// The Preview tab's summary line of the open card: its records, tags, cross-reference texts and pages
    /// (zero counts left out), or `None` without a card. The window paints it under the tab's header; the text interface
    /// prints it for a bulk or table card, which has no inline card of its own.
    pub fn preview_summary(&self) -> Option<String> {
        let card = self.property_grid.card()?;
        // A route card's summary is its plan's lead, and so is an Arrange and route card's; the lead is worded here, where
        // it is drawn.
        if let crate::shell::CardOrigin::Route { lead, .. } = &card.origin {
            return Some(strings::render(lead));
        }
        if let Some(lead) = self.cabinet_card_lead(&card.origin) {
            return Some(strings::render(lead));
        }
        if let Some(lead) = card.origin.pages_lead() {
            return Some(strings::render(lead));
        }
        if let crate::shell::CardOrigin::Wires(w) = &card.origin {
            return Some(w.lead.as_ref().map(strings::render).unwrap_or_default());
        }
        // A card with a lead (Move to page's) says what it does, then what its count of items is made of. Move layout's
        // lead and Merge into's Devices line count the devices the move takes along, which the records it writes (the
        // few devices whose own location it sets) would contradict: their lead stands alone, their lines below it.
        if let crate::shell::CardOrigin::Bulk { lead: Some(lead), .. } = &card.origin {
            let lead = strings::render(lead);
            if card.preview.name == MoveLayoutSpace::NAME || card.preview.name == MergeStructureNodes::NAME {
                return Some(lead);
            }
            let made_of = crate::preview::records_made_of(self.preview.entities());
            return Some(format!("{lead} \u{b7} {made_of}"));
        }
        let records =
            (card.preview.result.as_ref()).map_or(0, |p| crate::preview::item_count(&card.preview.name, p));
        // A count of one takes the singular ("1 item · 1 page"); a count of none is left out ("0
        // cross-reference texts"), the records always said.
        Some(crate::preview::counted(
            &[
                (crate::preview::item_words(&card.preview.name), records),
                (count_key!("preview-tags-count"), self.preview.tags().len()),
                (count_key!("preview-wires-count"), self.preview.wires().len()),
                (count_key!("preview-tubes-count"), self.preview.tubes().len()),
                (count_key!("preview-xrefs-count"), self.preview.xrefs().len()),
                (count_key!("preview-pages-count"), self.preview.pages().len()),
            ],
            " \u{b7} ",
        ))
    }
}

/// The numbers `changes` (of wires or of tubes) as the Preview tab lists them, each with its two ends as `ends` says
/// them, in the order of the new numbers (doc 08 §5.4).
fn number_changes<T>(
    changes: &[DerivedChange<Id<T>>],
    ends: impl Fn(&[Uuid]) -> Vec<Option<[String; 2]>>,
) -> Vec<WireChange> {
    if changes.is_empty() {
        return Vec::new();
    }
    let keys: Vec<Uuid> = changes.iter().map(|w| w.key.as_uuid()).collect();
    let mut out: Vec<WireChange> = changes
        .iter()
        .zip(ends(&keys))
        .map(|(w, ends)| WireChange {
            before: w.before.clone(),
            after: w.after.clone(),
            ends,
        })
        .collect();
    out.sort_by(|a, b| crate::shell::natural::natural_cmp(&a.after, &b.after).then_with(|| a.cmp(b)));
    out
}

impl Frame {
    /// Whether the Preview tab is in the layout.
    pub fn preview_shown(&self) -> bool {
        self.panes.layout.panes().contains(&PaneKind::Preview)
    }

    /// The Preview tab follows the card (module documentation): a new card fetches its lists and shows the tab; a card
    /// whose tab was closed is cancelled; no card forgets the lists and, when the card chain opened the tab, closes it
    /// (a tab the user opened by hand stays; a fitted, untouched view refits to the freed space). A find and replace's
    /// card is the exception (doc 16-panels §7.6): it shows inside the find pane, so it neither opens the tab nor is
    /// cancelled with it; its lists are fetched for a tab the person opens.
    pub(super) fn sync_preview(&mut self) {
        let Some(card) = self.property_grid.card() else {
            let close = self.preview.key.is_some() && self.preview.opened_by_card;
            self.preview.clear();
            if close && self.preview_shown() {
                // The pane the card covered and the keyboard stayed in (a table's Clear) shows again, its keys with it.
                let mut layout = self.panes.layout.without(PaneKind::Preview);
                if let Some(pane) = layout
                    .panes()
                    .into_iter()
                    .find(|p| self.focus == Some(super::Focus::of_pane(*p)))
                {
                    layout = layout.showing(pane);
                }
                self.replace_layout(layout);
            }
            return;
        };
        let (key, in_find_pane) = (card_key(card), matches!(card.origin, CardOrigin::Find { .. }));
        if self.preview.key.as_ref() == Some(&key) {
            if !in_find_pane && !self.preview_shown() {
                // The tab was closed with the card pending: the card is cancelled.
                self.property_grid.card = None;
                self.preview.clear();
            }
            return;
        }
        // A card following another (a paste choice's update card) keeps who opened the tab.
        let shown = self.preview_shown();
        let opened_by_card = if self.preview.key.is_some() && shown {
            self.preview.opened_by_card
        } else {
            !shown && !in_find_pane
        };
        self.fetch_preview_lists();
        self.preview.key = Some(key);
        self.preview.opened_by_card = opened_by_card;
        if in_find_pane {
            return;
        }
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
        let (Some(project), Some(card)) = (&self.project, self.property_grid.card.as_ref()) else {
            return;
        };
        let Ok(preview) = &card.preview.result else {
            return;
        };
        bump(calls, |c| c.preview_entities += 1);
        self.preview.entities = crate::preview::item_entities(
            &card.preview.name,
            preview,
            project.session.preview_entities(preview),
        );
        // A copy of pages says first what it leaves out and what continues outside it; a move what stays; an update
        // what changes.
        self.preview.notices = match &card.origin {
            CardOrigin::Bulk { rows, .. } => rows.clone(),
            CardOrigin::Wires(w) => w
                .lines
                .iter()
                .cloned()
                .map(crate::preview::PreviewNotice::line)
                .collect(),
            other => other
                .notice_rows()
                .unwrap_or_default()
                .iter()
                .cloned()
                .map(crate::preview::PreviewNotice::line)
                .collect(),
        };
        // Then the command's notices the card has not placed among its own lines (Merge into… puts them before its last)
        // nor says in its own words.
        let said = super::tools::preview_notices(&preview.outcome().notices);
        let retold = card.origin.retold();
        let rest: Vec<_> = (said.into_iter())
            .filter(|n| !self.preview.notices.contains(n) && !retold.contains(&n.words.key()))
            .collect();
        self.preview.notices.extend(rest);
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
        // A device the card removes is no change of a tag: the list of records says it goes.
        let mut tags: Vec<(String, String)> = (card.preview.derived.tags.iter())
            .filter(|t| !t.after.is_empty())
            .map(|t| (t.before.clone(), t.after.clone()))
            .collect();
        tags.sort_by(|a, b| crate::shell::natural::natural_cmp(&a.0, &b.0).then_with(|| a.cmp(b)));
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
                .then_with(|| crate::shell::natural::natural_cmp(&a.1.before, &b.1.before))
                .then_with(|| a.1.before.cmp(&b.1.before))
                .then_with(|| a.1.after.cmp(&b.1.after))
        });
        self.preview.xrefs = xrefs.into_iter().map(|(_, x)| x).collect();
        // Each with the wire's two ends, so that a person knows which wire a number is on (doc 08 §5.4).
        let ends = |keys: &[Uuid]| project.session.preview_wire_ends(preview, keys);
        self.preview.wires = number_changes(&card.preview.derived.wires, ends);
        self.preview.tubes = number_changes(&card.preview.derived.tubes, ends);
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
}

impl Frame {
    // -----------------------------------------------------------------------------------------------------------
    // The bulk card

    /// Previews the `Bulk` command `cmd` through the host's path and shows its `bulk` card; a refused
    /// preview opens no card and is the outcome's message.
    pub(super) fn preview_bulk(&mut self, cmd: &dyn DynCommand) -> Outcome {
        self.preview_host_card(cmd, key!("reason-bulk"))
    }

    /// Previews the command `cmd` that a host action built (a renumber dialog, Draw ▸ Bond) and shows its card with
    /// the reason `reason`; Apply goes through `Whole::apply_bulk_card`. A refused preview opens no card and is
    /// the outcome's message.
    pub(super) fn preview_host_card(&mut self, cmd: &dyn DynCommand, reason: Key<'static>) -> Outcome {
        let origin = CardOrigin::Bulk {
            rows: Vec::new(),
            lead: None,
            made: None,
            title: None,
        };
        self.preview_host_card_as(cmd, reason, origin)
    }
}

impl Whole {
    /// A value of the company standard set in its own form (Colour profile, Wire cross-sections, Numbering): committed
    /// at once when its whole effect is that value (the project record alone, no tag, cross-reference text or wire
    /// number changes), as a Properties row is; else its card, which names what else changes.
    pub(super) fn set_standard(&mut self, cmd: &dyn DynCommand, reason: Key<'static>) -> Outcome {
        let out = self.preview_host_card(cmd, reason);
        let alone = self.property_grid.card().is_some_and(|c| {
            c.changes <= 1
                && c.preview.derived.is_empty()
                && c.preview
                    .result
                    .as_ref()
                    .is_ok_and(|p| p.outcome().notices.is_empty())
        });
        match self.property_grid.card.take() {
            Some(card) if out == Outcome::Done && alone => self.apply_bulk_card(card),
            card => {
                self.property_grid.card = card;
                out
            }
        }
    }
}

impl Frame {
    /// [`Frame::preview_host_card`] with the card's origin (the part card).
    pub(super) fn preview_host_card_as(
        &mut self,
        cmd: &dyn DynCommand,
        reason: Key<'static>,
        origin: CardOrigin,
    ) -> Outcome {
        let Some(rev) = self.revision() else {
            return Outcome::refused(key!("reason-no-project"));
        };
        let command = match super::tools::kept_of(cmd) {
            Ok(command) => command,
            Err(e) => return super::tools::command_failed(&e, &Value::Null),
        };
        let cut_move = self.moves_the_cut(&command);
        let submit = Submit::from(Frame::origin_of(self.mode, self.person, &self.origin_file));
        let calls = &self.calls;
        let Some(project) = &mut self.project else {
            return Outcome::Done;
        };
        bump(calls, |c| c.preview_with += 1);
        let preview = match project.session.preview_with(cmd, submit) {
            Ok(p) => p,
            // A refusal in the window's language, as every command error shows
            Err(e) => return super::tools::command_failed(&e, &command.params),
        };
        let mut derived = project.session.derived_diff(&preview);
        if cut_move {
            derived.xrefs.clear();
        }
        let changes = crate::preview::item_count(&command.name, &preview);
        let edit = PendingEdit::for_command(command.clone());
        self.property_grid.card = Some(Card {
            preview: PreviewState {
                base_rev: rev,
                command: command.params,
                name: command.name,
                result: Ok(preview),
                derived,
            },
            edit,
            targets: changes,
            changes,
            reason,
            origin,
            page_delete: None,
        });
        Outcome::Done
    }
}

impl Whole {
    /// Apply on a bulk card: a fresh card commits one transaction; a stale one previews the same parameters again and
    /// shows a fresh card (a second Apply), as the reorder card does.
    pub(super) fn apply_bulk_card(&mut self, card: Card) -> Outcome {
        let Some(rev) = self.revision() else {
            return Outcome::Done;
        };
        if let Some(message) = card.preview.refusal_words() {
            self.property_grid.card = Some(card);
            return Outcome::Failed { message };
        }
        if card.preview.base_rev == rev {
            let copied = self.page_copy_toast(&card);
            let pages_copied = copied.is_some();
            let positions = self.positions_toast(&card);
            // Positions set are that step in the history, with the plugs of a valve set spare too.
            let step = (positions.as_ref()).map(|_| key!("command-valve-set_positions"));
            let toast = self
                .plc_addressing_toast(&card)
                .or(copied)
                .or_else(|| self.libraries_update_toast(&card))
                .or_else(|| self.structure_toast(&card))
                .or(positions)
                .or_else(|| self.plugged_toast(&card))
                .or_else(|| {
                    let (device, on) = self.shares_moved_to(&card)?;
                    Some(self.card_drawn_on(device, &on))
                })
                .or_else(|| renumber_toast(&card));
            let parts_of = Self::parts_card_terminal(&card);
            let moved_to = self.moved_to(&card);
            // The node made for the card is the step below: one undo takes both back, named as the move.
            let fold = matches!(card.origin, CardOrigin::Bulk { made: Some((_, at)), .. } if at == rev);
            let to_new_pages = self.cards_to_new_pages(&card);
            // A delete that takes a card over pages: the pages it leaves that keep the card's title, and the page shown
            // after it when the page shown goes (doc 10 §3.6).
            let card_after = match card.edit.command.parse::<DeleteSelection>() {
                Ok(Some(delete)) => Some(self.card_delete_after(&delete)),
                _ => None,
            };
            let Card { preview, edit, .. } = card;
            // The ports the step closes, said with their plug once they are closed (doc 11 §8.4 rule 7).
            let closes = ew_api::plugs::closes_of(&edit.command);
            let made = fold.then(|| self.step_mark());
            // A cut's move says what it moved, and the tags it changed, read before it lands.
            let cut_moved = self
                .moves_the_cut(&edit.command)
                .then(|| self.redrawn_tags(&edit.command));
            let before = self.history_cursor();
            let out = self.commit(&edit.command, Kept::Card(preview, None));
            if out == Outcome::Done {
                self.name_step(before, step);
            }
            if out == Outcome::Done
                && let Some(made) = &made
            {
                self.fold_named_newest(made);
            }
            // The cards a move takes to pages it makes stand clear of the frame with what they draw.
            if out == Outcome::Done
                && let Some((made, cards)) = to_new_pages
                && let Err(message) = self.keep_cards_inside(&made, &cards)
            {
                return Outcome::Failed { message };
            }
            if out == Outcome::Done
                && let Some((retitle, back)) = card_after
            {
                self.retitle_left_pages(retitle);
                if let Some(folio) = back {
                    let _ = self.dispatch("page.goto", &json!({ "folio": folio }));
                }
            }
            let toast = toast.or_else(|| parts_of.map(|t| self.parts_toast(t)));
            if out == Outcome::Done
                && let Some(mut text) = toast
            {
                // A copy of pages says what its command said of the copies, as its card did.
                if pages_copied && !self.tools.commit_notices.is_empty() {
                    let said = ew_l10n::listed(&self.tools.commit_notices);
                    text = format!("{text} {}", strings::format(key!("toast-copy-notices"), &[&said]));
                }
                let closed = (self.project_session()).map(|s| s.closed_words(&closes));
                for words in closed.unwrap_or_default() {
                    text = format!("{text} {}", strings::render(&words));
                }
                self.notify(text, true);
            }
            if out == Outcome::Done
                && let Some(folio) = moved_to
            {
                let _ = self.dispatch("page.goto", &json!({ "folio": folio }));
            }
            if out == Outcome::Done
                && let Some(before) = cut_moved
            {
                self.cut_card_applied(&before);
            }
            return out;
        }
        // A stale delete of pages asks again which devices only they draw.
        if let Some(delete) = card.page_delete {
            return self.preview_delete(delete.targets, delete.delete_devices);
        }
        self.preview_host_card_as(&card.edit.command, card.reason, card.origin)
    }
}

/// What Apply of a renumber card did, as its toast says it: the wire numbers or the device tags it changed, as the card
/// counted them before; `None` for another card.
fn renumber_toast(card: &Card) -> Option<String> {
    let derived = &card.preview.derived;
    let (key, changed) = match card.edit.command.name.as_str() {
        RenumberWires::NAME => (count_key!("toast-wires-renumbered"), derived.wires.len()),
        RenumberDevices::NAME => (count_key!("toast-devices-renumbered"), derived.tags.len()),
        _ => return None,
    };
    Some(strings::format_count(key, changed))
}

impl Frame {
    /// What Apply of a card that plugs sensors did (doc 11 §3.4 rule 7), as its toast says it: each sensor with the
    /// input it takes ("-201B1 → I4.0 of -201K1"), read before the step while the inputs are free; `None` for another
    /// card.
    fn plugged_toast(&self, card: &Card) -> Option<String> {
        if card.edit.command.name != ConnectSensors::NAME {
            return None;
        }
        let connect = card.edit.command.parse::<ConnectSensors>().ok()??;
        let session = self.project_session()?;
        let pairs: Vec<String> = (connect.sensors.iter())
            .filter_map(|plug| {
                let (sensor, input) = (plug.sensor.as_uuid(), plug.input?.as_uuid());
                let choice = session
                    .sensor_inputs(sensor)
                    .into_iter()
                    .find(|c| c.channel == input)?;
                let words = strings::format(
                    key!("sensor-input-choice"),
                    &[&choice.address, &choice.station_tag],
                );
                Some(format!("{} \u{2192} {words}", session.sensor_facts(sensor)?.tag))
            })
            .collect();
        (!pairs.is_empty()).then(|| strings::format(key!("toast-sensors-plugged"), &[&pairs.join(", ")]))
    }

    /// What Apply of a card of a valve terminal's positions did (doc 10 §3.7), as its toast says it: what went on the
    /// positions, from the first to the last, and how many pasted lines were left out; `None` for another card.
    fn positions_toast(&self, card: &Card) -> Option<String> {
        // Alone, or before the plugs of the valves it sets spare.
        let set = match card.edit.command.parse::<FixAll>().ok().flatten() {
            Some(all) => {
                let set = all.fixes.into_iter().find(|f| f.cmd == SetPositions::NAME)?;
                serde_json::from_value(set.params).ok()?
            }
            None => card.edit.command.parse::<SetPositions>().ok()??,
        };
        let tag = self
            .project_session()?
            .device_tag(set.terminal.as_uuid())
            .unwrap_or_default();
        let all = |f: fn(&OccupancyParam) -> bool| set.rows.iter().all(|r| f(&r.holds));
        let key = if all(|h| matches!(h, OccupancyParam::Valve { part: Some(_), .. })) {
            crate::count_key!("toast-positions-filled")
        } else if all(|h| matches!(h, OccupancyParam::Blank { .. })) {
            crate::count_key!("toast-positions-blanked")
        } else if all(|h| matches!(h, OccupancyParam::Empty)) {
            crate::count_key!("toast-positions-emptied")
        } else if all(|h| matches!(h, OccupancyParam::Valve { part: None, .. })) {
            crate::count_key!("toast-positions-state")
        } else {
            crate::count_key!("toast-positions-set")
        };
        let (first, last) = (set.rows.first()?.position, set.rows.last()?.position);
        let mut text = strings::format_counted(
            key,
            set.rows.len(),
            &[&first.to_string(), &last.to_string(), &tag],
        );
        if let CardOrigin::Bulk { rows, .. } = &card.origin
            && !rows.is_empty()
        {
            let left = strings::format_count(crate::count_key!("toast-lines-left-out"), rows.len());
            text = format!("{text} {left}");
        }
        Some(text)
    }

    /// What Apply of Move layout's or Merge into's card did, as its toast says it, read before it commits: the layout
    /// of one location moved to another, one node merged into another; `None` for another card.
    fn structure_toast(&self, card: &Card) -> Option<String> {
        let session = self.project_session()?;
        let command = &card.edit.command;
        let (key, from, to) = match command.name.as_str() {
            MoveLayoutSpace::NAME => {
                let m = command.parse::<MoveLayoutSpace>().ok()??;
                let (_, _, from) =
                    (session.layout_spaces().into_iter()).find(|(id, _, _)| *id == m.space.as_uuid())?;
                (key!("toast-layout-relocated"), from?, m.location.as_uuid())
            }
            MergeStructureNodes::NAME => {
                let m = command.parse::<MergeStructureNodes>().ok()??;
                (key!("toast-structure-merged"), m.from.as_uuid(), m.into.as_uuid())
            }
            _ => return None,
        };
        let words = |id| super::creation::node_words(session, id);
        Some(strings::format(key, &[&words(from), &words(to)]))
    }

    /// Completion toast after `library.update` applies, counting the library copies it changed
    /// ([`ew_api::copies_updated`]) and repeating any kept-contact line; it says so when none needed it. The library
    /// update, the paste's update and an EPLAN set's update all end here.
    fn libraries_update_toast(&self, card: &Card) -> Option<String> {
        if card.edit.command.name != UpdateLibraryCopies::NAME {
            return None;
        }
        let preview = card.preview.result.as_ref().ok()?;
        let head = strings::format_count(
            crate::count_key!("toast-libraries-updated"),
            ew_api::copies_updated(preview),
        );
        let kept = (preview.outcome().notices.iter())
            .filter(|n| {
                matches!(
                    n.key(),
                    "notice-part-drawing-kept-contact-one" | "notice-part-drawing-kept-contact-many"
                )
            })
            .map(strings::render);
        Some(std::iter::once(head).chain(kept).collect::<Vec<_>>().join(" "))
    }

    /// What Apply of a PLC addressing card did, as its toast says it (after Freeze addresses it says
    /// that they were frozen): Freeze addresses counts the channel addresses it made manual and names
    /// the configuration project, Re-address counts the addresses that moved; `None` for another card.
    fn plc_addressing_toast(&self, card: &Card) -> Option<String> {
        let preview = card.preview.result.as_ref().ok()?;
        let command = &card.edit.command;
        match command.name.as_str() {
            FreezeAddresses::NAME => {
                let frozen = preview
                    .diff()
                    .changes
                    .iter()
                    .filter(|c| c.key.0.name() == "channel")
                    .count();
                let Ok(Some(freeze)) = command.parse::<FreezeAddresses>() else {
                    return None;
                };
                let cfg = freeze.config_project.as_uuid();
                let name = self
                    .project_session()?
                    .plc_config_projects()
                    .into_iter()
                    .find(|(id, _)| *id == cfg)?
                    .1;
                Some(strings::format(
                    key!("toast-plc-freeze"),
                    &[
                        &strings::format_count(count_key!("plc-count-addresses"), frozen),
                        &name,
                    ],
                ))
            }
            Readdress::NAME => Some(strings::format(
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
            .map_or_else(|| "front".to_owned(), |p| self.section_text_of(p))
    }

    /// The section of the page `page` as the renumber takes it: its number, else `front`.
    pub(super) fn section_text_of(&self, page: crate::canvas::PageId) -> String {
        self.row_index(page)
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
}

impl Whole {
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
}

impl Frame {
    /// The `page.renumber` of [`Whole::act_pages_renumber`] once its start is known.
    fn renumber_pages(&mut self, section: &str, start: u32, p: &Map<String, Value>) -> Outcome {
        let step = match uint_param(p, "step") {
            Err(e) => return e,
            Ok(s) => s.unwrap_or(1),
        };
        let keep_gaps = or_return!(bool_text_param(p, "keep_gaps", false));
        let pages = or_return!(self.section_pages(section));
        let scope = if section == "front" {
            PageScope::Pages(pages.iter().map(|(id, _)| Id::from_uuid(*id)).collect())
        } else {
            let number: u16 = section.parse().unwrap_or(u16::MAX);
            let id = self.project.as_ref().and_then(|pr| {
                pr.session
                    .query()
                    .sections()
                    .iter()
                    .find(|(_, s)| s.number == number)
                    .map(|(id, _)| id)
            });
            let Some(id) = id else {
                return failed(key!("error-no-section"), &[section]);
            };
            PageScope::Section(id)
        };
        self.preview_bulk(&RenumberPages {
            scope,
            start,
            step,
            keep_gaps,
        })
    }
}

impl Whole {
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
                        &["scheme", &NumberingScheme::NAMES.join(", ")],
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
                        super::choices::SCHEMES[0],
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
}

impl Frame {
    /// The `numbering.renumber` of [`Whole::act_devices_renumber`] once its scheme is known.
    fn renumber_devices(&mut self, scope: &str, scheme: &str, p: &Map<String, Value>) -> Outcome {
        let Ok(scheme) = serde_json::from_value::<NumberingScheme>(Value::String(scheme.to_owned())) else {
            return failed(key!("error-bad-param"), &["scheme"]);
        };
        let include_frozen = or_return!(bool_text_param(p, "include_frozen", false));
        let only = or_return!(bool_text_param(p, "only_nonconforming", true));
        let scope = match scope {
            "project" => DeviceScope::Project,
            "page" => {
                let page = self
                    .current_page()
                    .and_then(|p| self.row_index(p))
                    .map(|i| &self.page_rows()[i])
                    .filter(|r| !r.generated);
                match page {
                    Some(r) => DeviceScope::Pages(vec![Id::from_uuid(r.id)]),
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
                DeviceScope::Selection(devices.into_iter().map(Id::from_uuid).collect())
            }
            _ => return failed(key!("error-bad-param"), &["scope"]),
        };
        self.preview_bulk(&RenumberDevices {
            scope,
            scheme,
            include_frozen,
            options: RenumberOptions {
                only_nonconforming: only,
                ..RenumberOptions::default()
            },
        })
    }
}

impl Whole {
    /// `wires.renumber {scope?, include_frozen?}` (Draw ▸ Connect ▸ Wire numbers ▸ Renumber wires…, doc 08 §5.4):
    /// `numbering.renumber_wires` in its card at once, no dialog: on the selected wires where wires are selected, else on
    /// the page on show. The card's scope and tick run it again with the one they change (an open card keeps the
    /// other); the card says when a released revision stands behind the project and when the pages print the
    /// potentials' codes, and counts the numbers that change and stay.
    pub(crate) fn act_wires_renumber(&mut self, p: &Map<String, Value>) -> Outcome {
        let open = self.property_grid.card().and_then(|c| match &c.origin {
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
        let wire_scope = match (scope, &page) {
            ("selection", _) if selected.is_empty() => {
                return Outcome::refused(key!("reason-no-wires-selected"));
            }
            ("selection", _) => WireScope::Selection(selected.iter().copied().map(Id::from_uuid).collect()),
            ("page", Some((id, _))) => WireScope::Pages(vec![Id::from_uuid(*id)]),
            ("page", None) => return Outcome::refused(key!("reason-no-page")),
            _ => WireScope::Project,
        };
        let command = RenumberWires {
            scope: wire_scope,
            include_frozen,
        };
        let mut lines = Vec::new();
        if let Some(label) = self.released_labels().last() {
            lines.push(strings::keyed(
                key!("wires-renumber-released"),
                vec![label.into()],
            ));
        }
        if self.wire_numbering_per_potential() {
            lines.push(strings::keyed(key!("wires-renumber-per-potential"), Vec::new()));
        }
        let card = crate::properties::WiresCard {
            scope,
            selected,
            page,
            include_frozen,
            lines,
            lead: None,
        };
        let out = self.preview_host_card_as(&command, key!("reason-bulk"), CardOrigin::Wires(Box::new(card)));
        // The lead counts what the plan changes: the numbers, the rows of the wire list and the wire markers.
        let lead = self.property_grid.card().and_then(|c| {
            let preview = c.preview.result.as_ref().ok()?;
            let (in_scope, changed, markers) =
                self.project.as_ref()?.session.renumber_wires_counts(preview)?;
            Some(strings::counts(
                count_key!("wires-renumber-lead"),
                &[changed, in_scope, in_scope.saturating_sub(changed), markers],
                Vec::new(),
            ))
        });
        if let (Some(lead), Some(CardOrigin::Wires(w))) =
            (lead, self.property_grid.card.as_mut().map(|c| &mut c.origin))
        {
            w.lead = Some(lead);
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
        let cmd = PurgeAssets {
            assets: Some(assets.clone()),
        };
        let origin = self.origin();
        let frame: &mut Frame = self;
        let calls = &frame.calls;
        let Some(project) = &mut frame.project else {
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
            Err(e) => failed(
                key!("error-purge"),
                &[&super::tools::command_error_message(&e, &Value::Null)],
            ),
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
            "1 of the listed images can no longer be purged. Nothing was removed. Preview again."
        );
        assert_eq!(
            purge_reason(&stale(2)),
            "2 of the listed images can no longer be purged. Nothing was removed. Preview again."
        );
        assert!(strings::set_locale("nl"));
        let dutch = (purge_reason(&stale(1)), purge_reason(&stale(2)));
        assert!(strings::set_locale("en"));
        assert_eq!(
            dutch,
            (
                "1 van de vermelde afbeeldingen kan niet meer worden opgeruimd. Er is niets verwijderd. Bekijk het voorbeeld opnieuw."
                    .to_owned(),
                "2 van de vermelde afbeeldingen kunnen niet meer worden opgeruimd. Er is niets verwijderd. Bekijk het voorbeeld opnieuw."
                    .to_owned()
            )
        );
    }
}
