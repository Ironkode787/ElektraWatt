// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The actions of the symbol editor (doc 07 §5.6) on its drawing, [`crate::shell::symbol_document::SymbolEditor`]: an
//! import, its history, its tools and selection, a test placement, the save. Where the drawing opens and what its next
//! step does is [`place`]'s.

use super::State;
use crate::notifications::{Note, NoteTone, back_to_editor};
use crate::shell::Frame;
use crate::shell::symbol_document::{
    Clipboard, DISCIPLINES, Drawing, Item, SymbolEditor, TOOLS, Why, as_it_reads, damaged, edit_error,
    key_from_name, key_of_name, library_error, name_words, nm, symbol_error, text, why,
};
use crate::shell::whole::{Area, run_handler};
use crate::shell::{Mode, Outcome, Prompt, failed};
use crate::{key, strings};
use ew_api::commands::{Command as _, EmbedLibraryCopies, PlaceSymbol};
use ew_api::symbols::{self, SymbolDraft};
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};

mod device_box;
mod place;
mod sheet;

/// The function types the editor offers for a symbol of `discipline` (one of [`DISCIPLINES`]), in the order of its list:
/// a valve for a fluid symbol, a contact or a coil for an electrical one, a port for a bus one; a black box for each.
pub fn function_kinds(discipline: &str) -> &'static [&'static str] {
    match discipline {
        "pneumatic" | "vacuum" | "hydraulic" => &["valve", "pole", "black_box"],
        "bus" => &["bus_port", "black_box"],
        _ => &[
            "no",
            "nc",
            "co",
            "coil",
            "pole",
            "terminal",
            "plc_io",
            "black_box",
        ],
    }
}

/// The direction a wire leaves a connection point at `pos` (nm) in: the way the line or path that ends nearest it,
/// within half a connection-grid step, points out of its other end (`up`, `right`, `down`, `left`); `None` where no
/// lead ends there.
fn lead_direction(draft: &SymbolDraft, [x, y]: [i64; 2]) -> Option<&'static str> {
    use symbols::schema::Primitive;
    let reach = draft.symbol.grid.at(1).map_or(2_000_000, |n| n.0 / 2);
    let xy = |p: &symbols::units::Pt2| (p.x.0, p.y.0);
    let ends = draft.symbol.graphics.iter().flat_map(|g| match g {
        Primitive::Line(l) => vec![(xy(&l.to), xy(&l.from)), (xy(&l.from), xy(&l.to))],
        Primitive::Polyline(l) if l.points.len() >= 2 => {
            let n = l.points.len();
            vec![
                (xy(&l.points[n - 1]), xy(&l.points[n - 2])),
                (xy(&l.points[0]), xy(&l.points[1])),
            ]
        }
        _ => Vec::new(),
    });
    let (end, other) = ends
        .map(|(end, other)| ((end.0 - x).abs().max((end.1 - y).abs()), end, other))
        .filter(|(d, ..)| *d <= reach)
        .min_by_key(|(d, ..)| *d)
        .map(|(_, end, other)| (end, other))?;
    let (dx, dy) = (end.0 - other.0, end.1 - other.1);
    Some(if dx.abs() >= dy.abs() {
        if dx >= 0 { "right" } else { "left" }
    } else if dy > 0 {
        "down"
    } else {
        "up"
    })
}

/// The style a new free text takes when none was chosen in the draft: the small style pin designations use
/// (`ew_scene`'s default for a connection point's designation).
const NEW_TEXT_STYLE: &str = "cp.small";

/// A suffix that only the same content repeats: FNV-1a over the draft's document, without its key and identity.
fn content_suffix(draft: &SymbolDraft) -> String {
    let mut d = draft.clone();
    d.key.clear();
    d.identity = None;
    let bytes = serde_json::to_vec(&d).unwrap_or_default();
    let hash = bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{hash:016x}")
}

/// The error of reading or writing a symbol file in the window's words: the reader's or the system's own message
/// (a parser's line and column, an operating system's error text) gives way to `words`, which say what a person
/// can do; a refusal that is already in words stays.
fn file_error(e: symbols::Error, words: strings::Key<'static>) -> Why {
    match e {
        symbols::Error::Input(_) => why(words, &[]),
        e => symbol_error(e),
    }
}

/// The error of an edit to the draft in the window's words.
// An edit the reader refuses is refused in words, never in the parser's (a text with no
// characters, say).
impl Area<State> {
    /// The drawing while Parts shows it, on its Drawing tab.
    pub fn symbol_editor(&self) -> Option<&SymbolEditor> {
        self.symbol_editor
            .as_ref()
            .filter(|e| e.shown && self.parts_place.as_deref().is_some_and(|p| !p.aside))
    }

    /// The drawing in hand with its history, also while Parts does not show it.
    pub fn kept_symbol_editor(&self) -> Option<&SymbolEditor> {
        self.symbol_editor.as_ref()
    }

    /// Why the drawing's action `symbol.<action>` does nothing now, in words, or `None` where it runs: what changes the
    /// drawing is refused while the drawing is not his to change, what acts on the selection while nothing is selected,
    /// a paste while nothing was copied. The action's own refusal and the context menu's greyed entry say it alike.
    pub fn symbol_refusal(&self, action: &str) -> Option<Why> {
        let editor = self.symbol_editor.as_ref()?;
        let changes = !matches!(
            action,
            "tool" | "variant" | "validate" | "select" | "copy" | "export" | "grid" | "what_filter"
        );
        if changes && let Some(locked) = &editor.locked {
            return Some(locked.clone());
        }
        match action {
            "copy" | "cut" | "delete" | "duplicate" if editor.selection.is_empty() => {
                Some(why(key!("symbol-nothing-selected"), &[]))
            }
            "paste" if self.state().symbol_clipboard.is_empty() => {
                Some(why(key!("symbol-nothing-copied"), &[]))
            }
            _ => None,
        }
    }

    /// The tiers a symbol is saved through: the sessions' (start's `configured_libraries`), else the user's;
    /// never tiers or an index in the working directory or beside the library.
    fn symbol_tiers(&self) -> Option<ew_api::library::LibraryTiers> {
        self.configured_libraries()
            .or_else(|| ew_api::library::LibraryTiers::for_user(Vec::new(), Vec::new()))
    }

    /// A path the user typed or picked: refused in words when empty, before any file system call; a relative path
    /// resolves against the default user library's folder, never the working directory.
    fn symbol_path(&self, text: &str, required: strings::Key<'static>) -> Result<PathBuf, Why> {
        if text.trim().is_empty() {
            return Err(why(required, &[]));
        }
        let path = Path::new(text);
        if path.is_absolute() {
            return Ok(path.to_path_buf());
        }
        let base = self.symbol_tiers().ok_or_else(|| why(required, &[]))?.user;
        std::path::absolute(base.join(path)).map_err(as_it_reads)
    }

    /// Text styles used by both the project and the editor preview.
    pub fn symbol_text_styles(&self) -> symbols::TextStyleTable {
        self.project
            .as_ref()
            .map_or_else(ew_api::output::new_project_text_style_table, |p| {
                ew_api::output::text_style_table(&p.session.query())
            })
    }

    /// The drawing's actions: an import, its history, its tools and selection, a test placement.
    pub(crate) fn act_symbol(&mut self, action: &str, p: &Map<String, Value>) -> Outcome {
        // In the window a missing path opens the house file picker.
        // An import's file is Import…'s (`parts.import {path}` on the Symbols shelf).
        let prompt = match action {
            "open" => Some(("parts.import", Prompt::OpenSymbol, "file", "path")),
            "export" => Some(("symbol.export", Prompt::SaveSymbol, "file", "file")),
            _ => None,
        };
        if let Some((name, prompt, param, asked)) = prompt
            && self.mode == Mode::Gui
            && !p.contains_key(param)
        {
            return self.need_path(name, prompt, asked, p);
        }
        if let Some(editor) = &mut self.symbol_editor {
            editor.offer_new_page = false;
        }
        // A bus symbol of his own keeps every text inside its body, clear of the sockets' ways out (doc 10 §2.7): an
        // edit that would put one elsewhere is taken back and refused in words.
        let bus_before = self
            .symbol_editor
            .as_ref()
            .filter(|e| matches!(e.purpose, Drawing::BusSymbol(_)))
            .map(|e| e.draft.symbol.clone())
            .filter(ew_api::texts_clear);
        let mut result = if action == "new_page" {
            self.place_published_on_new_page()
        } else {
            self.symbol_operation(action, p)
        };
        if let (Ok(()), Some(_), Some(editor)) = (&result, &bus_before, self.symbol_editor.as_mut())
            && !ew_api::texts_clear(&editor.draft.symbol)
        {
            if let Some(d) = editor.undo.pop() {
                editor.draft = d;
                editor.redo.clear();
                editor.revision = editor.revision.wrapping_add(1);
                editor.prune_selection();
            }
            result = Err(why(key!("symbol-bus-text-outside"), &[]));
        }
        match result {
            Ok(()) => {
                // A device box's test arms the Device tool instead (its own message says so).
                let boxed = self
                    .kept_symbol_editor()
                    .is_some_and(|e| e.device_box().is_some());
                if matches!(action, "place" | "scratch") && !boxed {
                    self.after_test_placement(action == "scratch");
                }
                Outcome::Done
            }
            Err(why) => {
                // The drawing says it under its controls only while it shows; an import that fails while Parts shows
                // its lists fails with the drawing out of sight, so the banner says it.
                let shown = self.symbol_editor().is_some();
                let message = strings::render(&why);
                if let Some(editor) = &mut self.symbol_editor {
                    match &mut editor.device_box {
                        Some(b) => b.error = Some(why),
                        None => {
                            editor.error = Some(why);
                            if shown {
                                self.said_at(crate::shell::said::Said::Editor);
                            }
                        }
                    }
                }
                failed(key!("symbol-operation-failed"), &[&message])
            }
        }
    }

    /// The window's way to an action that drops the drawing in hand (New symbol, Open or import, a candidate): with
    /// unsaved changes it asks Save symbol, Discard or Cancel in the house dialog first, the action then running with
    /// `discard`; otherwise the action runs at once.
    pub fn ask_symbol_discard(&mut self, action: &'static str, params: Value) -> Outcome {
        // What is typed in the drawing's Properties is a change of it, and is asked about.
        self.give_typed();
        // While a device box is edited the action is the box's: only its own changes are asked about (a symbol draft
        // under it stays in hand).
        let unsaved = self.symbol_editor.as_ref().is_some_and(|e| match e.device_box() {
            Some(b) => b.dirty(),
            None => e.dirty(),
        });
        if unsaved {
            return self.open_dialog(crate::shell::Dialog::ConfirmDiscard {
                pending: crate::shell::Pending {
                    action,
                    params,
                    cancelled: None,
                },
                symbol: true,
            });
        }
        self.dispatch(action, &params)
    }

    /// After a test placement Parts steps aside and the page shows with the symbol selected; the toast offers the way
    /// back to the drawing in hand.
    fn after_test_placement(&mut self, scratch: bool) {
        self.step_aside();
        if let Some(id) = self.tools.last_primary.clone() {
            let _ = self.dispatch("select.set", &json!({ "ids": [id] }));
        }
        let text = if scratch {
            let page = self
                .page_labels()
                .get(self.page_index())
                .cloned()
                .unwrap_or_default();
            strings::format(key!("symbol-scratch-created"), &[&page])
        } else {
            strings::text(key!("symbol-placed")).to_owned()
        };
        let back = back_to_editor();
        self.notes.push(Note::new("symbol", text).offering([Some(back)]));
    }

    /// `symbol.new_page`: the published symbol of a draft saved to a library and unchanged
    /// since, placed on a new page with its grid at 40/40 mm (Test on a new page's point) and selected, as the Insert
    /// symbol picker's offer places it; the editor steps aside as after a test placement. Any other draft is refused:
    /// its offer is Test on a new page.
    fn place_published_on_new_page(&mut self) -> Result<(), Why> {
        let editor = self
            .symbol_editor
            .as_ref()
            .ok_or_else(|| why(key!("symbol-not-open"), &[]))?;
        let address = editor
            .published()
            .ok_or_else(|| why(key!("symbol-not-published"), &[]))?
            .to_owned();
        let grid = json!(editor.draft.symbol.grid);
        let back = self.current_folio().map(str::to_owned);
        self.new_page_with_grid(grid, None)?;
        let page = self.tools.last_primary.clone();
        // Parts steps aside first, as after a test placement: the Place tool works on the project's page.
        self.step_aside();
        // The canvas and the tool's context follow the new page, so the placement's tool is not escaped by it.
        self.sync_views();
        self.sync_tool_context();
        for (action, params) in [
            ("place.pick", json!({ "symbol": address })),
            ("cursor.set", json!({"x_mm": 40, "y_mm": 40})),
            ("canvas.activate", json!({})),
        ] {
            let refusal = match self.dispatch(action, &params) {
                Outcome::Done => continue,
                Outcome::Failed { message } => as_it_reads(message),
                Outcome::Refused { reason } => reason,
            };
            // The page was made for this symbol alone: a refused placement takes it back.
            self.take_back_new_page(back.as_deref());
            if let Some(place) = self.parts_place.as_deref_mut() {
                place.aside = false;
            }
            return Err(refusal);
        }
        let placed = self
            .tools
            .last_primary
            .clone()
            .filter(|id| Some(id) != page.as_ref());
        let _ = self.dispatch("ui.dismiss", &json!({}));
        // The Place tool's own toast says what was placed where, with Undo; the Draw tab's Symbols returns to the draft.
        if let Some(id) = placed {
            let _ = self.dispatch("select.set", &json!({ "ids": [id] }));
        }
        Ok(())
    }

    /// A new page with the connection grid `grid` (`{num, den}`), at the first free whole folio, titled `title`, then
    /// shown: Test on a new page's and Place on a new page with its grid's page.
    pub(in crate::shell) fn new_page_with_grid(
        &mut self,
        grid: Value,
        title: Option<String>,
    ) -> Result<(), Why> {
        let labels = self.page_labels();
        let mut index = 1;
        while labels.iter().any(|l| l == &index.to_string()) {
            index += 1;
        }
        let mut params = json!({"number":index,"grid":grid});
        if let Some(title) = title {
            params["title"] = json!(title);
        }
        let command = ew_api::AnyCommand::named::<ew_api::commands::CreatePage>(params);
        match self.host_create(&command) {
            Outcome::Done => {}
            Outcome::Failed { message } => return Err(as_it_reads(message)),
            Outcome::Refused { reason } => return Err(reason),
        }
        if let Some(id) = self.tools.last_primary.clone() {
            self.tools.selection.clear();
            self.show_page_by_id(&id);
        }
        Ok(())
    }

    fn symbol_operation(&mut self, action: &str, p: &Map<String, Value>) -> Result<(), Why> {
        // While a device box is edited, the editor's actions are the box's.
        if let Some(done) = self.box_operation(action, p) {
            return done;
        }
        if action == "open" {
            return self.symbol_import(p);
        }
        if action == "scratch" {
            return self.symbol_scratch();
        }
        // A drawing that is not his reads as it is: what changes it is refused with why.
        if let Some(why) = self.symbol_refusal(action) {
            return Err(why);
        }
        if action == "prop" {
            return self.symbol_prop(p);
        }
        // The path is resolved, and an empty one refused, before the draft is borrowed.
        let file_path = matches!(action, "export")
            .then(|| self.symbol_path(text(p, "file"), key!("symbol-file-required")))
            .transpose()?;
        let (frame, state) = self.split();
        let editor = frame
            .symbol_editor
            .as_mut()
            .ok_or_else(|| why(key!("symbol-not-open"), &[]))?;
        match action {
            // A connection point's function pin and discipline, which its Properties rows set.
            "map_cp" => Self::symbol_map_cp(editor, p)?,
            "discipline" => Self::symbol_discipline(editor, p)?,
            "path" => Self::symbol_add_path(editor, p)?,
            "candidate" => Self::symbol_candidate(editor, &mut state.symbol_editor_generation, p)?,
            "undo" => {
                if let Some(d) = editor.undo.pop() {
                    editor.redo.push(std::mem::replace(&mut editor.draft, d));
                    editor.error = None;
                    editor.revision = editor.revision.wrapping_add(1);
                    editor.prune_selection();
                }
            }
            "redo" => {
                if let Some(d) = editor.redo.pop() {
                    editor.undo.push(std::mem::replace(&mut editor.draft, d));
                    editor.error = None;
                    editor.revision = editor.revision.wrapping_add(1);
                    editor.prune_selection();
                }
            }
            "tool" => {
                editor.tool = TOOLS
                    .into_iter()
                    .find(|t| *t == text(p, "tool"))
                    .ok_or_else(|| why(key!("symbol-tool-invalid"), &[]))?;
            }
            "variant" => {
                editor.variant =
                    p.get("variant")
                        .and_then(Value::as_u64)
                        .filter(|v| *v < 8)
                        .ok_or_else(|| why(key!("symbol-variant-invalid"), &[]))? as u8;
            }
            "what_filter" => {
                editor.what_filter = text(p, "text").to_owned();
            }
            "reset_pins" => Self::symbol_reset_pins(editor)?,
            "validate" => {
                let issues = editor.draft.validate();
                if !issues.is_empty() {
                    return Err(symbol_error(symbols::Error::Invalid(issues)));
                }
                editor.error = None;
            }
            "select" => editor.select(p)?,
            "move" => editor.move_selection(p, false)?,
            "nudge" => editor.move_selection(p, true)?,
            "delete" => editor.delete_selection()?,
            "copy" | "cut" => {
                state.symbol_clipboard = editor.copied()?;
                if action == "cut" {
                    editor.delete_selection()?;
                }
                // On the system clipboard too: the platform turns Ctrl+V into a paste only when it holds a text.
                let gui = frame.mode == Mode::Gui;
                frame.clip.set(state.symbol_clipboard.text(), None, 0, gui);
            }
            // What was pasted is what the next paste copies, so each paste lands a step further.
            "paste" => {
                editor.paste(&state.symbol_clipboard)?;
                state.symbol_clipboard = editor.copied()?;
            }
            "duplicate" => {
                let clip = editor.copied()?;
                editor.paste(&clip)?;
            }
            "align" => editor.align(p)?,
            "grip" => editor.grip(p)?,
            "grid" => {
                editor.set_grid(p)?;
                // His drawing grid and Snap are the next drawing's.
                frame.settings.symbol_drawing_grid = Some(editor.grid);
                frame.settings.symbol_snap = Some(editor.snap);
                frame.save_settings();
            }
            "draw" => Self::symbol_draw(editor, p)?,
            "cp" => Self::symbol_cp(editor, p)?,
            "slot" => Self::symbol_slot(editor, p)?,
            "link" => Self::symbol_link(editor, p)?,
            "export" => {
                let path = file_path.ok_or_else(damaged)?;
                symbols::export(&editor.draft, &path)
                    .map_err(|e| file_error(e, key!("symbol-export-failed")))?;
                editor.saved = Some(editor.draft.clone());
                editor.stored = true;
            }
            "place" => {
                let draft = editor.draft.clone();
                let variant = editor.variant;
                self.symbol_place(draft, variant, p)?;
            }
            _ => return Err(why(key!("symbol-tool-invalid"), &[])),
        }
        Ok(())
    }

    /// Import… on the Symbols shelf (`parts.import {path, key?}`; a symbol file: a QElectroTech element, an EPLAN
    /// symbol file, a DXF drawing): its
    /// first drawing as the drawing in Parts, a symbol of his own, the file's other drawings beside it. The drawing in
    /// hand with unsaved changes is kept unless `discard` (the window asks first).
    fn symbol_import(&mut self, p: &Map<String, Value>) -> Result<(), Why> {
        let discard = p.get("discard") == Some(&Value::Bool(true));
        if self.symbol_editor.as_ref().is_some_and(SymbolEditor::dirty) && !discard {
            return Err(why(key!("symbol-unsaved"), &[]));
        }
        let path = self.symbol_path(text(p, "file"), key!("symbol-file-required"))?;
        let key = match text(p, "key") {
            "" => symbols::file_key(&path),
            key => key.to_owned(),
        };
        let candidates = symbols::open(&path, &key).map_err(|e| match e {
            // A reader's refusal of what the file holds names the file; the window's own sentences stand as they are.
            symbols::Error::Refused(t) if !t.key().starts_with("symbol-") => {
                let name = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy();
                strings::keyed(
                    key!("symbol-file-refused"),
                    vec![name.into_owned().into(), ew_api::TextArg::Text(t)],
                )
            }
            e => file_error(e, key!("symbol-file-unreadable")),
        })?;
        let draft = candidates
            .first()
            .cloned()
            .ok_or_else(|| why(key!("eplan-no-symbols"), &[]))?;
        // An import opened on a drawing for a page or a piece is drawn for the same errand.
        let purpose = (self
            .symbol_editor
            .as_ref()
            .filter(|e| e.shown && e.device_box.is_none()))
        .map_or(Drawing::Symbol, |e| e.purpose.clone());
        self.open_drawing(draft, purpose, None, None);
        if let Some(editor) = &mut self.symbol_editor {
            editor.candidates = candidates;
        }
        Ok(())
    }

    /// Test on a new page: the draft checked, a page with its grid and the draft's name made, and the draft placed
    /// on it at 40/40 mm.
    fn symbol_scratch(&mut self) -> Result<(), Why> {
        let draft = &self
            .symbol_editor
            .as_ref()
            .ok_or_else(|| why(key!("symbol-not-open"), &[]))?
            .draft;
        let project = self
            .project
            .as_ref()
            .ok_or_else(|| why(key!("reason-no-project"), &[]))?;
        draft
            .documents(symbols::DRAFT_LIBRARY, &mut project.session.ids())
            .map_err(symbol_error)?;
        draft
            .check_function(project.session.libraries())
            .map_err(symbol_error)?;
        let title = strings::format(key!("symbol-scratch-title"), &[&name_words(&draft.symbol.name)]);
        let grid = json!(draft.symbol.grid);
        self.new_page_with_grid(grid, Some(title))?;
        self.symbol_operation("place", json!({"x":40,"y":40}).as_object().ok_or_else(damaged)?)
    }

    /// Maps connection point `cp` to function pin `fn_cp`, swapping with the one other point that held the pin;
    /// both pins must be physical and of the point's discipline.
    fn symbol_map_cp(editor: &mut SymbolEditor, p: &Map<String, Value>) -> Result<(), Why> {
        let index = |key: &str| {
            p.get(key)
                .and_then(Value::as_u64)
                .and_then(|i| u16::try_from(i).ok())
        };
        let (Some(cp), Some(fn_cp)) = (index("cp"), index("fn_cp")) else {
            return Err(why(key!("symbol-mapping-incompatible"), &[]));
        };
        let mut draft = editor.draft.clone();
        let compatible = |c: &symbols::schema::SymbolCp, pin| {
            draft
                .function
                .cps
                .get(&pin)
                .is_some_and(|f| f.physical && f.discipline == c.discipline)
        };
        let mut target = draft
            .symbol
            .cps
            .get(&cp)
            .cloned()
            .ok_or_else(|| why(key!("symbol-mapping-incompatible"), &[]))?;
        if !compatible(&target, fn_cp) {
            return Err(why(key!("symbol-mapping-incompatible"), &[]));
        }
        let occupied: Vec<_> = draft
            .symbol
            .cps
            .iter()
            .filter(|c| c.idx != cp && c.fn_cp == fn_cp)
            .cloned()
            .collect();
        if occupied.len() > 1 {
            return Err(why(key!("symbol-mapping-incompatible"), &[]));
        }
        if let Some(mut other) = occupied.into_iter().next() {
            if !compatible(&other, target.fn_cp) {
                return Err(why(key!("symbol-mapping-incompatible"), &[]));
            }
            other.fn_cp = target.fn_cp;
            draft.symbol.cps.insert(other);
        }
        target.fn_cp = fn_cp;
        draft.symbol.cps.insert(target);
        editor.replace(draft);
        Ok(())
    }

    /// Sets the discipline the symbol is drawn for: every connection point and function pin takes it, and a
    /// function type it does not offer ([`function_kinds`]) becomes a black box; with `cp`, that one point and the pin it
    /// draws only (a point that differs). Refused while the draft uses a library's function definition.
    fn symbol_discipline(editor: &mut SymbolEditor, p: &Map<String, Value>) -> Result<(), Why> {
        let Some(&word) = DISCIPLINES.iter().find(|d| **d == text(p, "discipline")) else {
            return Err(why(key!("symbol-discipline-invalid"), &[]));
        };
        if editor.draft.function_ref.is_some() {
            return Err(why(key!("symbol-function-locked"), &[]));
        }
        let one = p.get("cp").and_then(Value::as_u64);
        let before = serde_json::to_value(&editor.draft).map_err(as_it_reads)?;
        let mut d = before.clone();
        let mut pins = Vec::new();
        for point in d
            .pointer_mut("/symbol/cps")
            .and_then(Value::as_array_mut)
            .into_iter()
            .flatten()
        {
            if one.is_none_or(|i| point["idx"] == i) {
                point["discipline"] = json!(word);
                pins.push(point["fn_cp"].clone());
            }
        }
        for pin in d
            .pointer_mut("/function/cps")
            .and_then(Value::as_array_mut)
            .into_iter()
            .flatten()
        {
            if one.is_none() || pins.contains(&pin["idx"]) {
                pin["discipline"] = json!(word);
            }
        }
        if one.is_none() {
            editor.chosen_discipline = Some(word);
            let kind = d["function"]["contact_kind"].as_str();
            if kind.is_some_and(|k| !function_kinds(word).contains(&k)) {
                d["function"]["contact_kind"] = json!("black_box");
            }
        }
        // A symbol with nothing to change (no point yet) keeps its draft: the choice waits for its first point.
        if d != before {
            editor.replace(
                SymbolDraft::parse(&serde_json::to_vec(&d).map_err(as_it_reads)?).map_err(edit_error)?,
            );
        }
        Ok(())
    }

    /// Adds a polyline, or a polygon when `closed`, through `points`.
    fn symbol_add_path(editor: &mut SymbolEditor, p: &Map<String, Value>) -> Result<(), Why> {
        let points = p
            .get("points")
            .and_then(Value::as_array)
            .ok_or_else(|| why(key!("error-missing-param"), &["points"]))?;
        if points.len() > symbols::MAX_ITEMS {
            return Err(crate::shell::symbol_document::symbol_error(
                symbols::too_many_items(),
            ));
        }
        let mut converted = Vec::new();
        for point in points {
            let params = json!({"x":point.get(0),"y":point.get(1)});
            converted.push([
                nm(params.as_object().ok_or_else(damaged)?, "x")?,
                nm(params.as_object().ok_or_else(damaged)?, "y")?,
            ]);
        }
        let kind = if p.get("closed") == Some(&Value::Bool(true)) {
            "polygon"
        } else {
            "polyline"
        };
        let mut d = serde_json::to_value(&editor.draft).map_err(as_it_reads)?;
        d["symbol"]
            .as_object_mut()
            .ok_or_else(damaged)?
            .entry("graphics")
            .or_insert(json!([]))
            .as_array_mut()
            .ok_or_else(damaged)?
            .push(json!({kind:{"points":converted,"closed":kind=="polygon","stroke":{"pen":"p026"}}}));
        editor
            .replace(SymbolDraft::parse(&serde_json::to_vec(&d).map_err(as_it_reads)?).map_err(edit_error)?);
        editor.select_last(Item::Graphic(0));
        Ok(())
    }

    /// Replaces the draft with another drawing of the same import, as a fresh start: it becomes the saved state and
    /// the view clears its tool state.
    fn symbol_candidate(
        editor: &mut SymbolEditor,
        generation: &mut u64,
        p: &Map<String, Value>,
    ) -> Result<(), Why> {
        if editor.dirty() && p.get("discard") != Some(&Value::Bool(true)) {
            return Err(why(key!("symbol-unsaved"), &[]));
        }
        let index = p
            .get("index")
            .and_then(Value::as_u64)
            .and_then(|i| usize::try_from(i).ok())
            .ok_or_else(|| why(key!("symbol-candidate-invalid"), &[]))?;
        let draft = editor
            .candidates
            .get(index)
            .cloned()
            .ok_or_else(|| why(key!("symbol-candidate-invalid"), &[]))?;
        editor.replace(draft.clone());
        editor.saved = Some(draft);
        editor.stored = false;
        *generation = generation.wrapping_add(1);
        editor.generation = *generation;
        Ok(())
    }

    /// Draws a graphic with drawing tool `tool` from `x`/`y` to `x2`/`y2`, a text or the anchor at `x`/`y`.
    fn symbol_draw(editor: &mut SymbolEditor, p: &Map<String, Value>) -> Result<(), Why> {
        let tool = text(p, "tool");
        let (x, y) = (nm(p, "x")?, nm(p, "y")?);
        let (x2, y2) = if matches!(tool, "text" | "anchor") {
            (x, y)
        } else {
            (nm(p, "x2")?, nm(p, "y2")?)
        };
        let mut d = serde_json::to_value(&editor.draft).map_err(as_it_reads)?;
        let object = d["symbol"].as_object_mut().ok_or_else(damaged)?;
        let stroke = json!({"pen":"p026"});
        let value = match tool {
            "line" => json!({"line":{"from":[x,y],"to":[x2,y2],"stroke":stroke}}),
            "rectangle" => {
                json!({"rect":{"rect":[[x.min(x2),y.min(y2)],[x.max(x2),y.max(y2)]],"stroke":stroke}})
            }
            "circle" => {
                json!({"circle":{"centre":[x,y],"r": (((x2-x) as f64).hypot((y2-y) as f64)).round() as i64,"stroke":stroke}})
            }
            "ellipse" => {
                json!({"ellipse":{"rect":[[x.min(x2),y.min(y2)],[x.max(x2),y.max(y2)]],"stroke":stroke}})
            }
            "arc" => {
                let angle = |key: &str, default: i64| -> Result<i32, Why> {
                    let degrees = match p.get(key) {
                        Some(v) => v.as_i64().ok_or_else(|| why(key!("symbol-angle-invalid"), &[]))?,
                        None => default,
                    };
                    if !(-360..=360).contains(&degrees) {
                        return Err(why(key!("symbol-angle-invalid"), &[]));
                    }
                    Ok((degrees * 1000) as i32)
                };
                json!({"arc":{"rect":[[x.min(x2),y.min(y2)],[x.max(x2),y.max(y2)]],"start":angle("start",0)?,"sweep":angle("sweep",180)?,"stroke":stroke}})
            }
            // Centred on its click, in the style last chosen, else the pin designations' small one.
            "text" => {
                let style = editor.text_style.as_deref().unwrap_or(NEW_TEXT_STYLE);
                json!({"text":{"pos":[x,y],"text":{"en":text(p,"text")},"align":"centre","style":style}})
            }
            // `centre`: at the centre of the drawing, wherever its graphics go.
            "anchor" if p.get("centre").and_then(Value::as_bool) == Some(true) => {
                object.insert("anchor".into(), json!("graphic_centre"));
                Value::Null
            }
            "anchor" => {
                object.insert("anchor".into(), json!({"named":[x,y]}));
                Value::Null
            }
            _ => return Err(why(key!("symbol-tool-invalid"), &[])),
        };
        if !value.is_null() {
            object
                .entry("graphics")
                .or_insert(json!([]))
                .as_array_mut()
                .ok_or_else(damaged)?
                .push(value);
        }
        editor
            .replace(SymbolDraft::parse(&serde_json::to_vec(&d).map_err(as_it_reads)?).map_err(edit_error)?);
        editor.select_last(if tool == "anchor" {
            Item::Anchor
        } else {
            Item::Graphic(0)
        });
        Ok(())
    }

    /// Adds or moves connection point `idx` (else the next free one) to `x`/`y`, with its function pin, direction
    /// and, while the draft owns its function, the pin's designation. A new point and pin take the symbol's discipline.
    fn symbol_cp(editor: &mut SymbolEditor, p: &Map<String, Value>) -> Result<(), Why> {
        let discipline = editor.discipline();
        let mut d = serde_json::to_value(&editor.draft).map_err(as_it_reads)?;
        let index = p.get("idx").and_then(Value::as_u64).unwrap_or_else(|| {
            editor
                .draft
                .symbol
                .cps
                .iter()
                .map(|p| u64::from(p.idx) + 1)
                .max()
                .unwrap_or(1)
        });
        if index > u64::from(u16::MAX) {
            return Err(why(key!("symbol-cp-index-invalid"), &[]));
        }
        let points = d["symbol"]
            .as_object_mut()
            .ok_or_else(damaged)?
            .entry("cps")
            .or_insert(json!([]))
            .as_array_mut()
            .ok_or_else(damaged)?;
        let old = points.iter().find(|v| v["idx"] == index).cloned();
        let new = old.is_none();
        // A new point of a drawing of a starter function (What it is) stands for the function's first pin no point
        // stands for yet; of a function of its own, for a pin of its own number.
        let free = (editor.draft.function_ref.is_some())
            .then(|| {
                let drawn: Vec<u16> = editor.draft.symbol.cps.iter().map(|c| c.fn_cp).collect();
                editor
                    .draft
                    .function
                    .cps
                    .iter()
                    .map(|c| c.idx)
                    .find(|i| !drawn.contains(i))
            })
            .flatten()
            .map_or(index, u64::from);
        let mut cp = old.unwrap_or(json!({"idx":index,"fn_cp":free,"dir":"left","discipline":discipline}));
        if let Some(mapping) = p.get("fn_cp") {
            cp["fn_cp"] = mapping.clone();
        }
        let pos = [nm(p, "x")?, nm(p, "y")?];
        match text(p, "direction") {
            "" => {}
            // `lead`: the way the lead it ends points, so a wire carries on from it; left where it ends none.
            "lead" => {
                if let Some(dir) = lead_direction(&editor.draft, pos) {
                    cp["dir"] = json!(dir);
                }
            }
            word => cp["dir"] = json!(word),
        }
        cp["pos"] = json!(pos);
        let fn_cp = cp["fn_cp"]
            .as_u64()
            .ok_or_else(|| why(key!("symbol-function-pin-invalid"), &[]))?;
        let dir = cp["dir"].clone();
        points.retain(|v| v["idx"] != index);
        points.push(cp);
        points.sort_by_key(|v| v["idx"].as_u64());
        let needs_fork = if editor.draft.function_ref.is_some()
            && !matches!(editor.purpose, Drawing::Piece(_) | Drawing::BusSymbol(_))
        {
            let desig = text(p, "designation");
            d["function"]["cps"]
                .as_array()
                .is_none_or(|a| match a.iter().find(|v| v["idx"] == fn_cp) {
                    None => true,
                    Some(existing) => !desig.is_empty() && existing["designation"].as_str() != Some(desig),
                })
        } else {
            false
        };
        // A symbol of its own takes pin numbers of its own on a copy of the starter function, which keeps its internal
        // links; the line under What it is says so and leads back.
        if needs_fork {
            d["function_ref"] = Value::Null;
            if let Some(meta) = d["function"].get_mut("meta").and_then(Value::as_object_mut) {
                meta.remove("key");
            }
        }
        if d["function_ref"].is_null() {
            let fpoints = d["function"]
                .as_object_mut()
                .ok_or_else(damaged)?
                .entry("cps")
                .or_insert(json!([]))
                .as_array_mut()
                .ok_or_else(damaged)?;
            let mut fcp = fpoints
                .iter()
                .find(|v| v["idx"] == fn_cp)
                .cloned()
                .unwrap_or(json!({"idx":fn_cp,"designation":index.to_string(),"discipline":discipline}));
            if !text(p, "designation").is_empty() {
                fcp["designation"] = json!(text(p, "designation"));
            }
            fpoints.retain(|v| v["idx"] != fn_cp);
            fpoints.push(fcp);
            fpoints.sort_by_key(|v| v["idx"].as_u64());
        }
        // A new point's number is written by a text of its own, clear of the wire line (horizontal by default), so the
        // drawing shows what the page prints.
        if new {
            let dir: symbols::schema::Dir4 = serde_json::from_value(dir).map_err(as_it_reads)?;
            if let Some((off, rot, align)) = symbols::symbol_pin_text_place(&dir) {
                let slot = json!({"kind":{"cp_designation":index},"pos":[pos[0] + off.x.0, pos[1] + off.y.0],
                    "rot":rot,"align":align,"visible":true});
                d["symbol"]
                    .as_object_mut()
                    .ok_or_else(damaged)?
                    .entry("text_slots")
                    .or_insert(json!([]))
                    .as_array_mut()
                    .ok_or_else(damaged)?
                    .push(slot);
            }
        }
        editor
            .replace(SymbolDraft::parse(&serde_json::to_vec(&d).map_err(as_it_reads)?).map_err(edit_error)?);
        if let Some(at) = editor
            .draft
            .symbol
            .cps
            .iter()
            .position(|c| u64::from(c.idx) == index)
        {
            editor.selection = vec![Item::Cp(at)];
        }
        Ok(())
    }

    /// `symbol.reset_pins`: restores a standalone symbol's forked function back to its matching starter function and
    /// standard pin designations.
    fn symbol_reset_pins(editor: &mut SymbolEditor) -> Result<(), Why> {
        if matches!(editor.purpose, Drawing::Piece(_) | Drawing::BusSymbol(_)) {
            return Err(why(key!("symbol-prop-invalid"), &[]));
        }
        let Some(what) = editor.standard_what() else {
            return Err(why(key!("symbol-prop-invalid"), &[]));
        };
        let (Some(def), Some(r)) = (
            ew_api::symbols::starter_function(&what),
            ew_api::symbols::piece_function(&what),
        ) else {
            return Err(why(key!("symbol-prop-invalid"), &[]));
        };
        let mut d = serde_json::to_value(&editor.draft).map_err(as_it_reads)?;
        let pins: Vec<u16> = def.cps.iter().map(|c| c.idx).collect();
        if let Some(points) = d.pointer_mut("/symbol/cps").and_then(Value::as_array_mut) {
            for (point, pin) in points.iter_mut().zip(&pins) {
                point["fn_cp"] = json!(pin);
            }
        }
        d["function"] = serde_json::to_value(def).map_err(as_it_reads)?;
        d["function_ref"] = serde_json::to_value(r).map_err(as_it_reads)?;
        editor.take(&d)
    }

    /// Adds a text slot of `kind` (a tag by default) at `x`/`y`.
    fn symbol_slot(editor: &mut SymbolEditor, p: &Map<String, Value>) -> Result<(), Why> {
        let mut d = serde_json::to_value(&editor.draft).map_err(as_it_reads)?;
        let slots = d["symbol"]
            .as_object_mut()
            .ok_or_else(damaged)?
            .entry("text_slots")
            .or_insert(json!([]))
            .as_array_mut()
            .ok_or_else(damaged)?;
        let kind = p.get("kind").cloned().unwrap_or(json!("tag"));
        slots.push(json!({"kind":kind,"pos":[nm(p,"x")?,nm(p,"y")?],"align":"top_left","visible":true}));
        editor
            .replace(SymbolDraft::parse(&serde_json::to_vec(&d).map_err(as_it_reads)?).map_err(edit_error)?);
        editor.select_last(Item::Slot(0));
        Ok(())
    }

    /// Adds a link point named `name` at `x`/`y`.
    fn symbol_link(editor: &mut SymbolEditor, p: &Map<String, Value>) -> Result<(), Why> {
        let mut d = serde_json::to_value(&editor.draft).map_err(as_it_reads)?;
        let points = d["symbol"]
            .as_object_mut()
            .ok_or_else(damaged)?
            .entry("link_points")
            .or_insert(json!([]))
            .as_array_mut()
            .ok_or_else(damaged)?;
        points.push(json!({"name":text(p,"name"),"pos":[nm(p,"x")?,nm(p,"y")?]}));
        editor
            .replace(SymbolDraft::parse(&serde_json::to_vec(&d).map_err(as_it_reads)?).map_err(edit_error)?);
        editor.select_last(Item::Link(0));
        Ok(())
    }

    /// Saves the drawing with his parts (doc 07 §5.6): the valid draft published to the library it came from where
    /// he can write it, else to My parts (made when missing); the draft and its history marked as saved there. Its
    /// address (`library:<library>:<item>`), which the Insert symbol picker and a piece name it by.
    pub(super) fn symbol_save(&mut self) -> Result<String, Why> {
        let tiers = self
            .symbol_tiers()
            .ok_or_else(|| why(key!("error-part-no-my-parts"), &[]))?;
        let use_session = self
            .parts_session()
            .is_some_and(|s| s.library_error().is_none() && s.libraries().tiers() == &tiers);
        // The new items' IDs and My parts' come from the session the place works on, so a session record holds them.
        let mut ids = self
            .parts_session()
            .map(ew_api::Session::ids)
            .ok_or_else(|| why(key!("symbol-not-open"), &[]))?;
        let frame: &mut Frame = self;
        let editor = frame
            .symbol_editor
            .as_mut()
            .ok_or_else(|| why(key!("symbol-not-open"), &[]))?;
        let mut draft = editor.draft.clone();
        let issues = draft.validate();
        if !issues.is_empty() {
            return Err(symbol_error(symbols::Error::Invalid(issues)));
        }
        let mut opened = if use_session {
            None
        } else {
            Some(ew_api::library::Registry::open(&tiers).map_err(|e| library_error(&e))?)
        };
        let registry = if let Some(reg) = opened.as_mut() {
            reg
        } else if let Some(alone) = &mut frame.parts_alone {
            alone.libraries_mut()
        } else if let Some(project) = &mut frame.project {
            project.session.libraries_mut()
        } else {
            unreachable!("use_session checked parts_session()");
        };
        draft.check_function(registry).map_err(symbol_error)?;
        let home = editor
            .home
            .filter(|h| registry.libraries().iter().any(|l| l.id == *h && l.writable));
        let target = match home {
            Some(h) => h,
            None => ew_api::eplan::user_parts_library(registry, &ids)
                .map_err(|_| why(key!("error-part-no-my-parts"), &[]))?,
        };
        let before = draft.identity.clone();
        // The writer's version refusals in words, the item named by the symbol, without its UUID.
        let fndef_item = draft.identity.as_ref().and_then(|i| i.fndef).map(|f| f.as_uuid());
        let name = name_words(&draft.symbol.name);
        let item = |id| {
            let kind = if Some(id) == fndef_item {
                key!("symbol-item-function")
            } else {
                key!("symbol-item-symbol")
            };
            ew_api::TextArg::Text(why(kind, &[&name]))
        };
        // Save saves. A key made from the name that the library holds for another symbol takes the next free number,
        // and a changed symbol whose version the library already holds takes the next patch version: neither is a
        // reason to send a person to the Library tab.
        let (from_name, base) = (key_from_name(&draft), draft.key.clone());
        let version = draft.version.clone();
        let (mut number, mut tries) = (1_u32, 0_u32);
        let published = loop {
            tries += 1;
            match draft.publish(registry, target, &mut ids) {
                Err(symbols::Error::KeyTaken { .. }) if from_name && tries < 1000 => {
                    number += 1;
                    draft.key = format!("{base}-{number}");
                }
                Err(symbols::Error::Library(ew_api::library::LibraryError::Immutable { .. }))
                    if tries < 1000 && ew_api::next_by_last_number(&draft.version).is_some() =>
                {
                    draft.version = ew_api::next_by_last_number(&draft.version).unwrap_or_default();
                }
                other => break other,
            }
        };
        published.map_err(|e| match e {
            symbols::Error::Library(ew_api::library::LibraryError::Immutable { item: id, version }) => {
                strings::keyed(key!("symbol-version-taken"), vec![item(id), version.into()])
            }
            symbols::Error::Library(ew_api::library::LibraryError::Downgrade {
                item: id,
                version,
                held,
            }) => strings::keyed(
                key!("symbol-version-older"),
                vec![item(id), version.into(), held.into()],
            ),
            e => symbol_error(e),
        })?;
        // A key other than the one the library holds for the draft's items published new ones.
        // Only when the symbol's own identity changed, not when only an owned function
        // definition took one.
        let symbol_of = |i: &Option<symbols::DraftIdentity>| i.as_ref().map(|i| i.symbol);
        let note = (before.is_some() && symbol_of(&before) != symbol_of(&draft.identity))
            .then(|| strings::format(key!("symbol-saved-new"), &[&draft.key]));
        // The library it was just saved into is among the registry's.
        let library = registry.library_name(target).ok_or_else(damaged)?;
        frame.config.libraries = Some(tiers);
        // The libraries the place reads, the project's or (no project) its own over the libraries alone, are those it
        // was saved into: a piece takes it, the Symbols shelf lists it.
        if let Some(registry) = opened {
            if let Some(project) = &mut frame.project {
                *project.session.libraries_mut() = registry;
            } else if let Some(alone) = &mut frame.parts_alone {
                *alone.libraries_mut() = registry;
            }
        }
        // The draft's history publishes the same items from now on, under the key the library took.
        let history = editor.undo.iter_mut().chain(editor.redo.iter_mut());
        for d in history.chain([&mut editor.draft]) {
            if d.key == draft.key || d.key == base {
                d.key.clone_from(&draft.key);
                d.identity.clone_from(&draft.identity);
            }
        }
        editor.draft.version.clone_from(&draft.version);
        let saved_version = (draft.version != version).then(|| draft.version.clone());
        editor.home = Some(target);
        // The published symbol as the Insert symbol picker addresses it, while the draft is this one.
        editor.published = draft
            .identity
            .as_ref()
            .map(|i| (draft.clone(), format!("library:{target}:{}", i.symbol)));
        editor.saved = Some(draft);
        editor.stored = true;
        editor.error = None;
        let address = editor
            .published
            .as_ref()
            .map(|(_, a)| a.clone())
            .ok_or_else(damaged)?;
        self.settings.record_symbol_edit(&address);
        self.save_settings();
        self.libraries_changed();
        // What was saved where, and how it gets onto a page: the click's answer.
        self.notify_toned(
            note.unwrap_or_else(|| match &saved_version {
                Some(v) => strings::format(key!("symbol-saved-version"), &[&name, &library, v]),
                None => strings::format(key!("symbol-saved-to"), &[&name, &library]),
            }),
            NoteTone::Success,
        );
        Ok(address)
    }

    /// Test placement: a copy of `draft` under a key its content derives, placed at `x`/`y` on the current page in
    /// orientation `variant`; refused when the page's connection grid differs.
    fn symbol_place(
        &mut self,
        mut draft: SymbolDraft,
        variant: u8,
        p: &Map<String, Value>,
    ) -> Result<(), Why> {
        if let Some(project) = &self.project {
            draft
                .check_function(project.session.libraries())
                .map_err(symbol_error)?;
        }
        let (docs, symbol) = self.placed_copies(&mut draft, "test")?;
        let page = self
            .current_page()
            .ok_or_else(|| why(key!("reason-no-page"), &[]))?;
        let canvas = self.canvas().ok_or_else(|| why(key!("reason-no-page"), &[]))?;
        let snapper = &canvas.page().snapper;
        let (num, den) = snapper.grid();
        if (num, den) != (draft.symbol.grid.num() as i64, draft.symbol.grid.den() as i64) {
            // The picker's words, both grids named; the editor then offers Place on a new page
            // with its grid.
            let grid = |(num, den): (u64, u64)| {
                crate::status::grid_words(num as i64, den as i64, strings::LengthOf::Library)
            };
            let words = why(
                key!("reason-symbol-grid"),
                &[
                    &grid((draft.symbol.grid.num(), draft.symbol.grid.den())),
                    &grid((num.unsigned_abs(), den.unsigned_abs())),
                ],
            );
            if let Some(editor) = &mut self.symbol_editor {
                editor.offer_new_page = true;
            }
            return Err(words);
        }
        let pos = snapper
            .snap_grid(snapper.page_to_sheet((nm(p, "x")?, nm(p, "y")?)))
            .page_nm;
        let params = json!({"cmd":PlaceSymbol::NAME,"params":{"page":page.uuid_text(),"symbol":symbol,"copies":docs,
            "pos":[pos.0,pos.1],"orient":crate::tools::orient2(variant),"target":{"new_device":{"letter":"U"}}}});
        match run_handler!(self, "command.run", params.as_object().ok_or_else(damaged)?) {
            Outcome::Done => {}
            Outcome::Failed { message } => return Err(as_it_reads(message)),
            Outcome::Refused { reason } => return Err(reason),
        }
        Ok(())
    }

    /// The symbol of a catalogue row (`source`: a starter key, a library address or a project copy) on another
    /// connection grid than the page's, as its copy drawn on the page's grid `grid` ([`SymbolDraft::on_grid`]), which
    /// the project then holds: its copy ID, for `place.pick`. The same symbol on the same grid is the same copy.
    pub(in crate::shell) fn symbol_on_page_grid(
        &mut self,
        source: &str,
        (num, den): (u64, u64),
    ) -> Result<String, Why> {
        let project = self
            .project
            .as_ref()
            .ok_or_else(|| why(key!("reason-no-project"), &[]))?;
        let grid = symbols::units::Grid::new(num, den).map_err(as_it_reads)?;
        let held = project
            .session
            .symbol_draft(source, "user.symbol")
            .map_err(symbol_error)?;
        let mut draft = held.on_grid(grid).map_err(symbol_error)?;
        draft.key = key_of_name(&name_words(&draft.symbol.name));
        let (docs, symbol) = self.placed_copies(&mut draft, "grid")?;
        let project = self
            .project
            .as_ref()
            .ok_or_else(|| why(key!("reason-no-project"), &[]))?;
        let q = project.session.query();
        let lacking: Vec<Value> = docs
            .iter()
            .filter(|d| match d {
                symbols::schema::LibDocument::Symbol(s) => !q.symbols().contains(s.id),
                symbols::schema::LibDocument::Fndef(f) => q.fndefs().get(f.id).is_none(),
                _ => true,
            })
            .filter_map(|d| serde_json::to_value(d).ok())
            .collect();
        drop(q);
        if !lacking.is_empty() {
            let command = EmbedLibraryCopies { copies: lacking };
            match self.run_commit(&command) {
                Outcome::Done => {}
                Outcome::Failed { message } => return Err(as_it_reads(message)),
                Outcome::Refused { reason } => return Err(reason),
            }
        }
        Ok(symbol.to_string())
    }

    /// The library documents a placement of `draft` embeds and its symbol's copy ID: the draft under a key its
    /// content derives (`<key>.<tag>.<suffix>`), with item IDs from that key, and the function it names.
    fn placed_copies(
        &self,
        draft: &mut SymbolDraft,
        tag: &str,
    ) -> Result<(Vec<symbols::schema::LibDocument>, ew_api::output::Uuid), Why> {
        // Each content placed embeds its own copies, after a draft edit, a reopen or a trimmed history too: the
        // suffix is derived from the content.
        let suffix = content_suffix(draft);
        draft.key = format!(
            "{}.{tag}.{suffix}",
            draft.key.chars().take(100).collect::<String>()
        );
        // The same content placed again is the same copy (re-review part 4): its item IDs come from its key,
        // which carries the content's suffix, never a new UUIDv7 per placement. The v5 name's parts
        // joined with U+001F (ADR-0004 amendment 4), as projects store these IDs.
        let item = |kind: &str| {
            ew_api::output::v5::kind_item_id(symbols::DRAFT_LIBRARY, kind, &draft.key).to_string()
        };
        let fndef = draft.function_ref.is_none().then(|| item("fndef"));
        draft.identity = Some(
            serde_json::from_value(json!({"symbol": item("symbol"), "fndef": fndef})).map_err(as_it_reads)?,
        );
        let project = self
            .project
            .as_ref()
            .ok_or_else(|| why(key!("reason-no-project"), &[]))?;
        let mut docs = draft
            .documents(symbols::DRAFT_LIBRARY, &mut project.session.ids())
            .map_err(symbol_error)?;
        if let Some(r) = &draft.function_ref {
            docs.extend(
                project
                    .session
                    .libraries()
                    .closure(r)
                    .map_err(|e| library_error(&e))?,
            );
        }
        let symbol = docs
            .iter()
            .find_map(|d| match d {
                symbols::schema::LibDocument::Symbol(s) => Some(s.id),
                _ => None,
            })
            .ok_or_else(damaged)?;
        Ok((docs, symbol.as_uuid()))
    }
}
