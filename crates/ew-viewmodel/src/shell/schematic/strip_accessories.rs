// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A strip's accessories in the strip editor (doc 16 §5.2, doc 12 §3.4): Add accessory (`strip.add_accessory`) with
//! its form What, Part and Where; Move up and Move down of an accessory row of its own (`strip.move` on that row);
//! Take off and Leave off (`strip.take_off`) and Take again (`strip.take_again`). The end brackets are the rail's: a
//! strip only chooses their part, on an End bracket row (its Part cell, Replace part…), so Add accessory offers the
//! four kinds of a piece at its place and refuses an end bracket in words.

use std::sync::Arc;

use ew_api::output::{
    ACCESSORY_KINDS, NavKind, NavRole, StripEdit, StripEditError, Uuid, accessory_kind_word,
};
use serde_json::{Map, Value};

use super::State;
use super::strip_editor::{Rows, record};
use crate::key;
use crate::navigators::table::{Chooser, accessory_index, derived_of};
use crate::shell::whole::Area;
use crate::shell::{FormDialog, FormField, Mode, Outcome, failed, string_param};
use crate::strings;
use crate::strings::Key;

/// The action of Add accessory, and of its form.
const ADD: &str = "strip.add_accessory";

/// Where's value of the start of a strip.
const START: &str = "start";

/// Where's value of the end of a strip.
const END: &str = "end";

/// One terminal place of a strip, in mounting order: a terminal, a block of several levels once.
struct Place {
    /// Its `seq`: the Pos of its first row.
    seq: u32,
    /// Its first row, the one with the Pos.
    first: usize,
    /// Its last row: a block's last level.
    last: usize,
}

/// The terminal places of strip node `s`: a terminal row with a Pos starts one, a level row without one belongs to the
/// place before it.
fn places(rows: &Rows, s: usize) -> Vec<Place> {
    let mut out: Vec<Place> = Vec::new();
    for i in rows.children(s) {
        if rows.node(i).role != NavRole::Terminal {
            continue;
        }
        match rows.cell(i, "pos").parse::<u32>() {
            Ok(seq) => out.push(Place {
                seq,
                first: i,
                last: i,
            }),
            Err(_) => {
                if let Some(p) = out.last_mut() {
                    p.last = i;
                }
            }
        }
    }
    out
}

/// The place an accessory added at row `i` follows: the last place whose first row stands at or before it (`None`:
/// the start of the strip). On an accessory row it is that row's terminal place.
fn place_at(places: &[Place], i: usize) -> Option<usize> {
    places.iter().rposition(|p| p.first <= i)
}

impl Area<State> {
    /// `strip.add_accessory {kind?, part?, after?}` (Edit ▸ Add accessory, the row menus' Add accessory after…): an
    /// accessory of `kind` (an end plate where none is given) after the terminal place `after` ("start", "end" or a
    /// terminal's designation), else after the cursor row's place (an accessory row's: its terminal's; the strip row:
    /// the start). Its part is the part text `part` (a text several parts match: the chooser list at the row in the
    /// window, an error listing them headless), else the first part that says it is that kind
    /// (`Session::accessory_part_choices`); with none, it is refused with where to make one. In the window without `kind`, the
    /// form What, Part and Where opens, Where on the cursor row's place. The toast names the kind, the part and the
    /// place; the cursor moves to the new row.
    pub(crate) fn act_strip_add_accessory(&mut self, p: &Map<String, Value>) -> Outcome {
        if let Err(reason_key) = self.strip_editor_shown() {
            return Outcome::Refused {
                reason: reason_key.into(),
            };
        }
        let kind = or_return!(string_param(p, "kind")).map(str::to_owned);
        let part = or_return!(string_param(p, "part"))
            .filter(|t| !t.trim().is_empty())
            .map(str::to_owned);
        let after = or_return!(string_param(p, "after")).map(str::to_owned);
        let Some(nav) = self.generic(NavKind::Strips) else {
            return Outcome::refused(key!("reason-not-strip-editor"));
        };
        let Some(table) = nav.table().map(Arc::clone) else {
            return Outcome::refused(key!("reason-no-nav-row"));
        };
        let Some(cursor) = nav
            .cursor_key()
            .and_then(|k| nav.node_of(&k).map(|(i, _)| i as usize))
        else {
            return Outcome::refused(key!("reason-no-nav-row"));
        };
        let rows = Rows {
            table,
            rows: vec![cursor],
        };
        let Some(s) = rows.strip_of(cursor) else {
            return Outcome::refused(key!("reason-no-nav-row"));
        };
        let Some(strip) = record(rows.node(s)) else {
            return Outcome::refused(key!("reason-no-nav-row"));
        };
        let places = places(&rows, s);
        if kind.is_none() && self.mode == Mode::Gui {
            return self.open_accessory_form(&rows, &places, place_at(&places, cursor));
        }
        let kind = kind.unwrap_or_else(|| ACCESSORY_KINDS[0].to_owned());
        let place = match after.as_deref().map(str::trim) {
            None => place_at(&places, cursor),
            Some(START) => None,
            Some(END) => places.len().checked_sub(1),
            Some(t) => match places
                .iter()
                .position(|p| (p.first..=p.last).any(|i| rows.node(i).label.eq_ignore_ascii_case(t)))
            {
                Some(i) => Some(i),
                None => {
                    let out = failed(key!("error-accessory-where"), &[t, &rows.words(s)]);
                    return self.form_done(ADD, out);
                }
            },
        };
        let after_seq = place.map_or(0, |i| places[i].seq);
        let edit = StripEdit::AddAccessory {
            strip,
            after_seq,
            kind: kind.clone(),
            part,
        };
        let Some(project) = &self.project else {
            return Outcome::Done;
        };
        if !self.is_writable() {
            return Outcome::refused(key!("reason-read-only"));
        }
        let cmd = match project.session.strip_edit(&edit) {
            Ok(c) => c,
            Err(StripEditError::Ambiguous(choices)) => {
                // The window: the chooser list at the row (16a §6.22); its pick dispatches this action again.
                if self.mode != Mode::Headless {
                    let row = rows.node(cursor).key.clone();
                    let items = (choices.iter())
                        .map(|c| {
                            (
                                strings::render(&c.text),
                                c.value.as_str().unwrap_or_default().to_owned(),
                            )
                        })
                        .collect();
                    if let Some(m) = self
                        .generic_mut(NavKind::Strips)
                        .and_then(|n| n.table_mode.as_mut())
                    {
                        m.chooser = Some(Box::new(Chooser { row, kind, items }));
                        self.dialog = None;
                        return Outcome::Done;
                    }
                }
                let list = (choices.iter())
                    .map(|c| strings::render(&c.text))
                    .collect::<Vec<_>>()
                    .join("; ");
                return self.form_done(ADD, failed(key!("error-accessory-part-ambiguous"), &[&list]));
            }
            Err(e) => return self.form_done(ADD, crate::shell::refusals::strip_refusal(e)),
        };
        let (out, follows) = self.commit_strip_step(&cmd, &[strip], Some(key!("action-strip-add-accessory")));
        if out != Outcome::Done {
            return self.form_done(ADD, out);
        }
        if let Some(m) = self
            .generic_mut(NavKind::Strips)
            .and_then(|n| n.table_mode.as_mut())
        {
            m.chooser = None;
        }
        // The cursor on the new row: the last of the accessories after that place (it was added after them).
        let strip_key = rows.node(s).key.clone();
        self.sync_navigators();
        let prefix = format!("{after_seq}.");
        self.strip_cursor_to(&strip_key, |n| {
            n.role == NavRole::Accessory
                && accessory_index(n).is_some()
                && pos_of(&rows, n).starts_with(&prefix)
        });
        // The toast names the kind in lower case inside the sentence (doc 16a §8.1), its part and the place.
        let word = strings::in_sentence(&strings::render(&accessory_kind_word(&kind)));
        let number = self.strip_cursor_part();
        let text = match place {
            Some(i) => strings::format(
                key!("toast-accessory-added"),
                &[&word, &number, &terminal_words(&rows, s, places[i].last)],
            ),
            None => strings::format(
                key!("toast-accessory-added-first"),
                &[&word, &number, &rows.words(s)],
            ),
        };
        let text = strings::sentence_start(&text).into_owned();
        self.notify(super::strip_editor::with_follows(text, follows), true);
        self.form_done(ADD, Outcome::Done)
    }

    /// Add accessory's form: What (the four kinds, an end plate first), Part (the kind's parts, the project's first),
    /// Where (the start, after each terminal place, the end), Where on place `here`.
    fn open_accessory_form(&mut self, rows: &Rows, places: &[Place], here: Option<usize>) -> Outcome {
        let kinds: Vec<(String, String)> = (ACCESSORY_KINDS.iter())
            .map(|k| ((*k).to_owned(), strings::render(&accessory_kind_word(k))))
            .collect();
        let (parts, part) = self.accessory_part_options(ACCESSORY_KINDS[0]);
        let mut wheres = vec![(
            START.to_owned(),
            strings::text(key!("form-accessory-where-start")).to_owned(),
        )];
        wheres.extend(places.iter().map(|p| {
            (
                rows.node(p.first).label.clone(),
                strings::format(key!("form-accessory-where-after"), &[&rows.node(p.last).label]),
            )
        }));
        wheres.push((
            END.to_owned(),
            strings::text(key!("form-accessory-where-end")).to_owned(),
        ));
        let at = here.map_or_else(|| START.to_owned(), |i| rows.node(places[i].first).label.clone());
        let field =
            |name: &'static str, label_key: Key<'static>, options: Vec<(String, String)>, value: String| {
                FormField {
                    name: name.into(),
                    label: None,
                    label_key,
                    choices: &crate::shell::choices::NONE,
                    options,
                    value,
                }
            };
        let form = FormDialog {
            action: ADD,
            title_key: key!("action-strip-add-accessory"),
            ok_key: key!("form-accessory-ok"),
            fields: vec![
                field(
                    "kind",
                    key!("form-accessory-what"),
                    kinds,
                    ACCESSORY_KINDS[0].to_owned(),
                ),
                field("part", key!("form-accessory-part"), parts, part),
                field("after", key!("form-accessory-where"), wheres, at),
            ],
            error: None,
            table: None,
        };
        self.open_dialog(crate::shell::Dialog::Form(form))
    }

    /// The parts Add accessory's Part offers for kind `kind` (`Session::accessory_part_choices`), and its default: the
    /// first that says it is that kind, else none (the form asks for a choice).
    fn accessory_part_options(&self, kind: &str) -> (Vec<(String, String)>, String) {
        let choices = (self.project.as_ref())
            .map(|p| p.session.accessory_part_choices(kind))
            .unwrap_or_default();
        let default = (choices.iter().find(|c| c.said)).map_or_else(String::new, |c| c.value.clone());
        (choices.into_iter().map(|c| (c.value, c.words)).collect(), default)
    }

    /// Add accessory's form after a choice: another kind offers its parts, the first that says it is that kind chosen.
    pub(in crate::shell) fn accessory_form_follow(&mut self, changed: &str) {
        if changed != "kind" {
            return;
        }
        let Some(crate::shell::Dialog::Form(form)) = &self.dialog else {
            return;
        };
        let kind = (form.fields.iter())
            .find(|f| f.name == "kind")
            .map(|f| f.value.clone())
            .unwrap_or_default();
        let (parts, part) = self.accessory_part_options(&kind);
        if let Some(crate::shell::Dialog::Form(form)) = &mut self.dialog
            && let Some(f) = form.fields.iter_mut().find(|f| f.name == "part")
        {
            f.value = part;
            f.options = parts;
        }
    }

    /// The Part cell of the strip editor's cursor row.
    fn strip_cursor_part(&self) -> String {
        let Some(nav) = self.generic(NavKind::Strips) else {
            return String::new();
        };
        let (Some(table), Some((_, node))) = (nav.table(), nav.cursor_key().and_then(|k| nav.node_of(&k)))
        else {
            return String::new();
        };
        (table.columns.iter())
            .position(|c| c.key == "part")
            .and_then(|c| node.cells.get(c).cloned())
            .unwrap_or_default()
    }

    /// Move up and Move down of the accessory row `i` of its own (`strip.move {step}` on it): past one terminal, in
    /// one undo step; up it stands last before the terminal it passed, down first after it.
    pub(super) fn move_accessory(&mut self, rows: &Rows, i: usize, step: Option<i64>) -> Outcome {
        let (Some(s), Some(index)) = (rows.strip_of(i), accessory_index(rows.node(i))) else {
            return Outcome::refused(key!("reason-strip-accessory-own"));
        };
        let Some(strip) = record(rows.node(s)) else {
            return Outcome::refused(key!("reason-no-nav-row"));
        };
        let places = places(rows, s);
        let at = places.iter().rposition(|p| p.first < i);
        let (to, first) = match step {
            Some(-1) => match at {
                None => return Outcome::refused(key!("reason-strip-move-none")),
                Some(k) => (k.checked_sub(1), false),
            },
            Some(1) => {
                let next = at.map_or(0, |k| k + 1);
                if next >= places.len() {
                    return Outcome::refused(key!("reason-strip-move-none"));
                }
                (Some(next), true)
            }
            Some(_) => return failed(key!("error-bad-param"), &["step"]),
            None => return failed(key!("error-missing-param"), &["step"]),
        };
        let after_seq = to.map_or(0, |k| places[k].seq);
        let edit = StripEdit::MoveAccessory {
            strip,
            index,
            after_seq,
            first,
        };
        let cmd = or_return!(self.strip_command(&edit));
        let out = self.run_commit(&cmd);
        if out != Outcome::Done {
            return out;
        }
        let word = strings::in_sentence(&rows.node(i).label);
        let text = match to {
            Some(k) => strings::format(
                key!("toast-accessory-moved"),
                &[&word, &terminal_words(rows, s, places[k].last)],
            ),
            None => strings::format(key!("toast-accessory-moved-first"), &[&word, &rows.words(s)]),
        };
        self.notify(strings::sentence_start(&text).into_owned(), true);
        let strip_key = rows.node(s).key.clone();
        self.sync_navigators();
        let prefix = format!("{after_seq}.");
        let exact = format!("{after_seq}.1");
        self.strip_cursor_to(&strip_key, |n| {
            n.role == NavRole::Accessory
                && accessory_index(n).is_some()
                && if first {
                    pos_of(rows, n) == exact
                } else {
                    pos_of(rows, n).starts_with(&prefix)
                }
        });
        Outcome::Done
    }

    /// `strip.take_off` (Take off on an accessory row of its own, Leave off on one the terminals' parts bring or an
    /// End bracket row): the acted accessory rows go, as Delete takes them.
    pub(crate) fn act_strip_take_off(&mut self) -> Outcome {
        let rows = or_return!(self.strip_rows());
        if rows.rows.iter().any(|i| rows.node(*i).role != NavRole::Accessory) {
            return Outcome::refused(key!("reason-strip-accessory-rows"));
        }
        self.delete_strip_rows()
            .unwrap_or(Outcome::refused(key!("reason-strip-accessory-rows")))
    }

    /// `strip.take_again` (Take again on a row its strip left off): the strip counts it again, in one undo step.
    pub(crate) fn act_strip_take_again(&mut self) -> Outcome {
        let rows = or_return!(self.strip_rows());
        let left_off: Vec<usize> = (rows.rows.iter().copied())
            .filter(|i| rows.node(*i).badges.iter().any(|b| b == "left off"))
            .collect();
        let edits: Vec<StripEdit> = (left_off.iter())
            .filter_map(|i| {
                Some(StripEdit::TakeAgain {
                    strip: record(rows.node(rows.strip_of(*i)?))?,
                    of: derived_of(rows.node(*i))?,
                })
            })
            .collect();
        if edits.is_empty() {
            return Outcome::refused(key!("reason-strip-not-left-off"));
        }
        let Some(project) = &self.project else {
            return Outcome::Done;
        };
        if !self.is_writable() {
            return Outcome::refused(key!("reason-read-only"));
        }
        let cmd = match project.session.strip_edits(&edits) {
            Ok(c) => c,
            Err(e) => return crate::shell::refusals::strip_refusal(e),
        };
        let strips: Vec<Uuid> = (edits.iter())
            .filter_map(|e| match e {
                StripEdit::TakeAgain { strip, .. } => Some(*strip),
                _ => None,
            })
            .collect();
        let (out, follows) = self.commit_strip_step(&cmd, &strips, Some(key!("action-strip-take-again")));
        if out != Outcome::Done {
            return out;
        }
        let text = match (&left_off[..], left_off.first().and_then(|i| rows.strip_of(*i))) {
            ([i], Some(s)) => {
                let text = strings::format(
                    key!("toast-accessory-taken-again"),
                    &[rows.cell(*i, "part"), &rows.words(s)],
                );
                strings::sentence_start(&text).into_owned()
            }
            _ => String::new(),
        };
        let told = super::strip_editor::with_follows(text, follows);
        if !told.is_empty() {
            self.notify(told, true);
        }
        out
    }
}

/// The Pos cell of row `n` of the strips table `rows` reads.
fn pos_of<'n>(rows: &Rows, n: &'n ew_api::output::NavNode) -> &'n str {
    (rows.table.columns.iter())
        .position(|c| c.key == "pos")
        .and_then(|c| n.cells.get(c))
        .map_or("", String::as_str)
}

/// A terminal of strip node `s` in words, by its row `i` ("terminal 3 of -X1011").
fn terminal_words(rows: &Rows, s: usize, i: usize) -> String {
    strings::format(
        key!("accessory-at-terminal"),
        &[&rows.words(s), &rows.node(i).label],
    )
}

/// The kind Add accessory's form `form` has chosen (its What).
fn form_kind(form: &FormDialog) -> &str {
    (form.fields.iter())
        .find(|f| f.name == "kind")
        .map_or(ACCESSORY_KINDS[0], |f| f.value.as_str())
}

/// The heading Add accessory's Part shows over its option `choice` (doc 08 §4): "Kind not said" over the first part
/// that says no kind, after those that say they are the kind chosen; `None` for every other option and form.
pub(in crate::shell) fn accessory_part_heading(
    session: &ew_api::Session,
    form: &FormDialog,
    field: &str,
    choice: &str,
) -> Option<String> {
    if (form.action, field) != (ADD, "part") {
        return None;
    }
    let first_unsaid = session
        .accessory_part_choices(form_kind(form))
        .into_iter()
        .find(|c| !c.said)?;
    (first_unsaid.value == choice).then(|| strings::text(key!("form-accessory-kind-not-said")).to_owned())
}

/// The line under Add accessory's Part where no part says it is the kind chosen: that none does and where to make one
/// (`ew_api::output::accessory_none_text`, the words `strip.add_accessory` without a part is refused with).
pub(in crate::shell) fn accessory_part_note(
    session: &ew_api::Session,
    form: &FormDialog,
    field: &str,
) -> Option<String> {
    if (form.action, field) != (ADD, "part") {
        return None;
    }
    let kind = form_kind(form);
    (!session.accessory_part_choices(kind).iter().any(|c| c.said))
        .then(|| strings::render(&ew_api::output::accessory_none_text(kind)))
}
