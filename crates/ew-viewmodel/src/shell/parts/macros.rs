// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The host duties of the Macros and Libraries navigators, Save as macro… and Make variable.
//!
//! **Insert.** Enter on a macro row of the Macros navigator (or Draw ▸ Insert macro… with one under the cursor, or a
//! drop of the row) arms the macro tool ([`crate::tools::MacroTool`]); its click asks for the host step `macro.place`,
//! which composes `macro.insert` (`Session::insert_macro`, with the instance ID the session mints from the project,
//! `Session::next_macro_instance`), lists its conflicts (`Session::macro_conflicts`) and opens the `macro` card in
//! the Preview tab. `macros.value_set` previews the card again with a value set. Apply commits one transaction
//! (`Whole::commit`; headless one command-log line). A card whose preview
//! a prevent rule refused still lists its conflicts, and Apply fails with the rule's text.
//!
//! **Update.** `libraries.update` previews `library.update` of the marked copies of the Libraries navigator (else the
//! copy under the cursor, else every copy with an update) and opens the bulk card (`Session::update_from_library`).
//!
//! **Save as macro… and Make variable.** A library write is a front-end operation: no command, no
//! command log, and headless (a script, `--record`, MCP) `macros.save` refuses (`reason-library-write-window`, as the
//! purge refuses). In the window the dialog is the confirmation (not undoable); a read-only library refuses before
//! anything is written. `props.make_variable` remembers the focused property row as a variable of the next save.

use super::State;
use crate::shell::parts::dialogs::PartsCardOrigin;
use std::collections::BTreeMap;
use std::sync::Arc;

use ew_api::output::{LibraryCopyDetail, MacroDetail, MacroThumbnail, NavRole, NavTable, PageRow, Uuid};
use ew_api::{AnyCommand, InsertAt, MacroScope, MacroSpec, MacroValues, Submit};
use ew_units::{Nm, Orient2, Pt2};
use serde_json::{Map, Value, json};

use crate::canvas::PageId;
use crate::key;
use crate::navigators::{NavKind, TableRef};
use crate::properties::{Card, MacroField, MacroInsert, PendingEdit};
use crate::shell::CardOrigin;
use crate::shell::Frame;
use crate::shell::forms::{FormDialog, FormField, FormRow, FormTable};
use crate::shell::navigation::bump;
use crate::shell::said::Banner;
use crate::shell::tools::Kept;
use crate::shell::whole::Area;
use crate::shell::{Dialog, Mode, Outcome, failed, string_param};
use crate::strings;
use crate::strings::Key;
use crate::tools::{MacroTool, PreviewRefusal, PreviewState};

/// The action of Save as macro… (its dialog dispatches it).
const SAVE: &str = "macros.save";

/// A variable Make variable remembered for the next Save as macro… (doc 07 §2.7 `VarDef` with one binding).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MacroVariable {
    /// The variable's name.
    pub name: String,
    /// The record the binding names (a record of the selection; the fragment keeps the source IDs).
    pub record: Uuid,
    /// The field path `<kind>.<path>`.
    pub field: String,
    /// The variable type's word (`text`, `process_tag`, …).
    pub ty: &'static str,
}

/// A macro's thumbnail, shared.
type Thumbnail = Arc<MacroThumbnail>;

/// The shell's macro state: the detail of the Macros navigator's cursor row, the variables of the next save.
#[derive(Default, Debug)]
pub(super) struct MacroState {
    /// The cursor row's key, its detail (`None`: no macro row) and its thumbnail (`None`: none drawn).
    detail: Option<(String, Option<Arc<MacroDetail>>, Option<Thumbnail>)>,
    /// The variables Make variable remembered.
    variables: Vec<MacroVariable>,
    /// The Libraries navigator's cursor row key, the table it was read from (its identity, never a bare address: a
    /// new table after a change reads it again) and the copy's detail (`None`: no copy row).
    copy_detail: Option<(String, Option<TableRef>, Option<Arc<LibraryCopyDetail>>)>,
}

/// The word of a variable type a property row's field takes (`Session::save_macro` checks the binding).
fn var_type(path: &str, ty: &ew_api::output::FieldType) -> &'static str {
    use ew_api::output::FieldType;
    match path {
        "process_tag" => "process_tag",
        "tag.counter" => "tag_counter",
        "state" => "state",
        // A representation's text slots, which a value set may move or reset.
        "text_slots" => "text_slots",
        _ => match ty.inner() {
            FieldType::Bool => "bool",
            FieldType::Ident => "ident",
            FieldType::Int { .. } | FieldType::Dec3 | FieldType::Quantity | FieldType::Nm => "number",
            _ => "text",
        },
    }
}

/// A typed text as the JSON value `macro.insert` coerces for a variable of type `ty`: `bool`
/// `true`/`yes` and `false`/`no` (any case) a boolean; `tag_counter` and `channel_binding` digits an integer; `number`
/// a decimal text read by the project's decimal mark (`comma`); `part` a copy ID `{"copy": <ID>}`; anything else the
/// text. A text that does not read as its type stays a text, which the command then refuses in words. A number that
/// reads two ways is refused with [`ew_api::output::two_readings`].
fn literal_value(ty: &str, text: &str, comma: bool) -> Result<Value, ew_api::Text> {
    let text = text.trim();
    Ok(match ty {
        "bool" => match text.to_lowercase().as_str() {
            "true" | "yes" => Value::Bool(true),
            "false" | "no" => Value::Bool(false),
            _ => Value::from(text),
        },
        "tag_counter" | "channel_binding" => text
            .parse::<u64>()
            .map_or_else(|_| Value::from(text), Value::from),
        "number" => match ew_units::Dec3::parse_lenient(text) {
            Ok(d) => {
                if let Some(why) = ew_api::output::two_readings(text, comma) {
                    return Err(why);
                }
                Value::from(d.to_string())
            }
            Err(_) => Value::from(text),
        },
        "part" if text.parse::<Uuid>().is_ok() => json!({ "copy": text }),
        "text_slots" => slots_value(text, comma)?.unwrap_or_else(|| Value::from(text)),
        _ => Value::from(text),
    })
}

/// A text-slots value typed in words, in the UI language: `as the symbol` is the empty list (every slot as
/// the symbol draws it), else one clause per slot, `;` between them: `slot 2: at 10; -5.5 mm, turned 90°, hidden`, each
/// part optional and in any order. The two coordinates are separated by `;` (or, as written before, `, `), and each
/// number is checked against the project's decimal mark (`comma`) with [`ew_api::output::two_readings`]. `Ok(None)` for
/// a text that does not read so; `Err` for a number that reads two ways.
fn slots_value(text: &str, comma: bool) -> Result<Option<Value>, ew_api::Text> {
    let word = |k: Key<'_>| strings::text(k).to_lowercase();
    let text = text.to_lowercase().replace('\u{2212}', "-");
    if text == word(key!("macro-slots-default")) {
        return Ok(Some(Value::Array(Vec::new())));
    }
    // A `;` that a slot word does not follow separates the coordinates: its text belongs to the clause before.
    let slot_word = word(key!("macro-slots-slot"));
    let mut clauses: Vec<String> = Vec::new();
    for (i, piece) in text.split(';').enumerate() {
        match clauses.last_mut() {
            Some(last) if i > 0 && !piece.trim_start().starts_with(&slot_word) => {
                last.push(' ');
                last.push_str(piece);
            }
            _ => clauses.push(piece.to_owned()),
        }
    }
    let mut slots = Vec::new();
    for clause in clauses {
        // A comma between two digits is a decimal comma; any other separates parts.
        let chars: Vec<char> = clause.chars().collect();
        let clause: String = chars
            .iter()
            .enumerate()
            .map(|(i, &c)| {
                let decimal = c == ','
                    && i > 0
                    && chars[i - 1].is_ascii_digit()
                    && chars.get(i + 1).is_some_and(char::is_ascii_digit);
                if (c == ',' && !decimal) || c == ':' || c == '°' {
                    ' '
                } else {
                    c
                }
            })
            .collect();
        let mut tokens = clause.split_whitespace().filter(|t| *t != "mm");
        let Some(head) = tokens.next() else {
            return Ok(None);
        };
        if head != word(key!("macro-slots-slot")) {
            return Ok(None);
        }
        let Some(num) = tokens.next() else {
            return Ok(None);
        };
        let Ok(n) = num.parse::<u16>().map(|n| (n >= 1).then_some(n)) else {
            return Ok(None);
        };
        let Some(n) = n else {
            return Ok(None);
        };
        let mut slot = Map::new();
        slot.insert("slot".to_owned(), json!(n - 1));
        while let Some(t) = tokens.next() {
            if t == word(key!("macro-slots-at")) {
                let (Some(xt), Some(yt)) = (tokens.next(), tokens.next()) else {
                    return Ok(None);
                };
                let (Some(x), Some(y)) = (ew_api::output::parse_mm(xt), ew_api::output::parse_mm(yt)) else {
                    return Ok(None);
                };
                for tok in [xt, yt] {
                    if let Some(why) = ew_api::output::two_readings(tok, comma) {
                        return Err(why);
                    }
                }
                let (Ok(x), Ok(y)) = (i64::try_from(x), i64::try_from(y)) else {
                    return Ok(None);
                };
                slot.insert("pos".to_owned(), json!([x, y]));
            } else if t == word(key!("macro-slots-turned")) {
                let Some(at) = tokens.next() else {
                    return Ok(None);
                };
                // Degrees to millidegrees, through the millimetre reading's six fraction digits.
                let Some(micro) = ew_api::output::parse_mm(at) else {
                    return Ok(None);
                };
                if let Some(why) = ew_api::output::two_readings(at, comma) {
                    return Err(why);
                }
                if micro % 1000 != 0 {
                    return Ok(None);
                }
                let Ok(angle) = i32::try_from(micro / 1000) else {
                    return Ok(None);
                };
                slot.insert("angle".to_owned(), json!(angle));
            } else if t == word(key!("macro-slots-hidden")) {
                slot.insert("visible".to_owned(), Value::Bool(false));
            } else if t == word(key!("macro-slots-shown")) {
                slot.insert("visible".to_owned(), Value::Bool(true));
            } else {
                return Ok(None);
            }
        }
        slots.push(Value::Object(slot));
    }
    Ok(Some(Value::Array(slots)))
}

/// A text-slots value in words, as [`slots_value`] reads them back, its numbers with the project's decimal
/// separator (`comma`) and its two coordinates separated by `; ` in every language; `None` for a list that is not one of
/// slot overrides. The words of a slot are keyed texts, worded where the value is drawn, its numbers as they are.
fn slots_arg(items: &[Value], comma: bool) -> Option<ew_api::TextArg> {
    use ew_api::TextArg;
    let word = |key: strings::Key<'static>| TextArg::Text(strings::keyed(key, Vec::new()));
    let then = |key: strings::Key<'static>, rest: String| strings::joined(vec![word(key), rest.into()], "");
    if items.is_empty() {
        return Some(word(key!("macro-slots-default")));
    }
    let mut clauses = Vec::new();
    for item in items {
        let slot = item.get("slot")?.as_u64()?;
        let mut parts = Vec::new();
        if let Some(pos) = item.get("pos") {
            let x = pos.get(0)?.as_i64()?;
            let y = pos.get(1)?.as_i64()?;
            parts.push(then(
                key!("macro-slots-at"),
                format!(
                    " {}; {} mm",
                    strings::mm(i128::from(x), strings::LengthOf::Project(comma)),
                    strings::mm(i128::from(y), strings::LengthOf::Project(comma))
                ),
            ));
        }
        if let Some(angle) = item.get("angle") {
            parts.push(then(
                key!("macro-slots-turned"),
                format!(
                    " {}°",
                    ew_api::output::mm_words(i128::from(angle.as_i64()?) * 1000, comma)
                ),
            ));
        }
        match item.get("visible").and_then(Value::as_bool) {
            Some(true) => parts.push(word(key!("macro-slots-shown"))),
            Some(false) => parts.push(word(key!("macro-slots-hidden"))),
            None => {}
        }
        let slot = then(key!("macro-slots-slot"), format!(" {}", slot + 1));
        clauses.push(if parts.is_empty() {
            slot
        } else {
            strings::joined(vec![slot, ": ".into(), strings::joined(parts, ", ")], "")
        });
    }
    Some(strings::joined(clauses, "; "))
}

/// A variable's value as the card and the value-set table show it: a text as it is, a part by its copy ID, a list of
/// text slots in words with the project's decimal separator (`comma`), any other value as its JSON text.
fn value_text(v: &Value, comma: bool) -> String {
    strings::render(&value_words(v, comma))
}

/// [`value_text`] by key, which a card keeps and words where it is drawn.
fn value_words(v: &Value, comma: bool) -> ew_api::Text {
    ew_api::Text::bare(match v {
        Value::Array(items) => slots_arg(items, comma).unwrap_or_else(|| v.to_string().into()),
        Value::String(s) => s.clone().into(),
        Value::Object(o) => match o.get("copy") {
            Some(Value::String(c)) => c.clone().into(),
            _ => v.to_string().into(),
        },
        other => other.to_string().into(),
    })
}

/// The typed values of a macro card's fields by variable name (blank fields left out).
fn literals(m: &MacroInsert) -> BTreeMap<String, String> {
    m.fields
        .iter()
        .filter(|f| !f.value.trim().is_empty())
        .map(|f| (f.name.clone(), f.value.clone()))
        .collect()
}

/// One value set of the `value_sets` parameter: its name and its values by variable name.
type ValueSetParam = (String, Map<String, Value>);

/// The `value_sets` parameter of `macros.save`: an array of `{"name": <text>, "values": {<variable>:
/// <value>}}`, `None` when absent.
fn value_sets_param(p: &Map<String, Value>) -> Result<Option<Vec<ValueSetParam>>, Outcome> {
    let bad = || failed(key!("error-bad-param"), &["value_sets"]);
    match p.get("value_sets") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Array(rows)) => rows
            .iter()
            .map(|r| {
                let name = r.get("name").and_then(Value::as_str).ok_or_else(bad)?;
                let values = match r.get("values") {
                    None | Some(Value::Null) => Map::new(),
                    Some(Value::Object(o)) => o.clone(),
                    Some(_) => return Err(bad()),
                };
                Ok((name.to_owned(), values))
            })
            .collect::<Result<Vec<_>, _>>()
            .map(Some),
        Some(_) => Err(bad()),
    }
}

/// A refused save in words: a value set's refusal names the set and, for a cell, the variable; any other
/// refusal by its reason, never by its place in the parameters. `sets` are the value sets' names in the order saved.
fn save_error(e: &ew_api::MacroError, sets: &[String]) -> Outcome {
    use ew_api::MacroError as E;
    if let E::Spec { at, message } = e
        && let Some(rest) = at.strip_prefix("value_sets/")
    {
        let (index, variable) = match rest.split_once('/') {
            Some((i, v)) => (i, Some(v)),
            None => (rest, None),
        };
        if let Some(set) = index.parse::<usize>().ok().and_then(|i| sets.get(i)) {
            let message = strings::render(message);
            let message = match variable {
                Some(v) => strings::format(key!("error-value-set-cell"), &[set, v, &message]),
                None => strings::format(key!("error-value-set"), &[set, &message]),
            };
            return Outcome::Failed { message };
        }
    }
    let why = match e {
        E::Copy(e) => strings::text(crate::clipboard::copy_refusal(*e)).to_owned(),
        E::Pages(t) | E::Spec { message: t, .. } => strings::render(t),
        E::Library(e) => strings::render(&crate::shell::symbol_document::library_error(e)),
    };
    failed(key!("error-macro-save"), &[&why])
}

/// A macro key from a name: lower case, letters and digits of any script kept, every run of other characters one `-`
/// (`PSU 24 V` → `psu-24-v`, `Übersicht` → `übersicht`). The name is NFC-normalised first, so a name typed with
/// combining marks (NFD) gives the same key as its composed form (an `Ident` is NFC).
fn key_of(name: &str) -> String {
    let name = ew_api::to_nfc(name);
    let mut out = String::new();
    for c in name.chars() {
        if c.is_alphanumeric() {
            out.extend(c.to_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_end_matches('-').to_owned()
}

impl Area<State> {
    /// Whether the project writes a decimal comma: the one rule of a length's mark ([`strings::LengthOf`]).
    fn decimal_comma(&self) -> bool {
        strings::LengthOf::project(self.project.as_ref().map(|p| &p.session)).comma()
    }

    // -----------------------------------------------------------------------------------------------------------
    // The Macros navigator's detail

    /// The detail of the macro under the Macros navigator's cursor (name, description, "No preview", devices,
    /// variables); `None` when the cursor is on no macro row or the navigator is closed.
    pub fn macro_detail(&self) -> Option<&MacroDetail> {
        self.state()
            .macros
            .detail
            .as_ref()
            .and_then(|(_, d, _)| d.as_deref())
    }

    /// The thumbnail of the macro under the Macros navigator's cursor (the macro drawn on a blank page of
    /// a throwaway copy, `Session::macro_thumbnail`); `None` when there is none, and the detail then says "No
    /// preview".
    pub fn macro_thumbnail(&self) -> Option<&MacroThumbnail> {
        self.state()
            .macros
            .detail
            .as_ref()
            .and_then(|(_, _, t)| t.as_deref())
    }

    /// The detail of the library copy under the Libraries navigator's cursor (name, kind, key, library,
    /// version, state, as the Macros navigator's detail shows a macro); `None` when the cursor is on no copy row or
    /// the navigator is closed.
    pub fn library_copy_detail(&self) -> Option<&LibraryCopyDetail> {
        self.state()
            .macros
            .copy_detail
            .as_ref()
            .and_then(|(_, _, d)| d.as_deref())
    }

    /// The whole extent of the window macro of row `key` about its insertion point (`MacroThumbnail::extent`): the
    /// cursor row's thumbnail's, else that of one drawn for it; `None` without one.
    fn macro_extent(&self, key: &str) -> Option<[i64; 4]> {
        if let Some((k, _, t)) = &self.state().macros.detail
            && k == key
        {
            return t.as_ref().and_then(|t| t.extent);
        }
        let session = &self.project.as_ref()?.session;
        session.macro_thumbnail(key)?.extent
    }

    /// The variables Make variable remembered for the next Save as macro….
    pub fn macro_variables(&self) -> &[MacroVariable] {
        &self.state().macros.variables
    }

    /// The detail follows the Macros navigator's cursor (end of every dispatch): one `Session::macro_detail` per new
    /// cursor row.
    pub(in crate::shell) fn sync_macros(&mut self) {
        let key = self
            .navs
            .contains_key(&NavKind::Macros)
            .then(|| self.nav_cursor(NavKind::Macros))
            .flatten();
        let Some(key) = key else {
            self.state_mut().macros.detail = None;
            return;
        };
        if self
            .state()
            .macros
            .detail
            .as_ref()
            .is_some_and(|(k, ..)| *k == key)
        {
            return;
        }
        let session = self.project.as_ref().map(|p| &p.session);
        let detail = session.and_then(|s| s.macro_detail(&key)).map(Arc::new);
        let thumbnail = session
            .filter(|_| detail.is_some())
            .and_then(|s| s.macro_thumbnail(&key))
            .map(Arc::new);
        self.state_mut().macros.detail = Some((key, detail, thumbnail));
    }

    /// The copy detail follows the Libraries navigator's cursor and table (end of every dispatch): one
    /// `Session::library_copy_detail` per new cursor row or new table.
    pub(in crate::shell) fn sync_library_copy(&mut self) {
        let key = self
            .navs
            .contains_key(&NavKind::Libraries)
            .then(|| self.nav_cursor(NavKind::Libraries))
            .flatten();
        let Some(key) = key else {
            self.state_mut().macros.copy_detail = None;
            return;
        };
        let table = self
            .generic(NavKind::Libraries)
            .and_then(|n| n.table())
            .map(TableRef::of);
        if self
            .state()
            .macros
            .copy_detail
            .as_ref()
            .is_some_and(|(k, t, _)| *k == key && *t == table)
        {
            return;
        }
        let detail = self
            .project
            .as_ref()
            .and_then(|p| p.session.library_copy_detail(&key))
            .map(Arc::new);
        self.state_mut().macros.copy_detail = Some((key, table, detail));
    }

    /// Drops what reads the libraries (after a library write): the tables of the Macros and Libraries navigators and
    /// the detail; the next sync fetches them again.
    pub(super) fn libraries_changed(&mut self) {
        self.tools.catalogue = None;
        self.tools.shapes = None;
        for k in [NavKind::Macros, NavKind::Libraries] {
            if let Some(n) = self.navs.get_mut(&k) {
                n.table = None;
            }
        }
        self.state_mut().macros.detail = None;
        self.state_mut().macros.copy_detail = None;
        self.forget_drawn_parts();
    }

    /// The page UUID of the focused tab, `None` without a drawn page.
    fn macro_page(&self) -> Option<Uuid> {
        match self.current_page()? {
            PageId(ew_dl::Destination::Page(p)) => Some(p),
            _ => None,
        }
    }

    // -----------------------------------------------------------------------------------------------------------
    // Insert

    /// `macros.insert {key?}` (Draw ▸ Insert macro…): arms the macro tool with the macro of row `key`, else of the
    /// Macros navigator's cursor row; without either shows the Macros navigator.
    pub(crate) fn act_macros_insert(&mut self, p: &Map<String, Value>) -> Outcome {
        let key = match string_param(p, "key") {
            Err(e) => return e,
            Ok(Some(k)) if !k.trim().is_empty() => Some(k.trim().to_owned()),
            Ok(_) => self
                .nav_cursor(NavKind::Macros)
                .filter(|k| self.macro_row(k).is_some()),
        };
        match key {
            Some(k) => self.arm_macro(&k),
            None => {
                let mut q = Map::new();
                q.insert("kind".into(), Value::from(NavKind::Macros.word()));
                self.act_navigator_show(&q)
            }
        }
    }

    /// The node of a macro row of the Macros navigator.
    fn macro_row(&self, key: &str) -> Option<&ew_api::output::NavNode> {
        self.generic(NavKind::Macros)
            .and_then(|n| n.node_of(key))
            .map(|(_, n)| n)
            .filter(|n| n.role == NavRole::Macro)
    }

    /// Arms the macro tool with the macro of row `key` (Enter on the row, Insert macro…).
    pub(in crate::shell) fn arm_macro(&mut self, key: &str) -> Outcome {
        if self.macro_page().is_none() {
            return Outcome::refused(key!("reason-no-page"));
        }
        let Some(detail) = self.project.as_ref().and_then(|p| p.session.macro_detail(key)) else {
            return failed(key!("error-nav-key"), &[key, NavKind::Macros.word()]);
        };
        if detail.reference.is_none() {
            return Outcome::refused(key!("reason-macro-not-installed"));
        }
        if self.navs.contains_key(&NavKind::Macros) {
            self.set_cursor(NavKind::Macros, key);
        }
        let extent = self.macro_extent(key);
        self.activate_tool(Box::new(MacroTool::new(
            key.to_owned(),
            detail.name.clone(),
            extent,
        )));
        Outcome::Done
    }

    /// `macros.place {key, x_mm, y_mm, value_set?}` (a macro row dropped on the canvas; the macro tool's click): the
    /// macro's card at the grid point nearest the sheet point.
    pub(crate) fn act_macros_place(&mut self, p: &Map<String, Value>) -> Outcome {
        let key = match string_param(p, "key") {
            Ok(Some(k)) if !k.trim().is_empty() => k.trim().to_owned(),
            Ok(_) => return failed(key!("error-missing-param"), &["key"]),
            Err(e) => return e,
        };
        let at = match crate::shell::canvas_actions::point_mm(p) {
            Ok(Some(at)) => at,
            Ok(None) => return failed(key!("error-missing-param"), &["x_mm"]),
            Err(e) => return e,
        };
        let value_set = match string_param(p, "value_set") {
            Ok(v) => v.filter(|v| !v.is_empty()).map(str::to_owned),
            Err(e) => return e,
        };
        let g = or_return!(self.group_param(p));
        if let Some(a) = &mut self.area {
            a.focused = g;
        }
        let Some(c) = self.canvas() else {
            return Outcome::refused(key!("reason-no-page"));
        };
        let snapped = c.page().snapper.snap_grid(at).page_nm;
        // Inside the drawing area with the macro's whole extent, as the macro tool puts it (doc 06 window edges, item 2).
        let extent = self.macro_extent(&key);
        let fitted = extent.map_or(Ok(snapped), |g| {
            crate::tools::area::fit_on_page(c.page(), snapped, &[(g[0], g[1]), (g[2], g[3])])
        });
        let page_nm = match fitted {
            Ok(p) => p,
            Err(refused) => return self.apply_tool_step(refused),
        };
        let Some(page) = self.macro_page() else {
            return Outcome::refused(key!("reason-no-page"));
        };
        self.open_macro_card(&key, page, page_nm, value_set, BTreeMap::new())
    }

    /// The macro tool's click ([`crate::tools::HostStep::MacroPlace`] of row `key` at `at`, page nm): the card (the
    /// tool then gives way to Select, `MacroTool::gives_way_after_step`).
    pub(in crate::shell) fn macro_place_from_tool(&mut self, key: &str, at: (i64, i64)) -> Outcome {
        let Some(page) = self.macro_page() else {
            return Outcome::refused(key!("reason-no-page"));
        };
        self.open_macro_card(key, page, at, None, BTreeMap::new())
    }

    /// Composes `macro.insert` of the macro of row `key` at `at` (page nm) on `page` with `value_set` and the typed
    /// values `typed` (by variable name; literals win over the value set and the defaults), lists its
    /// conflicts and shows the `macro` card. A refused composition opens no card; a refused preview opens it with its
    /// conflicts, and a typed value the command does not take shows the command's reason under its field.
    fn open_macro_card(
        &mut self,
        key: &str,
        page: Uuid,
        at: (i64, i64),
        value_set: Option<String>,
        typed: BTreeMap<String, String>,
    ) -> Outcome {
        let Some(rev) = self.revision() else {
            return Outcome::refused(key!("reason-no-project"));
        };
        let submit = Submit::from(Frame::origin_of(self.mode, self.person, &self.origin_file));
        let comma = self.decimal_comma();
        let frame: &mut Frame = self;
        let calls = &frame.calls;
        let Some(project) = &mut frame.project else {
            return Outcome::Done;
        };
        let Some(detail) = project.session.macro_detail(key) else {
            return failed(key!("error-nav-key"), &[key, NavKind::Macros.word()]);
        };
        let Some(reference) = detail.reference.clone() else {
            return Outcome::refused(key!("reason-macro-not-installed"));
        };
        if let Some(v) = &value_set
            && !detail.value_sets.contains(v)
        {
            return failed(key!("error-bad-param"), &["value_set"]);
        }
        let instance = project.session.next_macro_instance(detail.copy);
        let place = InsertAt {
            page,
            at: Some(Pt2::new(Nm(at.0), Nm(at.1))),
            orient: Orient2::default(),
        };
        // One field per variable; its placeholder is the chosen set's value, else the default.
        let set_values = value_set
            .as_ref()
            .and_then(|v| detail.value_sets.iter().position(|n| n == v))
            .and_then(|i| detail.value_set_values.get(i));
        let mut fields: Vec<MacroField> = detail
            .variable_fields
            .iter()
            .map(|(name, ty, default)| MacroField {
                name: name.clone(),
                ty: ty.clone(),
                placeholder: set_values
                    .and_then(|s| s.get(name))
                    .or(default.as_ref())
                    .map_or_else(|| ew_api::Text::bare(""), |v| value_words(v, comma)),
                value: typed.get(name).cloned().unwrap_or_default(),
                error: None,
            })
            .collect();
        let mut refused_fields: Vec<(String, ew_api::Text)> = Vec::new();
        let mut values_map = std::collections::BTreeMap::new();
        for f in &fields {
            if f.value.trim().is_empty() {
                continue;
            }
            match literal_value(&f.ty, &f.value, comma) {
                Ok(v) => {
                    values_map.insert(f.name.clone(), v);
                }
                Err(why) => refused_fields.push((f.name.clone(), why)),
            }
        }
        let values = MacroValues {
            value_set: value_set.clone(),
            values: values_map,
        };
        let cmd: AnyCommand = match project
            .session
            .insert_macro(&reference, &place, &values, instance)
        {
            Ok(c) => c,
            Err(e) => return crate::shell::refusals::library_item_refusal(e),
        };
        let conflicts = project.session.macro_conflicts(&cmd).unwrap_or_default();
        bump(calls, |c| c.preview_with += 1);
        let raw = project.session.preview_with(&cmd, submit);
        // A typed value the command does not take: its reason under the field, without the variable's name the field
        // already shows.
        if let Err(ew_api::CmdError::InvalidParams { path, text, .. }) = &raw
            && let Some(name) = path.strip_prefix("/values/")
            && let Some(f) = fields.iter_mut().find(|f| f.name == name)
        {
            // The reason by key, worded when the field is drawn, without the `refusal-macro-variable` lead.
            f.error = Some(match (text.key(), text.args()) {
                ("refusal-macro-variable", [_, ew_api::TextArg::Text(why)]) => why.clone(),
                _ => (**text).clone(),
            });
        }
        // The refusal as the session made it, its words led by a prevent rule's code, which the card's lead line
        // shows apart.
        let result = if let Some((_, first_why)) = refused_fields.first().cloned() {
            for (name, why) in refused_fields {
                if let Some(f) = fields.iter_mut().find(|f| f.name == name) {
                    f.error = Some(why);
                }
            }
            Err(PreviewRefusal::shell(first_why))
        } else {
            raw.map_err(PreviewRefusal::command_rule_first)
        };
        let derived = result
            .as_ref()
            .map(|p| project.session.derived_diff(p))
            .unwrap_or_default();
        let changes = result.as_ref().map_or(0, |p| p.diff().len());
        let edit = PendingEdit::for_command(cmd.clone());
        self.property_grid.card = Some(Card {
            preview: PreviewState {
                base_rev: rev,
                command: cmd.params.clone(),
                name: cmd.name.clone(),
                result,
                derived,
            },
            edit,
            targets: changes,
            changes,
            reason: key!("reason-macro-insert"),
            origin: CardOrigin::Parts(PartsCardOrigin::Macro(Box::new(MacroInsert {
                key: key.to_owned(),
                name: detail.name,
                page,
                at,
                instance,
                value_set,
                value_sets: detail.value_sets,
                fields,
                conflicts,
            }))),
            page_delete: None,
        });
        Outcome::Done
    }

    /// `macros.value_set {name?}`: previews the open macro card again with the value set `name` (absent or empty: the
    /// defaults); the typed values stay.
    pub(crate) fn act_macros_value_set(&mut self, p: &Map<String, Value>) -> Outcome {
        let name = match string_param(p, "name") {
            Ok(v) => v.filter(|v| !v.is_empty()).map(str::to_owned),
            Err(e) => return e,
        };
        let Some(CardOrigin::Parts(PartsCardOrigin::Macro(m))) =
            self.property_grid.card().map(|c| c.origin.clone())
        else {
            return Outcome::refused(key!("reason-no-card"));
        };
        let typed = literals(&m);
        self.open_macro_card(&m.key, m.page, m.at, name, typed)
    }

    /// `macros.value {name, value?}`: previews the open macro card again with `value` typed for its variable
    /// `name` (absent or blank: none, the value set's or the default's value applies); the value set and the other
    /// typed values stay.
    pub(crate) fn act_macros_value(&mut self, p: &Map<String, Value>) -> Outcome {
        let name = match string_param(p, "name") {
            Ok(Some(n)) if !n.trim().is_empty() => n.trim().to_owned(),
            Ok(_) => return failed(key!("error-missing-param"), &["name"]),
            Err(e) => return e,
        };
        let value = match string_param(p, "value") {
            Ok(v) => v.map(|v| v.trim().to_owned()).unwrap_or_default(),
            Err(e) => return e,
        };
        let Some(CardOrigin::Parts(PartsCardOrigin::Macro(m))) =
            self.property_grid.card().map(|c| c.origin.clone())
        else {
            return Outcome::refused(key!("reason-no-card"));
        };
        if !m.fields.iter().any(|f| f.name == name) {
            return failed(key!("error-bad-param"), &["name"]);
        }
        let mut typed = literals(&m);
        if value.is_empty() {
            typed.remove(&name);
        } else {
            typed.insert(name, value);
        }
        self.open_macro_card(&m.key, m.page, m.at, m.value_set.clone(), typed)
    }

    /// Apply on a macro card: a fresh card commits one transaction; a refused one fails with the rule's text; a stale
    /// one is composed again (a second Apply).
    pub(in crate::shell) fn apply_macro_card(&mut self, card: Card) -> Outcome {
        let Some(rev) = self.revision() else {
            return Outcome::Done;
        };
        if let Some(message) = card.preview.refusal_words() {
            self.property_grid.card = Some(card);
            return Outcome::Failed { message };
        }
        if card.preview.base_rev == rev {
            let Card { preview, edit, .. } = card;
            // What it put on the page shown is the selection, as after a paste.
            let before = self.canvas().map(|c| Arc::clone(&c.page().tables));
            let out = self.commit(&edit.command, Kept::Card(preview, None));
            if out == Outcome::Done {
                self.sync_views();
                self.select_put_on_page(before.as_deref());
            }
            return out;
        }
        let CardOrigin::Parts(PartsCardOrigin::Macro(m)) = card.origin else {
            return Outcome::Done;
        };
        let typed = literals(&m);
        self.open_macro_card(&m.key, m.page, m.at, m.value_set, typed)
    }

    // -----------------------------------------------------------------------------------------------------------
    // Update

    /// The Libraries navigator's table: the open navigator's, else one read.
    fn libraries_table(&self) -> Option<Arc<NavTable>> {
        if let Some(t) = self.generic(NavKind::Libraries).and_then(|n| n.table()) {
            return Some(Arc::clone(t));
        }
        let project = self.project.as_ref()?;
        bump(&self.calls, |c| c.navigator_table += 1);
        Some(Arc::new(project.session.navigator_table(NavKind::Libraries)))
    }

    /// `libraries.update {keys?}` (the Libraries navigator's Update…): previews `library.update` of the copies of rows
    /// `keys`, else of the marked copy rows, else of the copy row under the cursor, else of every copy with an update,
    /// and opens the bulk card.
    pub(crate) fn act_libraries_update(&mut self, p: &Map<String, Value>) -> Outcome {
        let keys = or_return!(crate::shell::table::list_param(p, "keys"));
        let copies = or_return!(self.libraries_update_copies(keys));
        if copies.is_empty() {
            return Outcome::refused(key!("reason-no-updates"));
        }
        let Some(project) = &self.project else {
            return Outcome::Done;
        };
        let plan = match project.session.update_from_library(&copies, &[]) {
            Ok(plan) => plan,
            Err(e) => return crate::shell::refusals::library_item_refusal(e),
        };
        if plan.copies.is_empty() {
            return Outcome::refused(key!("reason-no-updates"));
        }
        self.show_update_card(&plan)
    }

    /// The card of an update of the project's copies, from a library or from a file of parts: what `plan` changes, in
    /// words.
    pub(super) fn show_update_card(&mut self, plan: &ew_api::UpdatePlan) -> Outcome {
        // One list per copy: its name, then each thing that changes in it under the name.
        let notice = |words: ew_api::Text, under: bool| crate::preview::PreviewNotice {
            under,
            ..crate::preview::PreviewNotice::line(words)
        };
        let mut rows = Vec::new();
        for copy in plan.copies.iter().filter(|c| !c.summary.is_empty()) {
            rows.push(notice(ew_api::Text::bare(copy.title.as_str()), false));
            rows.extend(copy.summary.iter().map(|t| notice(t.clone(), true)));
        }
        // What stays of a copy that does not change.
        let said = |t: &ew_api::Text| plan.copies.iter().any(|c| c.summary.contains(t));
        rows.extend((plan.stays.iter().filter(|t| !said(t))).map(|t| notice(t.clone(), false)));
        // The devices it draws otherwise: anew, or still as before and why.
        rows.extend(
            self.drawing_lines(plan.drawn.iter().map(|(d, c)| (d.as_uuid(), c)), &plan.kept)
                .into_iter()
                .map(|l| notice(l, false)),
        );
        if !plan.device_tags.is_empty() {
            rows.push(notice(
                strings::keyed(
                    key!("preview-library-devices"),
                    vec![plan.device_tags.join(", ").into()],
                ),
                false,
            ));
        }
        // An added part the part no longer names stays on the devices that carry it.
        rows.extend(plan.added_kept.iter().map(|t| notice(t.clone(), false)));
        // On the layout, as Save's question says it: what moves or leaves its place, then where the rail cannot make
        // room.
        if !plan.cabinet.is_empty() || !plan.rail.is_empty() {
            rows.push(notice(
                strings::keyed(key!("part-replace-layout"), Vec::new()),
                false,
            ));
            rows.extend((plan.cabinet.iter().chain(&plan.rail)).map(|t| notice(t.clone(), true)));
        }
        let origin = crate::shell::CardOrigin::Bulk {
            rows,
            lead: None,
            made: None,
            title: None,
        };
        self.preview_host_card_as(&plan.command, key!("reason-library-update"), origin)
    }

    /// How many copies the Libraries pane's Update… would update now (`libraries.update` without keys): the
    /// button says it, and is disabled at none.
    pub fn libraries_update_count(&self) -> usize {
        self.libraries_update_copies(None).map_or(0, |c| c.len())
    }

    /// The copies `libraries.update` previews: of the copy rows `keys`, else the marked ones, else the one under the
    /// cursor, else every copy row, those with an update.
    fn libraries_update_copies(&self, keys: Option<Vec<String>>) -> Result<Vec<Uuid>, Outcome> {
        let Some(table) = self.libraries_table() else {
            return Err(Outcome::refused(key!("reason-no-project")));
        };
        let copy_rows: Vec<&ew_api::output::NavNode> = table
            .nodes
            .iter()
            .filter(|n| n.role == NavRole::LibCopy)
            .collect();
        let by_key = |k: &str| copy_rows.iter().find(|n| n.key == k).copied();
        let chosen: Vec<&ew_api::output::NavNode> = if let Some(keys) = keys {
            let mut out = Vec::new();
            for k in &keys {
                match by_key(k) {
                    Some(n) => out.push(n),
                    None => return Err(failed(key!("error-nav-key"), &[k, NavKind::Libraries.word()])),
                }
            }
            out
        } else {
            let nav = self.generic(NavKind::Libraries);
            let marked: Vec<_> = nav
                .map(|n| n.marked().iter().filter_map(|k| by_key(k)).collect())
                .unwrap_or_default();
            if !marked.is_empty() {
                marked
            } else if let Some(n) = self.nav_cursor(NavKind::Libraries).and_then(|k| by_key(&k)) {
                vec![n]
            } else {
                copy_rows
                    .iter()
                    .copied()
                    .filter(|n| n.badges.iter().any(|b| b == "update_available"))
                    .collect()
            }
        };
        Ok(chosen
            .iter()
            .filter(|n| n.badges.iter().any(|b| b == "update_available"))
            .filter_map(|n| n.records.first().copied())
            .collect())
    }

    // -----------------------------------------------------------------------------------------------------------
    // Make variable and Save as macro…

    /// `props.make_variable {row?, name?}` (the property row's Make variable): remembers the row's field of the one
    /// record it shows as a variable of the next Save as macro… (`name` default: the field's last member).
    pub(crate) fn act_props_make_variable(&mut self, p: &Map<String, Value>) -> Outcome {
        let key = or_return!(self.props_row_param(p));
        let Some((section, row)) = self.props_find(&key) else {
            return failed(key!("error-no-row"), &[&key]);
        };
        let [record] = section.targets.as_slice() else {
            return Outcome::refused(key!("reason-variable-one-record"));
        };
        if row.path.starts_with("derived.") {
            return Outcome::refused(key!("reason-variable-derived"));
        }
        let field = format!("{}.{}", section.kind, row.path);
        let default_name = key_of(row.path.rsplit('.').next().unwrap_or(&row.path)).replace('-', "_");
        let name = match string_param(p, "name") {
            Ok(Some(n)) if !n.trim().is_empty() => n.trim().to_owned(),
            Ok(_) => default_name,
            Err(e) => return e,
        };
        let var = MacroVariable {
            name: name.clone(),
            record: *record,
            field,
            ty: var_type(&row.path, &row.ty),
        };
        self.state_mut()
            .macros
            .variables
            .retain(|v| v.name != var.name && (v.record, &v.field) != (var.record, &var.field));
        self.state_mut().macros.variables.push(var);
        self.tools.announcement = Some(strings::format(key!("announce-variable"), &[&name]));
        Outcome::Done
    }

    /// The pages of a page macro (Save as macro…, with `of_macro`) or of Copy pages…: the folios of `pages`, else the
    /// marked rows of the Pages navigator (else its cursor's row), as page IDs in page order. A report page or a
    /// divider page among them refuses the whole: Save as macro… takes drawn pages (`error-macro-page`), Copy pages… says
    /// why that page does not go ([`super::navigators::not_a_record`]).
    pub(in crate::shell) fn macro_pages(
        &self,
        p: &Map<String, Value>,
        of_macro: bool,
    ) -> Result<Vec<Uuid>, Outcome> {
        let refused = |r: &PageRow| {
            let why = if of_macro {
                key!("error-macro-page")
            } else {
                crate::shell::navigators::not_a_record(r)
            };
            failed(why, &[])
        };
        let folios = crate::shell::table::list_param(p, "pages")?;
        let rows = match folios.filter(|f| !f.is_empty()) {
            Some(folios) => {
                let all = self.page_rows();
                let mut rows = Vec::new();
                for f in &folios {
                    match PageRow::by_folio(all, f) {
                        Some(r) => rows.push(r.clone()),
                        None => return Err(failed(key!("error-no-folio"), &[f])),
                    }
                }
                rows
            }
            None => self.marked_rows()?,
        };
        if let Some(r) = rows.iter().find(|r| !crate::shell::navigators::is_record(r)) {
            return Err(refused(r));
        }
        Ok(rows.into_iter().map(|r| r.id).collect())
    }

    /// The end of Save as macro…: a failure or refusal stays in its dialog with its text, a success closes it. A
    /// refusal before the dialog opens (nothing selected, no project) shows its reason in the banner (a refused
    /// save leaves a trace in the window; a failure becomes the banner through the window's report).
    fn save_done(&mut self, out: Outcome) -> Outcome {
        if !self.in_form_of(SAVE)
            && let Outcome::Refused { reason: reason_key } = &out
        {
            self.banner = Some(Banner::refusal(reason_key));
        }
        if self.in_form_of(SAVE) {
            let text = strings::Kept::of(&out);
            if text.is_none() {
                self.dialog = None;
            }
            if let (Some(text), Some(Dialog::Form(f))) = (text, &mut self.dialog) {
                f.error = Some(text);
            }
        }
        out
    }

    /// `macros.save {name?, key?, description?, library?, kind?, pages?, x_mm?, y_mm?, confirm?}` (Edit ▸ Save as
    /// macro…): writes the selection as a window macro, or pages as a page macro, into a writable library (by name,
    /// key or ID; default the first writable one). `kind` is `window` or `page`; without it `pages`, no selection or
    /// one of pages only (marking pages selects them) make a page macro, and any other selection of drawn records a
    /// window macro; with `pages` the action needs no selection and no marked page. A page macro's pages are
    /// `pages` (folios), else the marked pages (else the Pages cursor's page). A window macro's insertion point is
    /// `x_mm`/`y_mm` (a sheet point of the page on show, snapped to its grid), else the selection's anchor. Without
    /// `name` or `confirm` the window opens the dialog (name, key, description, library, kind, insertion point), which
    /// is the confirmation (the write is not undoable); headless the action refuses (a library write is a
    /// front-end operation).
    pub(crate) fn act_macros_save(&mut self, p: &Map<String, Value>) -> Outcome {
        if self.mode == Mode::Headless {
            return Outcome::refused(key!("reason-library-write-window"));
        }
        let text = |name: &str| -> Result<String, Outcome> {
            Ok(string_param(p, name)?
                .map(|s| s.trim().to_owned())
                .unwrap_or_default())
        };
        let (name, key, description, library) =
            match (text("name"), text("key"), text("description"), text("library")) {
                (Ok(a), Ok(b), Ok(c), Ok(d)) => (a, b, c, d),
                (Err(e), ..) | (_, Err(e), ..) | (_, _, Err(e), _) | (.., Err(e)) => {
                    return self.save_done(e);
                }
            };
        let kind = match text("kind") {
            Ok(k) => k.to_lowercase(),
            Err(e) => return self.save_done(e),
        };
        // The insertion point's coordinates: a number (a script) or a length typed in the dialog's field, mm.
        let of = strings::LengthOf::project(self.project_session());
        let coordinate = |name: &str| -> Result<Option<f64>, Outcome> {
            match p.get(name) {
                None | Some(Value::Null) => Ok(None),
                Some(Value::Number(n)) => Ok(n.as_f64().filter(|v| v.is_finite())),
                Some(Value::String(t)) if t.trim().is_empty() => Ok(None),
                Some(Value::String(t)) => {
                    if let Some(why) = ew_api::output::two_readings(t, of.comma()) {
                        return Err(Outcome::Failed {
                            message: crate::shell::tools::rejected_words(&why),
                        });
                    }
                    ew_api::output::parse_mm(t)
                        .map(|nm| Some(nm as f64 / 1e6))
                        .ok_or_else(|| failed(key!("error-bad-param"), &[name]))
                }
                Some(_) => Err(failed(key!("error-bad-param"), &[name])),
            }
        };
        let (x_mm, y_mm) = match (coordinate("x_mm"), coordinate("y_mm")) {
            (Ok(x), Ok(y)) => (x, y),
            (Err(e), _) | (_, Err(e)) => return self.save_done(e),
        };
        // The dialog's fields read back what they show: the project's decimal mark.
        let mm_text = |v: Option<f64>| {
            v.map(|v| strings::mm_number(&format!("{v}"), of))
                .unwrap_or_default()
        };
        let (x_text, y_text) = (mm_text(x_mm), mm_text(y_mm));
        let value_sets = match value_sets_param(p) {
            Ok(v) => v.unwrap_or_default(),
            Err(e) => return self.save_done(e),
        };
        let confirm = match crate::shell::jobs::bool_param(p, "confirm", false) {
            Ok(c) => c || self.in_form_of(SAVE),
            Err(e) => return self.save_done(e),
        };
        let selection: Vec<Uuid> = self.copy_targets().iter().map(|e| e.0).collect();
        let page_macro = match kind.as_str() {
            "window" => false,
            "page" => true,
            // No kind: pages named by folio, or nothing selected, or only pages (marking pages selects them), make a
            // page macro.
            "" => {
                let rows = self.page_rows();
                p.get("pages")
                    .and_then(Value::as_array)
                    .is_some_and(|a| !a.is_empty())
                    || selection.iter().all(|id| rows.iter().any(|r| r.id == *id))
            }
            _ => return self.save_done(failed(key!("error-bad-param"), &["kind"])),
        };
        let scope = if page_macro {
            match self.macro_pages(p, true) {
                Ok(pages) => MacroScope::Pages(pages),
                Err(e) => return self.save_done(e),
            }
        } else if selection.is_empty() {
            return self.save_done(Outcome::refused(key!("reason-nothing-selected")));
        } else {
            MacroScope::Window(selection)
        };
        // The insertion point: the form's texts or the parameters' numbers (a sheet point in mm), snapped to the page
        // grid; a page macro has none.
        let origin = if page_macro {
            None
        } else {
            match (x_mm, y_mm) {
                (Some(x), Some(y)) => {
                    let at = ((x * 1_000_000.0).round() as i64, (y * 1_000_000.0).round() as i64);
                    self.canvas().map(|c| {
                        let (px, py) = c.page().snapper.snap_grid(at).page_nm;
                        Pt2::new(Nm(px), Nm(py))
                    })
                }
                (None, None) => None,
                (None, _) => return self.save_done(failed(key!("error-missing-param"), &["x_mm"])),
                (_, None) => return self.save_done(failed(key!("error-missing-param"), &["y_mm"])),
            }
        };
        if self.project.is_none() {
            return self.save_done(Outcome::refused(key!("reason-no-project")));
        }
        let comma = self.decimal_comma();
        let project = or_return!(crate::shell::gated(&self.project));
        let libraries = project.session.libraries().libraries();
        if !confirm || name.is_empty() {
            if self.in_form_of(SAVE) {
                return self.save_done(failed(key!("error-missing-param"), &["name"]));
            }
            let library = if library.is_empty() {
                libraries
                    .iter()
                    .find(|l| l.writable)
                    .map(|l| l.name.clone())
                    .unwrap_or_default()
            } else {
                library
            };
            let field = |name: &'static str, label_key: Key<'static>, value: String| FormField {
                label: None,
                name: name.into(),
                label_key,
                choices: &crate::shell::choices::NONE,
                options: Vec::new(),
                value,
            };
            let mut fields = vec![
                field("name", key!("form-name"), name),
                field("key", key!("form-macro-key"), key),
                field("description", key!("form-macro-description"), description),
                field("library", key!("form-macro-library"), library),
                FormField {
                    label: None,
                    name: "kind".into(),
                    label_key: key!("form-kind"),
                    choices: &crate::shell::choices::MACRO_KINDS,
                    options: Vec::new(),
                    value: if page_macro { "page" } else { "window" }.to_owned(),
                },
            ];
            // A window macro's insertion point, prefilled with the point the save would take (empty: the selection's
            // anchor).
            if !page_macro {
                fields.push(field("x_mm", key!("form-macro-x"), x_text));
                fields.push(field("y_mm", key!("form-macro-y"), y_text));
            }
            // The value-set table, one column per variable of the next save, prefilled from `value_sets`.
            let columns: Vec<(String, String)> = self
                .state()
                .macros
                .variables
                .iter()
                .map(|v| (v.name.clone(), v.ty.to_owned()))
                .collect();
            let rows = value_sets
                .iter()
                .map(|(name, values)| FormRow {
                    key: name.clone(),
                    cells: columns
                        .iter()
                        .map(|(c, _)| values.get(c).map(|v| value_text(v, comma)).unwrap_or_default())
                        .collect(),
                })
                .collect();
            let form = FormDialog {
                action: SAVE,
                title_key: key!("save-macro-title"),
                ok_key: key!("dialog-save-macro"),
                fields,
                error: None,
                table: Some(FormTable {
                    name: "value_sets",
                    heading_key: key!("form-value-sets"),
                    fixed: false,
                    key_label: key!("form-value-set-name"),
                    add_key: key!("form-value-set-add"),
                    columns,
                    rows,
                    lists: Vec::new(),
                    supply: Default::default(),
                }),
            };
            return self.open_dialog(Dialog::Form(form));
        }
        let wanted = library.to_lowercase();
        let Some(target) = libraries.iter().find(|l| {
            wanted.is_empty() && l.writable
                || l.name.to_lowercase() == wanted
                || l.key == library
                || l.id.to_string() == library
        }) else {
            // An empty library field means "the first writable one"; with none installed that is the reason,
            // not a library called "".
            if library.is_empty() {
                return self.save_done(Outcome::refused(key!("reason-no-writable-library")));
            }
            return self.save_done(failed(key!("error-no-library"), &[&library]));
        };
        if !target.writable {
            return self.save_done(Outcome::refused(key!("reason-library-read-only")));
        }
        let (target, target_name) = (target.id, target.name.clone());
        let key = if key.is_empty() { key_of(&name) } else { key };
        // A name without a letter or digit gives no key; refused in words before any write, not left
        // to the library's identifier error.
        if key.is_empty() {
            return self.save_done(Outcome::refused(key!("reason-macro-no-key")));
        }
        let variables = match serde_json::from_value(Value::Array(
            self.state()
                .macros
                .variables
                .iter()
                .map(|v| {
                    json!({"name": v.name, "ty": v.ty,
                        "bindings": [{"record": v.record.to_string(), "field": v.field}]})
                })
                .collect(),
        )) {
            Ok(v) => v,
            Err(e) => {
                return self.save_done(failed(
                    key!("error-macro-save"),
                    &[&crate::shell::text_words(&ew_api::serde_error_text(&e))],
                ));
            }
        };
        // The value sets, each cell read as its variable's type; a set needs a name.
        let mut set_names = Vec::new();
        let mut sets = Vec::new();
        for (i, (set, values)) in value_sets.iter().enumerate() {
            let set = ew_api::to_nfc(set.trim()).into_owned();
            if set.is_empty() {
                return self.save_done(failed(key!("error-value-set-name"), &[&(i + 1).to_string()]));
            }
            let mut cell_values = Map::new();
            for (var, v) in values {
                if v.as_str().is_some_and(|s| s.trim().is_empty()) {
                    continue;
                }
                let ty = self
                    .state()
                    .macros
                    .variables
                    .iter()
                    .find(|x| x.name == *var)
                    .map_or("text", |x| x.ty);
                let v = match v {
                    Value::String(s) => match literal_value(ty, s, of.comma()) {
                        Ok(v) => v,
                        Err(why) => {
                            return self.save_done(Outcome::Failed {
                                message: crate::shell::tools::rejected_words(&why),
                            });
                        }
                    },
                    other => other.clone(),
                };
                cell_values.insert(var.clone(), v);
            }
            sets.push(json!({ "name": set, "values": cell_values }));
            set_names.push(set);
        }
        let value_sets = match serde_json::from_value(Value::Array(sets)) {
            Ok(v) => v,
            Err(e) => {
                return self.save_done(failed(
                    key!("error-macro-save"),
                    &[&crate::shell::text_words(&ew_api::serde_error_text(&e))],
                ));
            }
        };
        let (Ok(name_text), Ok(description_text)) = (
            serde_json::from_value(Value::String(name.clone())),
            serde_json::from_value(Value::String(description)),
        ) else {
            return self.save_done(failed(key!("error-bad-param"), &["name"]));
        };
        let spec = MacroSpec {
            key,
            name: name_text,
            description: description_text,
            scope,
            origin,
            keep_tags: Vec::new(),
            variables,
            groups: Vec::new(),
            value_sets,
        };
        let Some(project) = &mut self.project else {
            return Outcome::Done;
        };
        let saved = match project.session.save_macro(target, &spec) {
            Ok(s) => s,
            Err(e) => return self.save_done(save_error(&e, &set_names)),
        };
        self.state_mut().macros.variables.clear();
        self.libraries_changed();
        self.notes.push(crate::notifications::Note::new(
            "library",
            strings::format(key!("note-macro-saved"), &[&name, &saved.version, &target_name]),
        ));
        self.save_done(Outcome::Done)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// [`slots_arg`] worded now.
    fn slots_text(items: &[Value], comma: bool) -> Option<String> {
        slots_arg(items, comma).map(|a| strings::render(&ew_api::Text::bare(a)))
    }

    /// A card's field keeps its placeholder as the text it was made as (here in English), and words it where it is drawn:
    /// after a language switch the same text reads in Dutch, and back in English as it did.
    #[test]
    fn a_placeholder_made_in_english_reads_in_dutch_after_a_switch() {
        let slots = json!([
            {"slot": 1, "pos": [10_000_000, -5_500_000], "angle": 90_000, "visible": false},
            {"slot": 2, "visible": true}
        ]);
        let kept = value_words(&slots, false);
        let english = strings::render(&kept);
        assert!(strings::set_locale("nl"));
        let dutch = strings::render(&kept);
        assert!(strings::set_locale("en"));
        assert_ne!(english, dutch);
        assert_eq!(strings::render(&kept), english);
        assert_eq!(english, value_text(&slots, false));
    }

    #[test]
    fn keys_are_lower_case_words_joined_by_dashes() {
        assert_eq!(key_of("PSU 24 V DC"), "psu-24-v-dc");
        assert_eq!(key_of("  Motor (DOL) "), "motor-dol");
        // Letters and digits of any script are kept; a name of none gives the empty key `macros.save` refuses.
        assert_eq!(key_of("Übersicht"), "übersicht");
        assert_eq!(key_of("Ωμέγα"), "ωμέγα");
        assert_eq!(key_of("Schütz K1"), "schütz-k1");
        assert_eq!(key_of("  "), "");
        assert_eq!(key_of("--"), "");
        // A decomposed name (U + combining diaeresis) gives the composed name's key.
        assert_eq!(key_of("U\u{308}bersicht"), "übersicht");
        assert_eq!(key_of("Schu\u{308}tz K1"), key_of("Schütz K1"));
    }

    /// A text-slots value reads and shows in words in each language, and the words read back.
    #[test]
    fn a_text_slots_value_reads_in_words() {
        let slots = json!([
            {"slot": 1, "pos": [10_000_000, -5_500_000], "angle": 90_000, "visible": false},
            {"slot": 2, "visible": true},
            {"slot": 4}
        ]);
        let Value::Array(items) = &slots else {
            unreachable!()
        };
        let en = "slot 2: at 10; -5.5 mm, turned 90°, hidden; slot 3: shown; slot 5";
        assert_eq!(value_text(&slots, false), en);
        assert_eq!(literal_value("text_slots", en, false), Ok(slots.clone()));
        // The project's decimal comma, and the form written before, read the same.
        assert_eq!(
            value_text(&slots, true),
            "slot 2: at 10; -5,5 mm, turned 90°, hidden; slot 3: shown; slot 5"
        );
        assert_eq!(
            literal_value("text_slots", &value_text(&slots, true), true),
            Ok(slots.clone())
        );
        assert_eq!(
            literal_value(
                "text_slots",
                "slot 2: at 10, -5.5 mm, turned 90°, hidden; slot 3: shown; slot 5",
                false
            ),
            Ok(slots.clone())
        );
        assert_eq!(
            literal_value("text_slots", "slot 1: at 2,5; 7, turned 22,5°", true),
            Ok(json!([{"slot": 0, "pos": [2_500_000, 7_000_000], "angle": 22_500}]))
        );
        // A number that reads two ways is refused in the project's decimal mark; one in the project's mark
        // canonicalises to a decimal text `coerce_value` accepts, and non-numbers pass through for command refusal.
        assert!(literal_value("number", "1,500", false).is_err());
        assert!(literal_value("number", "1.500", true).is_err());
        assert_eq!(literal_value("number", "1,500", true), Ok(json!("1.5")));
        assert_eq!(literal_value("number", "1.500", false), Ok(json!("1.5")));
        assert_eq!(literal_value("number", "1,500 kg", false), Ok(json!("1,500 kg")));
        assert!(literal_value("text_slots", "slot 1: at 1,500; 7", false).is_err());
        assert!(literal_value("text_slots", "slot 1: at 1.500; 7", true).is_err());
        assert!(literal_value("text_slots", "slot 1: turned 1.500°", true).is_err());
        assert_eq!(
            literal_value("text_slots", "slot 1: at 1,500foo; 7", false),
            Ok(json!("slot 1: at 1,500foo; 7"))
        );
        assert_eq!(literal_value("text_slots", "As the symbol", false), Ok(json!([])));
        assert_eq!(value_text(&json!([]), false), "as the symbol");
        // Any order, the minus sign, no unit.
        assert_eq!(
            literal_value("text_slots", "Slot 2: hidden, turned 90, at 10 −5.5", false),
            Ok(json!([{"slot": 1, "visible": false, "angle": 90_000, "pos": [10_000_000, -5_500_000]}]))
        );
        // A text that does not read stays a text, which the command refuses.
        assert_eq!(
            literal_value("text_slots", "slot 0: hidden", false),
            Ok(json!("slot 0: hidden"))
        );
        assert_eq!(
            literal_value("text_slots", "slot 2: left", false),
            Ok(json!("slot 2: left"))
        );
        assert!(strings::set_locale("nl"));
        let nl = (
            slots_text(items, true),
            slots_value(
                "tekstvak 2: op 10; -5,5 mm, gedraaid 90°, verborgen; tekstvak 3: zichtbaar; tekstvak 5",
                true,
            ),
            slots_value(
                "tekstvak 2: op 10; -5.5 mm, gedraaid 90°, verborgen; tekstvak 3: zichtbaar; tekstvak 5",
                true,
            ),
        );
        assert!(strings::set_locale("en"));
        assert_eq!(
            nl,
            (
                Some(
                    "tekstvak 2: op 10; -5,5 mm, gedraaid 90°, verborgen; tekstvak 3: zichtbaar; tekstvak 5"
                        .to_owned()
                ),
                Ok(Some(slots.clone())),
                Ok(Some(slots.clone()))
            )
        );
    }
}
