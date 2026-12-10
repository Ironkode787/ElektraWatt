// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A length in a sheet shows at most two decimals of a millimetre (`ew_api::output::mm_sheet`) while the stored value
//! stays exact: a field's row (a drawn line's stroke width, as an import writes one) and a layout row (a rail's start)
//! with a value to the micrometre, and a point row (a free text's place), each opened and left as shown, write nothing.

use crate::common;

use common::{Tmp, done};
use ew_viewmodel::properties::{RowValue, find_row};
use ew_viewmodel::shell::{Mode, ShellModel};
use serde_json::{Value, json};

/// The text and the stored JSON of row `key`.
fn row(shell: &ShellModel, key: &str) -> (String, Value) {
    let sheet = shell.property_grid().sheet().expect("a sheet");
    match &find_row(sheet, key)
        .unwrap_or_else(|| panic!("no row {key}"))
        .1
        .value
    {
        RowValue::One { text, json } => (text.clone(), json.clone()),
        other => panic!("{key}: {other:?}"),
    }
}

/// Opens row `key`'s editor and commits it untouched: the number of recorded commands after.
fn edit_untouched(shell: &mut ShellModel, key: &str) -> usize {
    done(shell, "props.edit", json!({ "row": key }));
    done(shell, "props.commit", json!({}));
    shell.recorded_commands().len()
}

/// A drawn line whose stroke is one QET pixel wide (0.264583 mm) shows "0.26 mm"; its editor left as shown writes
/// nothing and the width stays to the nanometre.
#[test]
fn a_fields_length_shows_two_decimals_and_an_untouched_editor_writes_nothing() {
    let tmp = Tmp::new("sheet-length-field");
    let mut shell = tmp.sample_in(Mode::Headless, true, "102");
    let items = |s: &ShellModel| -> Vec<String> {
        let page = s.canvas().expect("102").page();
        page.tables.items.iter().map(|i| i.id.to_string()).collect()
    };
    let (page, held) = (
        shell.canvas().expect("102").page().tables.page.to_string(),
        items(&shell),
    );
    done(
        &mut shell,
        "command.run",
        json!({"cmd": "item.place", "params": {"page": page, "kind": {"graphic": {
            "shape": {"line": {"a": [10_000_000, 10_000_000], "b": [50_000_000, 10_000_000]}},
            "stroke": {"width": 264_583}
        }}}}),
    );
    let line = items(&shell)
        .into_iter()
        .find(|i| !held.contains(i))
        .expect("the line");
    done(&mut shell, "props.show", json!({"on": true}));
    done(&mut shell, "select.set", json!({ "ids": [line] }));
    let width = "page_item/kind.graphic.stroke.width";
    assert_eq!(row(&shell, width), ("0.26 mm".to_owned(), json!(264_583)));
    let before = shell.recorded_commands().len();
    assert_eq!(edit_untouched(&mut shell, width), before, "nothing written");
    assert_eq!(row(&shell, width).1, json!(264_583));
    shell.shutdown();
}

/// Rail 1 of the sample's panel page started at a micrometre shows its start to the hundredth; its editor left as
/// shown writes nothing.
#[test]
fn a_layout_rows_length_shows_two_decimals_and_an_untouched_editor_writes_nothing() {
    let tmp = Tmp::new("sheet-length-layout");
    let mut shell = tmp.sample_in(Mode::Headless, true, "902");
    let rail = shell
        .panel_tables()
        .expect("902's panel tables")
        .carriers
        .iter()
        .find(|c| c.label.english() == "Rail 1")
        .expect("Rail 1")
        .id;
    done(&mut shell, "props.show", json!({"on": true}));
    done(&mut shell, "select.set", json!({ "ids": [rail.to_string()] }));
    let start = "carrier/derived.start_x";
    done(
        &mut shell,
        "props.set",
        json!({"row": start, "value": "20.123456"}),
    );
    let (text, _) = row(&shell, start);
    assert_eq!(text, "20.12 mm");
    let before = shell.recorded_commands().len();
    assert_eq!(edit_untouched(&mut shell, start), before, "nothing written");
    assert_eq!(row(&shell, start).0, "20.12 mm");
    shell.shutdown();
}

/// A free text placed at a QET point (111.125, 148.166667 mm) shows its place to the hundredth, as every length of a
/// sheet; its editor left as shown writes nothing and the place stays to the nanometre.
#[test]
fn a_point_row_shows_two_decimals_and_an_untouched_editor_writes_nothing() {
    let tmp = Tmp::new("sheet-length-point");
    let mut shell = tmp.sample_in(Mode::Headless, true, "102");
    let items = |s: &ShellModel| -> Vec<String> {
        let page = s.canvas().expect("102").page();
        page.tables.items.iter().map(|i| i.id.to_string()).collect()
    };
    let (page, held) = (
        shell.canvas().expect("102").page().tables.page.to_string(),
        items(&shell),
    );
    done(
        &mut shell,
        "command.run",
        json!({"cmd": "item.place", "params": {"page": page,
            "kind": {"free_text": {"text": "Note", "at": [111_125_000, 148_166_667]}}}}),
    );
    let text = items(&shell)
        .into_iter()
        .find(|i| !held.contains(i))
        .expect("the text");
    done(&mut shell, "props.show", json!({"on": true}));
    done(&mut shell, "select.set", json!({ "ids": [text] }));
    let at = "page_item/kind.free_text.at";
    assert_eq!(
        row(&shell, at),
        ("111.13, 148.17 mm".to_owned(), json!([111_125_000, 148_166_667]))
    );
    let before = shell.recorded_commands().len();
    assert_eq!(edit_untouched(&mut shell, at), before, "nothing written");
    assert_eq!(row(&shell, at).1, json!([111_125_000, 148_166_667]));
    shell.shutdown();
}
