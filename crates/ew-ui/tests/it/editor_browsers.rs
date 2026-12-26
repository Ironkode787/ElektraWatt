// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The symbol editor and the browsers each on the window's own path: the pointer and the keys of the visual driver.

use crate::support;

use egui::{Modifiers, PointerButton};
use ew_ui::visual::{Driver, Input, parse_chord};
use ew_viewmodel::shell::Outcome;
use ew_viewmodel::tools::PickerRow;
use serde_json::json;
use support::Tmp;

fn click(at: (i64, i64)) -> Input {
    Input::Click {
        at,
        button: PointerButton::Primary,
        mods: Modifiers::NONE,
    }
}

fn key(chord: &str) -> Input {
    let (key, mods) = parse_chord(chord).unwrap();
    Input::Key { key, mods, repeat: 1 }
}

fn drag(from: (i64, i64), to: (i64, i64)) -> Input {
    Input::Drag {
        from,
        to,
        button: PointerButton::Primary,
        mods: Modifiers::NONE,
    }
}

/// Clicks the widget named `label`, then settles.
fn press(d: &mut Driver, label: &str) {
    let at = d
        .find(label)
        .unwrap_or_else(|| panic!("{label}: {:?}", d.labels()));
    d.input(&click(at));
    d.settle();
}

/// Clicks the first widget whose name starts with `start`, then settles.
fn press_starting(d: &mut Driver, start: &str) {
    let at = d
        .labels()
        .into_iter()
        .find(|(l, _)| l.starts_with(start))
        .unwrap_or_else(|| panic!("{start}: {:?}", d.labels()))
        .1;
    d.input(&click(at));
    d.settle();
}

/// A driver on a new project from the built-in template, on its first page, with its accessibility tree.
fn new_project(tmp: &Tmp) -> Driver {
    crate::support::driver_on_new_project(tmp, tmp.config())
}

/// A driver with Parts open on a new drawing named `name`.
fn drawing(d: &mut Driver, name: &str) {
    if d.shell_mut().parts_place().is_none() {
        assert_eq!(d.shell_mut().dispatch("parts.open", &json!({})), Outcome::Done);
    }
    for (action, params) in [
        ("parts.new_symbol", json!({"discard": true})),
        ("parts.field", json!({"field": "symbol.name", "value": name})),
    ] {
        assert_eq!(d.shell_mut().dispatch(action, &params), Outcome::Done, "{action}");
    }
    d.settle();
}

/// A driver with Parts open on a new drawing named "Drawn".
fn editor(tmp: &Tmp) -> Driver {
    let mut d = Driver::in_folder(tmp.config(), None, tmp.0.clone()).unwrap();
    d.enable_accesskit();
    drawing(&mut d, "Drawn");
    d
}

/// Every tool of the editor's bar says in its tooltip, under its name and key, what it does and how.
#[test]
fn the_symbol_editor_s_tools_say_what_they_do_and_how() {
    let tmp = Tmp::new();
    let mut d = editor(&tmp);
    let line = d.find("Line").unwrap();
    d.input(&Input::Hover { at: line });
    d.input(&Input::Wait { ms: 1500 });
    d.settle();
    let texts = d.texts();
    assert!(
        texts
            .iter()
            .any(|t| t.starts_with("Line (") && t.contains("\nDrag, or click two points\n")),
        "{texts:?}"
    );
    d.shell_mut().shutdown();
}

/// The drawing grid chosen in the editor's header is the step a drag snaps to; Snap to grid off takes the
/// pointer as it is; a connection point keeps to the connection grid whatever is chosen; the choice outlives the draft.
#[test]
fn the_symbol_editor_snaps_to_the_drawing_grid_chosen_and_pins_to_the_connection_grid() {
    let tmp = Tmp::new();
    let mut d = editor(&tmp);
    press(&mut d, "Drawing grid");
    press(&mut d, "4 mm");
    press(&mut d, "Line");
    let canvas = d.find("Drawing of Drawn").unwrap();
    d.input(&drag(
        (canvas.0 - 113, canvas.1 - 71),
        (canvas.0 + 59, canvas.1 + 37),
    ));
    d.settle();
    let ends = |d: &mut Driver, i: usize| -> Vec<i64> {
        let g =
            serde_json::to_value(&d.shell_mut().symbol_editor().unwrap().draft.symbol.graphics[i]).unwrap();
        let line = &g["line"];
        [&line["from"], &line["to"]]
            .iter()
            .flat_map(|p| [p[0].as_i64().unwrap(), p[1].as_i64().unwrap()])
            .collect()
    };
    let first = ends(&mut d, 0);
    assert!(
        first.iter().all(|v| v % 4_000_000 == 0),
        "on the 4 mm grid: {first:?}"
    );
    assert!(first.iter().any(|v| *v != 0), "{first:?}");
    // Off: the pointer as it is, to 0.01 mm, no longer on the 0.5 mm grid.
    press(&mut d, "Snap to grid");
    d.input(&drag(
        (canvas.0 - 113, canvas.1 - 71),
        (canvas.0 + 59, canvas.1 + 37),
    ));
    d.settle();
    let free = ends(&mut d, 1);
    assert!(free.iter().any(|v| v % 500_000 != 0), "off the grid: {free:?}");
    // A pin lands on the connection grid with snapping off.
    press(&mut d, "Pin");
    d.input(&click((canvas.0 - 113, canvas.1 - 71)));
    d.settle();
    let cp = d
        .shell_mut()
        .symbol_editor()
        .unwrap()
        .draft
        .symbol
        .cps
        .iter()
        .next()
        .unwrap()
        .pos;
    assert!(cp.x.0 % 4_000_000 == 0 && cp.y.0 % 4_000_000 == 0, "{cp:?}");
    // The grid is his, not the drawing's: a new drawing keeps 4 mm, and Snap as he left it (on again).
    press(&mut d, "Snap to grid");
    drawing(&mut d, "Next");
    press(&mut d, "Line");
    let canvas = d.find("Drawing of Next").unwrap();
    d.input(&drag(
        (canvas.0 - 113, canvas.1 - 71),
        (canvas.0 + 59, canvas.1 + 37),
    ));
    d.settle();
    let next = ends(&mut d, 0);
    assert!(next.iter().all(|v| v % 4_000_000 == 0), "still 4 mm: {next:?}");
    d.shell_mut().shutdown();
}

/// A symbol drawn in Parts is listed where what it is says, chosen in a panel builder's words, and the symbol browser
/// lists it there once saved.
#[test]
fn a_drawn_symbol_is_listed_under_what_it_is() {
    let tmp = Tmp::new();
    let mut d = new_project(&tmp);
    assert_eq!(
        d.shell_mut().dispatch("parts.new_symbol", &json!({})),
        Outcome::Done
    );
    d.settle();
    for (action, params) in [
        // Named, as To do asks first.
        (
            "parts.field",
            json!({"field": "symbol.name", "value": "New symbol"}),
        ),
        (
            "symbol.draw",
            json!({"tool": "rectangle", "x": -4, "y": 4, "x2": 4, "y2": 8}),
        ),
        (
            "symbol.cp",
            json!({"x": 0, "y": 0, "designation": "A1", "direction": "up"}),
        ),
    ] {
        assert_eq!(d.shell_mut().dispatch(action, &params), Outcome::Done, "{action}");
    }
    d.settle();
    assert_eq!(
        d.shell_mut().dispatch("symbol.select", &json!({"items": []})),
        Outcome::Done
    );
    d.settle();
    d.input(&Input::Wait { ms: 50 });
    press(&mut d, "What it is of New symbol");
    press(&mut d, "Coil, rectangular");
    assert!(d.texts().iter().any(|t| t == "Relays"), "Listed under follows");
    assert_eq!(
        d.shell_mut()
            .symbol_editor()
            .unwrap()
            .draft
            .function
            .category
            .0
            .as_str(),
        "Relay"
    );
    // Save and place on the page it was drawn for; Esc puts the symbol under the pointer down.
    press_starting(&mut d, "Save and place on ");
    assert!(d.shell_mut().parts_place().is_none(), "back on the page");
    d.input(&key("escape"));
    d.settle();
    press(&mut d, "Symbol");
    // The symbol browser's groups stand under their trade.
    press_starting(&mut d, "Electrical, ");
    press_starting(&mut d, "Relays, ");
    let picker = d.shell_mut().picker().unwrap();
    let names: Vec<String> = picker
        .rows
        .iter()
        .filter_map(|r| picker.row_symbol(*r).map(|s| s.name.clone()))
        .collect();
    assert!(names.iter().any(|n| n == "New symbol"), "{names:?}");
    d.shell_mut().shutdown();
}

/// The symbol browser lists symbols alone (no part, no terminal) and says so in its head; the device browser
/// lists the parts and says what a device is; the right rail names them as the browsers' titles do.
#[test]
fn the_symbol_and_the_device_browser_say_what_they_list_and_share_no_row() {
    let tmp = Tmp::new();
    let mut d = new_project(&tmp);
    assert!(
        d.find("Symbol browser").is_some(),
        "the right rail: {:?}",
        d.labels()
    );
    assert!(
        d.find("Device browser").is_some(),
        "the right rail: {:?}",
        d.labels()
    );
    press(&mut d, "Symbol");
    let head = "A symbol is a drawing without a part. To place a part with its functions, use Device.";
    assert!(d.texts().iter().any(|t| t == head), "{:?}", d.texts());
    {
        let picker = d.shell_mut().picker().unwrap();
        assert!(!picker.rows.is_empty());
        for row in &picker.rows {
            let PickerRow::Symbol(i) = row else {
                panic!("a part in the symbol browser: {row:?}");
            };
            assert!(
                !picker.catalogue.symbols[*i].terminal,
                "a terminal in the symbol browser"
            );
        }
    }
    d.input(&key("escape"));
    d.settle();
    press(&mut d, "Device");
    let head = "A device is a part of the catalogue with its functions. To draw without a part, use Symbol.";
    assert!(d.texts().iter().any(|t| t == head), "{:?}", d.texts());
    let picker = d.shell_mut().picker().unwrap();
    assert!(picker.rows.iter().all(|r| matches!(r, PickerRow::Part(_))));
    d.shell_mut().shutdown();
}

/// Open in Parts on a part's row of Insert device opens the part's sheet, not the drawing of its symbol.
#[test]
fn insert_device_opens_a_part_in_parts() {
    let tmp = Tmp::new();
    let mut d = new_project(&tmp);
    press(&mut d, "Device");
    d.input(&Input::Type {
        text: "EW-GEN-SEL-1".to_owned(),
    });
    d.settle();
    press(&mut d, "Open in Parts");
    let shell = d.shell_mut();
    assert!(shell.symbol_editor().is_none(), "no drawing");
    let sheet = shell
        .parts_place()
        .and_then(|p| p.sheet.as_ref())
        .expect("a sheet");
    assert_eq!(sheet.sheet.text("part_number"), "EW-GEN-SEL-1");
    d.shell_mut().shutdown();
}

/// A starter symbol opens in Parts from the symbol browser (Open in Parts) as it is, with a line that says why it
/// cannot be changed and Make my own from it; his own copy saves into My parts, and opened again from the browser
/// it is changed where it lives, under its own key.
#[test]
fn the_browser_opens_a_starter_symbol_in_parts_and_his_copy_is_changed_where_it_lives() {
    let tmp = Tmp::new();
    let mut d = new_project(&tmp);
    press(&mut d, "Symbol");
    d.input(&Input::Type {
        text: "coil, rect".to_owned(),
    });
    d.settle();
    press(&mut d, "Open in Parts");
    {
        let editor = d
            .shell_mut()
            .symbol_editor()
            .expect("the starter symbol in Parts");
        assert!(editor.locked.is_some(), "a starter symbol is not changed");
        assert!(
            editor.outline().todo.is_empty(),
            "nothing to do on a symbol he only views: {:?}",
            editor.outline().todo
        );
    }
    assert!(
        d.texts().iter().any(|t| t.starts_with("A starter symbol.")),
        "{:?}",
        d.texts()
    );
    press(&mut d, "Make my own from it");
    let key = {
        let editor = d.shell_mut().symbol_editor().expect("his copy");
        assert!(editor.locked.is_none() && editor.draft.identity.is_none());
        assert!(editor.draft.key.starts_with("user."), "{}", editor.draft.key);
        editor.draft.key.clone()
    };
    press(&mut d, "Save");
    assert_eq!(d.shell_mut().symbol_editor().unwrap().error, None);
    // The save's message stands over the header's corner: he closes it.
    press(
        &mut d,
        ew_viewmodel::strings::text(ew_viewmodel::key!("toast-dismiss")),
    );
    assert!(
        d.shell_mut().notifications().visible().is_empty(),
        "the message is gone"
    );
    for _ in 0..2 {
        assert_eq!(d.shell_mut().dispatch("parts.back", &json!({})), Outcome::Done);
    }
    d.input(&Input::Wait { ms: 50 });
    // The copy, in My parts, is changed where it lives.
    press(&mut d, "Symbol");
    d.input(&Input::Type {
        text: "coil, rect".to_owned(),
    });
    d.settle();
    let row = {
        let picker = d.shell_mut().picker().unwrap();
        picker
            .rows
            .iter()
            .position(|r| {
                picker
                    .row_symbol(*r)
                    .is_some_and(|s| s.key.starts_with("library:"))
            })
            .expect("the copy's row")
    };
    assert_eq!(
        d.shell_mut().dispatch("picker.row", &json!({"to": row})),
        Outcome::Done
    );
    d.settle();
    d.input(&Input::Wait { ms: 300 });
    press(&mut d, "Open in Parts");
    let editor = d.shell_mut().symbol_editor().expect("his symbol in Parts");
    assert_eq!(editor.draft.key, key);
    assert!(editor.draft.identity.is_some(), "the same item");
    assert!(editor.locked.is_none(), "his own");
    d.shell_mut().shutdown();
}

// Terminal… asks for the strip (a new one here), the kind, how many and from which number; Place floats
/// the first terminal and one click lays the row.
#[test]
fn terminal_asks_its_strip_kind_and_count_and_one_click_lays_the_row() {
    let tmp = Tmp::new();
    let mut d = new_project(&tmp);
    press(&mut d, "Terminal");
    assert!(
        d.texts().iter().any(|t| t == "Place terminals"),
        "the form: {:?}",
        d.texts()
    );
    // The first text field, How many, has the focus; Tab goes to First name, or all names; Enter presses Place.
    d.input(&key("ctrl+a"));
    d.input(&Input::Type { text: "3".to_owned() });
    d.input(&key("tab"));
    d.input(&Input::Type { text: "5".to_owned() });
    d.input(&key("enter"));
    d.settle();
    assert_eq!(d.shell_mut().tool().name(), "place", "the first terminal floats");
    let canvas = d
        .shell_mut()
        .canvas()
        .map(|c| c.page().tables.reps.iter().filter(|r| r.terminal).count())
        .unwrap();
    assert_eq!(canvas, 0);
    d.input(&click((640, 420)));
    d.settle();
    let reps: Vec<(i64, i64)> = d
        .shell_mut()
        .canvas()
        .unwrap()
        .page()
        .tables
        .reps
        .iter()
        .filter(|r| r.terminal)
        .map(|r| r.pos)
        .collect();
    assert_eq!(reps.len(), 3, "{reps:?}");
    assert!(
        reps.windows(2).all(|w| w[0].1 == w[1].1 && w[0].0 < w[1].0),
        "a row: {reps:?}"
    );
    let labels: Vec<String> = d
        .shell_mut()
        .canvas()
        .unwrap()
        .page()
        .tables
        .cps
        .iter()
        .map(|c| c.label.clone())
        .collect();
    for n in ["5", "6", "7"] {
        assert!(
            labels.iter().any(|l| l.contains(&format!(":{n}"))),
            "terminal {n}: {labels:?}"
        );
    }
    d.shell_mut().shutdown();
}

/// Places the starter power supply from the device browser with its symbol, by one click.
fn place_power_supply(d: &mut Driver) {
    press(d, "Device");
    d.input(&Input::Type {
        text: "EW-GEN-PSU".to_owned(),
    });
    d.settle();
    d.input(&key("enter"));
    d.settle();
    d.input(&click((640, 380)));
    d.settle();
}

/// The power supply's representation: the starter supply's symbol (FT-2206).
fn power_supply(d: &mut Driver) -> ew_viewmodel::ew_api::output::TableRep {
    let tables = &d.shell_mut().canvas().unwrap().page().tables;
    tables
        .reps
        .iter()
        .find(|r| r.symbol_key.starts_with("ew.iec.psu-ac-dc"))
        .expect("the supply")
        .clone()
}

/// The power supply's symbol has its inputs (L, N, PE) on top and its outputs (+, +, −, −) at the bottom.
#[test]
fn the_power_supply_s_outputs_stand_together_at_the_bottom_of_its_symbol() {
    let tmp = Tmp::new();
    let mut d = new_project(&tmp);
    place_power_supply(&mut d);
    let rep = power_supply(&mut d);
    let tables = d.shell_mut().canvas().unwrap().page().tables.clone();
    let words: Vec<(u16, &str)> = tables
        .cps
        .iter()
        .filter(|c| c.rep == rep.id)
        .map(|c| (c.idx, c.dir.map(|d| d.word()).unwrap_or_default()))
        .collect();
    assert_eq!(words.len(), 7, "{words:?}");
    for (idx, dir) in &words {
        let want = if *idx < 3 { "up" } else { "down" };
        assert_eq!(*dir, want, "pin {idx}: {words:?}");
    }
    d.shell_mut().shutdown();
}

/// A connection point's row chosen in a device's Properties is marked on the drawing: the canvas has its
/// point to ring, the point of that row's connection point.
#[test]
fn a_connection_point_chosen_in_properties_is_marked_on_the_drawing() {
    let tmp = Tmp::new();
    let mut d = new_project(&tmp);
    place_power_supply(&mut d);
    d.input(&key("escape"));
    d.input(&key("escape"));
    d.settle();
    let id = power_supply(&mut d).id.to_string();
    assert_eq!(
        d.shell_mut().dispatch("select.set", &json!({"ids": [id]})),
        Outcome::Done
    );
    // A frame draws the selection's rows, so that the filter is found where the window shows it.
    d.input(&Input::Wait { ms: 100 });
    assert_eq!(d.shell_mut().properties_cp_point(), None, "no row chosen yet");
    // The header's filter icon opens the field.
    press(&mut d, "Filter properties (Ctrl+F)");
    press(&mut d, "Filter properties");
    d.input(&Input::Type {
        text: "Pin".to_owned(),
    });
    d.settle();
    // The first "+" of the supply, its row's value cell ("+1" on Pin 4):
    let value = d
        .labels()
        .into_iter()
        .find(|(l, _)| l == "+1")
        .unwrap_or_else(|| panic!("the value cell: {:?}", d.labels()))
        .1;
    d.input(&click(value));
    d.settle();
    let at = d.shell_mut().properties_cp_point().expect("the point to mark");
    let tables = &d.shell_mut().canvas().unwrap().page().tables;
    let plus = tables.cps.iter().find(|c| c.label == "-1G1:+1").unwrap();
    assert_eq!(at, plus.at, "the row's own point");
    d.shell_mut().shutdown();
}

/// The relay coil the symbol browser shows is a box wider than high across its vertical leads, as IEC 60617
/// draws a coil, no longer a resistor's upright box.
#[test]
fn the_relay_coil_is_drawn_wider_than_high() {
    let tmp = Tmp::new();
    let mut d = new_project(&tmp);
    press(&mut d, "Symbol");
    d.input(&Input::Type {
        text: "coil, rect".to_owned(),
    });
    d.settle();
    let picker = d.shell_mut().picker().unwrap();
    let shape = picker.preview.clone().expect("the coil's picture");
    let boxed = shape
        .outline
        .iter()
        .find(|line| line.len() == 5 && line.first() == line.last())
        .expect("the coil's box");
    let (xs, ys): (Vec<i64>, Vec<i64>) = boxed.iter().copied().unzip();
    let width = xs.iter().max().unwrap() - xs.iter().min().unwrap();
    let height = ys.iter().max().unwrap() - ys.iter().min().unwrap();
    assert!(width > height, "{width} × {height}");
    d.shell_mut().shutdown();
}
