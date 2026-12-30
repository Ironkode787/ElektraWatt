// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A cell of a table of the part sheet whose text the sheet refuses is seen, whichever table it is of (doc 16a §6.5,
//! §6.27): the refusal stands on the sheet's message line, which is under the scrolling sheet and always in view; the cell
//! that caused it carries the error colour and the mark; and a Save that was refused brings that cell into view. One rule
//! of the sheet's renderer does the last two for every cell (`parts_sheet::cell`, `mark_cells`): a core's colour, a
//! declared table's cell (accessories, holes, variants, a pin's), a level's pin.

use crate::support::{self, Tmp, dispatch, settle};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use ew_ui::app::App;
use serde_json::json;

/// A part whose sheet has a table with a refused cell far down it.
struct Case {
    /// What it is, for the failure's words.
    name: &'static str,
    /// The card New part… starts it from.
    start: &'static str,
    /// The fields to type first: the identity, the rows, and the cell last.
    fields: Vec<(String, String)>,
    /// The table to add rows to, and how many.
    rows: Option<(&'static str, usize)>,
    /// The words the message line holds.
    words: &'static str,
    /// The refused cell's accessible name.
    cell: String,
}

fn identity(number: &str) -> Vec<(String, String)> {
    vec![
        ("manufacturer".to_owned(), "Example".to_owned()),
        ("part_number".to_owned(), number.to_owned()),
    ]
}

fn cases() -> Vec<Case> {
    let mut cores = identity("CABLE-24");
    cores.extend(
        [
            ("cable.cores", "24"),
            ("cable.csa", "0.75"),
            ("cable.marking", "own"),
            ("cable.colour.19", "BR"),
        ]
        .map(|(f, v)| (f.to_owned(), v.to_owned())),
    );
    let mut accessories = identity("DEV-ACC");
    accessories.push(("accessories[27].part".to_owned(), "NOPE-X".to_owned()));
    // A front with 28 holes, the last given its place and no kind and no size: the row that lacks two cells.
    let mut holes = identity("DEV-HOLES");
    for (f, v) in [("mech.width", "1000"), ("mech.height", "1000")] {
        holes.push((f.to_owned(), v.to_owned()));
    }
    for i in 0..27 {
        for (cell, v) in [
            ("x", format!("{}", 20 + 30 * i)),
            ("y", "50".to_owned()),
            ("hole.kind", "fixing".to_owned()),
            ("hole.size", "M3".to_owned()),
        ] {
            holes.push((format!("mech.holes[{i}].{cell}"), v));
        }
    }
    holes.extend([
        ("mech.holes[27].x".to_owned(), "40".to_owned()),
        ("mech.holes[27].y".to_owned(), "15".to_owned()),
    ]);
    // A part drawn as 28 pieces, a contact each, the last one's first pin typed as two.
    let mut pieces = identity("DEV-PINS");
    for i in 0..28 {
        pieces.push((format!("pieces[{i}].what"), "ew.fn.contact-no".to_owned()));
    }
    pieces.push(("pieces[27].pins[0]".to_owned(), "1 2".to_owned()));
    vec![
        Case {
            name: "a core's colour, in the cores of a 24-core cable",
            start: "cable",
            fields: cores,
            rows: None,
            words: "is not a colour code",
            cell: "Colour of core 20".to_owned(),
        },
        Case {
            name: "an accessory's part, in a device's accessories",
            start: "device",
            fields: accessories,
            rows: Some(("accessories", 28)),
            words: "NOPE-X",
            cell: "Accessory 28".to_owned(),
        },
        Case {
            name: "a hole's kind, in the holes of a front of 28",
            start: "device",
            fields: holes,
            rows: Some(("mech.holes", 28)),
            words: "needs a kind and a size",
            cell: "Kind 28".to_owned(),
        },
        Case {
            name: "a pin's cell, in the pieces of a part drawn from 28",
            start: "device",
            fields: pieces,
            rows: Some(("pieces", 28)),
            words: "contains more than one pin",
            cell: "Pin 1 of piece 28".to_owned(),
        },
    ]
}

/// Whether the error colour is drawn round `rect` (a cell's border, inside it).
fn marked(h: &Harness<'_, App>, rect: egui::Rect) -> bool {
    let t = ew_ui::theme::current(&h.ctx);
    support::shapes(h).iter().any(|(s, _)| {
        matches!(s, egui::Shape::Rect(r)
            if r.stroke.color == t.error.color32()
                && (r.rect.min - rect.min).length() < 1.5
                && (r.rect.max - rect.max).length() < 1.5)
    })
}

/// The sheet's message lines as the last frame painted them, each whole or cut (`elided`): the text that was laid out.
fn painted_lines(h: &Harness<'_, App>) -> Vec<(String, bool, egui::Rect)> {
    support::shapes(h)
        .into_iter()
        .filter_map(|(s, _)| match s {
            egui::Shape::Text(t) => Some((
                t.galley.text().to_owned(),
                t.galley.elided,
                egui::Rect::from_min_size(t.pos, t.galley.size()),
            )),
            _ => None,
        })
        .collect()
}

/// The refused cell of each case, in a window of `size`: the Save that was refused leaves the cell marked and in view,
/// inside the sheet's rectangle (the message line's, which is the card's inner width), and its message whole on the line.
fn a_refused_cell_is_seen_at(size: egui::Vec2) {
    let tmp = Tmp::new();
    let mut h = support::on_sample_sized(&tmp, "s.ew", Some("101"), size);
    for case in cases() {
        dispatch(&mut h, "parts.open", json!({}));
        dispatch(&mut h, "parts.new", json!({"start": case.start}));
        settle(&mut h);
        let (identity, rest): (Vec<_>, Vec<_>) = case
            .fields
            .iter()
            .partition(|(f, _)| f == "manufacturer" || f == "part_number");
        for (field, value) in identity {
            dispatch(&mut h, "parts.field", json!({"field": field, "value": value}));
        }
        if let Some((table, n)) = case.rows {
            for _ in 0..n {
                dispatch(&mut h, "parts.row", json!({"table": table}));
            }
        }
        for (field, value) in rest {
            dispatch(&mut h, "parts.field", json!({"field": field, "value": value}));
        }
        settle(&mut h);
        // The Save is refused, which brings the cell it names into view (once).
        let out = h.state_mut().shell_mut().dispatch("parts.save", &json!({}));
        assert!(
            !matches!(out, ew_viewmodel::shell::Outcome::Done),
            "{}: Save is refused: {out:?}",
            case.name
        );
        settle(&mut h);
        settle(&mut h);
        let screen = h.ctx.content_rect();
        // The lowest line that says it: a table's own line may say it too, under the table; the sheet's is pinned at its foot.
        let line = h
            .get_all_by_label_contains(case.words)
            .map(|n| n.rect())
            .filter(|r| screen.contains_rect(*r))
            .max_by(|a, b| a.top().total_cmp(&b.top()))
            .unwrap_or_else(|| panic!("{}: the message line says {:?}", case.name, case.words));
        assert!(
            line.bottom() > screen.bottom() - 120.0,
            "{}: the message line stands at the sheet's foot, in view: {line:?}",
            case.name
        );
        let cell = h
            .get_all_by_label(case.cell.as_str())
            .map(|n| n.rect())
            .find(|r| screen.contains_rect(*r))
            .unwrap_or_else(|| panic!("{}: the cell `{}` is in view", case.name, case.cell));
        assert!(
            cell.bottom() <= line.top() && cell.top() > 100.0,
            "{}: the cell {cell:?} is above the message line {line:?}, in the sheet",
            case.name
        );
        // The cell lies inside the sheet's rectangle, the width the message line has: the columns of a table share it.
        assert!(
            cell.left() >= line.left() - 0.5 && cell.right() <= line.right() + 0.5,
            "{} at {size:?}: the cell {cell:?} lies inside the sheet's width {line:?}",
            case.name
        );
        assert!(
            marked(&h, cell),
            "{} at {size:?}: the cell {cell:?} carries the error mark (the line {line:?}, the window {screen:?})",
            case.name
        );
        // The message is laid out whole, in rows if it needs them, never cut.
        let painted = painted_lines(&h);
        let said = painted
            .iter()
            .filter(|(text, _, rect)| text.contains(case.words) && screen.contains_rect(*rect))
            .max_by(|a, b| a.2.top().total_cmp(&b.2.top()))
            .unwrap_or_else(|| panic!("{}: the message is painted: {painted:?}", case.name));
        assert!(
            !said.1,
            "{} at {size:?}: the message line is cut: {said:?}",
            case.name
        );
        assert!(
            said.2.right() <= line.right() + 0.5 && said.2.bottom() <= screen.bottom(),
            "{} at {size:?}: the message lies inside the line's width and the window: {said:?} {line:?}",
            case.name
        );
        dispatch(&mut h, "parts.discard", json!({}));
        dispatch(&mut h, "parts.back", json!({}));
        settle(&mut h);
    }
    h.state_mut().shell_mut().shutdown();
}

#[test]
fn a_refused_cell_far_down_a_table_is_on_the_message_line_marked_and_in_view() {
    a_refused_cell_is_seen_at(support::MAIN);
}

/// The narrowest window the program is made for: the columns of a table share the sheet's width, and the message
/// wraps where the line is too short for it.
#[test]
fn a_refused_cell_is_seen_in_the_narrowest_window_too() {
    a_refused_cell_is_seen_at(egui::vec2(1280.0, 800.0));
}

/// Mass's label says under the pointer what the field is for and what data sheets call it, "Weight" (doc 07 §5.4): the
/// one does not take the other's place.
#[test]
fn a_label_says_its_own_tip_and_the_data_sheet_s_word() {
    let tmp = Tmp::new();
    let mut h = support::on_sample_sized(&tmp, "s.ew", Some("101"), egui::vec2(1920.0, 1080.0));
    dispatch(&mut h, "view.reduce_motion", json!({"on": false}));
    dispatch(&mut h, "parts.open", json!({}));
    dispatch(&mut h, "parts.new", json!({"start": "device"}));
    settle(&mut h);
    // The focus goes to the field, so that the list of makers under the first field closes: no tooltip shows beside it.
    h.get_by_label("Mass").click();
    settle(&mut h);
    let (_, _, label) = (painted_lines(&h).into_iter())
        .find(|(text, ..)| text == "Mass")
        .expect("the label");
    let whole = "The weight, used for the total weight of the panel.\nOn a data sheet also: Weight";
    assert!(tip_at(&mut h, label.center(), whole), "the tooltip: {whole}");
}

/// Whether a pointer resting at `at` is shown the tooltip `whole`.
fn tip_at(h: &mut Harness<'_, App>, at: egui::Pos2, whole: &str) -> bool {
    h.hover_at(at);
    let start = h.ctx.input(|i| i.time);
    (0..40).any(|i| {
        h.input_mut().time = Some(start + f64::from(i) * 0.05);
        h.step();
        h.get_all_by_role(egui::Role::Label)
            .any(|n| n.accesskit_node().value().as_deref() == Some(whole))
    })
}

/// A cell whose text is longer than its field shows has the whole text in its tooltip (doc 16a §6.27): a variant's
/// description in a Dutch window lost the colour at its end, the one word that tells the variants apart.
#[test]
fn a_cell_that_cuts_its_text_says_it_whole_in_its_tooltip() {
    let tmp = Tmp::new();
    let mut h = support::on_sample_sized(&tmp, "s.ew", Some("101"), egui::vec2(1920.0, 1080.0));
    dispatch(&mut h, "view.reduce_motion", json!({"on": false}));
    dispatch(&mut h, "parts.open", json!({}));
    dispatch(&mut h, "parts.new", json!({"start": "terminal"}));
    dispatch(&mut h, "parts.row", json!({"table": "variants"}));
    let whole = "Feed-through terminal for the workshop, blue";
    for (field, value) in [("name", "Blue"), ("description", whole)] {
        let field = format!("variants[0].{field}");
        dispatch(&mut h, "parts.field", json!({"field": field, "value": value}));
    }
    settle(&mut h);
    h.get_by_label("Related parts section").click();
    settle(&mut h);
    let (short, cut) = ("Name of the variant 1", "Description 1");
    let at = |h: &Harness<'_, App>, cell: &str| h.get_by_label(cell).rect().center();
    let place = at(&h, short);
    assert!(!tip_at(&mut h, place, "Blue"), "a text that is seen whole");
    let place = at(&h, cut);
    assert!(tip_at(&mut h, place, whole), "the tooltip: {whole}");
}

/// The note under Pins when a box has two pins of one name wraps instead of being cut with an ellipsis, in English and
/// in Dutch, at the main window size.
#[test]
fn a_box_with_pins_of_one_name_shows_its_whole_note_under_pins() {
    let tmp = Tmp::new();
    let mut h = support::on_sample_sized(&tmp, "s.ew", Some("101"), support::MAIN);
    dispatch(&mut h, "parts.open", json!({}));
    dispatch(&mut h, "parts.new", json!({"start": "box"}));
    for (field, value) in [("manufacturer", "Example"), ("part_number", "ACM-DUP")] {
        dispatch(&mut h, "parts.field", json!({"field": field, "value": value}));
    }
    for name in ["1", "2", "1", "2"] {
        dispatch(&mut h, "part.pin", json!({"add": true, "name": name}));
    }
    for (language, needle) in [("en", "X1:1"), ("nl", "X1:1")] {
        dispatch(&mut h, "view.language", json!({"value": language}));
        settle(&mut h);
        let painted = painted_lines(&h);
        let found = painted
            .iter()
            .find(|(text, _, _)| text.contains(needle))
            .unwrap_or_else(|| panic!("{language}: note under Pins is painted: {painted:?}"));
        assert!(
            !found.1,
            "{language}: note under Pins is cut with an ellipsis: {found:?}"
        );
    }
    h.state_mut().shell_mut().shutdown();
}
