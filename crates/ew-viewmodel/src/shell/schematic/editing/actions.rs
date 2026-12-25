// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The editing actions of the canvas: the picker, placing, the place tool's options and its announcements.

use super::super::State;
use super::Pick;
use crate::key;
use crate::notifications::Note;
use crate::shell::schematic::terminals::TERMINAL_DESIGNATION;
use crate::shell::whole::Area;
use crate::shell::{Outcome, failed, string_param};
use crate::strings;
use crate::tools::{
    BlackBoxTool, CanvasEvent, EntityKind, Ghost, PartChoice, Picker, PickerMode, PickerRow, PlaceTool,
    PortsOf, SelectTool, SelectionChange, ToolKey, ToolOutput, entity_kind, pt2, selection_kinds, tool_named,
    transform,
};
use ew_api::commands::{BusSymbolAt, PlaceBusSymbols};
use ew_api::commands::{Command as _, SetValveOccupancy, SwapTerminalSides};
use ew_api::output::{Id, PlacedBy, Uuid};
use ew_dl::EntityRef;
use serde_json::{Map, Value, json};
use std::sync::Arc;

impl Area<State> {
    /// Draw as one symbol (doc 10 §2.7): each device of the selected boxes on a bus page is drawn with its bus symbol
    /// where its first box stood (the leftmost, then the topmost), its boxes replaced, by one `bus.place_symbols`: all or
    /// nothing, one undo step; refused in words, naming the device, where a symbol would cover another device (another
    /// of the new symbols among them) or leave the drawing area.
    pub(crate) fn act_one_symbol(&mut self) -> Outcome {
        let devices = self.selected_bus_devices();
        if devices.is_empty() {
            return Outcome::refused(key!("reason-not-bus-box"));
        }
        let Some(canvas) = self.canvas() else {
            return Outcome::refused(key!("reason-no-page"));
        };
        let tables = canvas.page().tables.clone();
        let Some(cat) = self.catalogue() else {
            return Outcome::refused(key!("reason-no-catalogue"));
        };
        let project = or_return!(crate::shell::gated(&self.project));
        let Some(row) = cat.bus_symbol() else {
            return Outcome::refused(key!("reason-unknown-symbol"));
        };
        let Some(copy) = row.copy.or_else(|| project.session.starter_symbol_copy(&row.key)) else {
            return Outcome::refused(key!("reason-unknown-symbol"));
        };
        let copies = match super::embedding(&project.session, &row.key, None) {
            Ok(copies) => copies,
            Err(out) => return out,
        };
        // One command for every device: all or nothing, one undo step; it refuses in words, naming the device, a symbol
        // that would cover another device (one drawn before it in the same step among them) or leave the drawing area.
        let mut done: Vec<String> = Vec::new();
        let mut symbols = Vec::new();
        for (device, boxes) in &devices {
            let Some(pos) = tables
                .reps
                .iter()
                .filter(|r| boxes.contains(&r.id))
                .map(|r| r.pos)
                .min()
            else {
                continue;
            };
            done.push(project.session.device_tag(*device).unwrap_or_default());
            symbols.push(BusSymbolAt {
                device: Id::from_uuid(*device),
                pos: pt2(pos),
                replace: boxes.iter().copied().map(Id::from_uuid).collect(),
            });
        }
        let out = self.run_commit(&PlaceBusSymbols {
            page: Id::from_uuid(tables.page),
            symbol: Id::from_uuid(copy),
            symbols,
            copies,
        });
        if out != Outcome::Done {
            return out;
        }
        // The new symbols are the selection: the replaced boxes are gone, and Properties shows what was drawn.
        self.sync_views();
        let drawn: Vec<EntityRef> = self.canvas().map_or_else(Vec::new, |c| {
            let reps = &c.page().tables.reps;
            let ours = |r: &&ew_api::output::TableRep| {
                r.symbol == copy && devices.iter().any(|(d, _)| r.device == Some(*d))
            };
            reps.iter().filter(ours).map(|r| EntityRef(r.id)).collect()
        });
        self.tools.selection.apply(&SelectionChange::Replace(drawn));
        let text = match done.as_slice() {
            [one] => strings::format(key!("toast-one-symbol"), &[one]),
            many => strings::format(key!("toast-one-symbol-many"), &[&many.len().to_string()]),
        };
        self.notify(text, true);
        Outcome::Done
    }

    // -----------------------------------------------------------------------------------------------------------
    // Actions

    /// `tool.place` and `tool.place_part`: opens the picker of the focused page.
    pub(crate) fn act_open_picker(&mut self, mode: PickerMode) -> Outcome {
        let Some(cat) = self.catalogue() else {
            return Outcome::refused(key!("reason-no-catalogue"));
        };
        let Some(folio) = self.current_folio().map(str::to_owned) else {
            return Outcome::refused(key!("reason-no-page"));
        };
        self.palette = None;
        self.tools.junction_editor = None;
        let mut picker = Picker::new(mode, &folio, cat);
        picker.free = self.template_slots();
        self.tools.picker = Some(picker);
        Outcome::Done
    }

    /// `picker.filter {text}`.
    pub(crate) fn act_picker_filter(&mut self, p: &Map<String, Value>) -> Outcome {
        let text = match string_param(p, "text") {
            Ok(Some(t)) => t.to_owned(),
            Ok(None) => return failed(key!("error-missing-param"), &["text"]),
            Err(e) => return e,
        };
        if let Some(picker) = &mut self.tools.picker {
            picker.set_filter(&text);
        }
        Outcome::Done
    }

    /// `picker.row {step | to}`: Up, Down (`step` −1, 1), Home (`to` `first` or 0), End (`to` `last`, −1 or a large
    /// number). Either parameter alone is enough (the signature lists both as optional).
    pub(crate) fn act_picker_row(&mut self, p: &Map<String, Value>) -> Outcome {
        let step = p.get("step").and_then(Value::as_i64);
        let to = match p.get("to") {
            None => None,
            Some(Value::String(word)) => match word.as_str() {
                "first" => Some(0),
                "last" => Some(-1),
                _ => return failed(key!("error-bad-param"), &["to"]),
            },
            Some(v) => match v.as_i64() {
                Some(t) => Some(t),
                None => return failed(key!("error-bad-param"), &["to"]),
            },
        };
        if step.is_none() && to.is_none() {
            return failed(key!("error-missing-param"), &["step"]);
        }
        if let Some(picker) = &mut self.tools.picker {
            let to = to.map(|t| if t < 0 { picker.rows.len() as i64 - 1 } else { t });
            picker.move_row(step, to);
        }
        Outcome::Done
    }

    /// `picker.category {to | step}`: the browser's tree node by its word (`all`, `project`, `other` or a category
    /// key, [`Node::word`](crate::tools::Node::word)), or `step` nodes down (up when negative, clamped).
    pub(crate) fn act_picker_category(&mut self, p: &Map<String, Value>) -> Outcome {
        let to = match string_param(p, "to") {
            Ok(v) => v.map(str::to_owned),
            Err(e) => return e,
        };
        let step = p.get("step").and_then(Value::as_i64);
        let Some(picker) = &mut self.tools.picker else {
            return Outcome::refused(key!("reason-no-picker"));
        };
        let node = match (to, step) {
            (Some(word), _) => match crate::tools::Node::of_word(&word) {
                Some(node) => node,
                None => return failed(key!("error-bad-param"), &["to"]),
            },
            (None, Some(step)) => {
                let Some(at) = picker.nodes.iter().position(|(n, _)| *n == picker.node) else {
                    return Outcome::Done;
                };
                let last = picker.nodes.len().saturating_sub(1) as i64;
                let at = (at as i64).saturating_add(step).clamp(0, last) as usize;
                picker.nodes[at].0.clone()
            }
            (None, None) => return failed(key!("error-missing-param"), &["to"]),
        };
        picker.set_node(node);
        Outcome::Done
    }

    /// `picker.open {open?}`: opens the part of the current row to its functions (`open` true, the default) or closes
    /// it, its part's row current then.
    pub(crate) fn act_picker_open(&mut self, p: &Map<String, Value>) -> Outcome {
        let open = match p.get("open") {
            None => true,
            Some(Value::Bool(b)) => *b,
            Some(_) => return failed(key!("error-bad-param"), &["open"]),
        };
        let Some(picker) = &mut self.tools.picker else {
            return Outcome::refused(key!("reason-no-picker"));
        };
        picker.set_open(open);
        Outcome::Done
    }

    /// `picker.new_page`: the current row, a symbol on another connection grid than the page's, placed on
    /// a new page with its grid and selected; the picker closes.
    pub(crate) fn act_picker_new_page(&mut self) -> Outcome {
        let Some(picker) = &self.tools.picker else {
            return Outcome::refused(key!("reason-no-picker"));
        };
        let symbol = match picker.rows.get(picker.row) {
            Some(PickerRow::Symbol(i)) => picker.catalogue.symbols.get(*i),
            _ => None,
        };
        let Some((key, letter, [(num, den), _])) = symbol.and_then(|s| {
            Some((
                s.key.clone(),
                s.letter.as_ref().map(ToString::to_string),
                s.grid_mismatch?,
            ))
        }) else {
            return Outcome::refused(key!("reason-no-grid-mismatch"));
        };
        self.tools.picker = None;
        let back = self.current_folio().map(str::to_owned);
        if let Err(why) = self.new_page_with_grid(json!({"num": num, "den": den}), None) {
            return Outcome::Failed {
                message: crate::strings::render(&why),
            };
        }
        // The canvas and the tool's context follow the new page now, so the placement's tool is not escaped by it.
        self.sync_views();
        self.sync_tool_context();
        let letter = letter.unwrap_or_else(|| "U".to_owned());
        for (action, params) in [
            ("place.pick", json!({"symbol": key, "letter": letter})),
            ("cursor.set", json!({"x_mm": 40, "y_mm": 40})),
            ("canvas.activate", json!({})),
        ] {
            let out = self.dispatch(action, &params);
            if out != Outcome::Done {
                self.take_back_new_page(back.as_deref());
                return out;
            }
        }
        let placed = self.tools.last_primary.clone();
        let _ = self.dispatch("ui.dismiss", &json!({}));
        if let Some(id) = placed {
            return self.dispatch("select.set", &json!({ "ids": [id] }));
        }
        Outcome::Done
    }

    /// Takes back the page that Place on a new page with its grid made when the placement on it is refused (a
    /// terminal in a project without a strip): the page was made for the symbol alone, and an empty page left behind
    /// is a surprise. The page that was on show before, `back`, shows again.
    pub(in crate::shell) fn take_back_new_page(&mut self, back: Option<&str>) {
        let _ = self.dispatch("ui.dismiss", &json!({}));
        let _ = self.dispatch("edit.undo", &json!({}));
        if let Some(folio) = back {
            let _ = self.dispatch("page.goto", &json!({ "folio": folio }));
        }
    }

    /// `picker.choose`: the current row.
    pub(crate) fn act_picker_choose(&mut self, p: &Map<String, Value>) -> Outcome {
        let Some(picker) = &self.tools.picker else {
            return Outcome::refused(key!("reason-no-picker"));
        };
        let Some(&row) = picker.rows.get(picker.row) else {
            return Outcome::refused(key!("reason-no-picker-row"));
        };
        if let Some(reason_key) = picker.disabled(row) {
            return Outcome::Refused {
                reason: reason_key.into(),
            };
        }
        let (mode, cat, pending) = (picker.mode, Arc::clone(&picker.catalogue), picker.pending.clone());
        // The part the choice places, with the variant its Variant row chose: read here, once.
        let part = picker.part.or(picker.current_part());
        let choice = part.and_then(|p| picker.choice(p));
        // A valve terminal's position being filled: the valve chosen goes in that cell.
        if let (Some(fill), PickerRow::Part(_) | PickerRow::PartFn(..), Some(choice)) =
            (picker.cell, row, &choice)
        {
            let choice = choice.clone();
            return self.fill_cell(fill, &choice);
        }
        // Its Blanking plate: the position blanked, as the cell's menu does.
        if let (Some(fill), PickerRow::Blank) = (picker.cell, row) {
            self.tools.picker = None;
            let params = json!({ "cmd": SetValveOccupancy::NAME, "params": { "module": fill.module.to_string(),
                "position": fill.position, "occupancy": { "blank": {} } } });
            return self.dispatch("command.run", &params);
        }
        // A part without a function template asks for its symbol, then places with it.
        if let (PickerRow::Symbol(i), Some(choice)) = (row, &choice) {
            return self.arm(cat, Pick::PartSymbol(choice.clone(), i), p);
        }
        match (mode, row) {
            (PickerMode::Exchange, PickerRow::Symbol(i)) => self.arm_exchange(cat, i),
            // A symbol with a tool of its own arms that tool: a wire marker is drawn across its wires, an
            // interruption point is placed with its name and direction.
            (_, PickerRow::Symbol(i)) if cat.symbols[i].placed_by == PlacedBy::MarkerTool => {
                self.tools.picker = None;
                self.dispatch("tool.marker", &json!({}))
            }
            (_, PickerRow::Symbol(i)) if cat.symbols[i].placed_by == PlacedBy::InterruptionTool => {
                self.tools.picker = None;
                let incoming =
                    cat.symbols[i].key.split('@').next() == Some(ew_api::output::starter::GEN_IP_TARGET);
                let direction = if incoming { "target" } else { "source" };
                match self.dispatch("tool.ip", &json!({})) {
                    Outcome::Done => self.dispatch("tool.ip_direction", &json!({ "direction": direction })),
                    other => other,
                }
            }
            // A part with a function template places its main function, as its first function row did.
            (_, PickerRow::Part(pi)) => match picker.part_main(pi).zip(choice) {
                Some((k, choice)) => self.arm(cat, Pick::PartFn(choice, k), p),
                None => {
                    if let Some(picker) = &mut self.tools.picker {
                        picker.choose_part(pi);
                    }
                    Outcome::Done
                }
            },
            (_, PickerRow::Symbol(i)) => self.arm(cat, Pick::Symbol(i), p),
            (_, PickerRow::PartFn(_, k)) => match choice {
                Some(choice) => self.arm(cat, Pick::PartFn(choice, k), p),
                None => Outcome::refused(key!("reason-no-picker-row")),
            },
            // The strip chooser: the pending terminal placement with the chosen strip.
            (_, PickerRow::Strip(i)) => {
                let Some(pending) = pending else {
                    return Outcome::refused(key!("reason-no-picker-row"));
                };
                let Some(symbol) = cat.symbols.iter().position(|r| r.key == pending.symbol) else {
                    return Outcome::refused(key!("reason-unknown-symbol"));
                };
                // The parameters of this choice (`designation`, `letter`, `strip`) win over those of the choice that
                // opened the chooser; the strip is the current row's unless this choice names one.
                let mut params = pending.params.clone();
                // A designation of this choice replaces the earlier one under either of its names.
                if TERMINAL_DESIGNATION.iter().any(|k| p.contains_key(*k)) {
                    for k in TERMINAL_DESIGNATION {
                        params.remove(k);
                    }
                }
                params.extend(p.iter().map(|(k, v)| (k.clone(), v.clone())));
                if params.get("strip").is_none_or(Value::is_null) {
                    params.insert("strip".into(), Value::from(cat.strips[i].id.to_string()));
                }
                // A part-first terminal picks its part again (G-PP finding 2).
                let pick = match pending.part {
                    Some((choice, Some(entry))) => Pick::entry(&cat, choice, entry),
                    Some((choice, None)) => Some(Pick::PartSymbol(choice, symbol)),
                    None => Some(Pick::Symbol(symbol)),
                };
                match pick {
                    Some(pick) => self.arm(cat, pick, &params),
                    None => Outcome::refused(key!("reason-unknown-symbol")),
                }
            }
            // Only a position being filled lists it (above).
            (_, PickerRow::Blank) => Outcome::refused(key!("reason-no-picker-row")),
        }
    }

    /// `place.pick` (headless): one of `symbol` (key or copy ID), `part` (part number or copy ID) with
    /// `template` (0-based; a part without a function template with `symbol` instead), `function` (ID, with `symbol`); optional `letter`; for a terminal `strip` (tag or ID)
    /// and `designation`. `device=<tag>` (with `symbol`) joins an existing device, and `function` also
    /// takes `<tag>:<slot>` or `<tag>` (with `symbol`): see [`crate::shell::join`].
    pub(crate) fn act_place_pick(&mut self, p: &Map<String, Value>) -> Outcome {
        let Some(cat) = self.catalogue() else {
            return Outcome::refused(key!("reason-no-catalogue"));
        };
        let unknown = Outcome::refused(key!("reason-unknown-symbol"));
        let symbol = match string_param(p, "symbol") {
            Ok(v) => v.map(str::to_owned),
            Err(e) => return e,
        };
        // A library symbol's address names it before and after its first placement, and so does its key: an
        // installed library's symbol not yet embedded is listed by its address.
        let find = |s: &str| {
            let held = ew_api::output::address_copy(s);
            let by_key = |s: &str| {
                cat.symbols
                    .iter()
                    .position(|r| r.key == s || r.copy.is_some_and(|c| c.to_string() == s || held == Some(c)))
            };
            by_key(s).or_else(|| {
                let address = self.project.as_ref()?.session.library_symbol_address(s)?;
                cat.symbols.iter().position(|r| r.key == address)
            })
        };
        // A symbol named but not offered on this page is unknown, not missing.
        let named = |s: Option<&str>| match s {
            None => Err(failed(key!("error-missing-param"), &["symbol"])),
            Some(s) => find(s).ok_or_else(|| Outcome::refused(key!("reason-unknown-symbol"))),
        };
        let device = match string_param(p, "device") {
            Ok(v) => v.map(str::to_owned),
            Err(e) => return e,
        };
        let port = match string_param(p, "port") {
            Ok(v) => v.map(str::to_owned),
            Err(e) => return e,
        };
        // A port of a device (its tag or ID) on a bus-topology page: the box of that interface with its sockets (doc
        // 10 §2.7); `port` names the interface as its row does ("X1", "X1 P1R").
        if let (Some(device), Some(port)) = (&device, &port)
            && self.page_rows().get(self.page_index()).map(|r| &r.kind)
                == Some(&ew_api::PageType::BusTopology)
        {
            let id = match self.join_device_ref(device) {
                Ok(id) => id,
                Err(reason) => return failed(key!("error-join-device"), &[device, &reason]),
            };
            let Some(folio) = self.current_folio().map(str::to_owned) else {
                return Outcome::refused(key!("reason-no-page"));
            };
            let project = or_return!(crate::shell::gated(&self.project));
            // The port's device is drawn with its bus symbol, every interface of it at once.
            let interfaces: Vec<ew_api::output::CatalogueInterface> =
                project.session.undrawn_interfaces(id, &folio);
            let shape = project.session.device_bus_symbol(id, &folio);
            let Some(shape) = shape.filter(|_| interfaces.iter().any(|i| i.label == *port)) else {
                return Outcome::refused(key!("reason-port-drawn"));
            };
            let of = PortsOf::Device {
                device: id.to_string(),
                tag: project.session.device_tag(id).unwrap_or_default(),
            };
            return self.arm_ports(&cat, of, &interfaces, shape);
        }
        // A device by its printed tag (or its ID) joins it.
        if let Some(device) = device {
            let i = match named(symbol.as_deref()) {
                Ok(i) => i,
                Err(e) => return e,
            };
            return match self.pick_join_device(&cat, i, &device) {
                Ok((cat, i, j)) => {
                    self.tools.picker = None;
                    self.arm(cat, Pick::Join(j, i), p)
                }
                Err(e) => e,
            };
        }
        let pick = match (string_param(p, "part"), string_param(p, "function")) {
            (Err(e), _) | (_, Err(e)) => return e,
            // A function by its device's printed tag (`-101K1`, `-101K1:13-14`); an ID keeps the path below.
            (_, Ok(Some(function))) if function.trim().parse::<ew_api::output::Uuid>().is_err() => {
                let i = match named(symbol.as_deref()) {
                    Ok(i) => i,
                    Err(e) => return e,
                };
                return match self.pick_function_tag(&cat, i, function) {
                    Ok((cat, i, f)) => {
                        self.tools.picker = None;
                        self.arm(cat, Pick::Function(f, i), p)
                    }
                    Err(e) => e,
                };
            }
            (Ok(Some(part)), _) => {
                let template = p.get("template").and_then(Value::as_u64).unwrap_or(0);
                let Some(row) = cat
                    .parts
                    .iter()
                    .find(|r| r.part_number == part || r.copy.to_string() == part)
                else {
                    return unknown;
                };
                let choice = PartChoice::of(row);
                // A part without a function template is placed with the symbol named beside it.
                if row.functions.is_empty() {
                    let i = match named(symbol.as_deref()) {
                        Ok(i) => i,
                        Err(e) => return e,
                    };
                    Pick::PartSymbol(choice, i)
                } else {
                    let entry = u16::try_from(template).ok();
                    let Some(pick) = entry.and_then(|entry| Pick::entry(&cat, choice, entry)) else {
                        return unknown;
                    };
                    pick
                }
            }
            (_, Ok(Some(function))) => {
                // An unplaced terminal row names its terminal device, which places the device's main
                // function.
                let main = Uuid::parse_str(function)
                    .ok()
                    .and_then(|u| self.project.as_ref()?.session.main_function(u))
                    .map(|(f, key)| (f.to_string(), key));
                let function = main.as_ref().map_or(function, |(f, _)| f.as_str());
                // Without `symbol`, the drop of an unplaced function row takes the first
                // catalogue symbol that draws the function's FnDef (the Devices navigator's function row names it).
                let symbol = symbol.or_else(|| {
                    let fndef = match &main {
                        Some((_, key)) => key.clone(),
                        None => self.function_fndef_key(function)?,
                    };
                    cat.symbols
                        .iter()
                        .find(|s| s.fndef_key == fndef && s.allowed && !s.black_box)
                        // A black-box function (a station's supply pins) is drawn by the black-box frame.
                        .or_else(|| {
                            cat.symbols
                                .iter()
                                .find(|s| s.fndef_key == fndef && s.allowed && s.black_box)
                        })
                        // A black-box function on another FnDef (a multipin terminal's plug) by the frame too.
                        .or_else(|| {
                            let black_box = self.project.as_ref().is_some_and(|p| {
                                function.parse().is_ok_and(|f| p.session.is_black_box_function(f))
                            });
                            cat.symbols.iter().find(|s| black_box && s.allowed && s.black_box)
                        })
                        .map(|s| s.key.clone())
                });
                let i = match named(symbol.as_deref()) {
                    Ok(i) => i,
                    Err(e) => return e,
                };
                Pick::Function(function.to_owned(), i)
            }
            _ => match named(symbol.as_deref()) {
                Ok(i) => Pick::Symbol(i),
                Err(e) => return e,
            },
        };
        self.tools.picker = None;
        self.arm(cat, pick, p)
    }

    /// The transform keys: `Key(k)` to the active tool; with Select, V on several representations is
    /// refused `reason-one-rep` and Shift+V `reason-place-only`; with Place, Shift+V is the host's (the next
    /// catalogue symbol drawing the same function definition).
    pub(crate) fn act_tool_key(&mut self, key: ToolKey) -> Outcome {
        if matches!(key, ToolKey::NextProposal | ToolKey::ConnectOnMove) {
            return self.send_tool(&CanvasEvent::Key(key));
        }
        if self.tools.tool.name() == "select" {
            let count_reps = |s: &Self| {
                s.canvas().map_or(0, |c| {
                    selection_kinds(&s.tools.selection, &c.page().tables)
                        .iter()
                        .filter(|(_, k)| *k == EntityKind::Rep)
                        .count()
                })
            };
            let mut reps = count_reps(self);
            // A device or a function selected by reference (`select.set` with a tag, `-X1011:2`) is transformed as
            // the representations the page shown draws of it, as Delete and Cut take it (items 9 and 10):
            // the selection becomes those representations, but only once the key is sent: a refused key
            // leaves the selection as it was.
            let mut replace_with = None;
            if reps == 0 {
                let drawn = self.drawn_reps_of_selection();
                if !drawn.is_empty() {
                    let mut probe = crate::tools::Selection::default();
                    probe.apply(&crate::tools::SelectionChange::Replace(drawn.clone()));
                    reps = probe.items.len();
                    replace_with = Some(drawn);
                }
            }
            match key {
                ToolKey::NextRepType => {
                    return Outcome::refused(key!("reason-place-only"));
                }
                ToolKey::NextVariant if reps > 1 => {
                    return Outcome::refused(key!("reason-one-rep"));
                }
                _ if reps == 0 => {
                    return Outcome::refused(key!("reason-nothing-selected"));
                }
                _ => {}
            }
            if let Some(drawn) = replace_with {
                self.tools
                    .selection
                    .apply(&crate::tools::SelectionChange::Replace(drawn));
            }
        }
        if key == ToolKey::NextRepType && self.tools.tool.name() == "place" {
            return self.next_rep_type();
        }
        self.send_tool(&CanvasEvent::Key(key))
    }

    /// Shift+V with Place: the next catalogue symbol (key order, wrapping) that draws the same function
    /// definition and the page allows; an embedded one only (a starter symbol is chosen through the picker).
    /// `place.variant {variant}` (doc 07 §5.11.1): the variant, by its key, name or number (empty: the part's own
    /// numbers), of the browser's current row's part while the browser is open, else of the part the armed tool places
    /// (a symbol, a box or a bus symbol). Refused in words for a part without variants and a text that names none of
    /// its variants.
    pub(crate) fn act_place_variant(&mut self, p: &Map<String, Value>) -> Outcome {
        let text = match string_param(p, "variant") {
            Ok(v) => v.unwrap_or_default().trim().to_owned(),
            Err(e) => return e,
        };
        let in_browser = self.tools.picker.is_some();
        let set = match &mut self.tools.picker {
            Some(picker) => picker.choose_variant(&text),
            None => self.tools.tool.as_any_mut().and_then(|tool| {
                let choice = if tool.is::<PlaceTool>() {
                    tool.downcast_mut::<PlaceTool>()?.choice_mut()?
                } else {
                    tool.downcast_mut::<BlackBoxTool>()?.choice_mut()?
                };
                choice.has_variants().then(|| choice.choose(&text))
            }),
        };
        match set {
            Some(Ok(())) => {}
            Some(Err(message)) => return Outcome::Failed { message },
            None => return Outcome::refused(key!("reason-place-no-variants")),
        }
        if !in_browser {
            self.rejoin_template_slot();
            // The label names the variant now, not at the pointer's next move.
            let relabelled = self.with_tool(|t, cx| {
                let tool = t.as_any_mut()?;
                if tool.is::<PlaceTool>() {
                    tool.downcast_mut::<PlaceTool>()?.relabel(cx)
                } else {
                    tool.downcast_mut::<BlackBoxTool>()?.relabel(cx)
                }
            });
            if let Some(Some(ToolOutput::Transient(o))) = relabelled {
                self.tools.overlay = o;
            }
            self.tools.preview = None;
        }
        Outcome::Done
    }

    fn next_rep_type(&mut self) -> Outcome {
        let Some(cat) = self.catalogue() else {
            return Outcome::refused(key!("reason-no-catalogue"));
        };
        let current = self
            .with_tool(|t, _| {
                t.as_any_mut()
                    .and_then(|a| a.downcast_mut::<PlaceTool>())
                    .map(|p| p.shape().key.clone())
            })
            .flatten();
        let Some(current) = current else {
            return Outcome::Done;
        };
        let Some(at) = cat.symbols.iter().position(|s| s.key == current) else {
            return Outcome::refused(key!("reason-no-next-rep-type"));
        };
        let fndef = cat.symbols[at].fndef_key.clone();
        let n = cat.symbols.len();
        let next = (1..n)
            .map(|k| &cat.symbols[(at + k) % n])
            .find(|s| s.fndef_key == fndef && s.allowed && s.copy.is_some() && s.grid_mismatch.is_none())
            .cloned();
        let Some(row) = next else {
            return Outcome::refused(key!("reason-no-next-rep-type"));
        };
        let Some(shape) = self.row_shape(&row) else {
            return Outcome::refused(key!("reason-unknown-symbol"));
        };
        let out = self
            .with_tool(|t, cx| {
                t.as_any_mut()
                    .and_then(|a| a.downcast_mut::<PlaceTool>())
                    .map(|p| p.set_symbol(shape, cx))
            })
            .flatten();
        if let Some(ToolOutput::Transient(o)) = out {
            self.tools.overlay = o;
        }
        Outcome::Done
    }

    /// `tool.move` (M): the keyboard move of the selection's movable entities (representations, page items
    /// and structure boxes); the grid cursor goes to the primary entity's anchor when it is not shown, else the first
    /// movable entity's (a representation's insertion point, an item's top-left bounds corner, a structure box's
    /// first outline vertex).
    pub(crate) fn act_tool_move(&mut self) -> Outcome {
        if self.tools.tool.name() != "select"
            && let Some(select) = crate::tools::tool_named("select")
        {
            self.activate_tool(select);
        }
        let Some(c) = self.canvas() else {
            return Outcome::refused(key!("reason-no-page"));
        };
        let tables = Arc::clone(&c.page().tables);
        let mut movable = transform::selected_movable(&self.tools.selection, c.page());
        // A device or a function selected by reference (`select.set` with its tag) is moved as the
        // representations the page shown draws of it, as R and X take it: the selection becomes those symbols, but
        // only once the move starts: a refused move puts the selection back as it was.
        let mut replaced = None;
        if movable.is_empty() {
            let drawn = self.drawn_reps_of_selection();
            if !drawn.is_empty() {
                let before = self.tools.selection.clone();
                let changed = self
                    .tools
                    .selection
                    .apply(&crate::tools::SelectionChange::Replace(drawn.clone()));
                replaced = Some((before, changed));
                movable = drawn;
            }
        }
        let Some(c) = self.canvas() else {
            return Outcome::refused(key!("reason-no-page"));
        };
        if movable.is_empty() {
            return Outcome::refused(key!("reason-nothing-to-move"));
        }
        if c.cursor().is_none() {
            let primary = self
                .tools
                .selection
                .primary
                .filter(|e| movable.iter().any(|m| m == e))
                .unwrap_or(movable[0]);
            let anchor = if let Some(rep) = tables.reps.iter().find(|r| r.id == primary.0) {
                // A symbol fitted to the grid (its position between grid points) is carried by a pin on the grid, so
                // the first arrow key moves it a whole step.
                let g = crate::tools::wire::PageGridMap::new(tables.grid);
                let on = |p: (i64, i64)| g.coord(g.index(p.0)) == p.0 && g.coord(g.index(p.1)) == p.1;
                Some(if on(rep.pos) {
                    rep.pos
                } else {
                    tables
                        .cps
                        .iter()
                        .filter(|c| c.rep == rep.id && on(c.at))
                        .min_by_key(|c| c.idx)
                        .map_or(rep.pos, |c| c.at)
                })
            } else if let Some(item) = tables.items.iter().find(|i| i.id == primary.0) {
                Some((item.bounds[0], item.bounds[1]))
            } else {
                tables
                    .structure_boxes
                    .iter()
                    .find(|b| b.id == primary.0)
                    .and_then(|b| b.outline.first().copied())
            };
            if let Some(anchor) = anchor {
                let at = c.page().snapper.page_to_sheet(anchor);
                let g = self.area.as_ref().map_or(0, |a| a.focused);
                if let Some(c) = self.canvas_mut(g) {
                    c.put_cursor(Some(at));
                }
                self.cursor_moved(g);
            }
        }
        let out = self
            .with_tool(|t, cx| {
                t.as_any_mut()
                    .and_then(|a| a.downcast_mut::<SelectTool>())
                    .and_then(|s| s.start_move(cx))
            })
            .flatten();
        match out {
            Some(ToolOutput::Transient(o)) => {
                if replaced.is_some_and(|(_, changed)| changed) {
                    self.announce_selection();
                }
                self.tools.overlay = o;
                self.announce_tool();
                Outcome::Done
            }
            _ => {
                if let Some((before, _)) = replaced {
                    self.tools.selection = before;
                }
                Outcome::refused(key!("reason-no-cursor"))
            }
        }
    }

    /// Whether R rotates something of the selection and M moves something of it, as [`Self::act_tool_key`] and
    /// [`Self::act_tool_move`] take it: its symbols, and its symbols, texts and boxes; a device or a function selected
    /// by reference as its symbols here.
    pub(crate) fn selection_turns_and_moves(&self) -> (bool, bool) {
        let Some(c) = self.canvas() else {
            return (false, false);
        };
        let drawn = !self.drawn_reps_of_selection().is_empty();
        let reps = selection_kinds(&self.tools.selection, &c.page().tables)
            .iter()
            .any(|(_, k)| *k == EntityKind::Rep);
        let movable = !transform::selected_movable(&self.tools.selection, c.page()).is_empty();
        (reps || drawn, movable || drawn)
    }

    /// The representations of the page shown that the selection names by reference: for a selected device or function
    /// the page tables do not list, the representations drawing it; empty when nothing of the selection is drawn here.
    /// An actuator's marks are not among them: N-FL-6 puts them where its turn or move leaves them (doc 11 §3.4 rule 4).
    fn drawn_reps_of_selection(&self) -> Vec<EntityRef> {
        let Some(page) = self.canvas().map(|c| Arc::clone(c.page())) else {
            return Vec::new();
        };
        self.selected_targets()
            .into_iter()
            .filter(|e| crate::tools::entity_kind(&page.tables, *e) == Some(EntityKind::Rep))
            .collect()
    }

    /// `rep.exchange {symbol?}`: on exactly one selected representation that draws no interruption point;
    /// without `symbol` the picker opens in exchange mode, with one the tool is armed at once.
    pub(crate) fn act_rep_exchange(&mut self, p: &Map<String, Value>) -> Outcome {
        let Some(c) = self.canvas() else {
            return Outcome::refused(key!("reason-no-page"));
        };
        let tables = Arc::clone(&c.page().tables);
        let reps: Vec<EntityRef> = selection_kinds(&self.tools.selection, &tables)
            .into_iter()
            .filter(|(_, k)| *k == EntityKind::Rep)
            .map(|(e, _)| e)
            .collect();
        let rep = match reps.as_slice() {
            [] => {
                return Outcome::refused(key!("reason-nothing-selected"));
            }
            [one] => *one,
            _ => {
                return Outcome::refused(key!("reason-one-rep"));
            }
        };
        if tables.reps.iter().any(|r| r.id == rep.0 && r.ip.is_some()) {
            return Outcome::refused(key!("reason-ip-exchange"));
        }
        let Some(cat) = self.catalogue() else {
            return Outcome::refused(key!("reason-no-catalogue"));
        };
        self.tools.exchange_rep = Some(rep);
        match string_param(p, "symbol") {
            Err(e) => e,
            Ok(Some(s)) => {
                let Some(i) = cat
                    .symbols
                    .iter()
                    .position(|r| r.allowed && (r.key == s || r.copy.is_some_and(|c| c.to_string() == s)))
                else {
                    return Outcome::refused(key!("reason-unknown-symbol"));
                };
                self.arm_exchange(cat, i)
            }
            Ok(None) => {
                let Some(folio) = self.current_folio().map(str::to_owned) else {
                    return Outcome::refused(key!("reason-no-page"));
                };
                self.tools.picker = Some(Picker::new(PickerMode::Exchange, &folio, cat));
                Outcome::Done
            }
        }
    }

    /// A command of the host on the active selection (Delete): the tool's commit path with the after-commit duties.
    pub(in crate::shell) fn commit_from_host(&mut self, cmd: &dyn ew_api::DynCommand) -> Outcome {
        self.mark_before_commit();
        let out = self.run_commit(cmd);
        self.tools.overlay = crate::tools::Overlay::default();
        self.tools.preview = None;
        out
    }

    /// What the after-commit duties compare with, read before a drawing step commits: the page as drawn, and the wires
    /// as they are before the first commit of the step.
    pub(in crate::shell) fn mark_before_commit(&mut self) {
        self.tools.before_commit = self.canvas().map(|c| Arc::clone(&c.page().tables));
        if self.tools.looks_before.is_none() {
            self.tools.looks_before = Some(self.wire_looks());
        }
    }

    /// Says which wires that stood already took another size by the drawing step just committed (a load behind a larger
    /// breaker on their return), as a change of a part does. A wire made a cable's core took the size of the cable the
    /// person chose, which is not said.
    fn say_resized(&mut self, mut before: Vec<ew_api::output::WireLook>) {
        let now = self.wire_looks();
        let wires = now.iter().filter(|w| !w.core).map(|w| (w.wire, &w.csa));
        let sizes: std::collections::BTreeMap<_, _> = wires.collect();
        before.retain(|w| sizes.get(&w.wire).is_some_and(|csa| **csa != w.csa));
        if let Some(said) = self.wires_changed(&before, &[]) {
            let undo = self.undo_offer();
            self.notes
                .push_beneath(Note::new("resized", said).offering([undo]));
        }
    }

    /// The after-commit duties, at the end of a dispatch: a committed record the page tables no longer
    /// hold, or the project no longer holds, leaves the selection; the place tool's shape is read again for a new
    /// revision.
    pub(in crate::shell) fn after_commit(&mut self) {
        // A box armed with records this dispatch took away (a Delete in a navigator, as an Undo would) ends.
        self.end_tool_without_records();
        self.after_layout_commit();
        // A paste opens no station's view ([`Self::say_card_waits`]).
        let pasted = self.tools.pasted;
        self.after_paste();
        self.after_place();
        self.refresh_place_shape();
        self.refresh_strip_tag();
        self.place_terminal_row();
        // A sticky join target fills the next slot, then makes new auxiliary functions.
        self.refresh_join_target();
        self.cancel_stale_move();
        if let Some(looks) = self.tools.looks_before.take() {
            self.say_resized(looks);
        }
        let Some(before) = self.tools.before_commit.take() else {
            self.tools.result_note = None;
            return;
        };
        let Some(now) = self.canvas().map(|c| Arc::clone(&c.page().tables)) else {
            self.tools.result_note = None;
            return;
        };
        self.say_result(&before, &now);
        self.say_card_waits(&before, &now, pasted);
        // A bus line just drawn without a cable asks for one.
        let drawn = now
            .connections
            .iter()
            .filter(|c| c.kind == "bus" && !before.connections.iter().any(|b| b.id == c.id))
            .map(|c| c.id)
            .find(|id| {
                self.project
                    .as_ref()
                    .is_some_and(|p| p.session.bus_cable_form(&[*id]).cable.is_none())
            });
        // A bus line drawn without a cable says so, with Choose cable… opening its Cable form (no cable was asked
        // for, and the person looked for it in Properties). A toast, not a form, so drawing several lines goes on.
        if let Some(line) = drawn {
            let choose = self.session_offer(
                "choose_cable",
                key!("note-action-choose-cable"),
                vec![
                    crate::notifications::select_step(&[line]),
                    ("bus.cable", json!({})),
                ],
            );
            let text = strings::text(key!("toast-bus-line-no-cable")).to_owned();
            self.notes.push(Note::new("bus_line", text).offering([choose]));
        }
        self.turn_new_terminals(&before, &now);
        self.say_first_wire(&before, &now);
        // The IP tool's ghost proposes its next name on the page as the commit left it (its kept direction may meet
        // the name it just placed).
        self.after_ip_commit();
        // What the page no longer draws leaves the selection, and so does a record the commit took out of the project
        // that the page never drew (a device selected by its tag, from a navigator or from Find).
        let session = self.project_session();
        let kept: Vec<EntityRef> = self
            .tools
            .selection
            .items
            .iter()
            .copied()
            .filter(|e| {
                entity_kind(&now, *e).is_some()
                    || (entity_kind(&before, *e).is_none() && session.is_none_or(|s| s.can_be_picked(e.0)))
            })
            .collect();
        if kept != self.tools.selection.items && self.tools.selection.apply(&SelectionChange::Replace(kept)) {
            self.announce_selection();
        }
    }

    /// After an undo, a redo or any dispatch that commits (a Delete in a navigator): a black box armed before it whose records ([`crate::tools::black_box::BlackBoxTool::records`]) the step took
    /// out of the project is escaped and ended, so that it is armed again from the project as it is (put
    /// down, it named a symbol copy the Undo had taken). A tool whose records are all there stays armed.
    fn end_tool_without_records(&mut self) {
        let records: Vec<String> = self
            .tools
            .tool
            .as_any_mut()
            .and_then(|a| a.downcast_mut::<crate::tools::black_box::BlackBoxTool>())
            .map(|t| t.records().into_iter().map(str::to_owned).collect())
            .unwrap_or_default();
        let gone = self.project_session().is_some_and(|s| {
            records
                .iter()
                .filter_map(|r| r.parse::<ew_api::output::Uuid>().ok())
                .any(|id| !s.record_exists(id))
        });
        if !gone {
            return;
        }
        if let Some(out) = self.run_tool(&CanvasEvent::Escape) {
            let _ = self.apply_tool_output(out);
        }
        self.end_editing_tool();
    }

    /// After a committed placement of the schematic Place tool: the representations the page tables
    /// hold now and did not before the commit are the selection, one selection change; the tool stays armed.
    fn after_place(&mut self) {
        if !std::mem::take(&mut self.tools.placed) {
            return;
        }
        let before = self.tools.before_commit.clone();
        let Some(now) = self.canvas().map(|c| Arc::clone(&c.page().tables)) else {
            return;
        };
        let placed: Vec<EntityRef> = now
            .reps
            .iter()
            .filter(|r| {
                before
                    .as_ref()
                    .is_none_or(|b| !b.reps.iter().any(|o| o.id == r.id))
            })
            .map(|r| EntityRef(r.id))
            .collect();
        if !placed.is_empty() && self.tools.selection.apply(&SelectionChange::Replace(placed)) {
            self.announce_selection();
        }
    }

    /// After a committed paste: Select takes over with the pasted representations selected, one selection change.
    /// The pasted representations are those the page tables hold now and did not before the commit; a paste fitted to the
    /// page's grid has its wires routed and says so ([`Self::finish_fitted_paste`]).
    fn after_paste(&mut self) {
        if !std::mem::take(&mut self.tools.pasted) {
            return;
        }
        let before = self.tools.before_commit.clone();
        let Some(now) = self.canvas().map(|c| Arc::clone(&c.page().tables)) else {
            return;
        };
        let pasted: Vec<EntityRef> = now
            .reps
            .iter()
            .filter(|r| {
                before
                    .as_ref()
                    .is_none_or(|b| !b.reps.iter().any(|o| o.id == r.id))
            })
            .map(|r| EntityRef(r.id))
            .collect();
        // A pasted interruption point keeps its name, an explicit act like a typed one, so it
        // continues the points of that name; the toast says which, so nothing joins silently.
        let continued: Vec<String> = now
            .reps
            .iter()
            .filter(|r| pasted.contains(&EntityRef(r.id)))
            .filter_map(|r| r.ip.as_ref())
            .filter(|ip| !ip.continuation.is_empty())
            .map(|ip| strings::format(key!("toast-paste-ip-continues"), &[&ip.name, &ip.continuation]))
            .collect();
        // The paste's toast takes them in: a sentence more of its step.
        if !continued.is_empty() {
            let undo = self.undo_offer();
            self.notes
                .push(Note::of("edit", continued).offering([undo]).joining());
        }
        if let Some(select) = tool_named("select") {
            self.activate_tool(select);
        }
        if let Some(fit) = self.tools.paste_fit.take() {
            self.finish_fitted_paste(fit, &pasted, before.as_deref());
        }
        if self.tools.selection.apply(&SelectionChange::Replace(pasted)) {
            self.announce_selection();
        }
    }

    /// A paste fitted to the page's grid: the wires it brought are routed anew between the same ends, folded
    /// into the paste's undo step, and a message says that the paste was fitted, how many of its symbols and junctions
    /// moved onto the grid and that the wires were redrawn. `pasted` are the pasted representations, `before` the page
    /// tables before the paste.
    fn finish_fitted_paste(
        &mut self,
        fit: crate::tools::PasteFit,
        pasted: &[EntityRef],
        before: Option<&ew_api::output::PageTables>,
    ) {
        let Some(now) = self.canvas().map(|c| Arc::clone(&c.page().tables)) else {
            return;
        };
        let new = |id: Uuid, old: &dyn Fn(&ew_api::output::PageTables) -> bool| {
            before.is_none_or(|b| !old(b)) && !id.is_nil()
        };
        // Moved: the pasted symbols and junctions that do not stand where the fragment put them.
        let moved = |unfitted: &[(i64, i64)], at: Vec<(i64, i64)>| {
            let mut left = unfitted.to_vec();
            at.into_iter()
                .filter(|p| match left.iter().position(|q| q == p) {
                    Some(i) => {
                        left.swap_remove(i);
                        false
                    }
                    None => true,
                })
                .count()
        };
        let reps: Vec<(i64, i64)> = now
            .reps
            .iter()
            .filter(|r| pasted.contains(&EntityRef(r.id)))
            .map(|r| r.pos)
            .collect();
        let junctions: Vec<(i64, i64)> = now
            .junctions
            .iter()
            .filter(|j| new(j.id, &|b| b.junctions.iter().any(|o| o.id == j.id)))
            .map(|j| j.at)
            .collect();
        let count = moved(&fit.reps, reps) + moved(&fit.junctions, junctions);
        let mut ids: Vec<Uuid> = now
            .connections
            .iter()
            .filter(|c| new(c.id, &|b| b.connections.iter().any(|o| o.id == c.id)))
            .map(|c| c.id)
            .collect();
        ids.extend(pasted.iter().map(|e| e.0));
        let plan = self.current_folio().map(str::to_owned).and_then(|folio| {
            self.project
                .as_ref()?
                .session
                .route_plan(&folio, &ew_api::routing::RouteScope::Selection(ids))
        });
        if let Some(params) = plan.as_ref().and_then(|p| p.params.clone()) {
            let mark = self.step_mark();
            if self.run_commit(&params) == Outcome::Done {
                self.fold_since(&mark);
            }
            // The canvas shows the routes (the end of the dispatch synchronised it before this commit).
            self.sync_views();
        }
        let mut text = strings::format_counted(crate::count_key!("toast-paste-fitted"), count, &[&fit.grid]);
        // The wires the router found no way for stay dashed: the message counts them and says what to do (it said
        // the wires were redrawn while two were not).
        let lost = plan.as_ref().map_or(0, |p| p.plan.unrouted.len());
        if lost > 0 {
            text.push(' ');
            text.push_str(&strings::format_count(
                crate::count_key!("toast-wires-unrouted"),
                lost,
            ));
        }
        self.notify(text, true);
    }

    /// A terminal drawn alone whose first wire, just drawn or made on placing, landed on the side it does not want
    /// turns with the unwired terminals of its row (doc 08 §6.3): `terminal.swap_sides`, folded into the step that made
    /// the wire, so one undo takes both back. A wired terminal and a strip segment never turn.
    fn turn_new_terminals(&mut self, before: &ew_api::output::PageTables, now: &ew_api::output::PageTables) {
        if before.page != now.page {
            return;
        }
        let new: Vec<ew_api::output::Uuid> = now
            .connections
            .iter()
            .filter(|c| !before.connections.iter().any(|b| b.id == c.id))
            .map(|c| c.id)
            .collect();
        let Some(project) = self.project.as_ref() else {
            return;
        };
        if new.is_empty() {
            return;
        }
        let all = project.session.terminals_to_turn(&new);
        if all.is_empty() {
            return;
        }
        // The row turns in one step; where a terminal of it cannot turn (Swap sides refuses it: no clamp on each side),
        // each turns alone, so that one holds back no other. What turned is what the toast says.
        let turn: Vec<_> = if self.swap_folded(&all) {
            all
        } else {
            all.iter().copied().filter(|t| self.swap_folded(&[*t])).collect()
        };
        // The canvas shows the turn (the end of the dispatch synchronised it before this commit).
        self.sync_views();
        // The step's toast says it: the clamp the first wire is on now and its side.
        let Some(now) = self.canvas().map(|c| Arc::clone(&c.page().tables)) else {
            return;
        };
        let turned = |rep: Uuid| {
            now.reps
                .iter()
                .any(|r| r.id == rep && r.device.is_some_and(|d| turn.contains(&d)))
        };
        let Some(landed) = now
            .cps
            .iter()
            .find(|c| c.side.is_some() && turned(c.rep) && c.connections.iter().any(|w| new.contains(w)))
        else {
            return;
        };
        let text = strings::format(
            key!("toast-terminal-turned"),
            &[
                &crate::describe::pin_in_sentence(&landed.label),
                landed.side.unwrap_or_default(),
            ],
        );
        if self.notes.said_in_action() {
            self.notes.extend_newest(text, None);
        } else {
            self.notes.push(Note::new("terminal_turned", text));
        }
    }

    /// `terminal.swap_sides` of `terminals`, folded into the step before it (the one that made the wire); whether they
    /// turned. A refusal changes nothing and says nothing: the wire stands where it was drawn.
    fn swap_folded(&mut self, terminals: &[Uuid]) -> bool {
        let mark = self.step_mark();
        let cmd = SwapTerminalSides {
            terminals: terminals.iter().copied().map(Id::from_uuid).collect(),
        };
        self.run_commit(&cmd) == Outcome::Done && self.fold_since(&mark)
    }

    /// The commit that gave the project its first numbered wires while its pages print no wire numbers says so once,
    /// with Show wire numbers (doc 03 §5.1): every numbered wire of the project is new on the page on show. Nothing is
    /// stored: a project that has a numbered wire never says it again.
    fn say_first_wire(&mut self, before: &ew_api::output::PageTables, now: &ew_api::output::PageTables) {
        // The page before and after the step must be one: on another page every wire would read as new.
        if self.wire_numbers_on() || before.page != now.page {
            return;
        }
        let Some(project) = self.project.as_ref() else {
            return;
        };
        let numbered = project.session.wire_numbers();
        let new: Vec<&str> = now
            .connections
            .iter()
            .filter(|c| !before.connections.iter().any(|b| b.id == c.id))
            .filter_map(|c| numbered.iter().find(|(w, _)| *w == c.id).map(|(_, n)| n.as_str()))
            .collect();
        let Some(first) = new.first() else { return };
        if new.len() != numbered.len() {
            return;
        }
        let text = strings::format(key!("toast-first-wire"), &[first]);
        let show = self.session_offer(
            "show_wire_numbers",
            key!("note-action-show-wire-numbers"),
            vec![("project.wire_numbers", json!({ "on": true }))],
        );
        // A toast this step said already (a placement's, Route's) ends with it; else it is a toast of its own.
        if self.notes.said_in_action() {
            self.notes.extend_newest(text, show);
        } else {
            self.notes.push(Note::new("wire_numbers", text).offering([show]));
        }
    }

    /// A pending drag or keyboard move whose selection changed or whose representations are gone is escaped at the end
    /// of the dispatch that changed them: its ghost, readout and preview go.
    fn cancel_stale_move(&mut self) {
        let stale = self
            .with_tool(|t, cx| {
                t.as_any_mut()
                    .and_then(|a| a.downcast_mut::<SelectTool>())
                    .is_some_and(|s| s.pending_move_stale(cx))
            })
            .unwrap_or(false);
        if stale {
            // The tool's answer is `Cancel`; the host's part of it follows.
            let _ = self.with_tool(|t, cx| t.on_event(&CanvasEvent::Escape, cx));
            self.tools.overlay = crate::tools::Overlay::default();
            self.tools.preview = None;
            self.announce_tool();
        }
    }

    /// The place tool's shape after a new revision: read once again through the per-revision cache, so
    /// a library update reaches the floating symbol; nothing else of the tool changes.
    fn refresh_place_shape(&mut self) {
        if self.tools.tool.name() != "place" {
            return;
        }
        let Some(rev) = self.project_epoch().zip(self.revision()) else {
            return;
        };
        if self.tools.shapes.as_ref().is_some_and(|(r, _)| *r == rev) {
            return;
        }
        let copy = self
            .with_tool(|t, _| {
                t.as_any_mut()
                    .and_then(|a| a.downcast_mut::<PlaceTool>())
                    .map(|p| p.shape().copy)
            })
            .flatten();
        let Some(copy) = copy else { return };
        if let Some(shape) = self.cached_shape(copy.to_string(), |s| s.symbol_shape(copy)) {
            let _ = self.with_tool(|t, _| {
                if let Some(p) = t.as_any_mut().and_then(|a| a.downcast_mut::<PlaceTool>()) {
                    p.replace_shape(shape);
                }
            });
        }
    }

    /// The live-region text of the place tool after a change: `Place <key>: <label>, at <cell>`, the label as the
    /// ghost has it (its turn and its target).
    pub(in crate::shell) fn announce_place(&mut self) {
        let Some(Ghost::Place { symbol, at_nm, .. }) = self.tools.tool.ghost() else {
            return;
        };
        let Some(c) = self.canvas() else { return };
        let label = self
            .tools
            .overlay
            .labels()
            .next()
            .map(str::to_owned)
            .unwrap_or_default();
        let cell = at_nm
            .map(|p| c.page().snapper.page_to_sheet(p))
            .and_then(|s| c.page().cell_text(s));
        self.tools.announcement = Some(match cell {
            Some(cell) => strings::format(key!("announce-place"), &[&symbol, &label, &cell]),
            None => strings::format(key!("announce-place-no-cell"), &[&symbol, &label]),
        });
    }
}
