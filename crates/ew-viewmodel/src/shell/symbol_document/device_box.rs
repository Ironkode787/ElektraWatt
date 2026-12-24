// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The box of a part drawn as a box with pins, arranged in Parts (doc 07 §2.5, §5.6: Arrange…): the drawing shows the
//! box as a device of the part is drawn; a pin is dragged along its edge or onto another edge, an edge to size the
//! box. There is one list of pins, the open sheet's: the box works on a copy of the sheet, which Done and To the part
//! give back to it, so a pin dragged is its row changed; nothing is saved until the part is (its Save's card names
//! the boxes it draws anew).

use super::{
    Outline, OutlineGroup, RowValue, Sheet, SheetRow, SymbolEditor, Todo, role_words, trim_mm, words,
};
use crate::{key, strings};
use ew_api::PartSheet;
use ew_api::part_box::{BoxSteps, Dir4, EDIT_STEP, PinsFrom};

/// The edges of a box in the order the pin table lists them, each with the word an action names it by.
pub const SIDES: [(&str, Dir4, strings::Key<'static>); 4] = [
    ("top", Dir4::Up, key!("box-side-top")),
    ("bottom", Dir4::Down, key!("box-side-bottom")),
    ("left", Dir4::Left, key!("box-side-left")),
    ("right", Dir4::Right, key!("box-side-right")),
];

/// The word of an edge.
pub fn side_word(side: &Dir4) -> &'static str {
    SIDES
        .iter()
        .find(|(_, d, _)| d == side)
        .map_or("bottom", |(w, ..)| w)
}

/// The words of an edge (Top, Bottom, Left, Right).
pub fn side_words(side: &Dir4) -> String {
    let key = SIDES
        .iter()
        .find(|(_, d, _)| d == side)
        .map_or(key!("box-side-bottom"), |(.., k)| *k);
    strings::text(key).to_owned()
}

/// One row of the pin table.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PinLine {
    /// The pin.
    pub idx: u16,
    /// Its name as the device prints it.
    pub name: String,
    /// What it carries, in words; empty for none.
    pub role: String,
    /// The voltage it gives, as a person types it; empty for none.
    pub gives: String,
    /// The edge it stands on.
    pub side: Dir4,
    /// Its distance along the edge, in grid steps.
    pub at: i64,
}

/// A part's device box being edited.
#[derive(Clone, Debug)]
pub struct DeviceBox {
    /// The part's draft: its identity, its pins and its box.
    pub draft: PartSheet,
    /// The draft as it was opened or last saved; equality decides unsaved changes.
    pub(in crate::shell) saved: PartSheet,
    pub(in crate::shell) undo: Vec<PartSheet>,
    pub(in crate::shell) redo: Vec<PartSheet>,
    /// The selected pins, in the order they were selected.
    pub selection: Vec<u16>,
    /// Counts the changes, so the window reads the box again.
    pub revision: u64,
    /// Why the last action did nothing.
    pub error: Option<super::Why>,
    /// The pin table's order held while the same pins are edited (a pin given another edge jumped to that
    /// edge's rows under the pointer): the selection it was taken for and the pins in that order.
    held: Option<(Vec<u16>, Vec<u16>)>,
    /// The width of the widest drawing area of the project's schematic pages in nanometres, which a card's box is
    /// compared with ([`Self::too_wide`]); `None` without such a page.
    pub(in crate::shell) area: Option<i64>,
}

impl DeviceBox {
    pub(in crate::shell) fn new(draft: PartSheet) -> DeviceBox {
        DeviceBox {
            saved: draft.clone(),
            draft,
            undo: Vec::new(),
            redo: Vec::new(),
            selection: Vec::new(),
            revision: 0,
            error: None,
            held: None,
            area: None,
        }
    }

    /// A card's box wider than the drawing area of the project's pages (doc 10 §3.6), in a sentence under the box: how
    /// a page draws it then, and the width a drawing area needs to hold it as arranged. `None` for a box that fits.
    pub fn too_wide(&self) -> Option<String> {
        let area = self.area?;
        let (boxes, most, width) = self.draft.wide_card(area)?;
        let mm = |nm: i64| strings::mm_number(&trim_mm(nm as f64 / 1e6), strings::LengthOf::Library);
        Some(strings::format(
            key!("box-card-too-wide"),
            &[&mm(area), &boxes.to_string(), &most.to_string(), &mm(width)],
        ))
    }

    /// Whether the box has changes that are not saved.
    pub fn dirty(&self) -> bool {
        self.draft != self.saved
    }

    /// Whether Undo and Redo have a step.
    pub fn can_step(&self, redo: bool) -> bool {
        !(if redo { &self.redo } else { &self.undo }).is_empty()
    }

    /// The part's name as the screen titles it: its part number, else "New part".
    pub fn title(&self) -> String {
        let number = self.draft.text("part_number").trim();
        if number.is_empty() || number == "-" {
            words(key!("box-new-part"))
        } else {
            number.to_owned()
        }
    }

    /// The box as it will be drawn, on the 4 mm grid.
    pub fn steps(&self) -> BoxSteps {
        self.draft.box_steps()
    }

    /// Where the pins come from when they are not added, named and removed here, in a sentence; `None` when they are
    /// (a bus device's pins among them: its sockets come from its ports, its other pins are its own).
    pub fn pins_from(&self) -> Option<String> {
        names_locked(&self.draft).map(from_words)
    }

    /// [`Self::pins_from`] by key, worded where it is read: why the pins are not added, named or removed here.
    pub fn pins_refusal(&self) -> Option<super::Why> {
        names_locked(&self.draft).map(from_why)
    }

    /// The sentence that says where the pins come from, also for a bus device whose pins are named here.
    pub fn pins_note(&self) -> Option<String> {
        self.draft.pins_from().map(from_words)
    }

    /// The box's size in millimetres and in steps of the 4 mm grid a page draws it on: `(width, height)` each.
    pub fn size(&self) -> ((f64, f64), (i64, i64)) {
        let b = self.steps();
        let mm = |steps: i64| (steps * EDIT_STEP) as f64 / 1e6;
        ((mm(b.w), mm(b.h)), (b.w, b.h))
    }

    /// Whether the pins' places on the box and the box's size are edited here: also on a PLC card's or a bus
    /// device's box, whose pins' names and potentials are the part's.
    pub fn places_pins(&self) -> bool {
        self.draft.places_pins()
    }

    /// The pin table: the pins in the order they stand on the box, the edges top, bottom, left, right, each from its
    /// start; while the same pins stay selected and are edited, in the order they had when the editing began, so a row
    /// keeps its place under the pointer, and a new selection sorts them again.
    pub fn pin_table(&self) -> Vec<PinLine> {
        let mut lines = self.placed_pins();
        if let Some((selection, order)) = &self.held
            && *selection == self.selection
        {
            lines.sort_by_key(|l| order.iter().position(|i| *i == l.idx).unwrap_or(usize::MAX));
        }
        lines
    }

    /// The pins in the order they stand on the box.
    fn placed_pins(&self) -> Vec<PinLine> {
        self.steps()
            .pins
            .into_iter()
            .filter_map(|(idx, side, at)| {
                let pin = self.draft.pins.iter().find(|p| p.idx == idx)?;
                Some(PinLine {
                    idx,
                    name: pin.name.clone(),
                    role: if pin.role.is_empty() {
                        String::new()
                    } else {
                        role_words(&pin.role)
                    },
                    gives: pin.gives.clone(),
                    side,
                    at,
                })
            })
            .collect()
    }

    /// Takes `change` of the draft as one undo step; a change that changes nothing is none.
    pub(in crate::shell) fn edit<T>(&mut self, change: impl FnOnce(&mut PartSheet) -> T) -> T {
        // The table's order is held from the first edit of these pins on.
        if self
            .held
            .as_ref()
            .is_none_or(|(selection, _)| *selection != self.selection)
        {
            let order = self.placed_pins().iter().map(|l| l.idx).collect();
            self.held = Some((self.selection.clone(), order));
        }
        let before = self.draft.clone();
        let out = change(&mut self.draft);
        if self.draft != before {
            self.undo.push(before);
            if self.undo.len() > 32 {
                self.undo.remove(0);
            }
            self.redo.clear();
            self.revision = self.revision.wrapping_add(1);
            self.error = None;
        }
        self.selection
            .retain(|i| self.draft.pins.iter().any(|p| p.idx == *i));
        out
    }

    pub(in crate::shell) fn step(&mut self, redo: bool) {
        let (from, to) = if redo {
            (&mut self.redo, &mut self.undo)
        } else {
            (&mut self.undo, &mut self.redo)
        };
        if let Some(d) = from.pop() {
            to.push(std::mem::replace(&mut self.draft, d));
            self.revision = self.revision.wrapping_add(1);
            self.error = None;
            self.selection
                .retain(|i| self.draft.pins.iter().any(|p| p.idx == *i));
        }
    }

    /// What a pin's text that cannot be read says, under the box.
    fn todo(&self) -> Vec<Todo> {
        let d = &self.draft;
        d.messages
            .iter()
            .map(|m| Todo {
                text: m.text.clone(),
                item: None,
            })
            .collect()
    }

    /// The box as the left panel lists it: the part, and what is left to do; the pins are the pin table's.
    pub fn outline(&self) -> Outline {
        Outline {
            title: self.title(),
            what: strings::format(key!("box-what-line"), &[self.draft.text("manufacturer").trim()])
                .trim_end_matches([' ', '·'])
                .to_owned(),
            groups: Vec::<OutlineGroup>::new(),
            todo: self.todo(),
            candidates: Vec::new(),
            import_notes: Vec::new(),
            import_reviewed: false,
        }
    }

    /// The rows of the selected pins, or of the part and its box with none selected.
    pub fn sheet(&self) -> Sheet {
        let text = |key: &'static str, label: Key, value: String| SheetRow {
            key,
            label: words(label),
            value: RowValue::Text(Some(value)),
            more: false,
            help: None,
            locked: None,
        };
        // A card's or a bus device's pins keep their names and potentials, which are the part's; their places and
        // the box's size are the box's.
        let locked = self.pins_from();
        let placed = locked.clone().filter(|_| !self.places_pins());
        let b = self.steps();
        let mm = |steps: i64| RowValue::Mm(Some((steps * EDIT_STEP) as f64 / 1e6));
        if self.selection.is_empty() {
            // The part's identity is its sheet's; here the box's size.
            let mut rows: Vec<SheetRow> = Vec::new();
            for (key, label, steps) in [
                ("width", key!("symbol-width-mm"), b.w),
                ("height", key!("symbol-height-mm"), b.h),
            ] {
                rows.push(SheetRow {
                    value: mm(steps),
                    locked: placed.clone(),
                    ..text(key, label, String::new())
                });
            }
            return Sheet {
                title: self.title(),
                line: words(key!("box-line")),
                rows,
            };
        }
        let table = self.pin_table();
        let chosen: Vec<&PinLine> = table.iter().filter(|p| self.selection.contains(&p.idx)).collect();
        let same = |f: &dyn Fn(&PinLine) -> String| {
            let first = chosen.first().map(|p| f(p));
            first.filter(|v| chosen.iter().all(|p| f(p) == *v))
        };
        let role_of = |p: &PinLine| {
            self.draft
                .pins
                .iter()
                .find(|d| d.idx == p.idx)
                .map(|d| {
                    if d.role.is_empty() {
                        "none".to_owned()
                    } else {
                        d.role.clone()
                    }
                })
                .unwrap_or_default()
        };
        let mut roles = vec![("none".to_owned(), role_words(""))];
        roles.extend(ew_api::part_box::pin_roles().into_iter().map(|r| {
            let text = role_words(&r);
            (r, text)
        }));
        let sides = SIDES
            .iter()
            .map(|(w, d, _)| ((*w).to_owned(), side_words(d)))
            .collect();
        let from = self.draft.pins_from();
        let own = from == Some(PinsFrom::Channels)
            && !chosen.is_empty()
            && chosen.iter().all(|p| !self.draft.given_by_form(&p.name));
        let says = from == Some(PinsFrom::Symbol)
            || (from == Some(PinsFrom::Channels)
                && !chosen.is_empty()
                && chosen
                    .iter()
                    .all(|p| !self.draft.given_by_form(&p.name) || self.draft.is_channel_output(&p.name)));
        let rows = vec![
            SheetRow {
                value: RowValue::Text(same(&|p| p.name.clone())),
                locked: locked.clone().filter(|_| !own),
                ..text("name", key!("box-pin-name"), String::new())
            },
            SheetRow {
                value: RowValue::Choice {
                    value: same(&role_of),
                    options: roles,
                },
                help: Some(words(key!("symbol-potential-role-help"))),
                locked: locked.clone().filter(|_| !says),
                ..text("role", key!("box-pin-carries"), String::new())
            },
            SheetRow {
                value: RowValue::Text(same(&|p| p.gives.clone())),
                help: Some(words(key!("part-pins-gives-help"))),
                locked: locked.clone().filter(|_| !says),
                ..text("gives", key!("box-pin-gives"), String::new())
            },
            SheetRow {
                value: RowValue::Choice {
                    value: same(&|p| side_word(&p.side).to_owned()),
                    options: sides,
                },
                locked: placed.clone(),
                ..text("side", key!("box-pin-side"), String::new())
            },
            SheetRow {
                value: RowValue::Mm(
                    same(&|p| p.at.to_string())
                        .and_then(|k| k.parse::<i64>().ok())
                        .map(|k| (k * EDIT_STEP) as f64 / 1e6),
                ),
                help: Some(words(key!("box-pin-at-help"))),
                locked: placed,
                ..text("at", key!("box-pin-at"), String::new())
            },
        ];
        let (title, line) = match chosen[..] {
            [pin] => (
                strings::format(key!("box-pin-title"), &[&pin.name]),
                strings::format(key!("box-pin-line"), &[&self.title()]),
            ),
            _ => (
                strings::format(key!("box-pins-selected"), &[&chosen.len().to_string()]),
                words(key!("symbol-things-shared")),
            ),
        };
        Sheet { title, line, rows }
    }
}

type Key = strings::Key<'static>;

impl SymbolEditor {
    /// The device box being edited, in the drawing's place.
    pub fn device_box(&self) -> Option<&DeviceBox> {
        self.device_box.as_ref()
    }
}

/// Where a part's pins come from when they are not added, named and removed by the person: a PLC card's channels or
/// a symbol. A bus device's pins are its own (its supply and the like); only its sockets follow its ports.
pub fn names_locked(draft: &PartSheet) -> Option<PinsFrom> {
    draft.pins_from()
}

/// Where a part's pins come from, in a sentence that says what is changed where.
pub(in crate::shell) fn from_words(from: PinsFrom) -> String {
    strings::render(&from_why(from))
}

/// [`from_words`] by key, worded where it is read.
pub(in crate::shell) fn from_why(from: PinsFrom) -> super::Why {
    match from {
        PinsFrom::Channels => key!("box-pins-from-channels").into(),
        PinsFrom::Symbol => key!("box-pins-from-symbol").into(),
    }
}
