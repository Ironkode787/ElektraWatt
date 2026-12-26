// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The tool host's duties: arming the Text, Graphic, Wire marker and Structure box
//! tools (and the Image tool with its asset), the Text tool's binding, text edit (F2, and the window's double click on a selected free text), the text
//! popup's content, the tools' strip fields, the marker mode action and the return to Select when an edit finishes.
//!
//! **Reads.** Arming and the pointer and cursor moves of the Text, Graphic, Wire marker and Structure box tools read
//! nothing; text edit resolves the selection through the page tables the canvas has already fetched. A
//! structure box's location node and external reference are resolved through the session's query when its field is
//! set.
//!
//! **Commits** go through the tool's commit path (`execute_with` in the window, `run_script` headless).

use std::io::Read as _;

use serde_json::{Map, Value, json};

use super::State;
use crate::shell::whole::Area;
use crate::shell::{Mode, Outcome, Prompt, failed, string_param};
use crate::strings;
use crate::strings::Key;
use crate::tools::{
    BINDABLE, EntityKind, Ghost, GraphicShape, GraphicTool, ImageAsset, ImageTool, MarkerTool,
    StructureBoxTool, TextEditTool, TextTool, pt2, selection_kinds, tool_named,
};
use crate::{count_key, key};
use ew_api::commands::SetProjectSettings;
use ew_api::commands::{AlignParam, AnchorParam, FreeTextParam, ItemKindParam, PlaceItem};
use ew_api::output::Id;
use ew_api::symbols::{Ident, MlText, ident};
use ew_units::Angle2;

/// The text popup of the window: the title's label key and the field's initial text.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TextPopup {
    /// The key of the window's title (`tool-text` or `tool-text_edit`).
    pub title_key: Key<'static>,
    /// The text the field starts with (the ghost's).
    pub text: String,
    /// Whether Tab takes the text and asks for the next (a box's pins, `tool.next_proposal`).
    pub tab_next: bool,
    /// Why the text typed cannot be taken, shown whole in a line under the field.
    pub error: Option<String>,
}

impl Area<State> {
    /// The Text tool's current binding (the tool strip's choice), while the tool is active.
    pub fn text_bind(&self) -> Option<String> {
        match self.tools.tool.ghost() {
            Some(Ghost::Text { bind, .. }) => bind,
            _ => None,
        }
    }

    /// The text popup, while the Text tool types or Text edit is open: its title and its field's initial text. (A
    /// title block cell opens the structured cell editor instead, `Whole::frame_cell_editor`.)
    pub fn text_popup(&self) -> Option<TextPopup> {
        let title_key = match (self.tools.tool.name(), self.tools.tool.state()) {
            ("text", "typing") => key!("tool-text"),
            ("text_edit", _) => key!("tool-text_edit"),
            ("box_pin", "typing") => key!("tool-box_pin"),
            _ => return None,
        };
        let text = match self.tools.tool.ghost() {
            Some(Ghost::Text { text, .. }) => text,
            _ => String::new(),
        };
        let tab_next = self.tools.tool.name() == "box_pin";
        Some(TextPopup {
            title_key,
            text,
            tab_next,
            error: self.tools.tool.field_error(),
        })
    }

    /// The free text `text.edit` would open: its UUID and its label point (the bounds' top-left corner, page nm).
    /// Errors: `reason-text-bound` for a bound text, `reason-select-one-text` for anything else.
    pub(crate) fn text_edit_target(&self) -> Result<(ew_api::output::Uuid, (i64, i64)), Key<'static>> {
        let Some(c) = self.canvas() else {
            return Err(key!("reason-select-one-text"));
        };
        let tables = &c.page().tables;
        let kinds = selection_kinds(self.selection(), tables);
        let [(e, EntityKind::Item)] = kinds.as_slice() else {
            return Err(key!("reason-select-one-text"));
        };
        let Some(item) = tables.items.iter().find(|i| i.id == e.0 && i.kind == "free_text") else {
            return Err(key!("reason-select-one-text"));
        };
        if item.bind.is_some() {
            return Err(key!("reason-text-bound"));
        }
        Ok((item.id, (item.bounds[0], item.bounds[1])))
    }

    // -----------------------------------------------------------------------------------------------------------
    // The Text tool and text edit

    /// `tool.text` (T): the Text tool, armed.
    pub(crate) fn act_tool_text(&mut self) -> Outcome {
        self.activate_tool(Box::new(TextTool::new()));
        Outcome::Done
    }

    /// `text.bind {bind}`: the Text tool's binding; `""` or `null` clears it, a name of [`BINDABLE`] sets it.
    pub(crate) fn act_text_bind(&mut self, p: &Map<String, Value>) -> Outcome {
        if self.tools.tool.name() != "text" {
            return Outcome::refused(key!("reason-text-tool-only"));
        }
        let bind = match p.get("bind") {
            None => return failed(key!("error-missing-param"), &["bind"]),
            Some(Value::Null) => None,
            Some(Value::String(s)) if s.is_empty() => None,
            Some(Value::String(s)) if BINDABLE.contains(&s.as_str()) => Some(s.clone()),
            Some(_) => return failed(key!("error-bad-param"), &["bind"]),
        };
        let overlay = self
            .with_tool(|t, cx| {
                t.as_any_mut()
                    .and_then(|a| a.downcast_mut::<TextTool>())
                    .map(|tool| {
                        tool.set_bind(bind);
                        tool.refresh(cx)
                    })
            })
            .flatten();
        // The binding changes no point: without one the overlay is left as it is.
        if let Some(o) = overlay
            && !o.items.is_empty()
        {
            self.tools.overlay = o;
        }
        self.announce_tool();
        Outcome::Done
    }

    /// `text.edit` (F2): text edit on exactly one selected unbound free text.
    pub(crate) fn act_text_edit(&mut self) -> Outcome {
        // The same guard as `text.edit`'s enabled predicate (`one_free_text`): the double-click path reaches here
        // without it, and a read-only project or a page without symbols has no text to edit.
        if let Err(reason_key) = crate::actions::editable_page(self) {
            return Outcome::Refused { reason: reason_key };
        }
        match self.text_edit_target() {
            Ok((item, at)) => {
                let base = self.member_base("page_item", item, crate::tools::text::FREE_TEXT);
                self.activate_tool(Box::new(TextEditTool::new(item, at, base)));
                Outcome::Done
            }
            Err(reason_key) => Outcome::Refused {
                reason: reason_key.into(),
            },
        }
    }

    /// The end of every dispatch that calls `after_commit`: a finished text edit returns to Select, the selection kept.
    pub(in crate::shell) fn after_text_edit(&mut self) {
        let finished = self
            .with_tool(|t, _| {
                t.as_any_mut()
                    .and_then(|a| a.downcast_mut::<TextEditTool>())
                    .is_some_and(|e| e.finished())
            })
            .unwrap_or(false);
        if finished && let Some(select) = tool_named("select") {
            self.activate_tool(select);
        }
    }

    // -----------------------------------------------------------------------------------------------------------
    // The Graphic tool

    /// `tool.graphic {shape?}` (L, Insert ▸ Graphic): the Graphic tool, `line` without a shape.
    pub(crate) fn act_tool_graphic(&mut self, p: &Map<String, Value>) -> Outcome {
        let shape = match string_param(p, "shape") {
            Ok(None) => GraphicShape::Line,
            Ok(Some(w)) => match GraphicShape::of_word(w) {
                Some(s) => s,
                None => return failed(key!("error-bad-param"), &["shape"]),
            },
            Err(e) => return e,
        };
        self.activate_tool(Box::new(GraphicTool::new(shape)));
        Outcome::Done
    }

    // -----------------------------------------------------------------------------------------------------------
    // The Wire marker tool

    /// `tool.marker` (Shift+W): the Wire marker tool, armed.
    pub(crate) fn act_tool_marker(&mut self) -> Outcome {
        self.activate_tool(Box::new(MarkerTool::new()));
        Outcome::Done
    }

    /// The Wire marker tool's cross-section and colours as its fields show them; `None` while another tool runs.
    pub fn marker_fields(&self) -> Option<(String, String)> {
        let any = self.tools.tool.as_any()?;
        Some(any.downcast_ref::<MarkerTool>()?.fields())
    }

    /// The Structure box tool's caption and location as its fields show them; `None` while another tool runs.
    pub fn structure_box_texts(&self) -> Option<(String, String)> {
        let any = self.tools.tool.as_any()?;
        let (caption, location) = any.downcast_ref::<StructureBoxTool>()?.texts();
        Some((caption.to_owned(), location.to_owned()))
    }

    /// `marker.fields {csa?, colours?}`: the Wire marker tool's fields; `""` clears one. `csa` is what a person types
    /// for a wire's cross-section, refused in words where it is none. `colours` is what a person
    /// types (`Session::typed_colours`: `BK`, `bk`, `BK, BU`, `GN+YE`, a colour's name from the colour profile): one
    /// entry per wire, or one entry for every wire crossed. An entry the project does not know is refused in words
    /// with the codes it knows.
    pub(crate) fn act_marker_fields(&mut self, p: &Map<String, Value>) -> Outcome {
        if self.tools.tool.name() != "marker" {
            return Outcome::refused(key!("reason-marker-tool-only"));
        }
        if !p.contains_key("csa") && !p.contains_key("colours") {
            return failed(key!("error-missing-param"), &["csa"]);
        }
        let csa = match p.get("csa") {
            None => None,
            Some(Value::String(s)) if s.trim().is_empty() => Some(None),
            Some(Value::String(s)) => {
                let project = or_return!(crate::shell::gated(&self.project));
                match project
                    .session
                    .parse_field_input("connection", "overrides.csa", s)
                {
                    Ok(parsed) => Some(Some((s.trim().to_owned(), parsed.value))),
                    Err(why) => {
                        return Outcome::Failed {
                            message: crate::shell::tools::rejected_words(&why.why(s)),
                        };
                    }
                }
            }
            Some(_) => return failed(key!("error-bad-param"), &["csa"]),
        };
        let colours = match p.get("colours") {
            None => None,
            Some(Value::String(s)) => {
                let project = or_return!(crate::shell::gated(&self.project));
                match project.session.typed_colours(s) {
                    Ok(colours) => Some(colours),
                    Err(unknown) => {
                        return failed(
                            key!("error-marker-colour"),
                            &[&unknown.entry, &unknown.choices.join(", ")],
                        );
                    }
                }
            }
            Some(_) => return failed(key!("error-bad-param"), &["colours"]),
        };
        let overlay = self
            .with_tool(|t, cx| {
                t.as_any_mut()
                    .and_then(|a| a.downcast_mut::<MarkerTool>())
                    .map(|tool| {
                        tool.set_fields(csa, colours);
                        tool.refresh(cx)
                    })
            })
            .flatten();
        // The fields change no point: without one the overlay is left as it is.
        if let Some(o) = overlay
            && !o.items.is_empty()
        {
            self.tools.overlay = o;
        }
        self.announce_tool();
        Outcome::Done
    }

    // -----------------------------------------------------------------------------------------------------------
    // The Structure box tool

    /// `tool.structure_box` (Shift+B): the Structure box tool, armed.
    pub(crate) fn act_tool_structure_box(&mut self) -> Outcome {
        self.activate_tool(Box::new(StructureBoxTool::new()));
        Outcome::Done
    }

    /// `structure_box.fields {style?, caption?, location?, external?}`: the Structure box tool's fields; `""` clears
    /// a text, `null` or `""` clears the external reference. Every given member is checked before any is applied.
    pub(crate) fn act_structure_box_fields(&mut self, p: &Map<String, Value>) -> Outcome {
        if self.tools.tool.name() != "structure_box" {
            return Outcome::refused(key!("reason-structure-box-tool-only"));
        }
        if !["style", "caption", "location", "external"]
            .iter()
            .any(|name| p.contains_key(*name))
        {
            return failed(key!("error-missing-param"), &["style"]);
        }
        let style: Option<&'static str> = match p.get("style") {
            None => None,
            Some(Value::String(s)) if s == "dotted" => Some("dotted"),
            Some(Value::String(s)) if s == "dash_dot" => Some("dash_dot"),
            Some(_) => return failed(key!("error-bad-param"), &["style"]),
        };
        let caption: Option<Option<String>> = match p.get("caption") {
            None => None,
            Some(Value::String(s)) => Some((!s.is_empty()).then(|| s.clone())),
            Some(_) => return failed(key!("error-bad-param"), &["caption"]),
        };
        let location: Option<Option<(ew_api::output::Uuid, String)>> = match p.get("location") {
            None => None,
            Some(Value::String(s)) if s.is_empty() => Some(None),
            Some(Value::String(s)) => match self.structure_node("location", s) {
                Ok(id) => Some(Some((id.as_uuid(), s.clone()))),
                Err(message) => return Outcome::Failed { message },
            },
            Some(_) => return failed(key!("error-bad-param"), &["location"]),
        };
        let external: Option<Option<(String, String)>> = match p.get("external") {
            None => None,
            Some(Value::Null) => Some(None),
            Some(Value::String(s)) if s.is_empty() => Some(None),
            Some(Value::String(s)) => match self.resolve_external(s) {
                Ok(e) => Some(Some((e.id, e.label))),
                Err(outcome) => return outcome,
            },
            Some(_) => return failed(key!("error-bad-param"), &["external"]),
        };
        let overlay = self
            .with_tool(|t, cx| {
                t.as_any_mut()
                    .and_then(|a| a.downcast_mut::<StructureBoxTool>())
                    .map(|tool| {
                        if let Some(style) = style {
                            tool.set_style(style);
                        }
                        if let Some(caption) = caption {
                            tool.set_caption(caption);
                        }
                        if let Some(location) = location {
                            tool.set_location(location);
                        }
                        if let Some(external) = external {
                            tool.set_external(external);
                        }
                        tool.refresh(cx)
                    })
            })
            .flatten();
        // The fields change no point: without one the overlay is left as it is.
        if let Some(o) = overlay
            && !o.items.is_empty()
        {
            self.tools.overlay = o;
        }
        self.announce_tool();
        Outcome::Done
    }

    // -----------------------------------------------------------------------------------------------------------
    // The Image tool

    /// `tool.image` (Insert ▸ Image…): the Image tool, without an asset until `image.pick`.
    ///
    /// In the window it also raises the native file dialog (`Prompt::OpenImage`), whose answer is `image.file`;
    /// headless the tool waits for `image.pick`.
    pub(crate) fn act_tool_image(&mut self) -> Outcome {
        self.activate_tool(Box::new(ImageTool::new()));
        match self.mode {
            Mode::Gui => self.need_path("image.file", Prompt::OpenImage, "path", &Map::new()),
            Mode::Headless => Outcome::Done,
        }
    }

    /// `image.file {path}`: the Image tool's asset from a file (the window's dialog answer, or a file dropped on the
    /// canvas; any tool may be active, the Image tool is armed when it is not). The file is read (at most
    /// [`ew_api::MAX_LOGO_BYTES`]), sniffed as the asset store sniffs ([`ew_api::asset_ref_of`]: format, intrinsic
    /// size, the limits, the SVG rejecter) and hashed. A project that holds the hash arms the tool with it, as
    /// `image.pick` does; otherwise the tool keeps the bytes as pending `data` for the commit. A file the store does
    /// not accept fails with the store's text and changes nothing.
    pub(crate) fn act_image_file(&mut self, p: &Map<String, Value>) -> Outcome {
        let path = match string_param(p, "path") {
            Err(e) => return e,
            Ok(Some(path)) => std::path::PathBuf::from(path),
            Ok(None) => return self.need_path("image.file", Prompt::OpenImage, "path", p),
        };
        // The file by its name: a path is never a user text.
        let name = path
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let limit = ew_api::MAX_LOGO_BYTES;
        let too_large = || {
            failed(
                key!("error-image-too-large"),
                &[&name, &strings::size(limit as u64)],
            )
        };
        // Only a regular file is read: a character device or a FIFO reports length 0, and reading it to the end would
        // not finish. The read is bounded as well (the file may grow after the metadata).
        match std::fs::metadata(&path) {
            Ok(m) if !m.is_file() => {
                return failed(
                    key!("error-image-file"),
                    &[&name, strings::text(key!("error-typeface-not-a-file"))],
                );
            }
            Ok(m) if m.len() > limit as u64 => return too_large(),
            Ok(_) => {}
            Err(e) => return failed(key!("error-image-file"), &[&name, &crate::jobs::read_cause(&e)]),
        }
        let mut bytes = Vec::new();
        if let Err(e) =
            std::fs::File::open(&path).and_then(|f| f.take(limit as u64 + 1).read_to_end(&mut bytes))
        {
            return failed(key!("error-image-file"), &[&name, &crate::jobs::read_cause(&e)]);
        }
        if bytes.len() > limit {
            return too_large();
        }
        let reference = match ew_api::asset_ref_of(&bytes) {
            Ok(r) => r,
            // The gate's refusal in the window's language.
            Err(e) => {
                let why = crate::shell::tools::rejected_words(&ew_api::asset_error_text(&e));
                return failed(key!("error-image-refused"), &[&name, strings::without_stop(&why)]);
            }
        };
        let project = or_return!(crate::shell::gated(&self.project));
        let held = project.session.asset(&reference.sha256).is_some();
        let asset = ImageAsset {
            hash: reference.sha256,
            size: reference.size,
            data: (!held).then(|| ew_api::base64_encode(&bytes)),
        };
        if self.tools.tool.name() != "image" {
            self.activate_tool(Box::new(ImageTool::new()));
        }
        let overlay = self
            .with_tool(|t, cx| {
                t.as_any_mut()
                    .and_then(|a| a.downcast_mut::<ImageTool>())
                    .map(|tool| {
                        tool.set_asset(asset);
                        tool.refresh(cx)
                    })
            })
            .flatten();
        if let Some(o) = overlay
            && !o.items.is_empty()
        {
            self.tools.overlay = o;
        }
        self.announce_tool();
        Outcome::Done
    }

    /// `image.pick {asset}`: the Image tool's asset, a hash (`sha256:<64 hex>`) the project already holds; the tool
    /// is armed with it and its intrinsic size. A hash the project does not hold fails and changes nothing.
    pub(crate) fn act_image_pick(&mut self, p: &Map<String, Value>) -> Outcome {
        if self.tools.tool.name() != "image" {
            return Outcome::refused(key!("reason-image-tool-only"));
        }
        let text = match string_param(p, "asset") {
            Ok(Some(t)) => t,
            Ok(None) => return failed(key!("error-missing-param"), &["asset"]),
            Err(e) => return e,
        };
        let Ok(sha256) = text.parse::<ew_api::Sha256>() else {
            return failed(key!("error-bad-param"), &["asset"]);
        };
        let project = or_return!(crate::shell::gated(&self.project));
        let Some((reference, _)) = project.session.asset(&sha256) else {
            return failed(key!("error-image-asset-missing"), &[text]);
        };
        // A held image over the pixel limit is refused as `image.file` refuses it.
        if let Err(e) = ew_api::pixel_limit(reference.format, reference.size) {
            // In the window's language, as `image.file`'s refusal; the image by where it shows (the company logo,
            // the first folio of a page that shows it), never by its hash: the project keeps no file name.
            let why = crate::shell::tools::rejected_words(&ew_api::asset_error_text(&e));
            let shown = project
                .session
                .undrawn_images()
                .into_iter()
                .find(|i| i.sha256 == sha256);
            return match shown {
                Some(i) if i.logo => failed(
                    key!("error-image-held-refused-logo"),
                    &[strings::without_stop(&why)],
                ),
                Some(i) if !i.folios.is_empty() => failed(
                    key!("error-image-held-refused-on"),
                    &[&i.folios[0], strings::without_stop(&why)],
                ),
                _ => failed(key!("error-image-held-refused"), &[strings::without_stop(&why)]),
            };
        }
        let asset = ImageAsset {
            hash: sha256,
            size: reference.size,
            data: None,
        };
        let overlay = self
            .with_tool(|t, cx| {
                t.as_any_mut()
                    .and_then(|a| a.downcast_mut::<ImageTool>())
                    .map(|tool| {
                        tool.set_asset(asset);
                        tool.refresh(cx)
                    })
            })
            .flatten();
        // The asset changes no point: without one the overlay is left as it is.
        if let Some(o) = overlay
            && !o.items.is_empty()
        {
            self.tools.overlay = o;
        }
        self.announce_tool();
        Outcome::Done
    }

    // -----------------------------------------------------------------------------------------------------------
    // The marker mode action

    /// `project.marker_mode {mode}` (Tools ▸ Wire markers): commits the drawing setting `marker_mode` (`project.settings.set`) with the mode, or `null`
    /// for `per_wire`; a mode the project already has commits nothing.
    pub(crate) fn act_marker_mode(&mut self, p: &Map<String, Value>) -> Outcome {
        let mode = match p.get("mode") {
            None => return failed(key!("error-missing-param"), &["mode"]),
            Some(Value::String(s))
                if matches!(
                    s.as_str(),
                    "per_wire" | "all" | "deviations" | "explicit" | "none"
                ) =>
            {
                s.as_str()
            }
            Some(_) => return failed(key!("error-bad-param"), &["mode"]),
        };
        if mode == self.marker_mode_word() {
            self.notify_marker_count(false);
            return Outcome::Done;
        }
        let value = if mode == "per_wire" {
            Value::Null
        } else {
            json!(mode)
        };
        let cmd = SetProjectSettings {
            member: "drawing".to_owned(),
            value: json!({ "marker_mode": value }),
            copies: Vec::new(),
        };
        let outcome = self.run_commit(&cmd);
        if matches!(outcome, Outcome::Done) {
            self.notify_marker_count(true);
        }
        outcome
    }

    /// `text.function_over_path` (Function text over its path, in the canvas context menu over one symbol of a device;
    /// doc 06 §3.8): `item.place` of a text bound to the symbol that prints its device's function text, centred on the
    /// symbol's column, its baseline a grid step above the highest wire or symbol the column holds: over its current
    /// path; the person drags it where the drawing wants it. Refused for a device without a function text, which
    /// would print nothing.
    pub(crate) fn act_text_function_over_path(&mut self) -> Outcome {
        let Some((page, rep, step)) = self.one_selected_symbol() else {
            return Outcome::refused(key!("reason-one-device-symbol"));
        };
        let empty = rep.device.is_none_or(|d| {
            self.project.as_ref().is_none_or(|p| {
                let q = p.session.query();
                d.to_string()
                    .parse()
                    .ok()
                    .and_then(|id| q.devices().get(id))
                    .is_none_or(|d| d.function_text.is_empty())
            })
        });
        if empty {
            return Outcome::refused(key!("reason-no-function-text"));
        }
        let [x0, y0, x1, _] = rep.body;
        let x = x0 + (x1 - x0) / 2;
        // The highest wire or symbol of the column: the head of the path.
        let top = self.canvas().map_or(y0, |c| {
            let t = &c.page().tables;
            let wires = t.connections.iter().flat_map(|c| {
                c.polyline
                    .windows(2)
                    .filter(|w| w[0].0.min(w[1].0) <= x && x <= w[0].0.max(w[1].0))
                    .map(|w| w[0].1.min(w[1].1))
                    .collect::<Vec<_>>()
            });
            let bodies = t
                .reps
                .iter()
                .filter(|r| r.body[0] <= x && x <= r.body[2])
                .map(|r| r.body[1]);
            wires.chain(bodies).min().unwrap_or(y0)
        });
        self.place_bound_text(
            page,
            rep.id,
            ident!("device.function_text"),
            (x, top - step),
            AlignParam::Centre,
            AnchorParam::Baseline,
        )
    }

    /// `text.strip_name` (Name the strip here, in the canvas context menu over one terminal's symbol; doc 06 §3.8):
    /// `item.place` of a text bound to the terminal that prints its strip's tag, right-aligned one grid step left of
    /// the terminal's body, level with its middle. The program then prints the strip's tag on that page no more.
    pub(crate) fn act_text_strip_name(&mut self) -> Outcome {
        let Some((page, rep, step)) = self.one_selected_symbol().filter(|(_, r, _)| r.terminal) else {
            return Outcome::refused(key!("reason-one-terminal-symbol"));
        };
        let [x0, y0, _, y1] = rep.body;
        self.place_bound_text(
            page,
            rep.id,
            ident!("strip.tag"),
            (x0 - step, y0 + (y1 - y0) / 2),
            AlignParam::Right,
            AnchorParam::Middle,
        )
    }

    /// The page, the one selected symbol and the page's grid step in nm.
    fn one_selected_symbol(&self) -> Option<(ew_api::output::Uuid, ew_api::output::TableRep, i64)> {
        let selected = self.selected_rep_rows();
        let [rep] = selected.as_slice() else {
            return None;
        };
        let tables = &self.canvas()?.page().tables;
        let (num, den) = tables.grid;
        Some((tables.page, (*rep).clone(), num / den.max(1)))
    }

    /// `item.place` of a text bound to the symbol `rep` that prints `bind`, at `at`, aligned `align` and anchored
    /// `anchor`.
    fn place_bound_text(
        &mut self,
        page: ew_api::output::Uuid,
        rep: ew_api::output::Uuid,
        bind: Ident,
        at: (i64, i64),
        align: AlignParam,
        anchor: AnchorParam,
    ) -> Outcome {
        self.commit_from_host(&PlaceItem {
            page: Id::from_uuid(page),
            kind: ItemKindParam::FreeText(FreeTextParam {
                text: MlText::new(),
                bind: Some(bind),
                of: Some(Id::from_uuid(rep)),
                at: pt2(at),
                angle: Angle2::ZERO,
                style: None,
                align: Some(align),
                anchor: Some(anchor),
            }),
        })
    }

    /// The toast of a marker-mode switch, how many wires carry a marker now (`0 wires carry an annotation`), so a
    /// mode that selects no wire on this project does not look like a mode that did nothing.
    fn notify_marker_count(&mut self, undo: bool) {
        let Some(project) = &self.project else { return };
        let n = project.session.marker_wire_count();
        self.notify(strings::format_count(count_key!("toast-marker-count"), n), undo);
    }
}
