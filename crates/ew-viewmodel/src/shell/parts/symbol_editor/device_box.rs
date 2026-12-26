// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The actions of the device box (doc 07 §2.5, §5.6: Arrange…): `parts.draw {what: box}`, `part.pin`, `part.box_size`,
//! `part.box_select` and the drawing's own actions while a box is arranged, on the box of
//! [`crate::shell::symbol_document::DeviceBox`].

use crate::shell::Frame;
use crate::shell::Outcome;
use crate::shell::parts::State;
use crate::shell::symbol_document::{
    DeviceBox, SIDES, SymbolEditor, Why, as_it_reads, from_words, names_locked, trim_mm, why,
};
use crate::shell::whole::Area;
use crate::{key, strings};
use ew_api::PartSheet;
use ew_api::part_box::{Dir4, EDIT_STEP, PinRow, PinsFrom, gives_field};
use serde_json::{Map, Value, json};

fn side_of(word: &str) -> Option<Dir4> {
    SIDES.iter().find(|(w, ..)| *w == word).map(|(_, d, _)| d.clone())
}

/// The marked pins of box `b` moved with pin `idx` in one step of its history (doc 07 §5.6): dragged along its own edge
/// to `at` millimetres, each marked pin goes as far along its edge; else every marked pin goes onto the edge `side`, in
/// the pin table's order, packed from its first corner ([`PartSheet::move_pins`]).
fn group_move(b: &mut DeviceBox, idx: u16, side: Dir4, at: Option<f64>) {
    let order: Vec<u16> = (b.pin_table().iter())
        .map(|l| l.idx)
        .filter(|i| b.selection.contains(i))
        .collect();
    let steps = b.steps();
    let own = steps.pins.iter().find(|q| q.0 == idx).map(|q| (q.1.clone(), q.2));
    let to = at.map(|mm| ((mm * 1e6) / EDIT_STEP as f64).round() as i64);
    match (own, to) {
        (Some((old, from)), Some(to)) if old == side => {
            let delta = to - from;
            let mut moved: Vec<(u16, Dir4, i64)> = (steps.pins.into_iter())
                .filter(|q| order.contains(&q.0))
                .collect();
            // The farthest first, so that none takes the place of one of them that moves next.
            moved.sort_by_key(|q| if delta > 0 { -q.2 } else { q.2 });
            b.edit(|d| {
                for (i, s, a) in moved {
                    d.place_pin(i, s, (a + delta) * EDIT_STEP);
                }
            });
        }
        _ => {
            b.edit(|d| d.move_pins(&order, side));
        }
    }
}

fn outcome_words(out: Outcome) -> Result<(), Why> {
    match out {
        Outcome::Done => Ok(()),
        Outcome::Failed { message } => Err(as_it_reads(message)),
        Outcome::Refused { reason } => Err(reason),
    }
}

impl Area<State> {
    /// `parts.draw {what: box, part?}` (Arrange… under the part's pins in Parts and in the device browser, which names
    /// it by `part`; Arrange its box… and Add pin on a placed box, which name it by the device in Properties): the
    /// part's box as the drawing of the place, its pins the sheet's. A part that is not his opens in Parts as it is,
    /// and a line says that Make my own from it is the way to its pins; on the open sheet it is refused in words.
    pub(in crate::shell) fn arrange_box(&mut self, part: Option<&str>) -> Outcome {
        let open_here = part.is_some()
            || self
                .parts_place
                .as_deref()
                .and_then(|p| p.sheet.as_ref())
                .is_none();
        if open_here {
            let named = part.map_or_else(|| json!({}), |part| json!({ "part": part }));
            let opened = self.dispatch("parts.open", &named);
            if opened != Outcome::Done {
                return opened;
            }
        }
        let Some(open) = self.parts_place.as_deref().and_then(|p| p.sheet.as_ref()) else {
            return Outcome::refused(key!("reason-no-part-open"));
        };
        if !open.editable() {
            if open_here {
                self.notify(strings::text(key!("toast-box-pin-not-yours")).to_owned(), false);
                return Outcome::Done;
            }
            return Outcome::refused(key!("reason-part-not-yours"));
        }
        let draft = open.sheet.clone();
        let area = self.parts_session().and_then(|s| s.widest_drawing_area());
        if self.symbol_editor.is_none() {
            // A drawing holds the box; nothing of a symbol is in hand under it.
            let Ok(blank) = ew_api::symbols::SymbolDraft::new("", strings::text(key!("symbol-untitled")))
            else {
                return Outcome::refused(key!("reason-no-part-open"));
            };
            self.symbol_editor = Some(SymbolEditor::new(blank));
        }
        self.state_mut().symbol_editor_generation = self.state().symbol_editor_generation.wrapping_add(1);
        let generation = self.state().symbol_editor_generation;
        if let Some(editor) = &mut self.symbol_editor {
            editor.shown = true;
            editor.generation = generation;
            let mut b = DeviceBox::new(draft);
            b.area = area;
            editor.device_box = Some(b);
        }
        self.enter_place();
        Outcome::Done
    }

    /// Done and To the part on the box: the open sheet takes the box's pins and their places, and the place shows the
    /// part again; a drawing of a symbol in hand under the box stays in hand.
    pub(in crate::shell::parts) fn close_box(&mut self) -> Outcome {
        let Some(b) = self.symbol_editor.as_mut().and_then(|e| e.device_box.take()) else {
            return Outcome::refused(key!("reason-no-device-box"));
        };
        let changed = b.dirty();
        let mut draft = b.draft;
        // A box arranged keeps its layout as the screen shows it, as 0.3.5's box Save did: a part with pins of its own
        // that had none takes the one drawn here. A card's or a bus device's box takes one only from a pin placed or
        // a size given (`relayout`). A box nobody arranged keeps none, and its part's Save draws no placed box anew.
        if changed && draft.box_.is_none() && draft.pins_from().is_none() && !draft.pins.is_empty() {
            draft.box_ = Some(draft.box_steps().layout(EDIT_STEP));
        }
        if let Some(editor) = &mut self.symbol_editor {
            editor.shown = false;
            if !editor.in_hand() {
                self.symbol_editor = None;
            }
        }
        if changed && let Some(open) = self.parts_place.as_deref_mut().and_then(|p| p.sheet.as_mut()) {
            open.sheet = draft;
            self.sheet_changed();
        }
        Outcome::Done
    }

    /// The draft of the part the pin actions change: the box's while it is arranged, else the open sheet of Parts.
    fn pin_draft(&mut self) -> Option<&mut PartSheet> {
        let frame: &mut Frame = self;
        if let Some(b) = frame.symbol_editor.as_mut().and_then(|e| e.device_box.as_mut()) {
            return Some(&mut b.draft);
        }
        frame
            .parts_place
            .as_deref_mut()
            .and_then(|p| p.sheet.as_mut())
            .map(|o| &mut o.sheet)
    }

    /// `part.pin {add?, name?, remove?, pin?, role?, gives?, side?, at?, before?}`: the pins of the part being edited. `add`
    /// adds a pin (named `name`, else the next free number), on the box arranged after the selected one; `remove` removes pin `remove`; with `pin`: `name` and
    /// `role` name it and say what it carries, `side` with `at` (millimetres along the edge, a number or as it is typed)
    /// puts it there, and `side` alone moves it onto that edge, before pin `before` or after the others. Refused in words
    /// for a part whose pins come from its channels or its symbol, except that a card's pin is put on its edge and
    /// moved along it (its name and what it carries are the part's). A bus device's pins are its own.
    pub(crate) fn act_part_pin(&mut self, p: &Map<String, Value>) -> Outcome {
        let index = |name: &str| {
            p.get(name)
                .and_then(Value::as_u64)
                .and_then(|n| u16::try_from(n).ok())
        };
        let text = |name: &str| p.get(name).and_then(Value::as_str);
        // A part is no project's: what is typed for it goes by the window's decimal mark.
        let comma = strings::LengthOf::Library.comma();
        let at = match p.get("at") {
            Some(Value::String(typed)) => {
                if let Some(why) = ew_api::output::two_readings(typed, comma) {
                    return Outcome::Failed {
                        message: crate::shell::tools::rejected_words(&why),
                    };
                }
                match ew_api::output::parse_mm(typed) {
                    Some(nm) => Some(nm as f64 / 1e6),
                    None => return crate::shell::failed(key!("symbol-prop-invalid"), &[]),
                }
            }
            at => at.and_then(Value::as_f64),
        };
        let in_box = self
            .symbol_editor
            .as_ref()
            .is_some_and(|e| e.device_box.is_some());
        // Many pins marked: an edge chosen on a marked row, or a marked pin dragged, moves them all in one step.
        if in_box
            && text("name").is_none()
            && text("role").is_none()
            && let (Some(word), Some(idx)) = (text("side"), index("pin"))
            && let Some(b) = self.symbol_editor.as_mut().and_then(|e| e.device_box.as_mut())
            && b.selection.len() > 1
            && b.selection.contains(&idx)
            && b.places_pins()
        {
            let Some(side) = side_of(word) else {
                return Outcome::Failed {
                    message: strings::render(&why(key!("box-side-invalid"), &[])),
                };
            };
            group_move(b, idx, side, at);
            return Outcome::Done;
        }
        let after = (self.symbol_editor.as_ref())
            .and_then(|e| e.device_box.as_ref())
            .and_then(|b| b.selection.last().copied());
        let Some(draft) = self.pin_draft() else {
            return Outcome::refused(key!("reason-no-part-open"));
        };
        if let Some(from) = names_locked(draft) {
            let names = p.get("add") == Some(&Value::Bool(true))
                || p.contains_key("remove")
                || text("name").is_some();
            // What a pin carries and gives is the part's, whatever symbol draws it; a card's form says it of its pins but
            // its digital outputs.
            let says = text("role").is_some() || text("gives").is_some();
            let output = index("pin")
                .is_some_and(|i| (draft.pins.iter()).any(|x| x.idx == i && draft.is_channel_output(&x.name)));
            let of_symbol = says && !names && (from == PinsFrom::Symbol || output);
            let names = names || says;
            // A card's or a station's own pins (PE beside its channels) are the person's: added, named and removed here.
            let pin = index("pin").or_else(|| index("remove"));
            let own = from == PinsFrom::Channels
                && (p.get("add") == Some(&Value::Bool(true))
                    || pin.is_some_and(|i| {
                        draft
                            .pins
                            .iter()
                            .any(|x| x.idx == i && !draft.given_by_form(&x.name))
                    }));
            // A pin no piece has is taken away here (the × beside it): no cell of a piece names it.
            let waits = index("remove").is_some_and(|i| {
                let waiting = draft.waiting_pins();
                (draft.pins.iter()).any(|x| x.idx == i && waiting.contains(&x.name))
            });
            if !of_symbol && !waits && ((names && !own) || !draft.places_pins()) {
                return Outcome::Failed {
                    message: from_words(from),
                };
            }
        }
        // A place typed between two steps of the pin grid, or on a corner, and where the pin stands instead.
        let taken = std::cell::Cell::new(None);
        let place = |d: &mut PartSheet, idx: u16, side: Dir4, mm: f64| -> bool {
            let at = (mm * 1e6).round() as i64;
            if !d.place_pin(idx, side, at) {
                return false;
            }
            let stands = d
                .box_steps()
                .pins
                .into_iter()
                .find(|pin| pin.0 == idx)
                .map_or(at, |pin| pin.2 * EDIT_STEP);
            if stands != at {
                taken.set(Some((mm, stands)));
            }
            true
        };
        let change = |d: &mut PartSheet| -> Result<Option<u16>, Why> {
            if p.get("add") == Some(&Value::Bool(true)) {
                return Ok(Some(d.add_pin_after(after, text("name"))));
            }
            if p.contains_key("remove") {
                let idx = index("remove").ok_or_else(|| why(key!("box-pin-unknown"), &[]))?;
                return if d.remove_pin(idx) {
                    Ok(None)
                } else {
                    Err(why(key!("box-pin-unknown"), &[]))
                };
            }
            let idx = index("pin").ok_or_else(|| why(key!("box-pin-unknown"), &[]))?;
            if text("name").is_some() || text("role").is_some() || text("gives").is_some() {
                let role = text("role").map(|r| if r == "none" { "" } else { r });
                // The drawing of the box undoes a step; the sheet keeps what was typed with its message.
                let set = if in_box {
                    PartSheet::set_pin
                } else {
                    PartSheet::type_pin
                };
                d.comma = Some(comma);
                set(d, idx, text("name"), role, text("gives"))
                    .map_err(|e| crate::shell::parts::part_dialog::draft_why(&e))?;
            }
            if let Some(word) = text("side") {
                let side = side_of(word).ok_or_else(|| why(key!("box-side-invalid"), &[]))?;
                let done = match at {
                    Some(mm) => place(d, idx, side, mm),
                    None => d.move_pin(idx, side, index("before")),
                };
                if !done {
                    return Err(why(key!("box-pin-unknown"), &[]));
                }
            } else if let Some(mm) = at {
                let side = d
                    .box_steps()
                    .pins
                    .into_iter()
                    .find(|pin| pin.0 == idx)
                    .map(|pin| pin.1)
                    .ok_or_else(|| why(key!("box-pin-unknown"), &[]))?;
                place(d, idx, side, mm);
            }
            Ok(None)
        };
        let result = if in_box {
            let Some(b) = self.symbol_editor.as_mut().and_then(|e| e.device_box.as_mut()) else {
                return Outcome::Done;
            };
            let result = b.edit(change);
            // A new pin is the one selected: its name is typed next.
            if let Ok(Some(added)) = &result {
                b.selection = vec![*added];
            }
            if let Err(message) = &result {
                b.error = Some(message.clone());
            }
            result
        } else {
            let result = change(draft);
            // What a pin cannot give is said on the form's line, which is always there: the sheet stands still.
            let said = index("pin").is_some_and(|i| draft.message(&gives_field(i)).is_some());
            // Ready for and the lacks follow the pins as they follow every other field.
            if result.is_ok() || said {
                self.sheet_changed();
            }
            if result.is_err() && said {
                self.said_at(crate::shell::said::Said::Sheet);
            }
            result
        };
        if let (Ok(_), Some((typed, stands))) = (&result, taken.get()) {
            self.notes.push(crate::notifications::Note::new(
                "part",
                strings::format(
                    key!("box-pin-on-step"),
                    &[
                        &strings::mm_number(&trim_mm(stands as f64 / 1e6), strings::LengthOf::Library),
                        &strings::mm_number(&trim_mm(EDIT_STEP as f64 / 1e6), strings::LengthOf::Library),
                        &strings::mm_number(&trim_mm(typed), strings::LengthOf::Library),
                    ],
                ),
            ));
        }
        match result {
            Ok(_) => Outcome::Done,
            Err(why) => Outcome::Failed {
                message: strings::render(&why),
            },
        }
    }

    /// `part.box_size {width, height, from_left?, from_top?}` in millimetres: the box's size, no smaller than its pins
    /// need; with `from_left` the width changes at the left edge and with `from_top` the height at the top, the pins on
    /// the other edges staying where they stand. A size its pins do not let it take is said, by the pin that holds the
    /// edge.
    pub(crate) fn act_part_box_size(&mut self, p: &Map<String, Value>) -> Outcome {
        let from = |name: &str| p.get(name) == Some(&Value::Bool(true));
        let side = |name: &str| p.get(name).and_then(Value::as_f64).filter(|v| *v > 0.0);
        let Some(b) = self.symbol_editor.as_mut().and_then(|e| e.device_box.as_mut()) else {
            return Outcome::refused(key!("reason-no-device-box"));
        };
        if !b.places_pins() {
            return Outcome::Failed {
                message: b.pins_from().unwrap_or_default(),
            };
        }
        let now = b.steps();
        let nm = |v: Option<f64>, steps: i64| v.map_or(steps * EDIT_STEP, |mm| (mm * 1e6).round() as i64);
        let (w, h) = (nm(side("width"), now.w), nm(side("height"), now.h));
        let (left, top) = (from("from_left"), from("from_top"));
        b.edit(|d| d.size_box(w, h, left, top));
        // A side typed smaller than the pins on the edges along it let the box be: which pin holds it, a step from the
        // corner on the side that moved.
        let got = b.steps();
        let table = b.pin_table();
        let steps = |nm: i64| ((nm as f64) / (EDIT_STEP as f64)).round() as i64;
        let mut said = Vec::new();
        for (along, typed, length, from_start, key) in [
            (true, steps(w), got.w, left, key!("box-size-floor-width")),
            (false, steps(h), got.h, top, key!("box-size-floor-height")),
        ] {
            if length <= typed.max(2) {
                continue;
            }
            let on_edge = (table.iter()).filter(|l| matches!(l.side, Dir4::Up | Dir4::Down) == along);
            let holder = if from_start {
                on_edge.min_by_key(|l| l.at)
            } else {
                on_edge.max_by_key(|l| l.at)
            };
            if let Some(pin) = holder {
                let mm = |s: i64| {
                    strings::mm_number(&trim_mm((s * EDIT_STEP) as f64 / 1e6), strings::LengthOf::Library)
                };
                said.push(strings::format(key, &[&mm(length), &pin.name]));
            }
        }
        for text in said {
            self.notes.push(crate::notifications::Note::new("part", text));
        }
        Outcome::Done
    }

    /// `part.box_select {pins, mode?}`: the selected pins of the device box, `pins` a list of pin numbers or `all`;
    /// `mode` `replace` (the default), `add` or `toggle`.
    pub(crate) fn act_part_box_select(&mut self, p: &Map<String, Value>) -> Outcome {
        let Some(b) = self.symbol_editor.as_mut().and_then(|e| e.device_box.as_mut()) else {
            return Outcome::refused(key!("reason-no-device-box"));
        };
        let all: Vec<u16> = b.pin_table().iter().map(|l| l.idx).collect();
        let named: Vec<u16> = match p.get("pins") {
            Some(Value::String(s)) if s == "all" => all,
            Some(Value::Array(list)) => list
                .iter()
                .filter_map(|v| v.as_u64().and_then(|n| u16::try_from(n).ok()))
                .filter(|i| all.contains(i))
                .collect(),
            _ => return crate::shell::failed(key!("error-bad-param"), &["pins"]),
        };
        match p.get("mode").and_then(Value::as_str) {
            Some("add") => {
                for i in named {
                    b.selection.retain(|s| *s != i);
                    b.selection.push(i);
                }
            }
            Some("toggle") => {
                for i in named {
                    if b.selection.contains(&i) {
                        b.selection.retain(|s| *s != i);
                    } else {
                        b.selection.push(i);
                    }
                }
            }
            _ => b.selection = named,
        }
        Outcome::Done
    }

    /// The drawing's own actions while a box is arranged: the keys a person learned on a page act on the pins (Delete
    /// removes the selected ones, an arrow moves them a grid step along their edge, Select all), Undo and Redo step
    /// the box's history, and Test on a page waits for the part's Save. `None` for an action that is the symbol's
    /// alone.
    pub(in crate::shell::parts) fn box_operation(
        &mut self,
        action: &str,
        p: &Map<String, Value>,
    ) -> Option<Result<(), Why>> {
        let (frame, state) = self.split();
        let b = frame.symbol_editor.as_mut()?.device_box.as_mut()?;
        let done = match action {
            "undo" | "redo" => {
                b.step(action == "redo");
                Ok(())
            }
            "delete" => {
                let gone = b.selection.clone();
                if names_locked(&b.draft).is_some() {
                    Err(b.pins_refusal().unwrap_or_else(|| as_it_reads("")))
                } else {
                    b.edit(|d| {
                        for idx in gone {
                            d.remove_pin(idx);
                        }
                    });
                    Ok(())
                }
            }
            "nudge" => {
                let step = |name: &str| p.get(name).and_then(Value::as_i64).unwrap_or(0);
                let (dx, dy) = (step("dx"), step("dy"));
                let moved: Vec<(u16, Dir4, i64)> = b
                    .steps()
                    .pins
                    .into_iter()
                    .filter(|pin| b.selection.contains(&pin.0))
                    .collect();
                if b.places_pins() {
                    b.edit(|d| {
                        for (idx, side, at) in moved {
                            let along = if matches!(side, Dir4::Up | Dir4::Down) {
                                dx
                            } else {
                                dy
                            };
                            if along != 0 {
                                d.place_pin(idx, side, (at + along) * EDIT_STEP);
                            }
                        }
                    });
                }
                Ok(())
            }
            "select" => {
                let all = p.get("items") == Some(&Value::String("all".to_owned()));
                b.selection = if all {
                    b.pin_table().iter().map(|l| l.idx).collect()
                } else {
                    Vec::new()
                };
                Ok(())
            }
            "prop" => return Some(self.box_prop(p)),
            // A device of the part is placed from the device browser once the part is saved.
            "scratch" => Err(why(key!("box-test-save-first"), &[])),
            // The clipboard holds pins: their names, what they carry and their edges; a pasted pin stands last on its
            // edge, and the pasted pins are selected.
            "copy" | "cut" | "duplicate" | "paste" if names_locked(&b.draft).is_some() => {
                Err(b.pins_refusal().unwrap_or_else(|| as_it_reads("")))
            }
            "copy" | "cut" | "duplicate" | "paste" => {
                let pins: Vec<(PinRow, Dir4)> = (b.pin_table().into_iter())
                    .filter(|l| b.selection.contains(&l.idx))
                    .filter_map(|l| {
                        let pin = b.draft.pins.iter().find(|p| p.idx == l.idx)?;
                        Some((pin.clone(), l.side))
                    })
                    .collect();
                let paste = match action {
                    "paste" => state.symbol_clipboard.1.clone(),
                    "duplicate" => pins.clone(),
                    _ => Vec::new(),
                };
                if action == "paste" && paste.is_empty() {
                    Err(why(key!("symbol-nothing-copied"), &[]))
                } else if action != "paste" && pins.is_empty() {
                    Err(why(key!("reason-nothing-selected"), &[]))
                } else {
                    if matches!(action, "copy" | "cut") {
                        state.symbol_clipboard = super::Clipboard::of_pins(pins);
                        let gui = frame.mode == crate::shell::Mode::Gui;
                        frame.clip.set(state.symbol_clipboard.text(), None, 0, gui);
                    }
                    let gone = if action == "cut" {
                        b.selection.clone()
                    } else {
                        Vec::new()
                    };
                    let added = b.edit(|d| {
                        for idx in gone {
                            d.remove_pin(idx);
                        }
                        paste
                            .iter()
                            .map(|(pin, side)| {
                                let idx = d.add_pin(Some(&pin.name));
                                let _ = d.set_pin(idx, None, Some(&pin.role), Some(&pin.gives));
                                d.move_pin(idx, side.clone(), None);
                                idx
                            })
                            .collect::<Vec<u16>>()
                    });
                    if !added.is_empty() {
                        b.selection = added;
                    }
                    Ok(())
                }
            }
            // The drawing tools are the symbol's: on a box they do nothing.
            "tool" | "grid" | "variant" | "align" | "grip" | "move" => Ok(()),
            _ => return None,
        };
        if let (Err(message), Some(b)) = (
            &done,
            self.symbol_editor.as_mut().and_then(|e| e.device_box.as_mut()),
        ) {
            b.error = Some(message.clone());
        }
        Some(done)
    }

    /// A row of the box's Properties: of the selected pins, or of the part and its box.
    fn box_prop(&mut self, p: &Map<String, Value>) -> Result<(), Why> {
        let key = super::text(p, "key");
        let value = p.get("value").cloned().unwrap_or(Value::Null);
        let invalid = || why(key!("symbol-prop-invalid"), &[]);
        let sheet = (self.symbol_editor.as_ref())
            .and_then(|e| e.device_box.as_ref())
            .map(|b| b.sheet());
        let value = match sheet {
            Some(sheet) => sheet.typed(key, value)?,
            None => value,
        };
        let selection = self
            .symbol_editor
            .as_ref()
            .and_then(|e| e.device_box.as_ref())
            .map(|b| b.selection.clone())
            .unwrap_or_default();
        if selection.is_empty() {
            return match key {
                "width" | "height" => outcome_words(
                    self.act_part_box_size(&json!({ key: value }).as_object().cloned().unwrap_or_default()),
                ),
                _ => Err(invalid()),
            };
        }
        let mut params = Map::new();
        match key {
            "name" | "role" | "gives" | "side" => {
                params.insert(key.to_owned(), json!(value.as_str().ok_or_else(invalid)?));
            }
            "at" => {
                params.insert("at".to_owned(), json!(value.as_f64().ok_or_else(invalid)?));
            }
            _ => return Err(invalid()),
        }
        // Several pins changed are one step of the box's history.
        let before = self
            .symbol_editor
            .as_ref()
            .and_then(|e| e.device_box.as_ref())
            .map(|b| (b.draft.clone(), b.undo.clone()));
        let mut result = Ok(());
        for idx in &selection {
            params.insert("pin".to_owned(), json!(idx));
            result = outcome_words(self.act_part_pin(&params));
            if result.is_err() {
                break;
            }
        }
        if let (Some((draft, undo)), Some(b)) = (
            before,
            self.symbol_editor.as_mut().and_then(|e| e.device_box.as_mut()),
        ) {
            b.undo = undo;
            if b.draft != draft {
                b.undo.push(draft);
            }
            b.selection = selection;
        }
        result
    }
}
