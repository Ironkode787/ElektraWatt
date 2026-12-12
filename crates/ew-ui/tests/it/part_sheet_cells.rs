// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A cell of a table of the part sheet whose text the sheet refuses is seen, whichever table it is of (doc 16a §6.5,
//! §6.27): the refusal stands on the sheet's message line, which is under the scrolling sheet and always in view; the cell
//! that caused it carries the error colour and the mark; and a Save that was refused brings that cell into view. One rule
//! of the sheet's renderer does the last two for every cell (`parts_sheet::cell`, `mark_cells`): a core's colour, a
//! declared table's cell (accessories, holes, variants, a pin's), a level's pin.

use crate::support::{self, Tmp, dispatch, settle};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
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
    vec![
        Case {
            name: "a core's colour, in the cores of a 24-core cable",
            start: "cable",
            fields: cores,
            rows: None,
            words: "is no colour code",
            cell: "Colour of core 20".to_owned(),
        },
        Case {
            name: "an accessory's part, in a device's Comes with",
            start: "device",
            fields: accessories,
            rows: Some(("accessories", 28)),
            words: "NOPE-X",
            cell: "Comes with 28".to_owned(),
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

#[test]
fn a_refused_cell_far_down_a_table_is_on_the_message_line_marked_and_in_view() {
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "101");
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
            .filter(|r| r.height() < 40.0 && screen.contains_rect(*r))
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
        assert!(
            marked(&h, cell),
            "{}: the cell {cell:?} carries the error mark",
            case.name
        );
        dispatch(&mut h, "parts.discard", json!({}));
        dispatch(&mut h, "parts.back", json!({}));
        settle(&mut h);
    }
    h.state_mut().shell_mut().shutdown();
}
