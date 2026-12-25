// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The strip editor: the Terminal strips navigator in table mode, opened by `strip.edit`, and its
//! row gestures `strip.insert`, `strip.move` and Delete of whole rows (`table.clear` in the key column;
//! `strip.unbridge` lives with the bridge rule in `bridge.rs`, a strip's accessories in `strip_accessories.rs`).
//!
//! **One gesture, one command.** Every gesture compiles through `Session::strip_edit` (the only door below the shell)
//! into one `terminal.insert`, `terminal.move` or `fields.set`, committed directly with the toast and one undo
//! step; deleting terminal rows is one `edit.delete` of the terminals with their symbols and wires, as the page's
//! Delete. The shell names no schema type: rows are read from the navigator's table, records through the session's
//! query by their ID text.
//!
//! **Context**: the Terminal strips navigator is open and focused (headless: open); otherwise the gestures refuse
//! `reason-not-strip-editor`.

use std::collections::BTreeSet;
use std::sync::Arc;

use ew_api::commands::InsertTerminals;
use ew_api::output::{
    NEW_STRIP, NavKind, NavNode, NavRole, NavTable, StripEdit, StripEditError, StripTarget, Uuid,
};
use serde_json::{Map, Value};

use super::State;
use crate::key;
use crate::navigators::table::TableMode;
use crate::shell::whole::Area;
use crate::shell::{Mode, Outcome, failed, flag, string_param};
use crate::strings;
use crate::strings::Key;

/// The strip a gesture acts on and the rows it acts on, in display order.
pub(super) struct Rows {
    /// The table.
    pub(super) table: Arc<NavTable>,
    /// The acted rows' node indices (the marked rows, else the cursor row), in node order.
    pub(super) rows: Vec<usize>,
}

impl Rows {
    pub(super) fn node(&self, i: usize) -> &NavNode {
        &self.table.nodes[i]
    }

    /// The strip node of row `i` (itself for a strip row).
    pub(super) fn strip_of(&self, i: usize) -> Option<usize> {
        let n = self.node(i);
        match n.role {
            NavRole::Strip => Some(i),
            _ => n.parent.map(|p| p as usize),
        }
    }

    /// The children of strip node `s` in node order (its rows in mounting order).
    pub(super) fn children(&self, s: usize) -> Vec<usize> {
        (0..self.table.nodes.len())
            .filter(|i| self.table.nodes[*i].parent == u32::try_from(s).ok())
            .collect()
    }

    /// The text of row `i`'s cell in column `key`.
    pub(super) fn cell(&self, i: usize, key: &str) -> &str {
        self.table
            .columns
            .iter()
            .position(|c| c.key == key)
            .and_then(|c| self.node(i).cells.get(c))
            .map_or("", String::as_str)
    }

    /// Strip node `s` in words (a strip without a tag yet reads in words).
    pub(super) fn words(&self, s: usize) -> String {
        crate::navigators::strip_label(&self.node(s).label)
    }
}

/// The first record of a node as a UUID.
pub(super) fn record(node: &NavNode) -> Option<Uuid> {
    node.records.first().copied()
}

impl Area<State> {
    /// The context of the strip editor's gestures: the Terminal strips navigator is open and focused (headless:
    /// open); open but without the keyboard, the reason says to click in it.
    pub(crate) fn strip_editor_shown(&self) -> Result<(), Key<'static>> {
        if !self.navigator_open(NavKind::Strips) {
            return Err(key!("reason-not-strip-editor"));
        }
        if self.mode != Mode::Headless && self.focused_navigator() != Some(NavKind::Strips) {
            return Err(key!("reason-strip-editor-unfocused"));
        }
        Ok(())
    }

    /// The strip editor's table and acted rows: the marked rows, else the cursor row.
    pub(super) fn strip_rows(&self) -> Result<Rows, Outcome> {
        if let Err(reason_key) = self.strip_editor_shown() {
            return Err(Outcome::Refused {
                reason: reason_key.into(),
            });
        }
        let nav = self
            .generic(NavKind::Strips)
            .ok_or(Outcome::refused(key!("reason-not-strip-editor")))?;
        let table = Arc::clone(nav.table().ok_or(Outcome::refused(key!("reason-no-nav-row")))?);
        let mut rows: Vec<usize> = nav
            .marked()
            .iter()
            .filter_map(|k| nav.node_of(k).map(|(i, _)| i as usize))
            .collect();
        if rows.is_empty()
            && let Some((i, _)) = nav.cursor_key().and_then(|k| nav.node_of(&k))
        {
            rows.push(i as usize);
        }
        rows.sort_unstable();
        if rows.is_empty() {
            return Err(Outcome::refused(key!("reason-no-nav-row")));
        }
        Ok(Rows { table, rows })
    }

    /// A printed tag of device `device` as the window shows it: a strip's tag not derived yet in words
    /// ([`crate::navigators::strip_label`]), any other tag (an unnumbered device's `-?K?` too) as it is.
    pub fn device_tag_label(&self, device: Uuid, tag: &str) -> String {
        let strip = self.project.as_ref().is_some_and(|project| {
            let q = project.session.query();
            device
                .to_string()
                .parse()
                .ok()
                .and_then(|id| q.devices().get(id))
                .is_some_and(|d| d.aspects.strip.is_some())
        });
        if strip {
            crate::navigators::strip_label(tag)
        } else {
            tag.to_owned()
        }
    }

    /// The strip of a device: itself when it is a strip, its strip when it is a terminal.
    pub(in crate::shell) fn strip_of_device(&self, d: Uuid) -> Option<Uuid> {
        let project = self.project.as_ref()?;
        let q = project.session.query();
        let device = q.devices().get(d.to_string().parse().ok()?)?;
        if device.aspects.strip.is_some() {
            return Some(d);
        }
        Some(device.aspects.terminal.as_ref()?.strip.as_uuid())
    }

    /// `strip.edit {strip?, accessories?, part?}` (Edit ▸ Strip editor; a strip's Accessories row in Properties; Show
    /// where it is used on an accessory part's row of Parts): the strip given (a printed tag), else the selected
    /// strip, else the strip of the selected terminal, else the strip of the navigator's cursor row; shows the Terminal
    /// strips navigator focused in table mode, filtered to the strip, its cursor on the strip's first terminal (with
    /// `accessories`, on its first accessory row). With `part` (a part number) and no strip: filtered to the rows of that
    /// part, under the strips that carry it.
    pub(crate) fn act_strip_edit(&mut self, p: &Map<String, Value>) -> Outcome {
        if !self.has_project() {
            return Outcome::refused(key!("reason-no-project"));
        }
        let given = match string_param(p, "strip") {
            Ok(v) => v.map(str::to_owned),
            Err(e) => return e,
        };
        if given.is_none()
            && let Some(part) = or_return!(string_param(p, "part"))
        {
            return self.strips_of_part(part);
        }
        let accessories = flag(p, "accessories");
        // The strip from the selection or the cursor, read before the navigator opens.
        let selected = self
            .selected_record_devices()
            .into_iter()
            .find_map(|d| self.strip_of_device(d));
        let from_cursor = self.generic(NavKind::Strips).and_then(|n| {
            let (i, node) = n.node_of(&n.cursor_key()?)?;
            let t = n.table()?;
            let s = match node.role {
                NavRole::Strip => i as usize,
                _ => node.parent? as usize,
            };
            record(&t.nodes[s])
        });
        let mut show = Map::new();
        show.insert("kind".into(), Value::from(NavKind::Strips.word()));
        let out = self.act_navigator_show(&show);
        if out != Outcome::Done {
            return out;
        }
        self.sync_navigators();
        let Some(table) = self
            .generic(NavKind::Strips)
            .and_then(|n| n.table().map(Arc::clone))
        else {
            return Outcome::Done;
        };
        let strip_node = |pred: &dyn Fn(&NavNode) -> bool| {
            table
                .nodes
                .iter()
                .position(|n| n.role == NavRole::Strip && pred(n))
        };
        let at = match &given {
            Some(text) => {
                let folded = text.to_lowercase();
                match strip_node(&|n| {
                    n.label == *text
                        || n.label.to_lowercase() == folded
                        || record(n).is_some_and(|r| r.to_string() == *text)
                }) {
                    Some(i) => i,
                    None => return failed(key!("error-nav-key"), &[text, NavKind::Strips.word()]),
                }
            }
            None => match selected.or(from_cursor) {
                Some(s) => match strip_node(&|n| record(n) == Some(s)) {
                    Some(i) => i,
                    None => {
                        return Outcome::refused(key!("reason-no-strip"));
                    }
                },
                None => {
                    return Outcome::refused(key!("reason-no-strip"));
                }
            },
        };
        let strip = &table.nodes[at];
        // A strip without a tag yet (`-?X?`) is shown by its ID, never by a filter built
        // from its placeholder tag; any other strip by its `strip:` filter.
        let (filter, scope) = if strip.label.contains('?') {
            (String::new(), Some(strip.key.clone()))
        } else {
            // The tag as it is written; the filter matches without case.
            (format!("strip:{}", strip.label), None)
        };
        // The cursor on the strip's first terminal (before it may stand what its terminals' parts bring), else on its
        // first row.
        let children: Vec<usize> = (0..table.nodes.len())
            .filter(|i| table.nodes[*i].parent == u32::try_from(at).ok())
            .collect();
        let first_of = |role: NavRole| children.iter().find(|i| table.nodes[**i].role == role);
        let first = (if accessories {
            first_of(NavRole::Accessory).or_else(|| first_of(NavRole::Terminal))
        } else {
            first_of(NavRole::Terminal)
        })
        .or(children.first())
        .map(|i| table.nodes[*i].key.clone());
        let generation = self.tools.selection.generation;
        if let Some(n) = self.generic_mut(NavKind::Strips) {
            if n.table_mode.is_none() {
                n.table_mode = Some(TableMode::default());
            }
            n.filter = filter;
            n.scope = scope;
            n.marked.clear();
            n.cursor = first.or_else(|| Some(table.nodes[at].key.clone()));
            // The cursor stays where the editor put it: the selection was seen.
            n.applied = Some(generation);
        }
        Outcome::Done
    }

    /// The strips table filtered to the rows of part number `part` (`part:` matches without case), under the strips
    /// that carry it, its cursor on the first: Show where it is used of an accessory part.
    fn strips_of_part(&mut self, part: &str) -> Outcome {
        let mut show = Map::new();
        show.insert("kind".into(), Value::from(NavKind::Strips.word()));
        let out = self.act_navigator_show(&show);
        if out != Outcome::Done {
            return out;
        }
        self.sync_navigators();
        let folded = part.trim().to_lowercase();
        let first = self
            .generic(NavKind::Strips)
            .and_then(|n| n.table())
            .and_then(|t| {
                let part = t.columns.iter().position(|c| c.key == "part")?;
                (t.nodes.iter())
                    .find(|n| {
                        n.role == NavRole::Accessory
                            && n.cells.get(part).is_some_and(|c| c.to_lowercase() == folded)
                    })
                    .map(|n| n.key.clone())
            });
        let Some(first) = first else {
            return Outcome::refused(key!("reason-part-unused-here"));
        };
        let generation = self.tools.selection.generation;
        if let Some(n) = self.generic_mut(NavKind::Strips) {
            if n.table_mode.is_none() {
                n.table_mode = Some(TableMode::default());
            }
            n.filter = crate::navigators::facet_filter("part", part);
            n.scope = None;
            n.marked.clear();
            n.cursor = Some(first);
            n.applied = Some(generation);
        }
        Outcome::Done
    }

    /// `strip.insert {count?, designation?, end?}` (Insert, the table bar's + Terminal, the row menus' Insert terminal
    /// before and Add terminal at the end): `count` terminals before the cursor terminal row (on an accessory row or
    /// the strip row, before the next terminal; with none after the cursor or with `end`, at the end), copying the
    /// reference terminal; one `terminal.insert`, the toast, the cursor on the first new row.
    pub(crate) fn act_strip_insert(&mut self, p: &Map<String, Value>) -> Outcome {
        let rows = or_return!(self.strip_rows());
        let count = match p.get("count") {
            None => 1,
            Some(v) => match v.as_u64().and_then(|n| u32::try_from(n).ok()).filter(|n| *n >= 1) {
                Some(n) => n,
                None => return failed(key!("error-bad-param"), &["count"]),
            },
        };
        let designation = match string_param(p, "designation") {
            Ok(v) => v.map(str::to_owned),
            Err(e) => return e,
        };
        if designation.is_some() && count != 1 {
            return failed(key!("error-bad-param"), &["designation"]);
        }
        let cursor = self
            .generic(NavKind::Strips)
            .and_then(|n| n.node_of(&n.cursor_key()?).map(|(i, _)| i as usize))
            .unwrap_or(rows.rows[0]);
        let Some(s) = rows.strip_of(cursor) else {
            return Outcome::refused(key!("reason-no-nav-row"));
        };
        let Some(strip) = record(rows.node(s)) else {
            return Outcome::refused(key!("reason-no-nav-row"));
        };
        // The next terminal row at or after the cursor; with `end`, none (Add terminal at the end).
        let before_row = (!flag(p, "end"))
            .then(|| {
                rows.children(s)
                    .into_iter()
                    .find(|i| *i >= cursor && rows.node(*i).role == NavRole::Terminal)
            })
            .flatten();
        let before = before_row.and_then(|i| record(rows.node(i)));
        let edit = StripEdit::Insert {
            strip,
            before,
            count,
            designation,
        };
        let cmd = or_return!(self.strip_command(&edit));
        // A designation the reader refuses (a person's input) leaves no names: the commit below refuses it in words.
        let names: Vec<String> = match cmd.parse::<InsertTerminals>() {
            Ok(Some(insert)) => insert
                .terminals
                .iter()
                .map(|t| t.designation.to_string())
                .collect(),
            _ => Vec::new(),
        };
        let (out, follows) = self.commit_strip_step(&cmd, &[strip], None);
        if out != Outcome::Done {
            return out;
        }
        let count = usize::try_from(count).unwrap_or(usize::MAX);
        let text = match before_row {
            Some(i) => {
                // The terminal in words, as in the toast ("terminal 5 of -X1031").
                let terminal = strings::format(
                    key!("accessory-at-terminal"),
                    &[&rows.words(s), &rows.node(i).label],
                );
                strings::format_counted(crate::count_key!("toast-strip-inserted"), count, &[&terminal])
            }
            None => strings::format_counted(
                crate::count_key!("toast-strip-appended"),
                count,
                &[&rows.words(s)],
            ),
        };
        self.notify(with_follows(text, follows), true);
        // The cursor on the first new row.
        let strip_key = rows.node(s).key.clone();
        self.sync_navigators();
        if let Some(first) = names.first() {
            self.strip_cursor_to(&strip_key, |n| n.role == NavRole::Terminal && n.label == *first);
        }
        Outcome::Done
    }

    /// Moves the Terminal strips cursor to the first child of strip `strip_key` that `pred` accepts.
    pub(super) fn strip_cursor_to(&mut self, strip_key: &str, pred: impl Fn(&NavNode) -> bool) {
        let Some(n) = self.generic_mut(NavKind::Strips) else {
            return;
        };
        let Some(t) = n.table().map(Arc::clone) else {
            return;
        };
        let Some(s) = t.nodes.iter().position(|x| x.key == strip_key) else {
            return;
        };
        let found = t
            .nodes
            .iter()
            .rfind(|x| x.parent == u32::try_from(s).ok() && pred(x))
            .map(|x| x.key.clone());
        if let Some(k) = found {
            n.cursor = Some(k);
        }
    }

    /// The one command of a strip edit, or the gesture's refusal.
    pub(super) fn strip_command(&self, edit: &StripEdit) -> Result<ew_api::AnyCommand, Outcome> {
        let project = crate::shell::gated(&self.project)?;
        if !self.is_writable() {
            return Err(Outcome::refused(key!("reason-read-only")));
        }
        project
            .session
            .strip_edit(edit)
            .map_err(crate::shell::refusals::strip_refusal)
    }

    /// Commits the strip edit `cmd` as the step `step` (the menu entry's key the history names it by; `None`: its
    /// command's), and returns what it does on the layout around `strips` (strip devices), one sentence each, read
    /// before it runs as Replace's What follows reads it (`Session::layout_plan`): for its toast, the step having no
    /// card to say it before. Empty where nothing moves and no fault follows.
    pub(in crate::shell) fn commit_strip_step(
        &mut self,
        cmd: &ew_api::AnyCommand,
        strips: &[Uuid],
        step: Option<Key<'static>>,
    ) -> (Outcome, Vec<String>) {
        let follows = (self.project.as_ref())
            .and_then(|p| p.session.layout_plan(cmd, strips))
            .map(|plan| {
                (plan.sentences().iter())
                    .map(|t| strings::sentence(&strings::render(t)))
                    .collect()
            })
            .unwrap_or_default();
        let before = self.history_cursor();
        let out = self.run_commit(cmd);
        self.name_step(before, step);
        (out, follows)
    }

    /// Delete with the cell cursor in the strip table's key column (`table.clear`) takes the acted rows whole:
    /// terminal rows are one `edit.delete` of their terminals with their symbols and the wires drawn to them, as the
    /// page's Delete; accessory rows one `fields.set` per strip, committed with the toast; a mix is refused. `None`
    /// where no terminal or accessory row is acted (a strip's row: its cell is cleared).
    pub(in crate::shell) fn delete_strip_rows(&mut self) -> Option<Outcome> {
        let rows = self.strip_rows().ok()?;
        let terminals: Vec<usize> = rows
            .rows
            .iter()
            .copied()
            .filter(|i| rows.node(*i).role == NavRole::Terminal)
            .collect();
        let accessories: Vec<usize> = rows
            .rows
            .iter()
            .copied()
            .filter(|i| rows.node(*i).role == NavRole::Accessory)
            .collect();
        if !terminals.is_empty() && !accessories.is_empty() {
            return Some(Outcome::refused(key!("reason-strip-mixed-rows")));
        }
        if !terminals.is_empty() {
            if !self.is_writable() {
                return Some(Outcome::refused(key!("reason-read-only")));
            }
            let devices: Vec<Uuid> = terminals.iter().filter_map(|i| record(rows.node(*i))).collect();
            return Some(self.delete_terminals(&devices));
        }
        if accessories.is_empty() {
            return None;
        }
        // One RemoveAccessories per strip, in row order; a row the terminals' parts bring is left off the strip (its
        // choice), the toast naming it.
        let mut edits: Vec<StripEdit> = Vec::new();
        let mut left_off: Vec<(String, String)> = Vec::new();
        for i in &accessories {
            if let (Some(s), Some(of)) = (
                rows.strip_of(*i).and_then(|s| record(rows.node(s))),
                crate::navigators::table::derived_of(rows.node(*i)),
            ) {
                edits.push(StripEdit::Choice {
                    strip: s,
                    of,
                    part: None,
                });
                let part = rows.cell(*i, "part").to_owned();
                let strip = rows
                    .strip_of(*i)
                    .map(|s| rows.node(s).label.to_string())
                    .unwrap_or_default();
                left_off.push((part, strip));
                continue;
            }
            let (Some(s), Some(index)) = (
                rows.strip_of(*i).and_then(|s| record(rows.node(s))),
                crate::navigators::table::accessory_index(rows.node(*i)),
            ) else {
                continue;
            };
            match edits.iter_mut().find_map(|e| match e {
                StripEdit::RemoveAccessories { strip, indexes } if *strip == s => Some(indexes),
                _ => None,
            }) {
                Some(indexes) => indexes.push(index),
                None => edits.push(StripEdit::RemoveAccessories {
                    strip: s,
                    indexes: vec![index],
                }),
            }
        }
        let Some(project) = &self.project else {
            return Some(Outcome::Done);
        };
        if !self.is_writable() {
            return Some(Outcome::refused(key!("reason-read-only")));
        }
        let cmd = match project.session.strip_edits(&edits) {
            Ok(c) => c,
            Err(StripEditError::Refused(reason_key)) => {
                return Some(Outcome::Refused {
                    reason: Key::run_time(reason_key).into(),
                });
            }
            Err(StripEditError::Invalid(message)) => {
                return Some(Outcome::Failed {
                    message: crate::shell::tools::rejected_words(&message),
                });
            }
            Err(StripEditError::Command(e)) => {
                return Some(crate::shell::tools::command_failed(&e, &Value::Null));
            }
            Err(StripEditError::Ambiguous(_)) => return Some(failed(key!("error-bad-param"), &["rows"])),
        };
        let strips: Vec<Uuid> = (edits.iter())
            .filter_map(|e| match e {
                StripEdit::Choice { strip, .. } | StripEdit::RemoveAccessories { strip, .. } => Some(*strip),
                _ => None,
            })
            .collect();
        let step = if left_off.len() == accessories.len() {
            key!("canvas-accessory-leave-off")
        } else {
            key!("action-strip-take-off")
        };
        let (out, follows) = self.commit_strip_step(&cmd, &strips, Some(step));
        if out == Outcome::Done {
            let n = accessories.len() - left_off.len();
            let text = match &left_off[..] {
                [(part, strip)] if n == 0 => {
                    strings::format(key!("toast-accessory-left-off"), &[part, strip])
                }
                _ => strings::format_count(crate::count_key!("toast-accessories-removed"), accessories.len()),
            };
            self.notify(with_follows(text, follows), true);
            if let Some(n) = self.generic_mut(NavKind::Strips) {
                n.marked.clear();
            }
        }
        Some(out)
    }

    /// `terminal.to_strip {strip?}` (Move to strip…, doc 08 §6.11): the selected terminals go to the strip `strip` (its
    /// tag or its ID, or `new`), at its end; in the window without it a small form asks which.
    pub(crate) fn act_terminal_to_strip(&mut self, p: &Map<String, Value>) -> Outcome {
        const ACTION: &str = "terminal.to_strip";
        let Some(found) = self.selected_terminals() else {
            return Outcome::refused(key!("reason-bridge-selection"));
        };
        let terminals: Vec<Uuid> = found.into_iter().map(|(_, d)| d).collect();
        let given = or_return!(string_param(p, "strip"));
        let project = or_return!(crate::shell::gated(&self.project));
        let Some(given) = given else {
            if self.mode != crate::shell::Mode::Gui {
                return failed(key!("error-missing-param"), &["strip"]);
            }
            // The strip they are all on already is no choice.
            let own: BTreeSet<Uuid> = terminals
                .iter()
                .filter_map(|t| self.strip_of_device(*t))
                .collect();
            let options: Vec<(String, String)> = (strip_options(&project.session).into_iter())
                .filter(|(id, _)| own.len() > 1 || !own.iter().any(|o| o.to_string() == *id))
                .collect();
            let form = crate::shell::FormDialog {
                action: ACTION,
                title_key: key!("terminal-to-strip-title"),
                ok_key: key!("terminal-to-strip-ok"),
                fields: vec![crate::shell::FormField {
                    label: None,
                    name: "strip".into(),
                    label_key: key!("form-terminal-strip"),
                    choices: &crate::shell::choices::NONE,
                    value: options[0].0.clone(),
                    options,
                }],
                error: None,
                table: None,
            };
            return self.open_dialog(crate::shell::Dialog::Form(form));
        };
        let Some(to) = project.session.strip_of_text(given) else {
            let why = strings::format(key!("error-nav-key"), &[given, NavKind::Strips.word()]);
            return self.form_failed(ACTION, why);
        };
        let edit = StripEdit::Move {
            terminals: terminals.clone(),
            before: None,
            to,
        };
        let cmd = or_return!(self.strip_command(&edit));
        let out = self.commit_to_strip(&cmd, &terminals);
        self.form_done(ACTION, out)
    }

    /// Commits the `terminal.move` `cmd` that brings `terminals` to another strip (Properties ▸ Terminal strip and
    /// Tag, Move to strip…). The toast says what they are called now, which strip went with them, and which other
    /// strip's tag changed: a strip's tag follows the page its first terminal stands on.
    pub(in crate::shell) fn commit_to_strip(
        &mut self,
        cmd: &ew_api::AnyCommand,
        terminals: &[Uuid],
    ) -> Outcome {
        let Some(session) = self.project_session() else {
            return Outcome::refused(key!("reason-no-project"));
        };
        let was = session.terminals_in_words(terminals);
        let strips = session.strip_choices();
        let out = self.run_commit(cmd);
        if out != Outcome::Done {
            return out;
        }
        let now = (self.project_session())
            .map(|s| s.terminals_in_words(terminals))
            .unwrap_or_default();
        let mut said = vec![strings::format_counted(
            crate::count_key!("toast-terminals-to-strip"),
            terminals.len(),
            &[&was, &now],
        )];
        said.extend(self.notice_sentences());
        said.extend(
            (self.retagged(&strips).into_iter())
                .map(|(_, was, now)| strings::format(key!("toast-strip-tag-follows"), &[&was, &now])),
        );
        let undo = self.undo_offer();
        self.notes
            .push(crate::notifications::Note::of("edit", said).offering([undo]));
        out
    }

    /// `strip.move {step?, before?}` (Alt+Up, Alt+Down): the marked terminal rows of one strip (else the
    /// cursor row) one terminal up (`step` −1) or down (+1), or before the terminal `before` (a printed designation of
    /// the same strip, or `end`); one `terminal.move` with the toast; the marks and the cursor follow the rows.
    pub(crate) fn act_strip_move(&mut self, p: &Map<String, Value>) -> Outcome {
        let rows = or_return!(self.strip_rows());
        // An accessory row of its own moves past one terminal (`step` only).
        if let [i] = rows.rows[..]
            && rows.node(i).role == NavRole::Accessory
        {
            let step = p.get("step").and_then(Value::as_i64);
            return self.move_accessory(&rows, i, step);
        }
        if rows.rows.iter().any(|i| rows.node(*i).role != NavRole::Terminal) {
            return Outcome::refused(key!("reason-strip-mixed-rows"));
        }
        let strips: BTreeSet<usize> = rows.rows.iter().filter_map(|i| rows.strip_of(*i)).collect();
        let [s] = strips.into_iter().collect::<Vec<_>>()[..] else {
            return Outcome::refused(key!("reason-bridge-strips"));
        };
        let order: Vec<usize> = rows
            .children(s)
            .into_iter()
            .filter(|i| rows.node(*i).role == NavRole::Terminal)
            .collect();
        let moved: Vec<usize> = order.iter().copied().filter(|i| rows.rows.contains(i)).collect();
        let at = |i: usize| order.iter().position(|x| *x == i).unwrap_or(0);
        let before_text = match string_param(p, "before") {
            Ok(v) => v.map(str::to_owned),
            Err(e) => return e,
        };
        let step = p.get("step").and_then(Value::as_i64);
        let before: Option<usize> = match (before_text, step) {
            (Some(t), _) if t == "end" => None,
            (Some(t), _) => match order.iter().copied().find(|i| rows.node(*i).label == t) {
                Some(i) => Some(i),
                None => return failed(key!("error-nav-key"), &[&t, NavKind::Strips.word()]),
            },
            (None, Some(-1)) => {
                let first = at(moved[0]);
                if first == 0 {
                    return Outcome::refused(key!("reason-strip-move-none"));
                }
                Some(order[first - 1])
            }
            (None, Some(1)) => {
                let last = at(moved[moved.len() - 1]);
                // The first terminal after the last moved one that is not moved; the moved ones go after it.
                let Some(next) = order[last + 1..].iter().position(|i| !moved.contains(i)) else {
                    return Outcome::refused(key!("reason-strip-move-none"));
                };
                order.get(last + 1 + next + 1).copied()
            }
            (None, Some(_)) => return failed(key!("error-bad-param"), &["step"]),
            (None, None) => return failed(key!("error-missing-param"), &["step"]),
        };
        let edit = StripEdit::Move {
            terminals: moved.iter().filter_map(|i| record(rows.node(*i))).collect(),
            before: before.and_then(|i| record(rows.node(i))),
            to: StripTarget::Own,
        };
        let cmd = or_return!(self.strip_command(&edit));
        let out = self.run_commit(&cmd);
        if out == Outcome::Done {
            let n = moved.len();
            let strip = rows.words(s);
            // The one terminal in words ("terminal 15 of -X1031"), more by their strip.
            let place = if n == 1 {
                strings::format(
                    key!("accessory-at-terminal"),
                    &[&strip, &rows.node(moved[0]).label],
                )
            } else {
                strip
            };
            let text = strings::format_counted(crate::count_key!("toast-strip-moved"), n, &[&place]);
            self.notify(strings::sentence_start(&text).into_owned(), true);
        }
        out
    }
}

/// The strips a terminal can go to, as a list offers them: each one's ID and its tag in the window's words, New strip
/// last.
pub(in crate::shell) fn strip_options(session: &ew_api::Session) -> Vec<(String, String)> {
    let new = strings::text(key!("form-terminal-strip-new-plain")).to_owned();
    (session.strip_choices().into_iter())
        .map(|(id, tag)| (id.to_string(), crate::navigators::strip_label(&tag)))
        .chain([(NEW_STRIP.to_owned(), new)])
        .collect()
}

/// A strip step's toast `text` with what it did on the layout after it (`commit_strip_step`), one text.
pub(in crate::shell) fn with_follows(text: String, follows: Vec<String>) -> String {
    (std::iter::once(text).filter(|t| !t.is_empty()))
        .chain(follows)
        .collect::<Vec<_>>()
        .join(" ")
}
