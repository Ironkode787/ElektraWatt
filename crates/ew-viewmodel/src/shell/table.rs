// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Table mode in the shell: `navigator.table` and the fourteen `table.*` actions over a
//! navigator's table, the gestures (a cell, a column over the marked rows, fill down, pattern fill, paste, clear), their
//! one compiled command, the policy and the table card.
//!
//! **One gesture, one command**: every gesture builds its cells in (row display order, column visible order),
//! marks the same-record conflicts, compiles the applicable cells into `fields.set` or `fields.set_many`, previews
//! that command once and decides by FR-UI-044's rules as built for the property grid, plus rule 3: any invalid or
//! ambiguous cell opens the card. A direct gesture commits the kept preview (the window `Session::commit`, headless a
//! one-line command log through `Session::run_script`) and shows the toast `"Set <columns> on <n> <rows>"`.
//!
//! **The card** holds the gesture: `table.resolve` picks a reading of an ambiguous cell and `table.drop` removes
//! a cell, each compiling and previewing again; Apply is refused while a cell blocks; a stale card retargets its rows
//! on the current table and shows a fresh card (a second Apply).

use std::sync::Arc;

use ew_api::commands::{Command as _, DefinePotential, SetFields, SetManyFields};
use ew_api::output::table_edit::{channel_text_cell, tube_end_cell, wire_end_cell};
use ew_api::output::{Id, InputError, NavKind, NavNode, NavTable, StripEdit, StripEditError, TableEnd, Uuid};
use ew_api::{AnyCommand, Exposure, Submit};
use serde_json::{Map, Value};

use super::navigation::bump;
use super::said::Said;
use super::tools::Kept;
use super::typed::Field;
use super::{Outcome, failed, flag, string_param};
use crate::key;
use crate::navigators::Navigator;
use crate::navigators::paste::{parse_tsv, write_tsv};
use crate::navigators::pattern::Template;
use crate::navigators::table::{
    CellEdit, CellValue, Compiled, Gesture, GestureCell, GestureKind, MemberBase, STRIP_ROUTE, TableMode,
    cell_text, compile, define_point, gesture_rows, mark_conflicts, pattern_texts, route_type, row_deck,
    row_targets, row_terminal, rows_word, strip_route, strip_targets,
};
use crate::navigators::table::{GestureCellText as _, TableGesture};
use crate::properties::{Card, Decision, PendingEdit, policy};
use crate::shell::CardOrigin;
use crate::shell::Frame;
use crate::shell::whole::Whole;
use crate::strings;
use crate::strings::Key;
use crate::tools::{PreviewRefusal, PreviewState};
use ew_api::commands::{DeleteSelection, KindName, TargetRef};
use ew_api::output::FieldType;

/// A navigator's table as a gesture reads it.
struct TableView {
    /// The table.
    table: Arc<NavTable>,
    /// The rows on show (node indices), in display order.
    rows: Vec<u32>,
    /// The column indices on show, in order.
    shown: Vec<usize>,
    /// The cursor row's position in `rows`.
    cursor_row: Option<usize>,
    /// The cursor column (a column index).
    cursor_col: Option<usize>,
    /// The rows a gesture acts on (node indices, display order): the marked ones, else the cursor row.
    acted: Vec<u32>,
}

impl TableView {
    /// The 1-based display position of node `i`.
    fn number(&self, i: u32) -> usize {
        self.rows.iter().position(|r| *r == i).map_or(0, |p| p + 1)
    }
}

/// The value a clear gives a field of type `ty`: `null` for an optional, the empty text for a text, an
/// identifier or a language text, else nothing ("cannot be cleared").
fn cleared(ty: Option<&FieldType>) -> Option<Value> {
    match ty {
        Some(FieldType::Optional(_)) => Some(Value::Null),
        Some(FieldType::Text | FieldType::Ident | FieldType::MlText) => Some(Value::String(String::new())),
        _ => None,
    }
}

/// A 1-based unsigned parameter.
fn index_param(p: &Map<String, Value>, name: &str) -> Result<usize, Outcome> {
    match p.get(name) {
        None => Err(failed(key!("error-missing-param"), &[name])),
        Some(v) => v
            .as_u64()
            .and_then(|i| usize::try_from(i).ok())
            .filter(|i| *i >= 1)
            .ok_or_else(|| failed(key!("error-bad-param"), &[name])),
    }
}

/// The heading of `column` of the table of `kind` by key, as its navigator heads it, worded where the card is drawn; a
/// column the navigator does not list (a report's) by the words it carries.
fn column_text(kind: NavKind, column: &ew_api::output::NavColumn) -> ew_api::Text {
    ew_api::output::navigator_columns(kind)
        .into_iter()
        .find(|c| c.key == column.key)
        .map_or_else(|| ew_api::Text::bare(column.label.as_str()), |c| c.label)
}

/// A command's error as the text a cell keeps: the error as a text made of keys, worded where the card is drawn by the
/// one path of a command's error ([`command_error_text`](super::tools::command_error_text)).
fn error_text(e: &ew_api::CmdError) -> ew_api::Text {
    super::tools::command_error_text(e, &Value::Null)
}

/// A list-of-text parameter: `Ok(None)` when absent.
pub(super) fn list_param(p: &Map<String, Value>, name: &str) -> Result<Option<Vec<String>>, Outcome> {
    match p.get(name) {
        None => Ok(None),
        Some(Value::Array(a)) => a
            .iter()
            .map(|x| x.as_str().map(str::to_owned))
            .collect::<Option<Vec<_>>>()
            .map(Some)
            .ok_or_else(|| failed(key!("error-bad-param"), &[name])),
        Some(_) => Err(failed(key!("error-bad-param"), &[name])),
    }
}

/// The strip edit of one strip-editor cell on `path` of row `row`, keyed by `targets`, with `text`.
fn strip_edit_of(path: &str, row: &str, targets: &[Uuid], text: &str) -> Option<StripEdit> {
    if path == "group" {
        return Some(StripEdit::GroupLabel {
            terminals: targets.to_vec(),
            label: text.to_owned(),
        });
    }
    if path == "variant" {
        return Some(StripEdit::Variant {
            terminal: *targets.first()?,
            text: text.to_owned(),
        });
    }
    if path.starts_with("bridge_part:") {
        return Some(StripEdit::BridgePart {
            terminals: vec![row_deck(row)?],
            part: text.to_owned(),
        });
    }
    if let Some(of) = path.strip_prefix("choice:") {
        return Some(StripEdit::Choice {
            strip: *targets.first()?,
            of: of.parse().ok()?,
            part: (!text.trim().is_empty()).then(|| text.to_owned()),
        });
    }
    let index = path.strip_prefix("accessory_part:")?.parse().ok()?;
    Some(StripEdit::AccessoryPart {
        strip: *targets.first()?,
        index,
        part: text.to_owned(),
    })
}

/// The strip edits of a gesture's applicable strip-editor cells: one `GroupLabel` per distinct text
/// (its rows' terminals, in row order) at the place of its first cell, then each Bridge part and accessory Part cell in
/// cell order.
fn strip_edits_of(gesture: &Gesture) -> Vec<StripEdit> {
    let mut out: Vec<StripEdit> = Vec::new();
    for cell in &gesture.cells {
        let (CellValue::Valid(Value::String(text)), Some((kind, path)), false, None) =
            (&cell.value, &cell.route, cell.dropped, cell.conflict)
        else {
            continue;
        };
        if kind != STRIP_ROUTE {
            continue;
        }
        if path == "group" {
            let merged = out.iter_mut().find_map(|e| match e {
                StripEdit::GroupLabel { terminals, label } if label == text => Some(terminals),
                _ => None,
            });
            match merged {
                Some(terminals) => terminals.extend(cell.targets.iter().copied()),
                None => out.push(StripEdit::GroupLabel {
                    terminals: cell.targets.clone(),
                    label: text.clone(),
                }),
            }
            continue;
        }
        if let Some(edit) = strip_edit_of(path, &cell.row, &cell.targets, text) {
            out.push(edit);
        }
    }
    out
}

/// The number of targets over the entries of a `fields.set` or `fields.set_many`.
fn command_targets(command: &AnyCommand) -> usize {
    let count = |e: &Value| e.get("targets").and_then(Value::as_array).map_or(0, Vec::len);
    if command.name == SetManyFields::NAME {
        command
            .params
            .get("edits")
            .and_then(Value::as_array)
            .map_or(0, |edits| edits.iter().map(count).sum())
    } else {
        count(&command.params)
    }
}

/// The one command of a gesture's plain cells (`plain`) and its strip-editor cells (`strip`): either alone, or one
/// `fields.set_many` with the plain entries first.
fn merge_compiled(plain: Option<Compiled>, strip: Option<AnyCommand>) -> Option<Compiled> {
    let Some(strip) = strip else {
        return plain;
    };
    let entries = |command: &AnyCommand| -> Vec<Value> {
        if command.name == SetManyFields::NAME {
            command
                .params
                .get("edits")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default()
        } else {
            vec![command.params.clone()]
        }
    };
    match plain {
        None => Some(Compiled {
            targets: command_targets(&strip),
            command: strip,
            identifier: false,
        }),
        // A defining cell compiles alone (it is never mixed: `define_clash`).
        Some(p) if p.command.name == DefinePotential::NAME => Some(p),
        Some(p) => {
            let mut edits = entries(&p.command);
            edits.extend(entries(&strip));
            let command = AnyCommand::named::<SetManyFields>(serde_json::json!({ "edits": edits }));
            Some(Compiled {
                targets: command_targets(&command),
                command,
                identifier: p.identifier,
            })
        }
    }
}

impl Frame {
    /// The command of a gesture's strip-editor cells: `Ok(None)` without any; a refusal of the
    /// combined edits refuses the gesture.
    fn strip_compiled(&self, gesture: &Gesture) -> Result<Option<AnyCommand>, Outcome> {
        let edits = strip_edits_of(gesture);
        if edits.is_empty() {
            return Ok(None);
        }
        let Some(project) = &self.project else {
            return Ok(None);
        };
        match project.session.strip_edits(&edits) {
            Ok(cmd) => Ok(Some(cmd)),
            Err(StripEditError::Refused(reason_key)) => Err(Outcome::Refused {
                reason: Key::run_time(reason_key).into(),
            }),
            Err(StripEditError::Invalid(message)) => Err(Outcome::Failed {
                message: super::tools::rejected_words(&message),
            }),
            Err(StripEditError::Command(e)) => Err(super::tools::command_failed(&e, &Value::Null)),
            Err(StripEditError::Ambiguous(choices)) => Err(failed(
                key!("error-accessory-part-ambiguous"),
                &[&choices
                    .iter()
                    .map(|c| strings::render(&c.text))
                    .collect::<Vec<_>>()
                    .join("; ")],
            )),
        }
    }
}

impl Frame {
    // -----------------------------------------------------------------------------------------------------------
    // State

    /// The navigator of `kind` in table mode, or the refusal "switch to the table first".
    pub(super) fn table_nav(&self, kind: NavKind) -> Result<&Navigator, Outcome> {
        match self.generic(kind) {
            Some(n) if n.table_mode.is_some() => Ok(n),
            Some(_) => Err(Outcome::refused(key!("reason-table-off"))),
            None if kind == NavKind::Pages => Err(Outcome::refused(key!("reason-table-off"))),
            None => Err(failed(key!("error-nav-closed"), &[kind.word()])),
        }
    }

    /// The table mode of navigator `kind`, mutable.
    fn mode_mut(&mut self, kind: NavKind) -> Option<&mut TableMode> {
        self.generic_mut(kind).and_then(|n| n.table_mode.as_mut())
    }

    /// The navigator from the `kind` parameter (else the focused one), in table mode.
    fn table_kind(&self, p: &Map<String, Value>) -> Result<NavKind, Outcome> {
        let kind = self.kind_param(p)?;
        self.table_nav(kind)?;
        Ok(kind)
    }

    /// What a gesture of navigator `kind` reads.
    fn table_view(&self, kind: NavKind) -> Option<TableView> {
        let n = self.generic(kind)?;
        let mode = n.table_mode.as_ref()?;
        let table = Arc::clone(n.table()?);
        let rows: Vec<u32> = n.visible().iter().map(|r| r.node).collect();
        let cursor = n.cursor_key();
        let cursor_row = cursor.and_then(|k| rows.iter().position(|i| table.nodes[*i as usize].key == k));
        Some(TableView {
            shown: mode.shown_columns(&table),
            cursor_col: mode.cursor_column(&table),
            acted: gesture_rows(n),
            table,
            rows,
            cursor_row,
        })
    }

    /// A cell of node `i`, column `col`, with `text` parsed for the column's route; a read-only cell is
    /// invalid with its reason.
    fn text_cell(&self, view: &TableView, i: u32, col: usize, text: &str) -> GestureCell {
        let mut extra = Vec::new();
        let value = match self.cell_route(view, i, col) {
            Err(reason) => CellValue::Invalid(reason),
            Ok((kind, path)) if kind == STRIP_ROUTE => self.strip_cell_value(view, i, &path, text),
            // A marker set by hand (doc 13 §5.1): a text of its own, `—` for none, empty for the marking's own.
            Ok((_, path)) if path.ends_with(".marker") => CellValue::Valid(marker_value(text)),
            Ok((kind, path)) => match &self.project {
                None => CellValue::Invalid(strings::keyed(key!("reason-no-project"), Vec::new())),
                Some(project) => {
                    // A word of an enumerated field, as its choices show it, is read back as its code.
                    let input = match ew_api::output::field_catalogue(&kind)
                        .and_then(|c| c.iter().find(|s| s.path == path).map(|s| s.ty.clone()))
                    {
                        Some(ty) => crate::properties::enum_word_of(&kind, &path, &ty, text).into_owned(),
                        None => text.to_owned(),
                    };
                    // A potential's cells read as its rows in Properties do.
                    let read = if kind == "potential_def" {
                        project.session.potential_values(&path, &input).map(|values| {
                            let mut values = values.into_iter();
                            let own = values.next().map_or(Value::Null, |(_, v)| v);
                            extra = values.collect();
                            own
                        })
                    } else {
                        let of = row_targets(&view.table.nodes[i as usize], &kind, &path);
                        (project.session.typed_for(&kind, &path, &of, &input))
                            .and_then(|text| project.session.parse_field_input(&kind, &path, &text))
                            .map(|parsed| parsed.value)
                    };
                    match read {
                        Ok(value) => CellValue::Valid(value),
                        Err(InputError::Invalid(why)) => CellValue::Invalid(why),
                        Err(InputError::UnknownPart(typed)) => CellValue::Invalid(strings::keyed(
                            key!("error-no-part"),
                            vec![typed.as_str().into()],
                        )),
                        Err(InputError::Ambiguous { choices, .. }) => CellValue::Ambiguous(choices),
                        // The field's words, not the stored ones.
                        Err(InputError::NotOneOf { typed, options }) => CellValue::Invalid(
                            crate::properties::not_one_of_words(&kind, &path, &typed, &options),
                        ),
                    }
                }
            },
        };
        let mut cell = self.cell(view, i, col, text, value);
        if cell.route.is_some() {
            cell.extra = extra;
        }
        cell
    }

    /// Whether cell (node `i`, column `col`) defines a potential known only at its CPs (G-PP triage row 8): its own
    /// text typed or pasted again still defines it, the user's intent to fix what the CP roles only suggest.
    fn defines(&self, view: &TableView, i: u32, col: usize) -> bool {
        let node = &view.table.nodes[i as usize];
        self.cell_route(view, i, col)
            .is_ok_and(|(k, p)| row_targets(node, &k, &p).is_empty() && define_point(node, &k).is_some())
    }

    /// The route of an editable cell, or why it is read-only.
    /// Whether `text` means what cell (node `i`, column `col`) shows: the same text, or in an enumerated field's
    /// column the same choice, by its code or by its words in a shipped language (such a cell reads
    /// in the window's language, so a copy made in the other language pastes unchanged).
    fn same_cell(&self, view: &TableView, i: u32, col: usize, text: &str) -> bool {
        let Some(shown) = view.table.nodes[i as usize].cells.get(col) else {
            return false;
        };
        if shown == text {
            return true;
        }
        let Ok((kind, path)) = self.cell_route(view, i, col) else {
            return false;
        };
        let Some(FieldType::Enum { options }) = ew_api::output::field_catalogue(&kind)
            .and_then(|c| c.iter().find(|s| s.path == path).map(|s| s.ty.inner().clone()))
        else {
            return false;
        };
        let fold = |t: &str| t.trim().to_lowercase();
        options.iter().any(|o| {
            let means = |t: &str| {
                fold(o) == fold(t)
                    || strings::field_choice_texts(&kind, &path, o)
                        .iter()
                        .any(|w| fold(w) == fold(t))
            };
            means(shown) && means(text)
        })
    }

    fn cell_route(&self, view: &TableView, i: u32, col: usize) -> Result<(String, String), ew_api::Text> {
        let node = &view.table.nodes[i as usize];
        let reason = |key: Key<'static>| strings::keyed(key, Vec::new());
        match ew_api::output::table_edit::cell_reason_key(&view.table, node, col) {
            Some(key) => Err(reason(Key::run_time(key))),
            // A PLC channel's function text is the wired device's: every gesture sets it there.
            None if channel_text_cell(&view.table, node, col).is_some() => {
                match self.channel_device(&view.table, node, col) {
                    Some(_) => Ok(("device".to_owned(), "function_text".to_owned())),
                    None => Err(reason(key!("rack-channel-no-device"))),
                }
            }
            // A wire's end is set by hand on the connection that lands on it, at its endpoint a or b.
            None if wire_end_cell(&view.table, node, col).is_some() => {
                match self.wire_end_of(&view.table, node, col) {
                    Some((_, at_a)) => {
                        let member = if view.table.columns[col].key.ends_with("_marker") {
                            "marker"
                        } else {
                            "treatment"
                        };
                        Ok((
                            "connection".to_owned(),
                            format!("overrides.end_{}.{member}", if at_a { "a" } else { "b" }),
                        ))
                    }
                    None => Err(reason(key!("table-reason-end-outside"))),
                }
            }
            // A tube end's fitting is set on the line whose end it is, at its end a or b.
            None if tube_end_cell(&view.table, col).is_some() => {
                match self.tube_end_of(&view.table, node, col) {
                    Some((_, at_a)) => Ok((
                        "connection".to_owned(),
                        if at_a { "fitting_a" } else { "fitting_b" }.to_owned(),
                    )),
                    None => Err(reason(key!("table-reason-end-outside"))),
                }
            }
            None => strip_route(&view.table, node, col)
                .or_else(|| view.table.columns[col].route.clone())
                .ok_or_else(|| reason(key!("table-reason-no-command"))),
        }
    }

    /// The device wired to the channel of a PLC channel row's Function text cell ([`channel_text_cell`]), whose
    /// function text the cell shows and sets; `None` for every other cell and for a channel nothing is wired to.
    fn channel_device(&self, table: &NavTable, node: &NavNode, col: usize) -> Option<Uuid> {
        let channel = channel_text_cell(table, node, col)??;
        self.project_session()?.channel_row(channel)?.device
    }

    /// The connection a wire row's end or marker cell sets and whether at its endpoint a ([`wire_end_cell`],
    /// `Session::wire_end`); `None` for every other cell and for an end made outside the project.
    fn wire_end_of(&self, table: &NavTable, node: &NavNode, col: usize) -> Option<(Uuid, bool)> {
        let end = wire_end_cell(table, node, col)?;
        self.project_session()?.wire_end(&node.records, end)
    }

    /// The command `c` with the library parts its values name and the project does not hold embedded in the same step
    /// (`copies`): a tube part or a fitting chosen in a cell from a library, as Properties embeds one.
    fn with_part_copies(&self, mut c: Compiled) -> Compiled {
        let Some(project) = &self.project else {
            return c;
        };
        if c.command.name != SetFields::NAME && c.command.name != SetManyFields::NAME {
            return c;
        }
        let params = &c.command.params;
        let values: Vec<&Value> = match params.get("edits").and_then(Value::as_array) {
            Some(edits) => edits.iter().filter_map(|e| e.get("value")).collect(),
            None => params.get("value").into_iter().collect(),
        };
        let mut copies: Vec<Value> = Vec::new();
        for part in values
            .iter()
            .filter_map(|v| v.get("copy")?.as_str()?.parse::<Uuid>().ok())
        {
            for doc in project.session.module_part_copies(part) {
                if !copies.contains(&doc) {
                    copies.push(doc);
                }
            }
        }
        if !copies.is_empty() {
            c.command.params["copies"] = Value::Array(copies);
        }
        c
    }

    /// The line a tube row's Fitting cell sets and whether at its end a ([`tube_end_cell`], `Session::tube_end`);
    /// `None` for every other cell.
    fn tube_end_of(&self, table: &NavTable, node: &NavNode, col: usize) -> Option<(Uuid, bool)> {
        let end = tube_end_cell(table, col)?;
        self.project_session()?.tube_end(*node.records.first()?, end)
    }

    /// The records a cell of route (`kind`, `path`) sets: a PLC channel's Function text the wired device
    /// ([`Frame::channel_device`]), a wire's end the connection that lands on it ([`Frame::wire_end_of`]), a tube
    /// end's fitting the line whose end it is ([`Frame::tube_end_of`]), every other cell its row's ([`row_targets`]).
    fn cell_targets(
        &self,
        table: &NavTable,
        node: &NavNode,
        col: usize,
        kind: &str,
        path: &str,
    ) -> Vec<Uuid> {
        if wire_end_cell(table, node, col).is_some() {
            return self
                .wire_end_of(table, node, col)
                .map(|(c, _)| c)
                .into_iter()
                .collect();
        }
        if tube_end_cell(table, col).is_some() {
            return self
                .tube_end_of(table, node, col)
                .map(|(c, _)| c)
                .into_iter()
                .collect();
        }
        match channel_text_cell(table, node, col) {
            Some(_) => self.channel_device(table, node, col).into_iter().collect(),
            None => row_targets(node, kind, path),
        }
    }

    /// The value of a strip-editor cell: the text, when `Session::strip_edit` compiles the cell's
    /// own edit; else its refusal, reason or readings (each reading's value the text `id:<uuid>` that resolves to it).
    fn strip_cell_value(&self, view: &TableView, i: u32, path: &str, text: &str) -> CellValue {
        let Some(project) = &self.project else {
            return CellValue::Invalid(strings::keyed(key!("reason-no-project"), Vec::new()));
        };
        let node = &view.table.nodes[i as usize];
        let Some(edit) = strip_edit_of(path, &node.key, &strip_targets(&view.table, node, path), text) else {
            return CellValue::Invalid(strings::keyed(key!("table-no-record"), Vec::new()));
        };
        match project.session.strip_edit(&edit) {
            Ok(_) => CellValue::Valid(Value::String(text.to_owned())),
            Err(StripEditError::Refused(key)) => {
                CellValue::Invalid(strings::keyed(Key::run_time(key), Vec::new()))
            }
            Err(StripEditError::Invalid(message)) => CellValue::Invalid(message),
            Err(StripEditError::Command(e)) => CellValue::Invalid(error_text(&e)),
            Err(StripEditError::Ambiguous(choices)) => CellValue::Ambiguous(
                choices
                    .into_iter()
                    .map(|c| (strings::render(&c.text), c.value))
                    .collect(),
            ),
        }
    }

    /// A gesture cell of node `i`, column `col`, holding `value`.
    fn cell(&self, view: &TableView, i: u32, col: usize, text: &str, value: CellValue) -> GestureCell {
        let node = &view.table.nodes[i as usize];
        let column = &view.table.columns[col];
        let route = match &value {
            CellValue::Invalid(_) => None,
            _ => self.cell_route(view, i, col).ok(),
        };
        let targets = route
            .as_ref()
            .map(|(k, p)| {
                if k == STRIP_ROUTE {
                    strip_targets(&view.table, node, p)
                } else {
                    self.cell_targets(&view.table, node, col, k, p)
                }
            })
            .unwrap_or_default();
        // The G-PP triage's row 8: a Type or Voltage cell of a potential without a definition defines it.
        let define = route
            .as_ref()
            .filter(|_| targets.is_empty())
            .and_then(|(k, _)| define_point(node, k));
        GestureCell {
            row: node.key.clone(),
            row_label: node.label.clone(),
            row_number: view.number(i),
            column: column.key.clone(),
            column_label: column_text(view.table.kind, column),
            text: text.to_owned(),
            route,
            targets,
            value,
            conflict: None,
            dropped: false,
            define,
            extra: Vec::new(),
            define_clash: false,
            define_unnamed: false,
        }
    }

    /// A target's stored member and the language a field of it opens on (`Session::member_base`).
    pub(super) fn member_base(&self, kind: &str, target: Uuid, member: &str) -> MemberBase {
        match &self.project {
            Some(project) => project.session.member_base(kind, target, member),
            None => MemberBase {
                value: None,
                language: "en".to_owned(),
            },
        }
    }
}

impl Whole {
    // -----------------------------------------------------------------------------------------------------------
    // The commit path

    /// Compiles, previews and decides a gesture: a direct commit with the toast, the card, or the error. `card` forces
    /// the card with that reason when the policy would commit (a rebuilt card).
    fn run_gesture(&mut self, mut gesture: Gesture, card: Option<Key<'static>>) -> Outcome {
        if !self.is_writable() {
            return Outcome::refused(key!("reason-read-only"));
        }
        let Some(rev) = self.revision() else {
            return Outcome::Done;
        };
        mark_conflicts(&mut gesture);
        let compiled = compile(
            &gesture,
            &mut |k, t, m| self.member_base(k, t, m),
            &|at, values| self.project_session()?.define_potential(at, values),
            &|def| match self.project_session() {
                Some(session) => session.potential_definitions(def),
                None => vec![def],
            },
        );
        // The strip-editor cells compile through `Session::strip_edits`, into the same one command.
        let compiled = match self.strip_compiled(&gesture) {
            Ok(strip) => merge_compiled(compiled, strip).map(|c| self.with_part_copies(c)),
            Err(outcome) => return outcome,
        };
        let blocking = gesture.blocking();
        let Some(c) = compiled else {
            if blocking == 0 {
                // Nothing applies (every cell dropped): the gesture ends.
                self.close_edit(gesture.nav);
                return Outcome::Done;
            }
            // A potential nobody named refuses in the cell: no card moves the rows under the pointer.
            if let Some(cell) = gesture.cells.iter().find(|c| c.define_unnamed)
                && let Some(message) = cell.reason()
            {
                if let Some(m) = self.mode_mut(gesture.nav) {
                    m.error = Some(strings::Kept::said(message.clone()));
                }
                return Outcome::Failed { message };
            }
            self.show_table_card(
                gesture,
                rev,
                None,
                Err(PreviewRefusal::shell(strings::keyed(
                    key!("table-nothing"),
                    Vec::new(),
                ))),
                Default::default(),
                0,
                key!("reason-table-invalid"),
            );
            return Outcome::Done;
        };
        let Some(project) = &self.project else {
            return Outcome::Done;
        };
        let Some(meta) = project.session.command_meta(&c.command.name) else {
            return failed(key!("error-unknown-action"), &[&c.command.name]);
        };
        if meta.exposure != Exposure::Edit {
            return Outcome::refused(key!("reason-human-only"));
        }
        let cmd = c.command.clone();
        let submit = Submit::from(Frame::origin_of(self.mode, self.person, &self.origin_file));
        let frame: &mut Frame = self;
        let calls = &frame.calls;
        let Some(project) = &mut frame.project else {
            return Outcome::Done;
        };
        bump(calls, |x| x.preview_with += 1);
        let result = project.session.preview_with(&cmd, submit);
        let derived = match &result {
            Ok(p) => project.session.derived_diff(p),
            Err(_) => Default::default(),
        };
        let changes = result.as_ref().map_or(0, |p| p.diff().len());
        let decision = if blocking > 0 {
            Decision::Card(key!("reason-table-invalid"))
        } else {
            policy(
                c.targets,
                c.identifier,
                derived.tags.len(),
                meta.cost,
                changes <= c.targets.max(1)
                    && derived.is_empty()
                    && result.as_ref().is_ok_and(|p| p.outcome().notices.is_empty()),
                result.is_ok(),
            )
        };
        match (decision, result) {
            (Decision::Error, Err(e)) => {
                let message = self.refusal(&e, None).words(&cmd.params);
                if gesture.kind == GestureKind::Edit
                    && let Some(m) = self.mode_mut(gesture.nav)
                {
                    m.error = Some(strings::Kept::said(message.clone()));
                }
                Outcome::Failed { message }
            }
            (Decision::Direct, Ok(preview)) if card.is_none() => {
                self.property_grid.card = None;
                let state = PreviewState {
                    base_rev: rev,
                    command: c.command.params.clone(),
                    name: c.command.name.clone(),
                    result: Ok(preview),
                    derived,
                };
                self.commit_gesture(state, &c, &gesture)
            }
            (decision, result) => {
                let reason = match decision {
                    Decision::Card(r) => r,
                    _ => card.unwrap_or(key!("reason-rebuilt")),
                };
                let result = result.map_err(|e| self.refusal(&e, None));
                self.show_table_card(gesture, rev, Some(&c), result, derived, changes, reason);
                Outcome::Done
            }
        }
    }
}

impl Frame {
    /// Shows the table card of `gesture`.
    #[allow(clippy::too_many_arguments)]
    fn show_table_card(
        &mut self,
        gesture: Gesture,
        rev: u64,
        compiled: Option<&Compiled>,
        result: Result<ew_api::Preview, PreviewRefusal>,
        derived: ew_api::DerivedDiff,
        changes: usize,
        reason: Key<'static>,
    ) {
        // A card without a command (nothing applies) keeps the empty one.
        let (command, targets) = compiled.map_or_else(
            || (crate::properties::no_command(), 0),
            |c| (c.command.clone(), c.targets),
        );
        let kind = gesture
            .cells
            .iter()
            .find_map(|c| c.route.as_ref().map(|r| r.0.clone()))
            .unwrap_or_default();
        let edit = PendingEdit {
            kind,
            label: ew_api::Text::bare(strings::joined(
                gesture
                    .column_labels()
                    .into_iter()
                    .map(|t| ew_api::TextArg::Text(t.clone()))
                    .collect(),
                ", ",
            )),
            ..PendingEdit::for_command(command.clone())
        };
        self.close_edit(gesture.nav);
        self.property_grid.card = Some(Card {
            preview: PreviewState {
                base_rev: rev,
                command: command.params,
                name: command.name,
                result,
                derived,
            },
            edit,
            targets,
            changes,
            reason,
            origin: CardOrigin::Table {
                gesture: TableGesture(gesture),
            },
            page_delete: None,
        });
    }
}

impl Whole {
    /// Commits a kept, fresh preview of a gesture's command and shows the toast.
    fn commit_gesture(&mut self, state: PreviewState, c: &Compiled, gesture: &Gesture) -> Outcome {
        // The potentials the gesture changes: what that does to the wires is said with it.
        let potentials: Vec<Uuid> = (gesture.cells.iter())
            .filter(|c| c.route.as_ref().is_some_and(|(k, _)| k == "potential_def"))
            .flat_map(|c| match &c.define {
                Some(at) => (self.project_session())
                    .and_then(|s| {
                        s.potential_at_end(TableEnd::Cp {
                            function: at.function,
                            idx: at.idx,
                        })
                    })
                    .into_iter()
                    .collect(),
                None => c.targets.clone(),
            })
            .collect();
        let looks = (!potentials.is_empty()).then(|| self.wire_looks());
        let before = self.revision();
        let out = self.commit(&c.command, Kept::Card(state, None));
        match &out {
            // What the cells held already is not said to be set.
            Outcome::Done if self.revision() == before => self.close_edit(gesture.nav),
            Outcome::Done => {
                self.close_edit(gesture.nav);
                let rows = gesture.rows();
                let set = strings::format(
                    key!("toast-set"),
                    &[
                        // Sentence case, "Set address on 1 channel".
                        &gesture
                            .column_labels()
                            .into_iter()
                            .map(|t| strings::in_sentence(&strings::render(t)))
                            .collect::<Vec<_>>()
                            .join(", "),
                        &rows.to_string(),
                        &rows_word(gesture.nav, rows),
                    ],
                );
                // A capital where a language puts the columns first ("Functietekst ingesteld op 2 klemmen.").
                let mut said = vec![strings::sentence_start(&set).into_owned()];
                said.extend(self.notice_sentences());
                said.extend(self.shared_pressure(&c.command));
                said.extend(looks.and_then(|before| self.wires_changed(&before, &potentials)));
                self.notify(said.join(" "), true);
            }
            Outcome::Failed { message } if gesture.kind == GestureKind::Edit => {
                if let Some(m) = self.mode_mut(gesture.nav) {
                    m.error = Some(strings::Kept::said(message.clone()));
                }
            }
            _ => {}
        }
        out
    }

    /// A sentence for each medium whose pressure `cmd` sets and that several supplies give: whose circuits it changed.
    pub(in crate::shell) fn shared_pressure(&self, cmd: &AnyCommand) -> Vec<String> {
        let edits = match (cmd.parse::<SetFields>(), cmd.parse::<SetManyFields>()) {
            (Ok(Some(one)), _) => vec![one],
            (_, Ok(Some(many))) => many.edits,
            _ => return Vec::new(),
        };
        let Some(session) = self.project_session() else {
            return Vec::new();
        };
        let set = edits
            .iter()
            .filter(|e| e.kind == KindName::Medium && e.path == "p_nom");
        set.flat_map(|e| &e.targets)
            .filter_map(|m| {
                let supplies = session.medium_supplies(m.as_uuid());
                (supplies.len() > 1).then(|| {
                    let medium = session.medium_text(m.as_uuid());
                    let medium = medium.map_or_else(String::new, |t| strings::render(&t));
                    strings::format(
                        key!("toast-medium-shared"),
                        &[&strings::and_list(&supplies), &medium],
                    )
                })
            })
            .collect()
    }
}

impl Frame {
    /// Ends the cell edit and the pattern dialog of navigator `kind`.
    fn close_edit(&mut self, kind: NavKind) {
        if let Some(m) = self.mode_mut(kind) {
            m.edit = None;
            m.error = None;
            m.pattern = None;
        }
    }
}

impl Whole {
    /// Apply on a table card: refused while a cell blocks; a fresh card commits; a stale one retargets its rows
    /// on the current table and shows a fresh card.
    pub(super) fn apply_table_card(&mut self, card: Card) -> Outcome {
        let CardOrigin::Table { gesture } = &card.origin else {
            return Outcome::refused(key!("reason-no-card"));
        };
        let blocking = gesture.blocking();
        if blocking > 0 {
            self.property_grid.card = Some(card);
            return Outcome::Failed {
                message: strings::format_count(crate::count_key!("error-table-blocking"), blocking),
            };
        }
        let Some(rev) = self.revision() else {
            return Outcome::Done;
        };
        if card.preview.base_rev == rev {
            if let Some(message) = card.preview.refusal_words() {
                return Outcome::Failed { message };
            }
            let Card {
                preview,
                edit,
                targets,
                origin,
                ..
            } = card;
            let CardOrigin::Table { gesture } = origin else {
                return Outcome::Done;
            };
            let c = Compiled {
                command: edit.command,
                targets,
                identifier: false,
            };
            return self.commit_gesture(preview, &c, &gesture.0);
        }
        let CardOrigin::Table { gesture } = card.origin else {
            return Outcome::Done;
        };
        let gesture = self.retarget(gesture.0);
        self.run_gesture(gesture, Some(key!("reason-rebuilt")))
    }
}

impl Frame {
    /// A gesture's cells on the current table (a stale card): each row by its key, its records again; a row that is
    /// gone is invalid ("no row").
    fn retarget(&self, mut gesture: Gesture) -> Gesture {
        let Some(view) = self.table_view(gesture.nav) else {
            return gesture;
        };
        for cell in &mut gesture.cells {
            let Some((kind, path)) = cell.route.clone() else {
                continue;
            };
            if kind == STRIP_ROUTE {
                // A strip-editor cell: its row and column again (a bridge's key may have changed).
                let col = view.table.columns.iter().position(|c| c.key == cell.column);
                let node = view.table.nodes.iter().find(|n| n.key == cell.row);
                match node
                    .zip(col)
                    .and_then(|(n, c)| strip_route(&view.table, n, c).map(|r| (n, r)))
                {
                    Some((n, route)) => {
                        cell.targets = strip_targets(&view.table, n, &route.1);
                        cell.route = Some(route);
                    }
                    None => {
                        cell.value = CellValue::Invalid(strings::keyed(key!("table-no-row"), Vec::new()));
                        cell.route = None;
                        cell.targets.clear();
                    }
                }
                continue;
            }
            match view.table.nodes.iter().find(|n| n.key == cell.row) {
                None => {
                    cell.value = CellValue::Invalid(strings::keyed(key!("table-no-row"), Vec::new()));
                    cell.route = None;
                    cell.targets.clear();
                    cell.define = None;
                }
                Some(node) => {
                    cell.targets = match view.table.columns.iter().position(|c| c.key == cell.column) {
                        Some(col) => self.cell_targets(&view.table, node, col, &kind, &path),
                        None => row_targets(node, &kind, &path),
                    };
                    // A potential defined meanwhile is set like any definition; one still without defines it.
                    cell.define = if cell.targets.is_empty() {
                        define_point(node, &kind)
                    } else {
                        None
                    };
                    if cell.targets.is_empty() && cell.define.is_none() {
                        cell.value = CellValue::Invalid(strings::keyed(key!("table-no-record"), Vec::new()));
                        cell.route = None;
                    }
                }
            }
        }
        gesture
    }

    /// Cells of `view` over `rows` (node indices) in column `col`, each with `text`.
    fn column_cells(&self, view: &TableView, rows: &[u32], col: usize, text: &str) -> Vec<GestureCell> {
        rows.iter().map(|i| self.text_cell(view, *i, col, text)).collect()
    }

    /// A gesture of navigator `kind`.
    fn gesture(kind: GestureKind, nav: NavKind, cells: Vec<GestureCell>) -> Gesture {
        Gesture {
            kind,
            nav,
            cells,
            ignored: Vec::new(),
        }
    }

    // -----------------------------------------------------------------------------------------------------------
    // The actions

    /// `navigator.table {kind, on?}`: switches a navigator between its tree (or flat list) and its table; without
    /// `on` it toggles.
    pub(crate) fn act_navigator_table(&mut self, p: &Map<String, Value>) -> Outcome {
        let kind = or_return!(self.open_kind(p));
        // The Messages pane's rows are read-only findings with their own
        // header, detail block and quick-fix card, so it has no table mode.
        if !kind.has_table() {
            return failed(key!("error-nav-no-table"), &[kind.word()]);
        }
        let now = self.generic(kind).is_some_and(|n| n.table_mode.is_some());
        let on = p.get("on").and_then(Value::as_bool).unwrap_or(!now);
        if kind == NavKind::Pages {
            if !on {
                self.pages_table = None;
            } else if self.pages_table.is_none() {
                let mut n = Navigator::new(NavKind::Pages);
                n.table_mode = Some(TableMode::opening(NavKind::Pages));
                self.pages_table = Some(n);
            }
            return Outcome::Done;
        }
        let Some(n) = self.generic_mut(kind) else {
            return failed(key!("error-nav-closed"), &[kind.word()]);
        };
        // A table of the bottom dock (the PLC grid) is always a table.
        if !on && !kind.bottom_table() {
            n.table_mode = None;
            n.scope = None;
        } else if n.table_mode.is_none() {
            n.table_mode = Some(TableMode::opening(kind));
        }
        Outcome::Done
    }

    /// `table.columns {kind, show?, hide?, order?}`: the column chooser. `show` adds each column after the shown column
    /// before it in the table's order (an offered column beside the one it goes with), `hide` removes them (the key
    /// column stays), `order` puts the listed columns first, in that order (showing them), the other shown ones after
    /// them.
    pub(crate) fn act_table_columns(&mut self, p: &Map<String, Value>) -> Outcome {
        let kind = or_return!(self.table_kind(p));
        let (show, hide, order) = match (
            list_param(p, "show"),
            list_param(p, "hide"),
            list_param(p, "order"),
        ) {
            (Ok(s), Ok(h), Ok(o)) => (s, h, o),
            (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => return e,
        };
        let Some(view) = self.table_view(kind) else {
            return Outcome::Done;
        };
        let keys: Vec<String> = view.table.columns.iter().map(|c| c.key.clone()).collect();
        let key_column = view
            .table
            .columns
            .iter()
            .find(|c| c.key_column)
            .map(|c| c.key.clone());
        let mut current: Vec<String> = view
            .shown
            .iter()
            .map(|i| view.table.columns[*i].key.clone())
            .filter(|k| Some(k) != key_column.as_ref())
            .collect();
        let check = |k: &String| -> Result<(), Outcome> {
            if keys.contains(k) {
                Ok(())
            } else {
                Err(failed(key!("error-nav-value"), &["column", k, &keys.join(", ")]))
            }
        };
        for k in show.iter().flatten() {
            if let Err(e) = check(k) {
                return e;
            }
            if Some(k) != key_column.as_ref() && !current.contains(k) {
                let n = keys.iter().position(|x| x == k).unwrap_or(keys.len());
                let at = (keys[..n].iter().rev())
                    .find_map(|x| current.iter().position(|c| c == x))
                    .map_or(0, |i| i + 1);
                current.insert(at, k.clone());
            }
        }
        for k in hide.iter().flatten() {
            if let Err(e) = check(k) {
                return e;
            }
            if Some(k) == key_column.as_ref() {
                return failed(key!("error-table-key-column"), &[k]);
            }
            current.retain(|c| c != k);
        }
        if let Some(order) = order {
            let mut next: Vec<String> = Vec::new();
            for k in &order {
                if let Err(e) = check(k) {
                    return e;
                }
                if Some(k) != key_column.as_ref() && !next.contains(k) {
                    next.push(k.clone());
                }
            }
            next.extend(current.into_iter().filter(|k| !order.contains(k)));
            current = next;
        }
        if let Some(m) = self.mode_mut(kind) {
            m.columns = Some(current);
        }
        Outcome::Done
    }

    /// Moves the cell cursor from the parameters `row`, `column`, `step` and `across`; the cell edit ends (reverted).
    fn move_cell(&mut self, kind: NavKind, p: &Map<String, Value>) -> Result<(), Outcome> {
        let row = self.nav_key_param(kind, p, "row")?;
        let column = string_param(p, "column")?.map(str::to_owned);
        let step = match p.get("step") {
            None => None,
            Some(v) => Some(
                v.as_i64()
                    .ok_or_else(|| failed(key!("error-bad-param"), &["step"]))?,
            ),
        };
        let across = match p.get("across") {
            None => None,
            Some(v) => Some(
                v.as_i64()
                    .ok_or_else(|| failed(key!("error-bad-param"), &["across"]))?,
            ),
        };
        let Some(view) = self.table_view(kind) else {
            return Ok(());
        };
        if let Some(k) = row {
            self.set_cursor(kind, &k);
        } else if let Some(s) = step
            && !view.rows.is_empty()
        {
            let here = i64::try_from(view.cursor_row.unwrap_or(0)).unwrap_or(0);
            let last = i64::try_from(view.rows.len() - 1).unwrap_or(0);
            let at = usize::try_from(here.saturating_add(s).clamp(0, last)).unwrap_or(0);
            let key = view.table.nodes[view.rows[at] as usize].key.clone();
            self.set_cursor(kind, &key);
        }
        let mut col = view.cursor_col;
        if let Some(c) = column {
            match view.shown.iter().find(|i| view.table.columns[**i].key == c) {
                Some(i) => col = Some(*i),
                None => {
                    let shown: Vec<&str> = view
                        .shown
                        .iter()
                        .map(|i| view.table.columns[*i].key.as_str())
                        .collect();
                    return Err(failed(
                        key!("error-nav-value"),
                        &["column", &c, &shown.join(", ")],
                    ));
                }
            }
        } else if let Some(a) = across
            && !view.shown.is_empty()
        {
            let here = col
                .and_then(|c| view.shown.iter().position(|i| *i == c))
                .and_then(|x| i64::try_from(x).ok())
                .unwrap_or(0);
            let last = i64::try_from(view.shown.len() - 1).unwrap_or(0);
            let at = usize::try_from(here.saturating_add(a).clamp(0, last)).unwrap_or(0);
            col = Some(view.shown[at]);
        }
        let key = col.map(|c| view.table.columns[c].key.clone());
        if let Some(m) = self.mode_mut(kind) {
            if key.is_some() {
                m.column = key;
            }
            m.edit = None;
            m.error = None;
        }
        Ok(())
    }

    /// `table.cell {kind?, row?, column?, step?, across?}`: moves the cell cursor (arrows, Tab, Home, End).
    pub(crate) fn act_table_cell(&mut self, p: &Map<String, Value>) -> Outcome {
        let kind = or_return!(self.table_kind(p));
        match self.move_cell(kind, p) {
            Ok(()) => Outcome::Done,
            Err(e) => e,
        }
    }
}

impl Whole {
    /// The refusal `out` of an edit of a cell of navigator `kind`, said once in the table's own line (the one a cell's
    /// parse error stands in), not as a banner over the window as well: each key typed on a cell that cannot be edited is
    /// refused again, and a banner each time said "read-only here" far from the cell. A script still gets `out`.
    fn refused_in_table(&mut self, kind: NavKind, out: Outcome) -> Outcome {
        if let Outcome::Failed { message } = &out
            && let Some(m) = self.mode_mut(kind)
        {
            m.error = Some(strings::Kept::said(message.clone()));
            self.said_at(Said::Table);
        }
        out
    }

    /// Starts editing the cursor cell of navigator `kind` with `buffer` (else the cell's text); a read-only cell
    /// refuses with its reason.
    fn begin_cell_edit(&mut self, kind: NavKind, buffer: Option<String>) -> Outcome {
        let Some(view) = self.table_view(kind) else {
            return Outcome::Done;
        };
        let (Some(r), Some(col)) = (view.cursor_row, view.cursor_col) else {
            return Outcome::refused(key!("reason-no-nav-row"));
        };
        let i = view.rows[r];
        // F2 on the Bridge cell over the marked rows of two or more terminals bridges them, each at the level its row
        // is (drawn or not, carrying `row_deck` into the selection); fewer rows say how a bridge is made, below.
        if kind == NavKind::Strips && view.table.columns[col].key == "bridge" {
            let rows: Vec<&NavNode> = view
                .acted
                .iter()
                .map(|i| &view.table.nodes[*i as usize])
                .filter(|n| row_terminal(&n.key).is_some())
                .collect();
            if rows.len() >= 2 {
                let mut decks: std::collections::BTreeMap<Uuid, std::collections::BTreeSet<u8>> =
                    std::collections::BTreeMap::new();
                let mut drawn: std::collections::BTreeSet<Uuid> = std::collections::BTreeSet::new();
                for n in &rows {
                    if let Some((terminal, level)) = row_deck(&n.key) {
                        decks.entry(terminal).or_default().insert(level);
                        if !n.drawables.is_empty() {
                            drawn.insert(terminal);
                        }
                    }
                }
                let mut items: Vec<ew_dl::EntityRef> = Vec::new();
                for n in &rows {
                    match n.drawables.first() {
                        Some(d) => items.push(ew_dl::EntityRef(d.record)),
                        None => {
                            for &u in &n.records {
                                if !drawn.contains(&u) {
                                    items.push(ew_dl::EntityRef(u));
                                }
                            }
                        }
                    }
                }
                self.tools
                    .selection
                    .apply_with_decks(&crate::tools::SelectionChange::Replace(items), decks);
                let generation = self.tools.selection.generation;
                if let Some(n) = self.generic_mut(NavKind::Strips) {
                    n.applied = Some(generation);
                }
                return self.act_strip_bridge();
            }
        }
        // A PLC channel's function text is typed as in the station view; one nothing is wired to says why.
        let channel_text = channel_text_cell(&view.table, &view.table.nodes[i as usize], col);
        if channel_text == Some(None) {
            return Outcome::Failed {
                message: strings::text(key!("rack-channel-no-device")).to_owned(),
            };
        }
        if channel_text.is_none()
            && let Err(reason) = self.cell_route(&view, i, col)
        {
            // Tips 2 and 3.
            self.tip_for_refused_cell(kind, &view.table, i, col);
            return self.refused_in_table(
                kind,
                failed(
                    key!("error-table-read-only"),
                    &[
                        &view.table.columns[col].label,
                        &super::tools::rejected_words(&reason),
                    ],
                ),
            );
        }
        let node = &view.table.nodes[i as usize];
        let edit = CellEdit {
            row: node.key.clone(),
            column: view.table.columns[col].key.clone(),
            typed: buffer.is_some(),
            buffer: buffer.unwrap_or_else(|| node.cells.get(col).cloned().unwrap_or_default()),
        };
        if let Some(m) = self.mode_mut(kind) {
            m.edit = Some(edit);
            m.error = None;
            m.pattern = None;
        }
        Outcome::Done
    }

    /// `table.edit {kind?, row?, column?}` (F2): edits the cursor cell (or the given one), the buffer starting with the
    /// cell's text.
    pub(crate) fn act_table_edit(&mut self, p: &Map<String, Value>) -> Outcome {
        let kind = or_return!(self.table_kind(p));
        if (p.contains_key("row") || p.contains_key("column"))
            && let Err(e) = self.move_cell(kind, p)
        {
            return e;
        }
        self.begin_cell_edit(kind, None)
    }

    /// `table.input {text}`: the whole buffer of the edited cell (typing a character starts editing the cursor cell
    /// with it), or the pattern dialog's pattern while that is open.
    pub(crate) fn act_table_input(&mut self, p: &Map<String, Value>) -> Outcome {
        let kind = or_return!(self.table_kind(p));
        let text = match string_param(p, "text") {
            Err(e) => return e,
            Ok(None) => return failed(key!("error-missing-param"), &["text"]),
            Ok(Some(t)) => t.to_owned(),
        };
        let Some(m) = self.mode_mut(kind) else {
            return Outcome::Done;
        };
        if m.pattern.is_some() {
            m.pattern = Some(text);
            m.error = None;
            return Outcome::Done;
        }
        if let Some(e) = &mut m.edit {
            e.buffer.clone_from(&text);
            e.typed = true;
            m.error = None;
        } else {
            let started = self.begin_cell_edit(kind, Some(text.clone()));
            if started != Outcome::Done {
                return started;
            }
        }
        // From here the shell holds it, as a text typed in the window (doc 16 §4.9.1, T1).
        if let Some((e, name)) = self.edited_cell(kind) {
            let field = Field::TableCell {
                kind,
                row: e.row,
                column: e.column,
            };
            self.hold_typed(field, &text, &name);
        }
        Outcome::Done
    }

    /// The cell of navigator `kind` being edited, and the name it is announced by without its place in the list: its
    /// column's heading and its text.
    fn edited_cell(&self, kind: NavKind) -> Option<(CellEdit, String)> {
        let nav = self.generic(kind)?;
        let edit = nav.table_mode.as_ref()?.edit.clone()?;
        let column = nav.table()?.columns.iter().find(|c| c.key == edit.column)?;
        let text = self.table_cell_text(kind, &edit.row, &edit.column);
        let name = if text.is_empty() {
            column.label.clone()
        } else {
            strings::format(key!("table-cell-name"), &[&column.label, &text])
        };
        Some((edit, name))
    }

    /// The text of the cell (`row`, `column`) of navigator `kind` as a person types it in its field; its edit opens where
    /// it was closed over a refused text.
    pub(super) fn cell_typed(&mut self, kind: NavKind, row: &str, column: &str, text: &str) {
        if let Some(m) = self.mode_mut(kind) {
            m.edit = Some(CellEdit {
                row: row.to_owned(),
                column: column.to_owned(),
                buffer: text.to_owned(),
                typed: true,
            });
            m.error = None;
        }
    }
}

impl Whole {
    /// `table.commit {row?, column?, text?, all?, down?, cancel?}` (Enter, Ctrl+Enter while editing): the buffer, or
    /// `text`, for the edited cell, or the one of `row` and `column`, which the text was typed for, whatever the cursor
    /// did since; or (`all`) for every marked row; with the pattern dialog open, the pattern fill; `cancel` closes the
    /// cell without it. With `down` (Enter) the cursor then stands in the same column of the next row shown, the one that
    /// followed before the commit; a refused text keeps the cell.
    pub(crate) fn act_table_commit(&mut self, p: &Map<String, Value>) -> Outcome {
        let kind = or_return!(self.table_kind(p));
        let Some(mode) = self.generic(kind).and_then(|n| n.table_mode.clone()) else {
            return Outcome::Done;
        };
        if flag(p, "cancel") {
            self.close_edit(kind);
            return Outcome::Done;
        }
        let text = or_return!(string_param(p, "text"));
        // The window gives the text of the cell that is left, also of one nobody typed in.
        let untouched = |row: &str, column: &str| {
            (mode.edit.as_ref()).is_some_and(|e| {
                !e.typed && e.row == row && e.column == column && text == Some(e.buffer.as_str())
            })
        };
        if let (Some(row), Some(column)) = (
            or_return!(string_param(p, "row")),
            or_return!(string_param(p, "column")),
        ) {
            if !untouched(row, column) {
                self.cell_typed(kind, row, column, text.unwrap_or_default());
            }
        } else if let Some(pattern) = mode.pattern {
            return self.pattern_fill(kind, &pattern);
        } else if let (Some(text), Some(e)) = (text, &mode.edit) {
            self.cell_typed(kind, &e.row, &e.column, text);
        }
        let Some(edit) = self.mode_mut(kind).and_then(|m| m.edit.clone()) else {
            return Outcome::refused(key!("reason-table-not-editing"));
        };
        let Some(view) = self.table_view(kind) else {
            return Outcome::Done;
        };
        let Some(col) = view.table.columns.iter().position(|c| c.key == edit.column) else {
            return Outcome::Done;
        };
        let Some(row) = view.table.nodes.iter().position(|n| n.key == edit.row) else {
            self.close_edit(kind);
            return failed(key!("props-gone"), &[]);
        };
        let row = u32::try_from(row).unwrap_or(u32::MAX);
        let all = flag(p, "all");
        // The row below as the rows stand now: a commit may sort the edited row elsewhere.
        let below = view
            .rows
            .iter()
            .position(|r| *r == row)
            .and_then(|at| view.rows.get(at + 1))
            .map(|r| view.table.nodes[*r as usize].key.clone())
            .filter(|_| flag(p, "down") && !all);
        // Nothing to write: nobody typed in the cell, or what it shows was typed, which only defines a potential
        // without a definition.
        let shown = view.table.nodes[row as usize].cells.get(col) == Some(&edit.buffer);
        if !all && (!edit.typed || (shown && !self.defines(&view, row, col))) {
            self.close_edit(kind);
            if let Some(key) = below {
                self.set_cursor(kind, &key);
            }
            return Outcome::Done;
        }
        // A parse error stays in the field.
        let first = self.text_cell(&view, row, col, &edit.buffer);
        if let CellValue::Invalid(message) = &first.value
            && first.route.is_none()
            && self.cell_route(&view, row, col).is_ok()
        {
            let message = super::tools::rejected_words(message);
            if let Some(m) = self.mode_mut(kind) {
                m.error = Some(strings::Kept::said(message.clone()));
            }
            return Outcome::Failed { message };
        }
        let rows = if all { view.acted.clone() } else { vec![row] };
        let cells = self.column_cells(&view, &rows, col, &edit.buffer);
        let out = self.run_gesture(Frame::gesture(GestureKind::Edit, kind, cells), None);
        if out == Outcome::Done
            && let Some(key) = below
        {
            self.set_cursor(kind, &key);
        }
        out
    }

    /// `table.set {kind, column, value, rows?, all?}`: sets a column's cells to a typed text: the listed rows, else the
    /// marked rows when any are marked, else the cursor row (`all` is the same); the column by its key or its
    /// header label.
    pub(crate) fn act_table_set(&mut self, p: &Map<String, Value>) -> Outcome {
        let kind = or_return!(self.table_kind(p));
        let column = match string_param(p, "column") {
            Err(e) => return e,
            Ok(None) => return failed(key!("error-missing-param"), &["column"]),
            Ok(Some(c)) => c.to_owned(),
        };
        let value = match string_param(p, "value") {
            Err(e) => return e,
            Ok(None) => return failed(key!("error-missing-param"), &["value"]),
            Ok(Some(v)) => v.to_owned(),
        };
        let listed = or_return!(list_param(p, "rows"));
        // A table not fetched yet has no row to set.
        let Some(view) = self.table_view(kind) else {
            return Outcome::refused(key!("reason-no-nav-row"));
        };
        // A column is named by its key or by its header label, which heads one column of a table.
        let columns = &view.table.columns;
        let labelled = || {
            let column = column.to_lowercase();
            columns.iter().position(|c| c.label.to_lowercase() == column)
        };
        let Some(col) = columns.iter().position(|c| c.key == column).or_else(labelled) else {
            let keys: Vec<&str> = view.table.columns.iter().map(|c| c.key.as_str()).collect();
            return failed(key!("error-nav-value"), &["column", &column, &keys.join(", ")]);
        };
        let rows: Vec<u32> = match listed {
            Some(keys) => {
                let mut out = Vec::new();
                for k in &keys {
                    // A printed label or `<strip>:<terminal>` names the row too.
                    let key = self.resolve_nav_key(kind, k).unwrap_or_else(|| k.clone());
                    match view
                        .rows
                        .iter()
                        .find(|i| view.table.nodes[**i as usize].key == key)
                    {
                        Some(i) => out.push(*i),
                        None => return failed(key!("error-nav-key"), &[k, kind.word()]),
                    }
                }
                out.sort_by_key(|i| view.number(*i));
                out.dedup();
                out
            }
            // Without `rows` the marked rows when any are marked, else the cursor row (`all` the same).
            None => view.acted.clone(),
        };
        if rows.is_empty() {
            return Outcome::refused(key!("reason-no-nav-row"));
        }
        let cells = self.column_cells(&view, &rows, col, &value);
        // Cells none of which takes the value change nothing: the set says why in the words typing into the first one
        // gives (its read-only reason, else its parse error), never "done" with a card that only shows it.
        if cells.iter().all(|c| matches!(c.value, CellValue::Invalid(_)))
            && let Some(CellValue::Invalid(message)) = cells.first().map(|c| &c.value)
        {
            return match self.cell_route(&view, rows[0], col) {
                Err(reason) => self.refused_in_table(
                    kind,
                    failed(
                        key!("error-table-read-only"),
                        &[
                            &view.table.columns[col].label,
                            &super::tools::rejected_words(&reason),
                        ],
                    ),
                ),
                Ok(_) => Outcome::Failed {
                    message: super::tools::rejected_words(message),
                },
            };
        }
        self.run_gesture(Frame::gesture(GestureKind::Edit, kind, cells), None)
    }

    /// `table.fill_down` (Ctrl+D): the first marked row's cell of the cursor column into every marked row.
    pub(crate) fn act_table_fill_down(&mut self, p: &Map<String, Value>) -> Outcome {
        let kind = or_return!(self.table_kind(p));
        let Some(view) = self.table_view(kind) else {
            return Outcome::Done;
        };
        let marked = self.generic(kind).map_or(0, |n| n.marked().len());
        let Some(col) = view.cursor_col else {
            return Outcome::Done;
        };
        if marked < 2 || view.acted.len() < 2 {
            return Outcome::refused(key!("reason-table-mark-fill"));
        }
        let text = view.table.nodes[view.acted[0] as usize]
            .cells
            .get(col)
            .cloned()
            .unwrap_or_default();
        let cells = self.column_cells(&view, &view.acted, col, &text);
        self.run_gesture(Frame::gesture(GestureKind::FillDown, kind, cells), None)
    }

    /// `table.pattern_fill {pattern?}` (Ctrl+Shift+D): without a pattern it opens the dialog; with one it fills the
    /// cursor column of the marked rows.
    pub(crate) fn act_table_pattern_fill(&mut self, p: &Map<String, Value>) -> Outcome {
        let kind = or_return!(self.table_kind(p));
        match string_param(p, "pattern") {
            Err(e) => e,
            Ok(Some(pattern)) => {
                let pattern = pattern.to_owned();
                self.pattern_fill(kind, &pattern)
            }
            Ok(None) => {
                if let Some(m) = self.mode_mut(kind) {
                    m.edit = None;
                    m.error = None;
                    m.pattern = Some(String::new());
                }
                Outcome::Done
            }
        }
    }

    /// The pattern fill of `pattern` over the marked rows (else the cursor row) in the cursor column.
    fn pattern_fill(&mut self, kind: NavKind, pattern: &str) -> Outcome {
        let template = Template::parse(pattern).and_then(|t| {
            let keys: Vec<&str> = self
                .generic(kind)
                .and_then(|n| n.table())
                .map(|t| t.columns.iter().map(|c| c.key.as_str()).collect())
                .unwrap_or_default();
            t.check_columns(&keys).map(|()| t)
        });
        let template = match template {
            Ok(t) => t,
            Err(e) => {
                let message = e.message();
                if let Some(m) = self.mode_mut(kind)
                    && m.pattern.is_some()
                {
                    m.error = Some(strings::Kept::said(message.clone()));
                }
                return Outcome::Failed { message };
            }
        };
        let (Some(view), Some(nav)) = (self.table_view(kind), self.generic(kind)) else {
            return Outcome::Done;
        };
        let Some(col) = view.cursor_col else {
            return Outcome::Done;
        };
        if view.acted.is_empty() {
            return Outcome::refused(key!("reason-no-nav-row"));
        }
        let texts = pattern_texts(nav, &template, None);
        let cells: Vec<GestureCell> = view
            .acted
            .iter()
            .zip(texts)
            .map(|(i, t)| match t {
                Ok(text) => self.text_cell(&view, *i, col, &text),
                Err(e) => self.cell(&view, *i, col, "", CellValue::Invalid(e.text())),
            })
            .collect();
        self.run_gesture(Frame::gesture(GestureKind::PatternFill, kind, cells), None)
    }

    /// `table.paste {text?}` (Ctrl+V): the tab-separated text (else the clipboard's) from the cursor cell. A
    /// first row naming at least half of the columns on show is a header and maps the columns by label (in any shipped
    /// language) or key; otherwise they map by position from the cursor column. A cell whose text equals the cell's own is unchanged and left out.
    pub(crate) fn act_table_paste(&mut self, p: &Map<String, Value>) -> Outcome {
        let kind = or_return!(self.table_kind(p));
        let text = match string_param(p, "text") {
            Err(e) => return e,
            Ok(Some(t)) => t.to_owned(),
            Ok(None) => match self.clip.text() {
                Some(t) => t.to_owned(),
                None => {
                    return Outcome::refused(key!("reason-clipboard-empty"));
                }
            },
        };
        let mut grid = match parse_tsv(&text) {
            Ok(g) => g,
            Err(e) => return Outcome::Failed { message: e.message() },
        };
        let Some(view) = self.table_view(kind) else {
            return Outcome::Done;
        };
        let fold = |s: &str| s.trim().to_lowercase();
        // A column's header in the window's language, in any shipped language (a copy made in en-GB, a
        // `table_export` file) by the column's heading, or as its key.
        let headings = ew_api::output::navigator_columns(view.table.kind);
        let labels: Vec<Vec<String>> = view
            .shown
            .iter()
            .map(|i| {
                let c = &view.table.columns[*i];
                let mut names = vec![fold(&c.label), fold(&c.key)];
                if let Some(h) = headings.iter().find(|h| h.key == c.key) {
                    names.extend(strings::shipped_renders(&h.label).iter().map(|t| fold(t)));
                }
                names
            })
            .collect();
        let first: Vec<String> = grid
            .first()
            .map(|r| r.iter().map(|c| fold(c)).collect())
            .unwrap_or_default();
        let matched = labels
            .iter()
            .filter(|names| names.iter().any(|n| first.contains(n)))
            .count();
        let header = matched > 0 && matched * 2 >= labels.len();
        let mut ignored = Vec::new();
        // Pasted column j → a column index on show, or `None` past the right edge.
        let map: Vec<Option<usize>> = if header {
            let names = grid.remove(0);
            let mut used: Vec<usize> = Vec::new();
            names
                .iter()
                .map(|n| {
                    let at = labels
                        .iter()
                        .position(|names| names.contains(&fold(n)))
                        .map(|k| view.shown[k])
                        .filter(|c| !used.contains(c));
                    match at {
                        Some(c) => used.push(c),
                        None => ignored.push(n.clone()),
                    }
                    at
                })
                .collect()
        } else {
            let start = view
                .cursor_col
                .and_then(|c| view.shown.iter().position(|i| *i == c))
                .unwrap_or(0);
            let width = grid.iter().map(Vec::len).max().unwrap_or(0);
            (0..width).map(|j| view.shown.get(start + j).copied()).collect()
        };
        let start = view.cursor_row.unwrap_or(0);
        let mut cells: Vec<GestureCell> = Vec::new();
        for (k, pasted) in grid.iter().enumerate() {
            let at = view.rows.get(start + k).copied();
            for (j, text) in pasted.iter().enumerate() {
                if header && map.get(j).copied().flatten().is_none() {
                    continue;
                }
                let col = map.get(j).copied().flatten();
                match (at, col) {
                    (Some(i), Some(c)) => {
                        if self.same_cell(&view, i, c, text) && !self.defines(&view, i, c) {
                            continue;
                        }
                        cells.push(self.text_cell(&view, i, c, text));
                    }
                    (at, col) => {
                        let reason = if at.is_none() {
                            key!("table-no-row")
                        } else {
                            key!("table-no-column")
                        };
                        cells.push(GestureCell {
                            row: at.map_or_else(String::new, |i| view.table.nodes[i as usize].key.clone()),
                            row_label: at
                                .map_or_else(String::new, |i| view.table.nodes[i as usize].label.clone()),
                            row_number: start + k + 1,
                            column: col.map_or_else(String::new, |c| view.table.columns[c].key.clone()),
                            column_label: col.map_or_else(
                                || ew_api::Text::bare(""),
                                |c| column_text(view.table.kind, &view.table.columns[c]),
                            ),
                            text: text.clone(),
                            route: None,
                            targets: Vec::new(),
                            value: CellValue::Invalid(strings::keyed(reason, Vec::new())),
                            conflict: None,
                            dropped: false,
                            define: None,
                            extra: Vec::new(),
                            define_clash: false,
                            define_unnamed: false,
                        });
                    }
                }
            }
        }
        if cells.is_empty() {
            // Nothing differs from the table: the paste writes nothing.
            return Outcome::Done;
        }
        let mut gesture = Frame::gesture(GestureKind::Paste, kind, cells);
        gesture.ignored = ignored;
        self.run_gesture(gesture, None)
    }
}

impl Frame {
    /// `table.copy` (Ctrl+C): the marked rows' cells on show (else the cursor row's) as tab-separated text with a
    /// header row of the column labels, onto the clipboard.
    pub(crate) fn act_table_copy(&mut self, p: &Map<String, Value>) -> Outcome {
        let kind = or_return!(self.table_kind(p));
        let Some(view) = self.table_view(kind) else {
            return Outcome::Done;
        };
        if view.acted.is_empty() {
            return Outcome::refused(key!("reason-no-nav-row"));
        }
        let mut grid: Vec<Vec<String>> = vec![
            view.shown
                .iter()
                .map(|i| view.table.columns[*i].label.clone())
                .collect(),
        ];
        for i in &view.acted {
            let node = &view.table.nodes[*i as usize];
            grid.push(
                view.shown
                    .iter()
                    .map(|c| node.cells.get(*c).cloned().unwrap_or_default())
                    .collect(),
            );
        }
        let to_system = self.mode == super::Mode::Gui;
        self.clip.set(write_tsv(&grid), None, 0, to_system);
        Outcome::Done
    }
}

impl Whole {
    /// `table.clear` (Delete): the cursor column of the marked rows (else the cursor row) cleared; in the Strips table
    /// with the cursor in its key column (Strip) or in no cell, their terminals deleted.
    pub(crate) fn act_table_clear(&mut self, p: &Map<String, Value>) -> Outcome {
        let kind = or_return!(self.table_kind(p));
        let Some(view) = self.table_view(kind) else {
            return Outcome::Done;
        };
        // Without a cell, or with the cursor in the Strips table's key column, the rows are chosen whole: Delete
        // deletes them.
        if kind == NavKind::Strips
            && !view.acted.is_empty()
            && view.cursor_col.is_none_or(|c| view.table.columns[c].key_column)
            && let Some(out) = self.delete_strip_rows()
        {
            return out;
        }
        let Some(col) = view.cursor_col else {
            return Outcome::Done;
        };
        if view.acted.is_empty() {
            return Outcome::refused(key!("reason-no-nav-row"));
        }
        // With the cursor in the Medium table's key column (Medium) Delete deletes the medium rows rather than trying
        // to empty a medium's name.
        if kind == NavKind::Media && view.table.columns[col].key_column {
            let mut params = Map::new();
            params.insert("kind".into(), Value::String(kind.word().to_owned()));
            return self.act_navigator_delete(&params);
        }
        let cells: Vec<GestureCell> = view
            .acted
            .iter()
            .map(|i| {
                let value = match self.cell_route(&view, *i, col) {
                    Err(reason) => CellValue::Invalid(reason),
                    Ok((k, path)) if k == STRIP_ROUTE => self.strip_cell_value(&view, *i, &path, ""),
                    Ok((k, path)) => match cleared(route_type(&k, &path).as_ref()) {
                        // A potential's cell empties as typing nothing in it does: a voltage takes its AC or DC with it. What
                        // typing nothing refuses, its name, cannot be cleared.
                        Some(_) if k == "potential_def" => {
                            let mut cell = self.text_cell(&view, *i, col, "");
                            if matches!(cell.value, CellValue::Invalid(_)) {
                                let why = strings::keyed(key!("table-not-clearable"), Vec::new());
                                cell.value = CellValue::Invalid(why);
                            }
                            return cell;
                        }
                        Some(v) => CellValue::Valid(v),
                        None => CellValue::Invalid(strings::keyed(key!("table-not-clearable"), Vec::new())),
                    },
                };
                self.cell(&view, *i, col, "", value)
            })
            .collect();
        self.run_gesture(Frame::gesture(GestureKind::Clear, kind, cells), None)
    }

    /// The Strips table's Delete of whole rows: one `edit.delete` of the terminals `terminals` with their symbols and
    /// the wires drawn to them, whose toast counts the wires as the page's Delete does.
    pub(super) fn delete_terminals(&mut self, terminals: &[Uuid]) -> Outcome {
        let session = &or_return!(crate::shell::gated(&self.project)).session;
        // The wires drawn on a page (a bridge is drawn on none) that end at the terminals.
        let mut wires: Vec<ew_dl::EntityRef> = Vec::new();
        {
            let q = session.query();
            let idx = q.idx();
            for t in terminals {
                let Ok(t) = t.to_string().parse() else { continue };
                for f in idx.functions_of_device(t) {
                    for (_, cs) in idx.connected_cps_of_function(f) {
                        for c in cs {
                            let drawn = q.connections().get(c).is_some_and(|c| c.page.is_some());
                            let w = ew_dl::EntityRef(c.as_uuid());
                            if drawn && !wires.contains(&w) {
                                wires.push(w);
                            }
                        }
                    }
                }
            }
        }
        let targets: Vec<TargetRef> = terminals
            .iter()
            .map(|t| TargetRef {
                kind: KindName::Device,
                id: Id::from_uuid(*t),
            })
            .chain(wires.iter().map(|w| TargetRef {
                kind: KindName::Connection,
                id: Id::from_uuid(w.0),
            }))
            .collect();
        let removed = {
            let q = session.query();
            let uses = (terminals.iter())
                .filter_map(|t| q.devices().get(Id::from_uuid(*t)))
                .flat_map(|d| d.parts.iter());
            crate::tools::RemovedTerminals {
                count: terminals.len(),
                words: session.terminals_in_words(terminals),
                parts: uses
                    .filter_map(|u| Some(q.parts().get(u.part.copy)?.item.part_number.to_string()))
                    .collect(),
                bridges: (session.bridges().into_iter())
                    .filter(|b| b.terminals.iter().any(|(t, ..)| terminals.contains(t)))
                    .map(|b| (b.words(), b.terminals.iter().map(|(t, l, _)| (*t, *l)).collect()))
                    .collect(),
            }
        };
        let cables = self.cables_of(wires.iter().map(|w| w.0));
        let out = self.commit_from_host(&DeleteSelection { targets });
        if out == Outcome::Done {
            self.tools.result_note = Some(crate::tools::ResultNote::Deleted {
                names: Vec::new(),
                wires: Vec::new(),
                others: wires,
                unplaced: Vec::new(),
                undrawn: Vec::new(),
                cables,
                removed: Some(removed),
            });
        }
        out
    }
}

impl Frame {
    /// The table card's gesture.
    fn table_card(&self) -> Option<&TableGesture> {
        match &self.property_grid.card()?.origin {
            CardOrigin::Table { gesture } => Some(gesture),
            _ => None,
        }
    }

    /// The table card's gesture, taken out of the card (`None`: no table card).
    fn take_table_card(&mut self) -> Option<Gesture> {
        self.table_card()?;
        match self.property_grid.card.take()?.origin {
            CardOrigin::Table { gesture } => Some(gesture.0),
            _ => None,
        }
    }
}

impl Whole {
    /// `table.resolve {cell, choice}`: picks reading `choice` (from 1) of the card's ambiguous cell `cell` (from 1)
    /// and rebuilds the command and its preview.
    pub(crate) fn act_table_resolve(&mut self, p: &Map<String, Value>) -> Outcome {
        let (cell, choice) = match (index_param(p, "cell"), index_param(p, "choice")) {
            (Ok(c), Ok(x)) => (c, x),
            (Err(e), _) | (_, Err(e)) => return e,
        };
        let Some(g) = self.table_card() else {
            return Outcome::refused(key!("reason-no-card"));
        };
        let value = match g.cells.get(cell - 1) {
            None => return failed(key!("error-bad-param"), &["cell"]),
            Some(c) if c.dropped => return failed(key!("error-bad-param"), &["cell"]),
            Some(c) => match &c.value {
                CellValue::Ambiguous(readings) => match readings.get(choice - 1) {
                    Some((_, v)) => v.clone(),
                    None => return failed(key!("error-bad-param"), &["choice"]),
                },
                _ => return failed(key!("error-table-not-ambiguous"), &[&cell.to_string()]),
            },
        };
        let Some(mut gesture) = self.take_table_card() else {
            return Outcome::Done;
        };
        gesture.cells[cell - 1].value = CellValue::Valid(value);
        self.run_gesture(gesture, Some(key!("reason-rebuilt")))
    }

    /// `table.drop {cell}`: removes the card's cell `cell` (from 1) from the gesture and rebuilds the command and its
    /// preview.
    pub(crate) fn act_table_drop(&mut self, p: &Map<String, Value>) -> Outcome {
        let cell = or_return!(index_param(p, "cell"));
        let Some(g) = self.table_card() else {
            return Outcome::refused(key!("reason-no-card"));
        };
        if !g.cells.get(cell - 1).is_some_and(|c| !c.dropped) {
            return failed(key!("error-bad-param"), &["cell"]);
        }
        let Some(mut gesture) = self.take_table_card() else {
            return Outcome::Done;
        };
        gesture.cells[cell - 1].dropped = true;
        self.run_gesture(gesture, Some(key!("reason-rebuilt")))
    }
}

impl Frame {
    /// The navigator pane's part of the Escape chain in table mode: the pattern dialog or the cell edit, then the table
    /// card. `None` when neither is open.
    pub(super) fn dismiss_table(&mut self, kind: NavKind) -> Option<Outcome> {
        if let Some(m) = self.mode_mut(kind)
            && (m.edit.is_some() || m.pattern.is_some() || m.error.is_some() || m.chooser.is_some())
        {
            m.edit = None;
            m.pattern = None;
            m.error = None;
            m.chooser = None;
            return Some(Outcome::Done);
        }
        self.take_table_card().map(|_| Outcome::Done)
    }

    /// The table card's gesture (the card in the navigator's pane), for the window and the describe text.
    pub fn table_gesture(&self) -> Option<&TableGesture> {
        self.table_card()
    }

    /// The first five texts of the open pattern dialog's pattern (the dialog's preview), or the pattern's error.
    pub fn pattern_preview(&self, kind: NavKind) -> Option<(String, Result<Vec<String>, String>)> {
        let n = self.generic(kind)?;
        let pattern = n.table_mode.as_ref()?.pattern.clone()?;
        let keys: Vec<&str> = n
            .table()
            .map(|t| t.columns.iter().map(|c| c.key.as_str()).collect())
            .unwrap_or_default();
        let values = Template::parse(&pattern)
            .and_then(|t| t.check_columns(&keys).map(|()| t))
            .map_err(|e| e.message())
            .map(|t| {
                pattern_texts(n, &t, Some(5))
                    .into_iter()
                    .map(|r| r.unwrap_or_else(|e| e.message().to_owned()))
                    .collect()
            });
        Some((pattern, values))
    }

    /// The text of cell (`row`, `column`) of navigator `kind`'s table.
    pub fn table_cell_text(&self, kind: NavKind, row: &str, column: &str) -> String {
        let Some(table) = self.generic(kind).and_then(|n| n.table()) else {
            return String::new();
        };
        table
            .nodes
            .iter()
            .position(|n| n.key == row)
            .map(|i| cell_text(table, u32::try_from(i).unwrap_or(u32::MAX), column))
            .unwrap_or_default()
    }
}

/// A wire end's marker typed in a cell or a Properties row (doc 13 §5.1): `{"text": …}`, `"none"` for `—` (no marker),
/// `null` for an empty text (the marking's own).
pub(crate) fn marker_value(text: &str) -> Value {
    match text.trim() {
        "" => Value::Null,
        "—" | "-" => Value::String("none".to_owned()),
        t => serde_json::json!({ "text": t }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A table cell's reason made of a command's error, whatever its reason, is a text of keys worded where the card is
    /// drawn, by the one path a toast words the error by: kept in English, it reads in Dutch after the switch, as the
    /// error words itself then.
    #[test]
    fn a_cells_command_error_is_worded_where_the_card_is_drawn() {
        let errors = [
            ew_api::CmdError::NeedsPreview {
                command: "part.assign".into(),
            },
            ew_api::CmdError::History {
                reason: "nothing to undo".into(),
                block: ew_api::HistoryBlock::NothingToUndo,
            },
            ew_api::CmdError::History {
                reason: "a checkpoint".into(),
                block: ew_api::HistoryBlock::Checkpoint {
                    label: "revision.release".into(),
                },
            },
            ew_api::CmdError::invalid_params(
                "ip.arrange",
                "/ips/2",
                strings::keyed(key!("props-gone"), Vec::new()),
            ),
        ];
        let kept: Vec<ew_api::Text> = errors.iter().map(error_text).collect();
        let words = |t: &ew_api::Text| crate::shell::tools::rejected_words(t);
        let english: Vec<String> = kept.iter().map(words).collect();
        assert!(strings::set_locale("nl"));
        let dutch: Vec<String> = kept.iter().map(words).collect();
        let toasts: Vec<String> = errors
            .iter()
            .map(|e| crate::shell::tools::command_error_message(e, &Value::Null))
            .collect();
        assert!(strings::set_locale("en"));
        assert_eq!(dutch, toasts, "worded as the toast words the error now");
        for (en, nl) in english.iter().zip(&dutch) {
            assert_ne!(en, nl, "a reason a cell kept in English");
        }
    }
}
