// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The UI script and its transcript: the headless mode's input and output.
//!
//! **Script** (`ew.uiscript/1`, JSON Lines). The first non-empty line is the header
//! `{"$schema":"ew.uiscript/1","label":"..."}`; every further line is `{"action":"<id>","params":{...}}` with
//! `params` optional. A line has no other member, an action ID is one of the registry. A line whose first character
//! other than a blank is `#` is a comment, read as a blank line (a session record's outcomes, doc 16 §3.11).
//! A refused step ends the run (unless `--keep-going`). To frame a refusal's window and go on, wrap the step in
//! `{"action":"script.expect_refused","params":{"action":"<id>","params":{...}}}`: it runs the inner step and
//! is `done` exactly when that step is refused, with the refusal's key in `reason`; an accepted inner step makes it
//! `failed` ("expected a refusal, but the step was accepted"). The refusal's window state stays for the next step. A step
//! that fails rather than being refused (a form's error) is wrapped in `script.expect_failed` the same way: it
//! is `done` exactly when the inner step fails, with the failure's text in `message`, so the visual driver frames the
//! failure and goes on; an inner step that is done or refused makes it `failed` ("expected a failure; the step did not
//! fail"). The header, like that of
//! `ew.cmdlog/1`, ignores members other than `$schema` and `label`.
//!
//! **Transcript** (`ew.uitranscript/1`, JSON Lines). A header `{"$schema":"ew.uitranscript/1","version":"..."}`,
//! then one object per step: `step`, `action`, `outcome` (`done`, `refused` or `failed`), `reason` (the key of a
//! refusal or null), `reason_text` (the sentence of that key, or null; G-PP triage row 10), `message` (the text of a
//! failure or null), `pending` (the summary line of a preview card left open after the step, as the window shows it,
//! or null), `state`, and for `ui.describe` the member
//! `describe` (for `ui.actions` the action list, [`crate::describe::actions`]); for a done `help.documentation` the member `doc`: the file the request opens below the
//! installed user guide's folder (`nl/` first in a Dutch window that has the Dutch guide), or null when no guide is
//! installed. `state` holds, in this order: `title`, `project` (the directory name, never a path), `access`,
//! `dirty`, `page`, `page_index` (0-based), `page_count`, `can_undo`, `can_redo`, `banner`, `status`, `canvas`, `tabs`,
//! `focus`, `navigator`.
//! `canvas` (section 6.6) is `null` while no page is shown, else an object with, in this order: `folio`,
//! `zoom` (per cent rounded to 0.1), `view_nm` (`[x0, y0, x1, y1]`, the sheet rectangle the pane shows), `grid`
//! (`[num_nm, den]`, `null` when off or absent), `pointer_nm` (`[x, y]` or `null`), `hover` (the entity's alias or
//! `null`), `backend` (the label), `statistics` (whether the overlay is shown) and `renderer` (the `canvas_backend`
//! setting, `auto` or `cpu`), then `cursor_nm` (the grid cursor, `[x, y]` or
//! `null`), `cell` (the status bar's cursor cell or `null`) and `link` (the hovered link: `{"folio", "cell"}`,
//! `{"external": true}` or `null`), then `tool` (`{"name", "state"}`), `snap` (`{"kind", "at_nm",
//! "label"}` or `null`), `selection` (the selected entities' aliases in selection order), `preview` (`{"command",
//! "state": "ready" | "stale" | "failed", "tags", "xrefs"}` or `null`), `overlay` (the number of overlay items) and
//! `link_preview` (the link preview's target folio or `null`), then `ghost` (`null`, or
//! `{"kind": "place", "symbol", "variant", "rep_type", "at_nm", "target", "tag", "hints", "wires"}`, `{"kind": "move",
//! "count", "steps"}` or `{"kind": "exchange", "symbol", "unmapped"}`) and `picker` (`null` or `{"mode", "filter",
//! "rows", "row"}`; `mode` also `strip`, the strip chooser), then `route` (`null` or
//! `{"from", "bends", "points", "end"}`: the labels of the Wire tool's start and target, the bends fixed by clicks,
//! the vertices of the ghost) and `junction_editor` (`null` or `{"junction", "style", "wiring", "sequence"}`: the
//! junction named by its frame cell, never its UUID, and the members by their far endpoints' labels). After `canvas`
//! come `tabs` (`null` without a project, else
//! `{"focused": [g, i], "groups": [[{"id", "folio", "back", "forward"}, …], …]}`), `focus` (`navigator`, `canvas`,
//! `properties` or `null`) and `navigator` (`null`, or `{"mode", "sort", "filter", "row"}`), then
//! `properties` (`null` without a project or while the pane is closed, else `{"title", "items", "kinds", "sections":
//! [{"kind", "targets", "rows"}, …], "missing", "row", "editing", "buffer", "error": {"row", "message"} | null,
//! "choices", "highlight" (the highlighted choice's index or null), "popup", "read_only"}`), `card` (`null` or `{"command", "state", "targets", "changes", "tags", "xrefs",
//! "origin"}`) and `toast` (`null` or `{"text", "undo"}`); then `find`
//! (`null` while the find pane is closed, else `{"text", "replace" (the replacement, or null outside find and
//! replace), "regex", "match_case", "whole_word", "in_selection", "fields", "folios", "results" (the number of hits, or
//! null before a search), "truncated", "error", "row" (1-based, or null), "stale", "note"}`); the card's `origin` is
//! `find` for a replace, and `focus` may be `find`; then `clipboard` (`null` while empty, else
//! `{"kind": "fragment", "records", "copies"}` or `{"kind": "text", "lines"}`), and the canvas `ghost` may be
//! `{"kind": "paste", "records", "at_nm", "dropped"}`. the `ghost` may also be
//! `{"kind": "text", …}`, `{"kind": "graphic", …}`, `{"kind": "marker", "connections", "text"}` or
//! `{"kind": "structure_box", "outline"}`, and (part 5) `{"kind": "image", "asset"}`. Nothing in it depends on time, process or location: two runs of one
//! script on equal inputs give equal bytes. A path under the run's working folder (an export's toast names its file's
//! folder) is written relative to it, the folder itself as `.`.
//!
//! **Record IDs**. No UUID reaches a transcript line: every UUID of a step's line
//! (`state`, `message`, `describe`, a buffer or an error) is printed as its alias `@n` ([`crate::alias`]), numbered in
//! the order of first appearance in this run's output; a run starts a new table, which lasts across every project the
//! run opens or creates. A script may write `@n` wherever an action parameter takes a UUID or a reference
//! ([`crate::actions::ActionMeta::aliases`]; `id:@n` in a reference or a typed link value); `--record` writes the resolved UUID.
//!
//! The core runner lives here; a [`StepExtension`] adds what needs a renderer (`view.snapshot`).

use std::fmt;
use std::io;

use serde_json::{Map, Value};

use crate::actions;
use crate::key;
use crate::shell::{AccessMode, Focus, Frame, Outcome, ShellModel, Whole};
use crate::strings;
use crate::strings::Key;

/// The `$schema` of a script header.
pub const SCRIPT_SCHEMA: &str = "ew.uiscript/1";

/// The `$schema` of the transcript header.
pub const TRANSCRIPT_SCHEMA: &str = "ew.uitranscript/1";

/// One step of a script.
#[derive(Clone, PartialEq, Debug)]
pub struct Step {
    /// The 1-based line of the script file.
    pub line: usize,
    /// The action ID.
    pub action: String,
    /// The parameters (an object).
    pub params: Value,
}

/// A script that cannot be run: exit code 2.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ScriptError {
    /// A line that is not valid: not JSON, no header, a foreign header, a missing or unknown member.
    Malformed {
        /// The 1-based line.
        line: usize,
        /// What is wrong.
        message: String,
    },
    /// An action ID that the registry does not have.
    UnknownAction {
        /// The 1-based line.
        line: usize,
        /// The ID.
        id: String,
    },
}

impl fmt::Display for ScriptError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ScriptError::Malformed { line, message } => write!(f, "script line {line}: {message}"),
            ScriptError::UnknownAction { line, id } => {
                write!(
                    f,
                    "script line {line}: {}",
                    strings::format(key!("error-unknown-action"), &[id])
                )
            }
        }
    }
}

impl std::error::Error for ScriptError {}

fn malformed(line: usize, message: impl Into<String>) -> ScriptError {
    ScriptError::Malformed {
        line,
        message: message.into(),
    }
}

/// Reads a script line by line (a file at once, a pipe as it arrives).
#[derive(Clone, Debug, Default)]
pub struct ScriptParser {
    header_seen: bool,
    line: usize,
    label: Option<String>,
}

impl ScriptParser {
    /// A parser at the start of a script.
    pub fn new() -> ScriptParser {
        ScriptParser::default()
    }

    /// The `label` of the header, once read.
    pub fn label(&self) -> Option<&str> {
        self.label.as_deref()
    }

    /// Reads one line: `Ok(None)` for a blank line, a comment or the header, `Ok(Some(step))` for a step.
    ///
    /// # Errors
    ///
    /// [`ScriptError`] for a line that is not valid or names an action the registry does not have.
    pub fn feed(&mut self, raw: &str) -> Result<Option<Step>, ScriptError> {
        self.line += 1;
        let line = self.line;
        if raw.trim().is_empty() || is_comment(raw) {
            return Ok(None);
        }
        let value: Value =
            serde_json::from_str(raw).map_err(|e| malformed(line, format!("not JSON: {e}")))?;
        let Value::Object(mut object) = value else {
            return Err(malformed(line, "a line is a JSON object"));
        };
        if !self.header_seen {
            self.header_seen = true;
            match object.get("$schema").and_then(Value::as_str) {
                Some(SCRIPT_SCHEMA) => {}
                other => {
                    return Err(malformed(
                        line,
                        format!(
                            "the first line is the header with \"$schema\": \"{SCRIPT_SCHEMA}\", found {other:?}"
                        ),
                    ));
                }
            }
            self.label = object.get("label").and_then(Value::as_str).map(str::to_owned);
            return Ok(None);
        }
        let action = match object.remove("action") {
            Some(Value::String(a)) => a,
            _ => return Err(malformed(line, "`action` is an action ID")),
        };
        let params = match object.remove("params") {
            None => Value::Object(Map::new()),
            Some(p @ Value::Object(_)) => p,
            Some(_) => return Err(malformed(line, "`params` is an object")),
        };
        if let Some(extra) = object.keys().next() {
            return Err(malformed(
                line,
                format!("unknown member `{extra}` (a line has `action` and `params`)"),
            ));
        }
        if actions::find(&action).is_none() {
            return Err(ScriptError::UnknownAction { line, id: action });
        }
        Ok(Some(Step { line, action, params }))
    }

    /// Whether the header has been read.
    pub fn header_seen(&self) -> bool {
        self.header_seen
    }

    /// The error of a script that ended before its header.
    pub fn finish(&self) -> Result<(), ScriptError> {
        if self.header_seen {
            Ok(())
        } else {
            Err(malformed(1, "empty script: the header line is missing"))
        }
    }
}

/// Whether `raw` is a comment line of a script: its first character other than a blank is `#`.
pub fn is_comment(raw: &str) -> bool {
    raw.trim_start().starts_with('#')
}

/// Parses a whole script; a bad line or an unknown action ID anywhere is an error before any step runs.
///
/// # Errors
///
/// The first [`ScriptError`].
pub fn parse(text: &str) -> Result<Vec<Step>, ScriptError> {
    let mut parser = ScriptParser::new();
    let mut steps = Vec::new();
    for raw in text.lines() {
        if let Some(step) = parser.feed(raw)? {
            steps.push(step);
        }
    }
    parser.finish()?;
    Ok(steps)
}

/// Runs the actions a core shell cannot (those that need a renderer), before `dispatch` sees them.
pub trait StepExtension {
    /// Handles `action` and returns its outcome, or `None` to leave it to [`ShellModel::dispatch`].
    fn handle(&mut self, shell: &mut ShellModel, action: &str, params: &Value) -> Option<Outcome>;
}

/// The extension that handles nothing.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoExtension;

impl StepExtension for NoExtension {
    fn handle(&mut self, _: &mut ShellModel, _: &str, _: &Value) -> Option<Outcome> {
        None
    }
}

/// How a run ended.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum RunEnd {
    /// The script ran to its end, or `app.quit` ended it (exit code 0 when `not_done` is 0, else 1). Without
    /// `--keep-going` a step that is not done ends the run as [`RunEnd::StepFailed`], so `not_done` is 0 here.
    Completed {
        /// Whether `app.quit` stopped the script before its last step.
        quit: bool,
        /// The steps that were refused or failed while `--keep-going` let the run go on.
        not_done: usize,
    },
    /// A step was refused or failed and the run stopped there (exit code 1).
    StepFailed {
        /// The 1-based number of the step.
        step: usize,
    },
    /// The script could not be read or names an unknown action (exit code 2).
    Usage(ScriptError),
}

impl RunEnd {
    /// The process exit code of the headless mode.
    pub fn exit_code(&self) -> i32 {
        match self {
            RunEnd::Completed { not_done: 0, .. } => 0,
            RunEnd::Completed { .. } | RunEnd::StepFailed { .. } => 1,
            RunEnd::Usage(_) => 2,
        }
    }
}

/// `"key":value` for a JSON member.
fn member(key: &str, value: &Value) -> String {
    format!("{}:{}", Value::from(key), value)
}

fn object(members: Vec<String>) -> String {
    format!("{{{}}}", members.join(","))
}

/// The header line of a transcript.
pub fn transcript_header(version: &str) -> String {
    object(vec![
        member("$schema", &Value::from(TRANSCRIPT_SCHEMA)),
        member("version", &Value::from(version)),
    ])
}

/// The observable state of the shell as the `state` object of a transcript step, members in the order of the
/// module documentation.
pub fn state_json(shell: &Whole) -> String {
    let opt = |s: Option<&str>| s.map_or(Value::Null, Value::from);
    let access = match shell.access() {
        None => Value::Null,
        Some(AccessMode::Edit) => Value::from("edit"),
        Some(AccessMode::ReadOnly { .. }) => Value::from("read-only"),
    };
    let page_index = if shell.page_count() > 0 {
        Value::from(shell.page_index())
    } else {
        Value::Null
    };
    let mut members = vec![
        member("title", &Value::from(shell.title())),
        member("project", &opt(shell.project_name())),
        member("access", &access),
        member("dirty", &Value::from(shell.is_dirty())),
        member("page", &opt(shell.current_folio().or(shell.station_page_folio()))),
        member("page_index", &page_index),
        member("page_count", &Value::from(shell.page_count())),
        member("can_undo", &Value::from(shell.can_undo())),
        member("can_redo", &Value::from(shell.can_redo())),
        member("banner", &opt(shell.banner())),
        member("status", &Value::from(shell.status_fields(false))),
        format!("\"canvas\":{}", canvas_json(shell)),
        format!("\"tabs\":{}", tabs_json(shell)),
        member(
            "focus",
            &match shell.focus() {
                None => Value::Null,
                // `navigator` for Pages, `navigator.<kind>` for the others.
                Some(Focus::Navigator(crate::navigators::NavKind::Pages)) => Value::from("navigator"),
                Some(Focus::Navigator(k)) => Value::from(format!("navigator.{}", k.word())),
                Some(Focus::Canvas(_)) => Value::from("canvas"),
                Some(Focus::Properties) => Value::from("properties"),
                Some(Focus::Find) => Value::from("find"),
                Some(Focus::CommandBar) => Value::from("commandbar"),
                Some(Focus::History) => Value::from("history"),
                Some(Focus::Rail) => Value::from("rail"),
                Some(Focus::StatusBar) => Value::from("statusbar"),
                Some(Focus::Stop(stop)) => Value::from(format!("stop.{}", stop.word())),
            },
        ),
        format!("\"navigator\":{}", navigator_json(shell)),
        format!("\"properties\":{}", properties_json(shell)),
        format!("\"card\":{}", card_json(shell)),
        format!("\"toast\":{}", toast_json(shell)),
        format!("\"find\":{}", find_json(shell)),
        format!("\"clipboard\":{}", clipboard_json(shell)),
    ];
    if let Some(e) = shell.symbol_editor() {
        members.push(member("symbol_editor",&serde_json::json!({"key":e.draft.key,"variant":e.variant,"dirty":e.dirty(),"graphics":e.draft.symbol.graphics.len(),"pins":e.draft.symbol.cps.len(),"issues":e.draft.validate(),"candidates":e.candidates.len()})));
    }
    object(members)
}

/// The `clipboard` member: `null` while empty, `{"kind": "fragment", "records", "copies"}` or `{"kind": "text",
/// "lines"}`. Never the text: a fragment holds real record IDs (data, not machine text).
fn clipboard_json(shell: &Frame) -> String {
    use crate::clipboard::ClipKind;
    match shell.clipboard().kind() {
        None => "null".to_owned(),
        Some(ClipKind::Fragment { records, copies }) => object(vec![
            member("kind", &Value::from("fragment")),
            member("records", &Value::from(*records)),
            member("copies", &Value::from(*copies)),
        ]),
        Some(ClipKind::Text { lines }) => object(vec![
            member("kind", &Value::from("text")),
            member("lines", &Value::from(*lines)),
        ]),
    }
}

/// The `find` member: `null` while the find pane is closed.
fn find_json(shell: &Whole) -> String {
    if !shell.find_shown() {
        return "null".to_owned();
    }
    let f = shell.find_state();
    let (regex, match_case, whole_word, in_selection) = f.options();
    let results = f.results();
    let words: Vec<Value> = f
        .fields()
        .iter()
        .map(|x| Value::from(crate::find::field_word(*x)))
        .collect();
    let folios: Vec<Value> = f.folios().iter().map(|x| Value::from(x.as_str())).collect();
    let opt = |s: Option<&str>| s.map_or(Value::Null, Value::from);
    object(vec![
        member("text", &Value::from(f.text())),
        member(
            "replace",
            &if f.replace_mode() {
                Value::from(f.replacement())
            } else {
                Value::Null
            },
        ),
        member("regex", &Value::from(regex)),
        member("match_case", &Value::from(match_case)),
        member("whole_word", &Value::from(whole_word)),
        member("in_selection", &Value::from(in_selection)),
        member("fields", &Value::from(words)),
        member("folios", &Value::from(folios)),
        member(
            "results",
            &results.map_or(Value::Null, |r| Value::from(r.hits.len())),
        ),
        member("truncated", &Value::from(results.is_some_and(|r| r.truncated))),
        member(
            "error",
            &opt(results
                .and_then(|r| r.error.as_ref())
                .map(crate::find::error_text)
                .as_deref()),
        ),
        member("row", &f.row().map_or(Value::Null, |r| Value::from(r + 1))),
        member("stale", &Value::from(f.stale(shell.revision()))),
        member("note", &opt(f.note().as_deref())),
    ])
}

/// The `properties` member: `null` without a project or while the pane is closed.
fn properties_json(shell: &Whole) -> String {
    let props = shell.property_grid();
    let (true, Some(sheet)) = (shell.properties_shown(), props.sheet()) else {
        return "null".to_owned();
    };
    let kinds: Vec<String> = sheet
        .header
        .kinds
        .iter()
        .map(|(k, n)| member(k, &Value::from(*n)))
        .collect();
    let sections: Vec<String> = sheet
        .sections
        .iter()
        .map(|s| {
            object(vec![
                member("kind", &Value::from(s.kind.as_str())),
                member("targets", &Value::from(s.targets.len())),
                member("rows", &Value::from(s.rows.len())),
            ])
        })
        .collect();
    let opt = |s: Option<&str>| s.map_or(Value::Null, Value::from);
    let error = match props.error() {
        None => "null".to_owned(),
        Some((row, message)) => object(vec![
            member("row", &Value::from(row)),
            member("message", &Value::from(message)),
        ]),
    };
    object(vec![
        member("title", &Value::from(sheet.header.title.as_str())),
        member("items", &Value::from(sheet.header.items)),
        format!("\"kinds\":{}", object(kinds)),
        format!("\"sections\":[{}]", sections.join(",")),
        member("missing", &Value::from(sheet.missing)),
        member("row", &opt(shell.properties_row().as_deref())),
        member("editing", &opt(props.edit().map(|e| e.row.as_str()))),
        member(
            "buffer",
            &props
                .edit()
                .map_or(Value::Null, |e| Value::from(e.buffer.as_str())),
        ),
        format!("\"error\":{error}"),
        member(
            "choices",
            &Value::from(props.choices().map_or(0, |c| c.items.len())),
        ),
        member(
            "highlight",
            &props
                .choices()
                .and_then(|c| c.index)
                .map_or(Value::Null, Value::from),
        ),
        member("popup", &opt(props.popup().map(crate::properties::Popup::word))),
        member("read_only", &opt(sheet.read_only.as_deref())),
    ])
}

/// The `card` member: the inline preview card or `null`.
fn card_json(shell: &Whole) -> String {
    let (Some(card), Some(rev)) = (shell.property_grid().card(), shell.revision()) else {
        return "null".to_owned();
    };
    object(vec![
        member("command", &Value::from(card.preview.name.as_str())),
        member("state", &Value::from(card.preview.status(rev).word())),
        member("targets", &Value::from(card.targets)),
        member("changes", &Value::from(card.changes)),
        member("tags", &Value::from(card.preview.derived.tags.len())),
        member("xrefs", &Value::from(card.preview.derived.xrefs.len())),
        member("origin", &Value::from(card.origin.word())),
    ])
}

/// The `toast` member: the newest visible toast or `null`; `undo` says whether it offers Undo (the describe
/// text lists every visible toast with its action's validity).
fn toast_json(shell: &Frame) -> String {
    match shell.toast() {
        None => "null".to_owned(),
        Some(t) => object(vec![
            member("text", &Value::from(t.text.as_str())),
            member("undo", &Value::from(t.action() == Some("undo"))),
        ]),
    }
}

/// The `canvas` member of the state as JSON text, members in the documented order (see the module
/// documentation).
fn canvas_json(shell: &Whole) -> String {
    let Some(c) = shell.canvas() else {
        return "null".to_owned();
    };
    let grid = c
        .page()
        .grid
        .filter(|_| shell.grid_on())
        .map_or(Value::Null, |g| Value::from(vec![g.num_nm, g.den]));
    let pointer = c.pointer().map_or(Value::Null, |(x, y)| Value::from(vec![x, y]));
    let hover = c
        .hover()
        .map_or(Value::Null, |(e, _)| Value::from(e.0.to_string()));
    let cursor = c.cursor().map_or(Value::Null, |(x, y)| Value::from(vec![x, y]));
    let cell = shell
        .shown_point()
        .and_then(|p| c.page().cell_text(p))
        .map_or(Value::Null, Value::from);
    let link = match c.hovered_link() {
        None => "null".to_owned(),
        Some(l) => match &l.target {
            None => object(vec![member("external", &Value::from(true))]),
            Some(t) => object(vec![
                member("folio", &Value::from(t.folio.as_str())),
                member("cell", &t.cell.as_deref().map_or(Value::Null, Value::from)),
            ]),
        },
    };
    object(vec![
        member("folio", &Value::from(c.page().folio.as_str())),
        member("zoom", &Value::from(crate::canvas::round_tenth(c.zoom() * 100.0))),
        member("view_nm", &Value::from(c.view_nm().to_vec())),
        member("grid", &grid),
        member("pointer_nm", &pointer),
        member("hover", &hover),
        member("backend", &Value::from(shell.canvas_backend().label())),
        member("statistics", &Value::from(shell.frame_stats_shown())),
        member("renderer", &Value::from(renderer_word(shell))),
        member("cursor_nm", &cursor),
        member("cell", &cell),
        format!("\"link\":{link}"),
        format!("\"tool\":{}", tool_json(shell)),
        format!("\"snap\":{}", snap_json(shell)),
        member(
            "selection",
            &Value::from(
                shell
                    .selection()
                    .items
                    .iter()
                    .map(|e| e.0.to_string())
                    .collect::<Vec<_>>(),
            ),
        ),
        format!("\"preview\":{}", preview_json(shell)),
        member("overlay", &Value::from(shell.tool_overlay().len())),
        member(
            "link_preview",
            &shell
                .link_preview()
                .map_or(Value::Null, |lp| Value::from(lp.target.folio.as_str())),
        ),
        format!("\"ghost\":{}", ghost_json(shell)),
        format!("\"picker\":{}", picker_json(shell)),
        format!("\"route\":{}", route_json(shell)),
        format!("\"junction_editor\":{}", junction_editor_json(shell)),
    ])
}

/// The `route` member of the canvas: `null`, or `{"from", "bends", "points", "end"}`.
fn route_json(shell: &Frame) -> String {
    match shell.tool().route_info() {
        None => "null".to_owned(),
        Some(r) => object(vec![
            member("from", &Value::from(r.from)),
            member("bends", &Value::from(r.bends)),
            member("points", &Value::from(r.points)),
            member("end", &r.end.map_or(Value::Null, Value::from)),
        ]),
    }
}

/// The `junction_editor` member of the canvas: `null`, or `{"junction" (its frame cell), "style",
/// "wiring", "sequence"}`.
fn junction_editor_json(shell: &Frame) -> String {
    match shell.junction_editor() {
        None => "null".to_owned(),
        Some(e) => object(vec![
            member("junction", &Value::from(e.cell.as_str())),
            member("style", &Value::from(e.style.as_str())),
            member("wiring", &Value::from(e.wiring.as_str())),
            member("sequence", &Value::from(e.sequence_labels())),
        ]),
    }
}

/// The `ghost` member of the canvas: `null`, or `{"kind": "place", "symbol", "variant",
/// "rep_type", "at_nm", "target", "tag", "hints", "wires"}` (`wires` the proposals the commit connects),
/// `{"kind": "move", "count", "steps"}` or `{"kind": "exchange", "symbol", "unmapped"}`, and the part 4b forms
/// (`text`, `graphic`, `marker`, `structure_box`) and part 5's `image`.
fn ghost_json(shell: &Whole) -> String {
    use crate::tools::Ghost;
    match shell.tool_ghost() {
        None => "null".to_owned(),
        Some(Ghost::Place {
            symbol,
            variant,
            rep_type,
            at_nm,
            target,
            tag,
            hints,
            proposals,
            ..
        }) => object(vec![
            member("kind", &Value::from("place")),
            member("symbol", &Value::from(symbol)),
            member("variant", &Value::from(variant.to_string())),
            member("rep_type", &Value::from(rep_type)),
            member(
                "at_nm",
                &at_nm.map_or(Value::Null, |(x, y)| Value::from(vec![x, y])),
            ),
            member("target", &Value::from(target)),
            member("tag", &tag.map_or(Value::Null, Value::from)),
            member("hints", &Value::from(hints)),
            // The wires the commit draws, before it: `"<cp>" -> "<target>"` each (a split names its segment).
            member(
                "wires",
                &Value::from(
                    proposals
                        .iter()
                        .map(|(cp, t)| match t {
                            Some(t) => format!("{cp} -> \"{t}\""),
                            None => format!("{cp} -> segment"),
                        })
                        .collect::<Vec<_>>(),
                ),
            ),
        ]),
        Some(Ghost::Move { count, steps, .. }) => object(vec![
            member("kind", &Value::from("move")),
            member("count", &Value::from(count)),
            member("steps", &Value::from(vec![steps.0, steps.1])),
        ]),
        Some(Ghost::Paste {
            records,
            at_nm,
            dropped,
            ..
        }) => object(vec![
            member("kind", &Value::from("paste")),
            member("records", &Value::from(records)),
            member(
                "at_nm",
                &at_nm.map_or(Value::Null, |(x, y)| Value::from(vec![x, y])),
            ),
            member("dropped", &Value::from(dropped)),
        ]),
        Some(Ghost::Exchange {
            symbol,
            name: _,
            unmapped,
        }) => object(vec![
            member("kind", &Value::from("exchange")),
            member("symbol", &Value::from(symbol)),
            member("unmapped", &Value::from(unmapped)),
        ]),
        // The IP tool's ghost.
        Some(Ghost::Ip {
            name,
            direction,
            star,
            at_nm,
            external,
            connects,
        }) => object(vec![
            member("kind", &Value::from("ip")),
            member("name", &Value::from(name)),
            member("direction", &Value::from(direction)),
            member("star", &Value::from(star)),
            member(
                "at_nm",
                &at_nm.map_or(Value::Null, |(x, y)| Value::from(vec![x, y])),
            ),
            // The external reference's printed text, as the describe line prints it.
            member("external", &external.map_or(Value::Null, Value::from)),
            // The pin a click connects the point to, `null` where it places it free.
            member("connects", &connects.map_or(Value::Null, Value::from)),
        ]),
        // The Supply tool's marks: the pin each joins, by the mark's name.
        Some(Ghost::Supply { at_nm, joins }) => object(vec![
            member("kind", &Value::from("supply")),
            member(
                "at_nm",
                &at_nm.map_or(Value::Null, |(x, y)| Value::from(vec![x, y])),
            ),
            member(
                "joins",
                &Value::from(
                    joins
                        .into_iter()
                        .map(|(mark, pin)| Value::from(vec![mark, pin]))
                        .collect::<Vec<_>>(),
                ),
            ),
        ]),
        Some(Ghost::Box { outline, cps, .. }) => object(vec![
            member("kind", &Value::from("box")),
            member("outline", &Value::from(outline)),
            member("cps", &Value::from(cps)),
        ]),
        // The Text tool's ghost.
        Some(Ghost::Text { at_nm, text, bind }) => object(vec![
            member("kind", &Value::from("text")),
            member(
                "at_nm",
                &at_nm.map_or(Value::Null, |(x, y)| Value::from(vec![x, y])),
            ),
            member("text", &Value::from(text)),
            member("bind", &bind.map_or(Value::Null, Value::from)),
        ]),
        Some(Ghost::Graphic {
            shape,
            points,
            anticlockwise,
        }) => object(vec![
            member("kind", &Value::from("graphic")),
            member("shape", &Value::from(shape)),
            member("points", &Value::from(points)),
            member("anticlockwise", &Value::from(anticlockwise)),
        ]),
        // The Wire marker tool's group and the Structure box tool's outline.
        Some(Ghost::Marker { connections, text }) => object(vec![
            member("kind", &Value::from("marker")),
            member("connections", &Value::from(connections)),
            member("text", &text.map_or(Value::Null, Value::from)),
        ]),
        Some(Ghost::StructureBox { outline }) => object(vec![
            member("kind", &Value::from("structure_box")),
            member("outline", &Value::from(outline)),
        ]),
        // The Image tool's ghost.
        Some(Ghost::Image { asset }) => object(vec![
            member("kind", &Value::from("image")),
            member("asset", &asset.map_or(Value::Null, Value::from)),
        ]),
        // `{"kind": "layout", "device", "carrier", "mode", "at_nm", "moved", "refused"}`; `at_nm`
        // is a rail's left edge `[s]` or the plate pose's `[u, v]`, surface nm.
        Some(Ghost::Layout {
            device,
            carrier,
            mode,
            at,
            moved,
            refused,
        }) => {
            let n = |v: i128| Value::from(i64::try_from(v).unwrap_or(0));
            let at_nm = match at.1 {
                Some(v) => Value::from(vec![n(at.0), n(v)]),
                None => Value::from(vec![n(at.0)]),
            };
            object(vec![
                member("kind", &Value::from("layout")),
                member("device", &Value::from(device)),
                member("carrier", &Value::from(carrier)),
                member("mode", &Value::from(mode)),
                member("at_nm", &at_nm),
                member("moved", &Value::from(moved)),
                member("refused", &refused.map_or(Value::Null, Value::from)),
            ])
        }
        // `{"kind": "line", "carrier": "rail"|"duct", "from_nm", "to_nm"}`, surface nm;
        // `to_nm` is null before the first click.
        Some(Ghost::Line { kind, from, to }) => {
            let n = |v: i128| Value::from(i64::try_from(v).unwrap_or(0));
            object(vec![
                member("kind", &Value::from("line")),
                member("carrier", &Value::from(kind)),
                member("from_nm", &Value::from(vec![n(from.0), n(from.1)])),
                member(
                    "to_nm",
                    &to.map_or(Value::Null, |t| Value::from(vec![n(t.0), n(t.1)])),
                ),
            ])
        }
    }
}

/// The `picker` member of the canvas: `null`, or `{"mode", "filter", "rows", "row"}`.
fn picker_json(shell: &Whole) -> String {
    match shell.picker() {
        None => "null".to_owned(),
        Some(p) => object(vec![
            member("mode", &Value::from(p.mode.word())),
            member("filter", &Value::from(p.filter.as_str())),
            member("rows", &Value::from(p.rows.len())),
            member("row", &Value::from(p.row)),
        ]),
    }
}

/// The `tool` member of the canvas: `{"name", "state"}`.
fn tool_json(shell: &Frame) -> String {
    let tool = shell.tool();
    object(vec![
        member("name", &Value::from(tool.name())),
        member("state", &Value::from(tool.state())),
    ])
}

/// The `snap` member of the canvas: the snap indicator `{"kind", "at_nm", "label"}` or `null`.
fn snap_json(shell: &Whole) -> String {
    match shell.snap_indicator() {
        None => "null".to_owned(),
        Some(s) => object(vec![
            member("kind", &Value::from(s.kind.word())),
            member("at_nm", &Value::from(vec![s.at_nm.0, s.at_nm.1])),
            member("label", &s.label.as_deref().map_or(Value::Null, Value::from)),
        ]),
    }
}

/// The `preview` member of the canvas: `{"command", "state", "tags", "xrefs"}` or `null`.
fn preview_json(shell: &Frame) -> String {
    match (shell.preview_state(), shell.preview_status()) {
        (Some(p), Some(status)) => object(vec![
            member("command", &Value::from(p.name.as_str())),
            member("state", &Value::from(status.word())),
            member("tags", &Value::from(p.derived.tags.len())),
            member("xrefs", &Value::from(p.derived.xrefs.len())),
        ]),
        _ => "null".to_owned(),
    }
}

/// The `tabs` member as JSON text: `null` without a project, else `{"focused": [g, i], "groups": [[{"id", "folio",
/// "back", "forward"}, …], …]}` with the members in this order.
fn tabs_json(shell: &Frame) -> String {
    let Some(area) = shell.area() else {
        return "null".to_owned();
    };
    let groups: Vec<String> = area
        .groups
        .iter()
        .map(|g| {
            let tabs: Vec<String> = g
                .tabs
                .iter()
                .map(|t| {
                    object(vec![
                        member("id", &Value::from(t.id)),
                        member(
                            "folio",
                            &shell
                                .tab_row(t)
                                .map_or(Value::Null, |r| Value::from(r.folio.as_str())),
                        ),
                        member("back", &Value::from(t.history.back_len())),
                        member("forward", &Value::from(t.history.forward_len())),
                    ])
                })
                .collect();
            format!("[{}]", tabs.join(","))
        })
        .collect();
    object(vec![
        member(
            "focused",
            &Value::from(vec![area.focused, area.focused_group().active]),
        ),
        format!("\"groups\":[{}]", groups.join(",")),
    ])
}

/// The `navigator` member as JSON text: `null` without a project, else `{"mode", "sort", "filter", "row"}`; `row` is
/// the key the row cursor was moved to, `null` while it follows the current page.
fn navigator_json(shell: &Frame) -> String {
    if !shell.has_project() {
        return "null".to_owned();
    }
    let nav = shell.navigator();
    let row = nav
        .moved_row(&shell.navigator_rows())
        .map_or(Value::Null, Value::from);
    object(vec![
        member("mode", &Value::from(nav.mode.word())),
        member("sort", &Value::from(nav.sort.word())),
        member("filter", &Value::from(nav.filter.as_str())),
        member("row", &row),
    ])
}

/// The `canvas_backend` setting as the transcript and the describe text name it: `auto` or `cpu`.
pub fn renderer_word(shell: &Frame) -> &'static str {
    if shell.cpu_canvas_setting() { "cpu" } else { "auto" }
}

/// The summary line of the open preview card as the window shows it (the card's own summary string), or `None`
/// without a card: a failed card prints its failure; a bulk or table card, which the window shows only in the Preview
/// tab, prints that tab's title and summary line, `<title> · <summary>` (`Whole::preview_summary`).
pub fn card_summary(shell: &Whole) -> Option<String> {
    use crate::shell::CardOrigin;
    let card = shell.property_grid().card()?;
    // A macro card's line ends with its conflicts, also when a prevent rule refused it.
    if let Some(m) = card.origin.macro_insert() {
        let head = match card.failed_lead() {
            Some(lead) => match lead.rule {
                Some(rule) => format!(
                    "{} · {}",
                    lead.text,
                    strings::format(key!("card-failed-rule"), &[&rule])
                ),
                None => lead.text,
            },
            None => format!(
                "{} · {}",
                strings::format(
                    key!("preview-title"),
                    &[strings::command_title(&card.preview.name)]
                ),
                shell.preview_summary().unwrap_or_default()
            ),
        };
        let conflicts = if m.conflicts.is_empty() {
            strings::text(key!("macro-no-conflicts")).to_owned()
        } else {
            ew_l10n::listed(&m.conflict_lines())
        };
        return Some(format!("{head} · {conflicts}"));
    }
    // The paste choice card's line is its lead and its copies.
    if let CardOrigin::PasteVersions(choice) = &card.origin {
        let rows: Vec<String> = choice
            .conflicts
            .iter()
            .map(crate::properties::PasteChoice::conflict_text)
            .collect();
        return Some(format!(
            "{} · {}",
            strings::text(key!("card-paste-versions-title")),
            rows.join("; ")
        ));
    }
    // A table import card's line is its title and its counts, also when no cell applies.
    if let CardOrigin::TableImport(c) = &card.origin
        && (c.import.command.is_none() || card.preview.result.is_ok())
    {
        return Some(format!(
            "{} · {}",
            strings::format(key!("table-import-title"), &[&c.source]),
            c.counts_line()
        ));
    }
    // A failed card's lead as the window shows it (a table card's gesture that cannot run: its reason alone).
    if let Some(lead) = card.failed_lead() {
        return Some(lead.text);
    }
    Some(match &card.origin {
        CardOrigin::Properties(_) => crate::properties::card_line(card),
        CardOrigin::Find { .. } => crate::properties::find_line(card),
        CardOrigin::Reorder { notices } => crate::properties::reorder_line(card, notices),
        CardOrigin::QuickFix { .. } => crate::properties::fix_line(card),
        // The Preview tab's title (a table card's gesture title with its counts, as its pane's card has it) and its
        // summary line, as the window shows them.
        CardOrigin::Bulk { .. }
        | CardOrigin::Table { .. }
        | CardOrigin::Parts(_)
        | CardOrigin::PasteVersions(_)
        | CardOrigin::PasteUpdate { .. }
        | CardOrigin::TableImport(_)
        | CardOrigin::Route { .. }
        | CardOrigin::Cabinet(_)
        | CardOrigin::Wires(_)
        | CardOrigin::Pages(_)
        | CardOrigin::Fluid(_) => format!(
            "{} · {}",
            shell.table_gesture().map_or_else(
                || strings::format(key!("preview-title"), &[&card.command()]),
                |g| g.title()
            ),
            shell.preview_summary().unwrap_or_default()
        ),
    })
}

/// What one executed step produced.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct StepResult {
    /// The transcript line of the step (no newline).
    pub line: String,
    /// Whether the step is done.
    pub ok: bool,
}

/// The action that expects its inner step to be refused.
pub const EXPECT_REFUSED: &str = "script.expect_refused";

/// The action that expects its inner step to fail.
pub const EXPECT_FAILED: &str = "script.expect_failed";

/// Runs one action as a step does: refused when its enabling rule says so, else the extension's or the shell's.
fn step_outcome(
    shell: &mut ShellModel,
    ext: &mut dyn StepExtension,
    action: &str,
    params: &Value,
) -> Outcome {
    let empty = Map::new();
    let map = params.as_object().unwrap_or(&empty);
    // Said where a person would read it, as the window says it ([`ShellModel::run_said`]): the step's state shows the
    // toast, the status line or the banner of a refusal or a failure.
    shell.run_said(
        Some(action),
        |shell| match actions::find(action).map(|m| actions::enabled_with(m, shell, map)) {
            Some(Err(reason_key)) => Outcome::Refused { reason: reason_key },
            _ => match ext.handle(shell, action, params) {
                Some(outcome) => outcome,
                None => shell.dispatch(action, params),
            },
        },
        |_| false,
    )
}

/// Runs the inner step of `script.expect_refused`: the refusal's key when it is refused, else the step's failure
/// (an accepted step fails with `message-expected-refusal`; a malformed inner step with
/// `message-expect-refused-inner`, and the inner step does not run).
fn expect_refused(
    shell: &mut ShellModel,
    ext: &mut dyn StepExtension,
    params: &Value,
) -> Result<ew_api::Text, Outcome> {
    let inner_fail = |key: Key<'_>| Outcome::Failed {
        message: strings::text(key).to_owned(),
    };
    let action = match params.get("action").and_then(Value::as_str) {
        Some(a) if a != EXPECT_REFUSED && a != EXPECT_FAILED && actions::find(a).is_some() => a.to_owned(),
        _ => return Err(inner_fail(key!("message-expect-refused-inner"))),
    };
    let inner = match params.get("params") {
        None => Value::Object(Map::new()),
        Some(p @ Value::Object(_)) => p.clone(),
        Some(_) => return Err(inner_fail(key!("message-expect-refused-inner"))),
    };
    match step_outcome(shell, ext, &action, &inner) {
        Outcome::Refused { reason: reason_key } => Ok(reason_key),
        Outcome::Done => Err(inner_fail(key!("message-expected-refusal"))),
        failed @ Outcome::Failed { .. } => Err(failed),
    }
}

/// Runs the inner step of `script.expect_failed`: the failure's text when it fails, else the step's failure
/// (a done or refused step fails with `message-expected-failure`; a malformed inner step with
/// `message-expect-failed-inner`, and the inner step does not run).
fn expect_failed(
    shell: &mut ShellModel,
    ext: &mut dyn StepExtension,
    params: &Value,
) -> Result<String, Outcome> {
    let inner_fail = |key: Key<'_>| Outcome::Failed {
        message: strings::text(key).to_owned(),
    };
    let action = match params.get("action").and_then(Value::as_str) {
        Some(a) if a != EXPECT_REFUSED && a != EXPECT_FAILED && actions::find(a).is_some() => a.to_owned(),
        _ => return Err(inner_fail(key!("message-expect-failed-inner"))),
    };
    let inner = match params.get("params") {
        None => Value::Object(Map::new()),
        Some(p @ Value::Object(_)) => p.clone(),
        Some(_) => return Err(inner_fail(key!("message-expect-failed-inner"))),
    };
    match step_outcome(shell, ext, &action, &inner) {
        Outcome::Failed { message } => Ok(message),
        Outcome::Done | Outcome::Refused { .. } => Err(inner_fail(key!("message-expected-failure"))),
    }
}

/// Runs step number `number` (1-based) and returns its transcript line.
pub fn run_step(
    shell: &mut ShellModel,
    ext: &mut dyn StepExtension,
    number: usize,
    step: &Step,
) -> StepResult {
    // The ends of the jobs that finished since the last step are taken first.
    shell.poll_jobs();
    // The project and revision before the step, so that a done step answers with what it changed.
    let before = shell.epoch_rev();
    // `script.expect_refused` runs its inner step and is done exactly when that step is refused; the refusal's
    // key stays in `reason` (with its sentence) so the transcript says which refusal was met.
    // `script.expect_failed` likewise, the failure's text staying in `message`.
    let (outcome, met_refusal, met_failure) = if step.action == EXPECT_REFUSED {
        match expect_refused(shell, ext, &step.params) {
            Ok(reason_key) => (Outcome::Done, Some(reason_key), None),
            Err(outcome) => (outcome, None, None),
        }
    } else if step.action == EXPECT_FAILED {
        match expect_failed(shell, ext, &step.params) {
            Ok(message) => (Outcome::Done, None, Some(message)),
            Err(outcome) => (outcome, None, None),
        }
    } else {
        (step_outcome(shell, ext, &step.action, &step.params), None, None)
    };
    let (word, reason, message) = match &outcome {
        Outcome::Done => (
            "done",
            met_refusal.as_ref().map_or(Value::Null, |k| Value::from(k.key())),
            met_failure.map_or(Value::Null, Value::from),
        ),
        Outcome::Refused { reason: reason_key } => ("refused", Value::from(reason_key.key()), Value::Null),
        Outcome::Failed { message } => ("failed", Value::Null, Value::from(message.as_str())),
    };
    // G-PP triage row 10: the sentence of a refusal's key beside the key (which stays as it is: recordings compare
    // `reason` by key), and the summary of a preview card the step leaves pending.
    let refusal = match &outcome {
        Outcome::Refused { reason: reason_key } => Some(reason_key.clone()),
        Outcome::Done => met_refusal,
        Outcome::Failed { .. } => None,
    };
    let reason_text = refusal.map_or(Value::Null, |reason| Value::from(strings::render(&reason)));
    let pending = card_summary(shell).map_or(Value::Null, Value::from);
    let mut members = vec![
        member("step", &Value::from(number)),
        member("action", &Value::from(step.action.as_str())),
        member("outcome", &Value::from(word)),
        member("reason", &reason),
        member("reason_text", &reason_text),
        member("message", &message),
        member("pending", &pending),
        format!("\"state\":{}", state_json(shell)),
    ];
    if step.action == "ui.describe" && outcome == Outcome::Done {
        members.push(member("describe", &Value::from(crate::describe::describe(shell))));
    }
    // `ui.actions` carries the action list in the same member.
    if step.action == "ui.actions" && outcome == Outcome::Done {
        members.push(member("describe", &Value::from(crate::describe::actions(shell))));
    }
    // A done step that changed the same project answers with what it changed, the undo steps it
    // committed in words (a finished wire, a chosen part), never a bare "done".
    if outcome == Outcome::Done
        && let Some((epoch, rev)) = before
        && shell.epoch_rev().is_some_and(|(e, now)| e == epoch && now > rev)
    {
        let changed = shell.changes_since(rev);
        if !changed.is_empty() {
            members.push(member("changed", &Value::from(changed)));
        }
    }
    // The page a documentation request opens, so that the installed tree's run proves the guide
    // is found.
    if step.action == "help.documentation" && outcome == Outcome::Done {
        let page = shell.doc_request().and_then(|r| r.page.as_deref());
        members.push(member("doc", &page.map_or(Value::Null, Value::from)));
    }
    // `page.describe` carries the page's text in the same member.
    if step.action == "page.describe" {
        let text = shell.take_page_text();
        if let (Outcome::Done, Some(text)) = (&outcome, text) {
            members.push(member("describe", &Value::from(text)));
        }
    }
    // Every UUID of the line becomes its alias `@n`, numbered in the order of first appearance in the output; a path
    // under the run's working folder is written relative to it.
    StepResult {
        line: without_location(&shell.alias_text(&object(members))),
        ok: outcome == Outcome::Done,
    }
}

/// `line` with the run's working folder, wherever a path in it starts with that folder, written `.` (a toast of an
/// export names the folder its file went to): a transcript names no location of the machine it ran on (the module
/// text), so two runs in two folders give equal bytes and a transcript reads the same elsewhere. A path outside the
/// working folder stays as it is; the root of a drive is no working folder to cut.
fn without_location(line: &str) -> String {
    let Some(folder) = std::env::current_dir()
        .ok()
        .filter(|d| d.parent().is_some())
        .and_then(|d| serde_json::to_string(&d.display().to_string()).ok())
    else {
        return line.to_owned();
    };
    // The folder as the JSON line spells it (its backslashes escaped), without the quotes.
    let folder = &folder[1..folder.len() - 1];
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(at) = rest.find(folder) {
        let after = &rest[at + folder.len()..];
        // Only a whole folder: `C:\run\a` is not the start of `C:\run\ab`.
        let whole = after
            .chars()
            .next()
            .is_none_or(|c| !(c.is_alphanumeric() || c == '-' || c == '_'));
        out.push_str(&rest[..at]);
        out.push_str(if whole { "." } else { folder });
        rest = after;
    }
    out.push_str(rest);
    out
}

/// Runs a parsed script: the header, then every step until one is refused or fails, or `app.quit` is done.
///
/// With `keep_going` (`--keep-going`) a step that is not done is written as before and the run goes
/// on; the count of such steps is [`RunEnd::Completed`]'s `not_done`. Without it the first such step ends the run.
///
/// `sink` receives each transcript line (no newline) as it is produced. Returns how the run ended; an I/O error
/// of the sink is returned as is.
///
/// # Errors
///
/// The sink's error.
pub fn run(
    shell: &mut ShellModel,
    ext: &mut dyn StepExtension,
    steps: &[Step],
    keep_going: bool,
    sink: &mut dyn FnMut(&str) -> io::Result<()>,
) -> io::Result<RunEnd> {
    shell.reset_aliases();
    sink(&transcript_header(&shell.config().app_version.clone()))?;
    let mut not_done = 0;
    for (i, step) in steps.iter().enumerate() {
        let result = run_step(shell, ext, i + 1, step);
        sink(&result.line)?;
        if !result.ok {
            if !keep_going {
                return Ok(RunEnd::StepFailed { step: i + 1 });
            }
            not_done += 1;
        }
        if shell.should_quit() {
            return Ok(RunEnd::Completed {
                quit: i + 1 < steps.len(),
                not_done,
            });
        }
    }
    Ok(RunEnd::Completed {
        quit: false,
        not_done,
    })
}

/// Runs a script that arrives line by line (a pipe), one transcript line per step, as the lines come in.
///
/// A line that is not valid ends the run with [`RunEnd::Usage`]; steps before it have run. `keep_going` is as for
/// [`run`]: a step that is not done does not end the run (a usage error still does).
///
/// # Errors
///
/// The sink's error or the line source's.
pub fn run_stream(
    shell: &mut ShellModel,
    ext: &mut dyn StepExtension,
    lines: &mut dyn Iterator<Item = io::Result<String>>,
    keep_going: bool,
    sink: &mut dyn FnMut(&str) -> io::Result<()>,
) -> io::Result<RunEnd> {
    shell.reset_aliases();
    sink(&transcript_header(&shell.config().app_version.clone()))?;
    let mut parser = ScriptParser::new();
    let mut number = 0;
    let mut not_done = 0;
    for raw in lines {
        let raw = raw?;
        let step = match parser.feed(&raw) {
            Ok(None) => continue,
            Ok(Some(step)) => step,
            Err(e) => return Ok(RunEnd::Usage(e)),
        };
        number += 1;
        let result = run_step(shell, ext, number, &step);
        sink(&result.line)?;
        if !result.ok {
            if !keep_going {
                return Ok(RunEnd::StepFailed { step: number });
            }
            not_done += 1;
        }
        if shell.should_quit() {
            return Ok(RunEnd::Completed { quit: true, not_done });
        }
    }
    Ok(match parser.finish() {
        Ok(()) => RunEnd::Completed {
            quit: false,
            not_done,
        },
        Err(e) => RunEnd::Usage(e),
    })
}

/// The `ew.cmdlog/1` text of the committed `command.run` steps of the shell (`--record`): a header labelled
/// `recorded by elektrawatt <version>`, then one `{"cmd":..,"params":..}` line per step in commit order.
pub fn record_log(shell: &Frame) -> String {
    let mut out = String::new();
    out.push_str(&object(vec![
        member("$schema", &Value::from(ew_api::CMDLOG_SCHEMA)),
        member(
            "label",
            &Value::from(format!("recorded by elektrawatt {}", shell.config().app_version)),
        ),
    ]));
    out.push('\n');
    for step in shell.recorded_commands() {
        out.push_str(&object(vec![
            member("cmd", &Value::from(step.cmd.as_str())),
            member("params", &step.params),
        ]));
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEADER: &str = r#"{"$schema":"ew.uiscript/1","label":"t"}"#;

    /// Parses `text` and runs it on a fresh shell without `--keep-going`: the end of the run and its transcript.
    fn run_text(text: &str) -> (RunEnd, Vec<String>) {
        let mut shell = ShellModel::for_tests();
        let steps = parse(text).unwrap();
        let mut lines = Vec::new();
        let end = run(&mut shell, &mut NoExtension, &steps, false, &mut |l| {
            lines.push(l.to_owned());
            Ok(())
        })
        .unwrap();
        (end, lines)
    }

    /// Steps with their lines; a blank line and a comment line (a session record's outcome) are no step but count.
    #[test]
    fn a_script_parses_into_steps() {
        let text = format!(
            "{HEADER}\n\n{}\n# done\n  # refused reason-no-project\n{}\n",
            r#"{"action":"file.open","params":{"dir":"x"}}"#, r#"{"action":"edit.undo"}"#
        );
        let steps = parse(&text).unwrap();
        assert_eq!(steps.len(), 2);
        assert_eq!(steps[0].action, "file.open");
        assert_eq!(steps[0].line, 3);
        assert_eq!(steps[1].line, 6);
        assert_eq!(steps[1].params, serde_json::json!({}));
    }

    #[test]
    fn a_missing_or_foreign_header_is_malformed() {
        assert!(matches!(
            parse(r#"{"action":"edit.undo"}"#),
            Err(ScriptError::Malformed { line: 1, .. })
        ));
        assert!(matches!(
            parse(r#"{"$schema":"ew.cmdlog/1"}"#),
            Err(ScriptError::Malformed { line: 1, .. })
        ));
        assert!(matches!(parse(""), Err(ScriptError::Malformed { .. })));
        assert!(matches!(
            parse("not json"),
            Err(ScriptError::Malformed { line: 1, .. })
        ));
    }

    #[test]
    fn unknown_members_and_unknown_actions_are_errors_before_any_step() {
        let bad_member = format!("{HEADER}\n{}", r#"{"action":"edit.undo","extra":1}"#);
        assert!(matches!(
            parse(&bad_member),
            Err(ScriptError::Malformed { line: 2, .. })
        ));
        let bad_params = format!("{HEADER}\n{}", r#"{"action":"edit.undo","params":[1]}"#);
        assert!(matches!(parse(&bad_params), Err(ScriptError::Malformed { .. })));
        let unknown = format!(
            "{HEADER}\n{}\n{}",
            r#"{"action":"edit.undo"}"#, r#"{"action":"no.such"}"#
        );
        assert_eq!(
            parse(&unknown),
            Err(ScriptError::UnknownAction {
                line: 3,
                id: "no.such".into()
            })
        );
    }

    #[test]
    fn a_refused_step_stops_the_run_with_exit_code_one() {
        let text = format!(
            "{HEADER}\n{}\n{}\n",
            r#"{"action":"file.save"}"#, r#"{"action":"help.about"}"#
        );
        let (end, lines) = run_text(&text);
        assert_eq!(end, RunEnd::StepFailed { step: 1 });
        assert_eq!(end.exit_code(), 1);
        // The header and the refused step; the second step did not run.
        assert_eq!(lines.len(), 2);
        let step: Value = serde_json::from_str(&lines[1]).unwrap();
        assert_eq!(step["outcome"], "refused");
        assert_eq!(step["reason"], "reason-no-project");
        // G-PP triage row 10: the key's sentence stands beside the key.
        assert_eq!(step["reason_text"], strings::text(key!("reason-no-project")));
        assert_ne!(step["reason_text"], "?");
        assert_eq!(step["pending"], Value::Null);
        assert_eq!(step["state"]["project"], Value::Null);
        assert_eq!(step["state"]["title"], "ElektraWatt");
    }

    #[test]
    fn expect_refused_meets_a_refusal_and_the_run_goes_on() {
        let text = format!(
            "{HEADER}
{}
{}
",
            r#"{"action":"script.expect_refused","params":{"action":"file.save"}}"#,
            r#"{"action":"help.about"}"#
        );
        let (end, lines) = run_text(&text);
        assert_eq!(end.exit_code(), 0);
        assert_eq!(lines.len(), 3);
        let step: Value = serde_json::from_str(&lines[1]).unwrap();
        assert_eq!(step["action"], "script.expect_refused");
        assert_eq!(step["outcome"], "done");
        assert_eq!(step["reason"], "reason-no-project");
        assert_eq!(step["reason_text"], strings::text(key!("reason-no-project")));
        let next: Value = serde_json::from_str(&lines[2]).unwrap();
        assert_eq!(next["outcome"], "done");
    }

    #[test]
    fn expect_refused_fails_when_the_step_is_accepted_or_malformed() {
        for (inner, message) in [
            (
                r#"{"action":"help.about"}"#,
                "expected a refusal, but the step was accepted",
            ),
            (
                r#"{"action":"no.such"}"#,
                strings::text(key!("message-expect-refused-inner")),
            ),
            (
                r#"{"action":"file.save","params":3}"#,
                strings::text(key!("message-expect-refused-inner")),
            ),
        ] {
            let text = format!(
                "{HEADER}
{{\"action\":\"script.expect_refused\",\"params\":{inner}}}
{}
",
                r#"{"action":"help.about"}"#
            );
            let (end, lines) = run_text(&text);
            assert_eq!(end, RunEnd::StepFailed { step: 1 }, "{inner}");
            let step: Value = serde_json::from_str(&lines[1]).unwrap();
            assert_eq!(step["outcome"], "failed", "{inner}");
            assert_eq!(step["reason"], Value::Null, "{inner}");
            assert_eq!(step["message"], message, "{inner}");
        }
    }

    /// `script.expect_failed` is done when its inner step fails, the failure's text in `message`, and the run
    /// goes on; a done, refused or malformed inner step makes it fail.
    #[test]
    fn expect_failed_meets_a_failure_and_the_run_goes_on() {
        let failing = r#"{"action":"script.expect_failed","params":{"action":"script.expect_refused"}}"#;
        let text = format!("{HEADER}\n{failing}\n{}\n", r#"{"action":"help.about"}"#);
        let (end, lines) = run_text(&text);
        // The inner `script.expect_refused` is malformed for `expect_failed` (an `expect_*` cannot be the inner step).
        assert_eq!(end, RunEnd::StepFailed { step: 1 });
        let step: Value = serde_json::from_str(&lines[1]).unwrap();
        assert_eq!(
            step["message"],
            "script.expect_failed needs `action`, an action ID other than script.expect_refused and \
             script.expect_failed, and `params` as an object"
        );
        for (inner, outcome, message) in [
            (
                r#"{"action":"file.open","params":{"dir":"\u0000"}}"#,
                "done",
                Value::Null,
            ),
            (
                r#"{"action":"help.about"}"#,
                "failed",
                Value::from("expected a failure, but the step did not fail"),
            ),
            (
                r#"{"action":"file.save"}"#,
                "failed",
                Value::from("expected a failure, but the step did not fail"),
            ),
        ] {
            let text = format!(
                "{HEADER}\n{{\"action\":\"script.expect_failed\",\"params\":{inner}}}\n{}\n",
                r#"{"action":"help.about"}"#
            );
            let (_, lines) = run_text(&text);
            let step: Value = serde_json::from_str(&lines[1]).unwrap();
            assert_eq!(step["outcome"], outcome, "{inner}: {step}");
            assert_eq!(step["reason"], Value::Null, "{inner}");
            if outcome == "done" {
                assert!(step["message"].is_string(), "{inner}: {step}");
                assert_eq!(lines.len(), 3, "the run goes on");
            } else {
                assert_eq!(step["message"], message, "{inner}");
            }
        }
    }

    #[test]
    fn the_transcript_members_are_in_the_documented_order() {
        let (_, lines) = run_text(&format!("{HEADER}\n{}\n", r#"{"action":"ui.describe"}"#));
        assert!(lines[0].starts_with(r#"{"$schema":"ew.uitranscript/1","version":""#));
        let order = [
            "\"step\"",
            "\"action\"",
            "\"outcome\"",
            "\"reason\"",
            "\"reason_text\"",
            "\"message\"",
            "\"pending\"",
            "\"state\"",
            "\"describe\"",
        ];
        let at: Vec<usize> = order.iter().map(|k| lines[1].find(k).unwrap()).collect();
        assert!(at.windows(2).all(|w| w[0] < w[1]), "{}", lines[1]);
        let state_order = [
            "\"title\"",
            "\"project\"",
            "\"access\"",
            "\"dirty\"",
            "\"page\"",
            "\"page_index\"",
            "\"page_count\"",
            "\"can_undo\"",
            "\"can_redo\"",
            "\"banner\"",
            "\"status\"",
            "\"canvas\"",
        ];
        let state = &lines[1][lines[1].find("\"state\"").unwrap()..];
        let at: Vec<usize> = state_order.iter().map(|k| state.find(k).unwrap()).collect();
        assert!(at.windows(2).all(|w| w[0] < w[1]), "{state}");
    }

    #[test]
    fn a_stream_runs_each_line_as_it_arrives() {
        let mut shell = ShellModel::for_tests();
        let input = [
            HEADER.to_owned(),
            r#"{"action":"help.about"}"#.to_owned(),
            r#"{"action":"no.such"}"#.to_owned(),
            r#"{"action":"ui.dismiss"}"#.to_owned(),
        ];
        let mut lines = input.into_iter().map(Ok);
        let mut out = Vec::new();
        let end = run_stream(&mut shell, &mut NoExtension, &mut lines, false, &mut |l| {
            out.push(l.to_owned());
            Ok(())
        })
        .unwrap();
        assert!(matches!(
            end,
            RunEnd::Usage(ScriptError::UnknownAction { line: 3, .. })
        ));
        assert_eq!(end.exit_code(), 2);
        // The header and the one step that ran before the bad line.
        assert_eq!(out.len(), 2);
    }

    #[test]
    fn quit_ends_the_script() {
        let mut shell = ShellModel::for_tests();
        let steps = parse(&format!(
            "{HEADER}\n{}\n{}\n",
            r#"{"action":"app.quit"}"#, r#"{"action":"help.about"}"#
        ))
        .unwrap();
        let end = run(&mut shell, &mut NoExtension, &steps, false, &mut |_| Ok(())).unwrap();
        assert_eq!(
            end,
            RunEnd::Completed {
                quit: true,
                not_done: 0
            }
        );
        assert_eq!(end.exit_code(), 0);
    }

    /// With `--keep-going` a refused step in the middle does not end the run; every step has its line
    /// and the exit code is 1. Without the flag the transcript is today's: it stops at the refusal.
    #[test]
    fn keep_going_runs_a_script_past_a_refused_step() {
        let text = format!(
            "{HEADER}\n{}\n{}\n{}\n",
            r#"{"action":"help.about"}"#, r#"{"action":"file.save"}"#, r#"{"action":"ui.dismiss"}"#
        );
        let steps = parse(&text).unwrap();
        let go = |keep_going: bool| {
            let mut shell = ShellModel::for_tests();
            let mut lines = Vec::new();
            let end = run(&mut shell, &mut NoExtension, &steps, keep_going, &mut |l| {
                lines.push(l.to_owned());
                Ok(())
            })
            .unwrap();
            (end, lines)
        };
        let (end, kept) = go(true);
        assert_eq!(
            end,
            RunEnd::Completed {
                quit: false,
                not_done: 1
            }
        );
        assert_eq!(end.exit_code(), 1);
        // The header and the three steps, the refused one in the middle.
        assert_eq!(kept.len(), 4);
        assert!(kept[2].contains(r#""outcome":"refused""#));
        assert!(kept[3].contains(r#""action":"ui.dismiss""#) && kept[3].contains(r#""outcome":"done""#));
        let (end, stopped) = go(false);
        assert_eq!(end, RunEnd::StepFailed { step: 2 });
        assert_eq!(stopped.len(), 3);
        // The lines the two runs share are equal byte for byte.
        assert_eq!(stopped[..], kept[..3]);
        // The same through the stream runner.
        let mut shell = ShellModel::for_tests();
        let mut input = text.lines().map(|l| Ok(l.to_owned()));
        let mut out = Vec::new();
        let end = run_stream(&mut shell, &mut NoExtension, &mut input, true, &mut |l| {
            out.push(l.to_owned());
            Ok(())
        })
        .unwrap();
        assert_eq!(
            end,
            RunEnd::Completed {
                quit: false,
                not_done: 1
            }
        );
        assert_eq!(out, kept);
        // A usage error still ends the run, whatever the flag.
        let mut shell = ShellModel::for_tests();
        let mut bad = [HEADER, r#"{"action":"no.such"}"#]
            .into_iter()
            .map(|l| Ok(l.to_owned()));
        let end = run_stream(&mut shell, &mut NoExtension, &mut bad, true, &mut |_| Ok(())).unwrap();
        assert_eq!(end.exit_code(), 2);
    }
}
