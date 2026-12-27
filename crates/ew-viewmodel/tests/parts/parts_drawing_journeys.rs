// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Drawing in Parts (doc 07 §5.6), the journeys of the place's design on a new project from nothing: a symbol
//! nobody has, drawn from the page and placed there (journey 4); the tenth one, drawn as he left the last, like the
//! last one, and like a symbol on the page (journey 5); a contactor of his own whose coil he draws (a piece's
//! symbol); a network switch of his own drawn as a box he arranges (journey h).

use crate::common::{Tmp, cursor, done, grid_point, tables};
use ew_viewmodel::ew_api::library::LibraryTiers;
use ew_viewmodel::shell::{Mode, ShellModel};
use ew_viewmodel::tools::{PickerMode, PickerRow};
use serde_json::json;

/// A shell on a new project from the built-in template with a schematic page 101 of the 4 mm grid on show, the
/// person's user folder (My parts) under `tmp`.
fn project(tmp: &Tmp) -> ShellModel {
    project_in(Mode::Headless, tmp)
}

/// [`project`] in a shell of mode `mode`: a form opens in the window's alone.
fn project_in(mode: Mode, tmp: &Tmp) -> ShellModel {
    let mine = LibraryTiers::under(&tmp.0.join("data"), &tmp.0.join("cache"), Vec::new(), Vec::new());
    let mut s = ShellModel::new(mode, tmp.config().with_libraries(Some(mine)));
    done(
        &mut s,
        "file.new",
        json!({"dir": tmp.0.join("p.ew"), "template": "builtin"}),
    );
    done(
        &mut s,
        "command.run",
        json!({"cmd": "page.create", "params": {
            "number": 101, "title": "Control", "kind": "multi_line", "grid": {"num": 4_000_000, "den": 1},
        }}),
    );
    done(&mut s, "page.goto", json!({"folio": "101"}));
    s
}

/// A click on page 101 at grid point `k` with the tool armed.
fn click(s: &mut ShellModel, k: (i64, i64)) {
    let p = grid_point(s, k);
    cursor(s, p);
    done(s, "canvas.activate", json!({}));
    done(s, "ui.dismiss", json!({}));
}

/// The symbols placed on the page shown, by their keys.
fn placed(s: &ShellModel) -> Vec<String> {
    tables(s).reps.iter().map(|r| r.symbol_key.clone()).collect()
}

/// Draws a contact with two pins on the drawing: a line and a circle, Pin clicked twice.
fn draw_contact(s: &mut ShellModel) {
    done(
        s,
        "symbol.draw",
        json!({"tool": "line", "x": 0, "y": 0, "x2": 0, "y2": 8}),
    );
    done(
        s,
        "symbol.draw",
        json!({"tool": "circle", "x": 0, "y": 4, "x2": 2, "y2": 4}),
    );
    for y in [0, 8] {
        done(s, "symbol.cp", json!({"x": 0, "y": y}));
    }
}

/// Journey 4: on page 101 the symbol picker has nothing that fits; its foot's New symbol… opens Parts on the drawing
/// at once, for page 101: the page's grid, a normally open contact as the first guess, the device tag's text already
/// where the standard puts it. Named, drawn and pinned, Save and place on 101 saves it into My parts and arms the
/// Place tool with it on the page; one click places it, and Undo takes the placing back, not the symbol.
#[test]
fn journey_4_a_symbol_nobody_has_is_drawn_from_the_page_and_placed_there() {
    let tmp = Tmp::new("journey-4");
    let mut s = project(&tmp);
    let page_grid = tables(&s).grid;
    done(&mut s, "tool.place", json!({}));
    done(&mut s, "picker.filter", json!({"text": "flow sw"}));
    // The foot's New symbol…
    done(&mut s, "parts.new_symbol", json!({}));
    assert!(s.picker().is_none(), "the picker gave way");
    let editor = s.symbol_editor().expect("Parts on the drawing");
    let strip = editor.strip().expect("the strip");
    assert!(strip.contains("101"), "{strip}");
    assert_eq!(editor.back_label(), "Back without it");
    assert_eq!(editor.save_label(), "Save and place on 101");
    let grid = serde_json::to_value(editor.draft.symbol.grid).unwrap();
    assert_eq!(
        (grid["num"].as_i64(), grid["den"].as_i64()),
        (Some(page_grid.0), Some(page_grid.1)),
        "page 101's grid"
    );
    assert_eq!(editor.what().as_deref(), Some("ew.fn.contact-no"));
    let slots = serde_json::to_value(&editor.draft.symbol.text_slots).unwrap();
    assert!(
        slots.as_array().unwrap().iter().any(|s| s["kind"] == "tag"),
        "the device tag's text stands on it: {slots}"
    );
    assert!(!editor.dirty(), "nothing drawn yet");
    done(
        &mut s,
        "parts.field",
        json!({"field": "symbol.name", "value": "Flow switch"}),
    );
    draw_contact(&mut s);
    assert!(
        s.symbol_editor().unwrap().outline().todo.is_empty(),
        "ready to save: {:?}",
        s.symbol_editor()
            .unwrap()
            .outline()
            .todo
            .iter()
            .map(|t| t.text.clone())
            .collect::<Vec<_>>()
    );
    let key = s.symbol_editor().unwrap().draft.key.clone();
    // Save and place on 101.
    done(&mut s, "parts.save", json!({}));
    assert!(s.parts_place().is_none(), "back on the page");
    assert_eq!(s.tool().name(), "place");
    let before = placed(&s);
    click(&mut s, (10, 10));
    let after = placed(&s);
    assert_eq!(after.len(), before.len() + 1);
    assert!(after.contains(&key), "{after:?}");
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(placed(&s), before, "Undo takes the placing back");
    let address = s
        .settings()
        .symbols_recent
        .first()
        .cloned()
        .expect("the saved symbol");
    assert!(address.starts_with("library:"), "{address}");
    assert_eq!(s.settings().symbol_last_kind.as_deref(), Some("ew.fn.contact-no"));
}

/// Journey 5: Ctrl+I on the page opens the drawing with What it is, the drawing grid and Snap as he left them; Like
/// the last one opens a copy of the symbol he saved last; Draw a symbol like this one… on a placed symbol reads Save and use for
/// its tag, and Save exchanges the symbol on the page for the new one.
#[test]
fn journey_5_the_tenth_symbol_is_drawn_as_the_last_one_was_left() {
    let tmp = Tmp::new("journey-5");
    let mut s = project(&tmp);
    // The first: a coil, on a 1 mm drawing grid without Snap.
    done(&mut s, "parts.new_symbol", json!({}));
    done(
        &mut s,
        "parts.field",
        json!({"field": "symbol.name", "value": "Valve coil"}),
    );
    done(
        &mut s,
        "parts.field",
        json!({"field": "symbol.what", "value": "ew.fn.coil"}),
    );
    done(&mut s, "symbol.grid", json!({"step": 1, "snap": false}));
    draw_contact(&mut s);
    done(&mut s, "parts.save", json!({}));
    click(&mut s, (10, 10));
    let first = s.settings().symbols_recent.first().cloned().unwrap();
    // Ctrl+I: What it is, the grid and Snap as he left them.
    done(&mut s, "parts.new_symbol", json!({}));
    let editor = s.symbol_editor().unwrap();
    assert_eq!(editor.what().as_deref(), Some("ew.fn.coil"));
    assert_eq!((editor.grid, editor.snap), (1, false));
    done(&mut s, "parts.back", json!({}));
    assert!(s.parts_place().is_none(), "Back without it returns to the page");
    // Like the last one: a copy of the coil, a new symbol of his own.
    done(
        &mut s,
        "parts.new_symbol",
        json!({"like": "last", "discard": true}),
    );
    let editor = s.symbol_editor().unwrap();
    assert_eq!(
        ew_viewmodel::shell::symbol_document::display_name(&editor.draft),
        "Valve coil"
    );
    assert!(editor.draft.identity.is_none(), "a new symbol");
    assert_eq!(editor.draft.symbol.cps.len(), 2);
    done(&mut s, "parts.back", json!({}));
    // Draw a symbol like this one… on the placed coil.
    let rep = tables(&s).reps[0].clone();
    done(&mut s, "select.set", json!({"ids": [rep.id.to_string()]}));
    done(
        &mut s,
        "parts.new_symbol",
        json!({"like": "selected", "discard": true}),
    );
    let editor = s.symbol_editor().unwrap();
    let label = editor.save_label();
    assert!(label.starts_with("Save and use for -"), "{label}");
    done(
        &mut s,
        "parts.field",
        json!({"field": "symbol.name", "value": "Valve coil, LED"}),
    );
    done(
        &mut s,
        "symbol.draw",
        json!({"tool": "line", "x": 2, "y": 2, "x2": 4, "y2": 2}),
    );
    let key = s.symbol_editor().unwrap().draft.key.clone();
    done(&mut s, "parts.save", json!({}));
    assert!(s.parts_place().is_none(), "back on the page");
    assert_eq!(placed(&s), [key], "the symbol on the page is exchanged");
    assert_ne!(s.settings().symbols_recent.first(), Some(&first));
}

/// A contactor of his own: its coil drawn with a symbol he draws (Draw a new symbol…: the coil's pins stand on the
/// drawing already), its contact with his copy of the starter's (Change it for this part…). Done gives each piece its
/// symbol; saved and placed, the page draws the coil with his symbol.
#[test]
fn a_contactor_of_his_own_is_drawn_with_the_symbols_he_draws_for_it() {
    let tmp = Tmp::new("journey-piece-symbol");
    let mut s = project(&tmp);
    done(&mut s, "parts.new", json!({"start": "device"}));
    for (field, value) in [("manufacturer", "Example"), ("part_number", "CON-OWN")] {
        done(&mut s, "parts.field", json!({"field": field, "value": value}));
    }
    for (i, what, pins) in [(0, "ew.fn.coil", "A1, A2"), (1, "ew.fn.contact-no", "13, 14")] {
        done(&mut s, "parts.row", json!({"table": "pieces"}));
        done(
            &mut s,
            "parts.field",
            json!({"field": format!("pieces[{i}].what"), "value": what}),
        );
        done(
            &mut s,
            "parts.field",
            json!({"field": format!("pieces[{i}].pins"), "value": pins}),
        );
    }
    // Draw a new symbol… for the coil.
    done(&mut s, "parts.draw", json!({"piece": 0, "from": "new"}));
    let editor = s.symbol_editor().expect("the drawing");
    assert_eq!(editor.back_label(), "To the part");
    assert_eq!(editor.save_label(), "Done");
    assert_eq!(editor.draft.symbol.cps.len(), 2, "the coil's pins stand on it");
    done(
        &mut s,
        "parts.field",
        json!({"field": "symbol.name", "value": "Coil, wide"}),
    );
    done(
        &mut s,
        "symbol.draw",
        json!({"tool": "rectangle", "x": -4, "y": 4, "x2": 12, "y2": 12}),
    );
    let coil = s.symbol_editor().unwrap().draft.key.clone();
    done(&mut s, "parts.save", json!({}));
    assert!(s.symbol_editor().is_none(), "back on the part");
    // Change it for this part… for the contact: his copy of the starter's.
    done(&mut s, "parts.draw", json!({"piece": 1, "from": "change"}));
    let editor = s.symbol_editor().expect("the copy");
    assert!(editor.draft.identity.is_none() && editor.locked.is_none());
    assert!(!editor.draft.symbol.cps.is_empty());
    done(&mut s, "parts.save", json!({}));
    let open = s.parts_place().and_then(|p| p.sheet.as_ref()).expect("the part");
    assert!(open.changed);
    assert!(
        open.sheet.pieces.iter().all(|p| p.symbol.starts_with("library:")),
        "each piece names its symbol: {:?}",
        open.sheet.pieces
    );
    done(&mut s, "parts.save", json!({}));
    // Opened again, the pieces keep their symbols.
    done(&mut s, "parts.open", json!({"part": "CON-OWN"}));
    let open = s.parts_place().and_then(|p| p.sheet.as_ref()).expect("the part");
    assert!(open.sheet.pieces.iter().all(|p| !p.symbol.is_empty()));
    done(&mut s, "parts.back", json!({}));
    done(&mut s, "tool.place", json!({}));
    done(&mut s, "place.pick", json!({"part": "CON-OWN"}));
    click(&mut s, (10, 10));
    assert!(
        placed(&s).contains(&coil),
        "the coil is drawn with his symbol: {:?}",
        placed(&s)
    );
}

/// A pneumatic piece is changed as an electrical one: a cylinder of his own, whose piece a fluid page draws, reads its
/// symbol by name in the Symbol cell; Change it for this part… opens his copy of the starter's fluid symbol, and Save
/// gives it to the piece, whose cell then offers it by its name.
#[test]
fn a_cylinder_of_his_own_is_drawn_with_a_copy_of_the_starter_s_symbol() {
    let tmp = Tmp::new("journey-fluid-piece-symbol");
    let mut s = project(&tmp);
    done(&mut s, "parts.new", json!({"start": "cylinder"}));
    for (field, value) in [("manufacturer", "Example"), ("part_number", "CY-OWN")] {
        done(&mut s, "parts.field", json!({"field": field, "value": value}));
    }
    done(&mut s, "parts.save", json!({}));
    let cell = |s: &ShellModel| -> (String, Vec<(String, String)>) {
        let open = s.parts_place().and_then(|p| p.sheet.as_ref()).expect("the part");
        (open.sheet.pieces[0].symbol.clone(), open.piece_symbols[0].clone())
    };
    let (_, symbols) = cell(&s);
    assert!(symbols.iter().all(|(_, name)| !name.is_empty()), "{symbols:?}");
    done(&mut s, "parts.draw", json!({"piece": 0, "from": "change"}));
    let editor = s.symbol_editor().expect("the copy");
    assert!(
        !editor.draft.symbol.cps.is_empty(),
        "with the starter symbol's ports"
    );
    done(&mut s, "parts.save", json!({}));
    let (own, symbols) = cell(&s);
    let name = (symbols.iter()).find(|(a, _)| *a == own).map(|(_, n)| n.as_str());
    assert!(
        name.is_some_and(|n| n.contains("CY-OWN")),
        "{own} among {symbols:?}"
    );
}

/// Journey h: a network switch of his own drawn as a box, its supply pins L+ and M and one PROFINET interface of two
/// sockets (drawn on the network page); Arrange… puts both supply pins on the top edge; Done and Save, and one click
/// of the Place tool draws the box so on the schematic page.
#[test]
fn journey_h_a_box_of_his_own_is_arranged_and_placed_that_way() {
    use ew_api::geometry::Dir;
    let tmp = Tmp::new("journey-h");
    let mut s = project(&tmp);
    done(&mut s, "parts.new", json!({"start": "box"}));
    for (field, value) in [("manufacturer", "Example"), ("part_number", "PN-SW2")] {
        done(&mut s, "parts.field", json!({"field": field, "value": value}));
    }
    for name in ["L+", "M"] {
        done(&mut s, "part.pin", json!({"add": true, "name": name}));
    }
    done(&mut s, "parts.row", json!({"table": "bus"}));
    for (field, value) in [
        ("bus.0.interface", "X1"),
        ("bus.0.bus", "profinet"),
        ("bus.0.role", "passive"),
        ("bus.0.ports", "2"),
    ] {
        done(&mut s, "parts.field", json!({"field": field, "value": value}));
    }
    // Arrange…
    done(&mut s, "parts.draw", json!({"what": "box"}));
    let table = s
        .symbol_editor()
        .and_then(|e| e.device_box())
        .expect("the box")
        .pin_table();
    let supply: Vec<u16> = table
        .iter()
        .filter(|l| l.name == "L+" || l.name == "M")
        .map(|l| l.idx)
        .collect();
    assert_eq!(supply.len(), 2, "{table:?}");
    for (k, pin) in supply.iter().enumerate() {
        done(
            &mut s,
            "part.pin",
            json!({"pin": pin, "side": "top", "at": 4 * (k + 1)}),
        );
    }
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "parts.back", json!({}));
    done(&mut s, "tool.place", json!({}));
    done(&mut s, "place.pick", json!({"part": "PN-SW2"}));
    click(&mut s, (10, 10));
    let b = tables(&s)
        .reps
        .iter()
        .find_map(|r| r.black_box.clone())
        .expect("the box");
    let on = |d: Dir| {
        let mut v: Vec<u16> = b.cps.iter().filter(|c| c.2 == d).map(|c| c.0).collect();
        v.sort_unstable();
        v
    };
    let sorted = |v: &[u16]| {
        let mut v = v.to_vec();
        v.sort_unstable();
        v
    };
    assert_eq!(on(Dir::Up), sorted(&supply), "the supply on top");
    assert!(on(Dir::Down).is_empty(), "nothing below");
}

/// A contactor of his own made in the test, `number`, with a coil A1, A2 and a normally open contact 13, 14, saved.
fn own_contactor(s: &mut ShellModel, number: &str) {
    done(s, "parts.new", json!({"start": "device"}));
    for (field, value) in [("manufacturer", "Example"), ("part_number", number)] {
        done(s, "parts.field", json!({"field": field, "value": value}));
    }
    for (i, what, pins) in [(0, "ew.fn.coil", "A1, A2"), (1, "ew.fn.contact-no", "13, 14")] {
        done(s, "parts.row", json!({"table": "pieces"}));
        done(
            s,
            "parts.field",
            json!({"field": format!("pieces[{i}].what"), "value": what}),
        );
        done(
            s,
            "parts.field",
            json!({"field": format!("pieces[{i}].pins"), "value": pins}),
        );
    }
    done(s, "parts.save", json!({}));
}

/// A new symbol from a page opens without a name, To do asking for one first (no two symbols called "New symbol"),
/// and Save says so; What it is taken from the symbol drawn last says so; the sample tag is what a page would show
/// for a device of it, unnumbered; the tool is the one used last; a drawing whose connection grid is no longer the
/// page's says so on its strip, naming both grids.
#[test]
fn a_new_symbol_from_a_page_asks_a_name_keeps_the_last_and_warns_of_another_grid() {
    let tmp = Tmp::new("journey-4-sheet");
    let mut s = project(&tmp);
    done(&mut s, "parts.new_symbol", json!({}));
    let editor = s.symbol_editor().expect("the drawing");
    assert!(editor.unnamed, "no name of his yet");
    let name = editor
        .symbol_rows()
        .into_iter()
        .find(|r| r.key == "name")
        .expect("Name");
    assert_eq!(
        name.value,
        ew_viewmodel::shell::symbol_document::RowValue::Text(Some(String::new())),
        "Name shows empty"
    );
    let todo = editor.outline().todo;
    assert_eq!(ew_viewmodel::strings::render(&todo[0].text), "Enter a name");
    assert!(!editor.kept_what, "nothing drawn before");
    assert_eq!(s.drawing_sample_tag(), "-K?", "a contact's device, unnumbered");
    assert_eq!(
        crate::common::failed(&mut s, "parts.save", json!({})),
        "Enter a name"
    );
    done(
        &mut s,
        "parts.field",
        json!({"field": "symbol.name", "value": "Level switch"}),
    );
    done(&mut s, "symbol.tool", json!({"tool": "line"}));
    draw_contact(&mut s);
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "ui.dismiss", json!({}));
    // The next: What it is and the tool as left.
    done(&mut s, "parts.new_symbol", json!({}));
    let editor = s.symbol_editor().unwrap();
    assert!(editor.kept_what, "Function as for the symbol drawn last");
    assert_eq!(editor.tool, "line");
    // Its connection grid made another (an import on the QET grid): the strip names both.
    let mut doc = serde_json::to_value(&editor.draft).unwrap();
    doc["symbol"]["grid"] = json!({"num": 7_937_500, "den": 3});
    let file = tmp.0.join("qet.symbol.json");
    std::fs::write(&file, serde_json::to_vec(&doc).unwrap()).unwrap();
    done(&mut s, "parts.import", json!({"path": file, "discard": true}));
    let strip = s.symbol_editor().unwrap().strip().unwrap_or_default();
    assert!(
        strip.contains("This symbol is on 2.65 mm and page 101 is on 4 mm"),
        "{strip}"
    );
}

/// A piece's symbol is named after the piece and the part, its key after the name, and its strip names both; its
/// sample tag is the part's first device's. Use it for every part with this piece… names his other contactor with a
/// coil of two pins before it applies, and Apply gives that part's coil the symbol.
#[test]
fn a_piece_s_symbol_is_named_by_its_part_and_is_used_for_every_part_with_the_piece() {
    let tmp = Tmp::new("journey-piece-for-all");
    let mut s = project(&tmp);
    own_contactor(&mut s, "MY-CON-8");
    own_contactor(&mut s, "MY-CON-9");
    done(&mut s, "parts.draw", json!({"piece": 0, "from": "new"}));
    let editor = s.symbol_editor().expect("the drawing");
    let name = ew_viewmodel::shell::symbol_document::display_name(&editor.draft);
    // The pins stand apart from what the piece is, whose words may hold a comma of their own.
    assert!(name.ends_with(" (pins A1, A2) of MY-CON-9"), "{name}");
    assert!(
        editor.draft.key.ends_with("-pins-a1-a2-of-my-con-9"),
        "{}",
        editor.draft.key
    );
    let strip = editor.strip().unwrap_or_default();
    assert!(
        strip.starts_with("You are changing the symbol of the piece ")
            && strip.contains(" (pins A1, A2) of MY-CON-9."),
        "{strip}"
    );
    assert_eq!(s.drawing_sample_tag(), "-K1");
    done(
        &mut s,
        "symbol.draw",
        json!({"tool": "rectangle", "x": -4, "y": 4, "x2": 12, "y2": 12}),
    );
    done(&mut s, "parts.use_for_all", json!({}));
    let card: Vec<String> = s
        .symbol_editor()
        .and_then(|e| e.use_for_all.clone())
        .expect("the card")
        .into_iter()
        .map(|p| p.number)
        .collect();
    assert_eq!(card, ["MY-CON-8"], "his other part with the piece, not this one");
    done(&mut s, "parts.use_for_all", json!({"apply": true}));
    assert!(
        s.symbol_editor().unwrap().use_for_all.is_none(),
        "the card is spent"
    );
    let address = s
        .settings()
        .symbols_recent
        .first()
        .cloned()
        .expect("the saved symbol");
    done(&mut s, "parts.draw", json!({"done": true}));
    done(&mut s, "parts.open", json!({"part": "MY-CON-8", "discard": true}));
    let open = s
        .parts_place()
        .and_then(|p| p.sheet.as_ref())
        .expect("the other part");
    assert_eq!(open.sheet.pieces[0].symbol, address, "its coil names the symbol");
    assert!(
        open.sheet.pieces[1].symbol.is_empty(),
        "its contact keeps its own"
    );
}

/// A symbol a library holds lists the parts a page draws with it (its sheet's Parts drawn with it): the starter coil
/// lists his contactor, whose coil names no symbol of its own.
#[test]
fn a_symbol_lists_the_parts_drawn_with_it() {
    let tmp = Tmp::new("journey-drawn-with");
    let mut s = project(&tmp);
    own_contactor(&mut s, "MY-CON-7");
    let coil = ew_viewmodel::ew_api::output::starter_piece_symbol("ew.fn.coil").expect("the starter coil");
    done(&mut s, "parts.open", json!({"symbol": coil}));
    let parts: Vec<String> = s.drawing_parts().into_iter().map(|p| p.number).collect();
    assert!(parts.iter().any(|n| n == "MY-CON-7"), "{parts:?}");
}

/// A box arranged says on the status line whose box it is and how many pins it has; a bus device's network ports are
/// no pins of it (they are pictured "On a bus page" on the sheet).
#[test]
fn a_box_speaks_of_its_part() {
    let tmp = Tmp::new("journey-h-status");
    let mut s = project(&tmp);
    done(&mut s, "parts.new", json!({"start": "box"}));
    for (field, value) in [("manufacturer", "Example"), ("part_number", "PN-SW2")] {
        done(&mut s, "parts.field", json!({"field": field, "value": value}));
    }
    for name in ["L+", "M"] {
        done(&mut s, "part.pin", json!({"add": true, "name": name}));
    }
    done(&mut s, "parts.row", json!({"table": "bus"}));
    for (field, value) in [("bus.0.interface", "X1"), ("bus.0.ports", "2")] {
        done(&mut s, "parts.field", json!({"field": field, "value": value}));
    }
    done(&mut s, "parts.draw", json!({"what": "box"}));
    let status: Vec<String> = ew_viewmodel::status::bar(&s, false)
        .into_iter()
        .map(|f| f.text)
        .collect();
    assert!(
        status
            .iter()
            .any(|f| f == "PN-SW2 · changed, not saved · the box: 2 pins"),
        "{status:?}"
    );
}

/// A box part of his own made in the test, `number`, with the supply pins L+ and M, saved and placed on page 101 at
/// grid points (10, 10) to (30, 20), drawn by its corners as a box nobody arranged is: the placed box's id.
fn own_box_placed(s: &mut ShellModel, number: &str) -> String {
    done(s, "parts.new", json!({"start": "box"}));
    for (field, value) in [("manufacturer", "Example"), ("part_number", number)] {
        done(s, "parts.field", json!({"field": field, "value": value}));
    }
    for name in ["L+", "M"] {
        done(s, "part.pin", json!({"add": true, "name": name}));
    }
    done(s, "parts.save", json!({}));
    done(s, "parts.back", json!({}));
    done(s, "tool.place", json!({}));
    done(s, "place.pick", json!({"part": number}));
    for k in [(10, 10), (30, 20)] {
        let p = grid_point(s, k);
        cursor(s, p);
        done(s, "canvas.activate", json!({}));
    }
    done(s, "ui.dismiss", json!({}));
    done(s, "tool.select", json!({}));
    let rep = tables(s)
        .reps
        .iter()
        .find(|r| r.black_box.is_some())
        .map(|r| r.id.to_string());
    rep.expect("the box on the page")
}

/// Every way into Parts' drawing that a page offers works from the page, Parts not open: a placed box's Arrange its
/// box… and the device browser's Arrange…, which open Parts on that part's box; a placed symbol's Draw a symbol like this one…;
/// Open in Parts of a symbol; and the Symbol cell's Draw a new symbol… of a part opened from the page.
#[test]
fn the_ways_into_parts_drawing_work_from_a_page() {
    use ew_viewmodel::command_bar::{MenuSpot, canvas_menu};
    let tmp = Tmp::new("drawing-from-a-page");
    let mut s = project(&tmp);
    let rep = own_box_placed(&mut s, "PN-SW3");
    crate::common::select_ids(&mut s, &[rep]);
    let menu = canvas_menu(&s, MenuSpot::Object, None);
    let arrange = menu
        .iter()
        .find(|i| i.label == "Arrange box…")
        .expect("Arrange box…");
    assert!(arrange.enabled, "{:?}", arrange.reason);
    done(&mut s, arrange.id, arrange.params.clone());
    assert!(
        s.symbol_editor().and_then(|e| e.device_box()).is_some(),
        "the box in Parts"
    );
    done(&mut s, "parts.draw", json!({"done": true}));
    done(&mut s, "parts.back", json!({"discard": true}));
    // The device browser's Arrange…, Parts not open.
    assert!(s.parts_place().is_none());
    done(&mut s, "parts.draw", json!({"what": "box", "part": "PN-SW3"}));
    assert!(
        s.symbol_editor().and_then(|e| e.device_box()).is_some(),
        "the box in Parts"
    );
    done(&mut s, "parts.draw", json!({"done": true}));
    done(&mut s, "parts.back", json!({"discard": true}));
    // Draw a symbol like this one… of a placed symbol.
    done(&mut s, "tool.place", json!({}));
    let coil = ew_viewmodel::ew_api::output::starter_piece_symbol("ew.fn.coil").expect("the starter coil");
    done(&mut s, "place.pick", json!({"symbol": coil}));
    click(&mut s, (30, 10));
    done(&mut s, "tool.select", json!({}));
    let placed = tables(&s)
        .reps
        .iter()
        .find(|r| r.symbol_key == coil)
        .map(|r| r.id.to_string());
    crate::common::select_ids(&mut s, &[placed.expect("the coil")]);
    let menu = canvas_menu(&s, MenuSpot::Object, None);
    let like = menu
        .iter()
        .find(|i| i.label == "Draw a symbol like this one…")
        .expect("Draw a symbol like this one…");
    assert!(like.enabled, "{:?}", like.reason);
    done(&mut s, like.id, like.params.clone());
    assert!(s.symbol_editor().is_some(), "the drawing");
    done(&mut s, "parts.back", json!({"discard": true}));
    // Open in Parts of a symbol, then a part's Symbol cell.
    done(&mut s, "parts.open", json!({"symbol": coil}));
    done(&mut s, "parts.back", json!({"discard": true}));
    own_contactor(&mut s, "MY-CON-6");
    done(&mut s, "parts.back", json!({}));
    done(&mut s, "parts.open", json!({"part": "MY-CON-6"}));
    done(&mut s, "parts.draw", json!({"piece": 0, "from": "new"}));
    assert!(s.symbol_editor().is_some(), "the piece's drawing");
}

/// A part whose piece he drew himself on 4 mm, a polyline among its shapes, is saved and placed on a page of the 2.65 mm
/// grid as any other part is: the page draws his symbol's copy on its own grid, for the function the part gives. A
/// placed symbol of the same function is changed for his there too.
#[test]
fn a_part_drawn_with_a_symbol_of_his_own_is_placed_on_a_page_of_another_grid() {
    let tmp = Tmp::new("drawing-own-piece-grid");
    let mut s = project(&tmp);
    own_contactor(&mut s, "MY-CON-7");
    done(&mut s, "parts.draw", json!({"piece": 0, "from": "change"}));
    let path = json!({"points": [[4, 4], [2, 4], [2, 8]], "closed": false});
    done(&mut s, "symbol.path", path);
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "parts.back", json!({}));
    let fine =
        json!({"number": 102, "title": "Fine", "kind": "multi_line", "grid": {"num": 7_937_500, "den": 3}});
    let page = json!({"cmd": "page.create", "params": fine});
    done(&mut s, "command.run", page);
    done(&mut s, "page.goto", json!({"folio": "102"}));
    done(&mut s, "tool.place_part", json!({}));
    done(&mut s, "picker.filter", json!({"text": "MY-CON-7"}));
    done(&mut s, "picker.choose", json!({}));
    if s.picker().is_some() {
        done(&mut s, "picker.choose", json!({}));
    }
    click(&mut s, (20, 20));
    done(&mut s, "tool.select", json!({}));
    let grid = ew_viewmodel::ew_api::symbols::units::Grid::QET_10PX;
    let on_page = |s: &ShellModel| {
        let tables = tables(s);
        let near = |v: i64| {
            let n = ew_viewmodel::ew_api::symbols::units::Nm(v);
            grid.at(grid.snap(n)).is_some_and(|g| (g.0 - v).abs() <= 1)
        };
        assert!(
            tables.cps.iter().all(|c| near(c.at.0) && near(c.at.1)),
            "{:?}",
            tables.cps
        );
        let labels: Vec<String> = tables.cps.iter().map(|c| c.label.clone()).collect();
        (tables.reps.clone(), labels)
    };
    let (reps, labels) = on_page(&s);
    assert_eq!(reps.len(), 1, "his part's coil");
    assert!(
        labels[0].ends_with(":A1") && labels[1].ends_with(":A2"),
        "{labels:?}"
    );
    let his = reps[0].symbol_key.clone();
    assert_ne!(
        his, "ew.iec.coil@qet10",
        "drawn with his symbol, not the starter's"
    );
    // A coil of the starter set, changed for his.
    done(&mut s, "tool.place", json!({}));
    done(
        &mut s,
        "place.pick",
        json!({"symbol": "ew.iec.coil@qet10", "letter": "K"}),
    );
    click(&mut s, (40, 20));
    done(&mut s, "tool.select", json!({}));
    let placed = on_page(&s).0;
    let coil = placed
        .iter()
        .find(|r| r.symbol_key != his)
        .expect("the starter's coil");
    crate::common::select_ids(&mut s, &[coil.id.to_string()]);
    done(&mut s, "rep.exchange", json!({}));
    done(&mut s, "picker.filter", json!({"text": "MY-CON-7"}));
    done(&mut s, "picker.choose", json!({}));
    let bar = ew_viewmodel::command_bar::hud(&s);
    assert!(
        bar.prompt.contains("MY-CON-7") && !bar.prompt.contains(&his),
        "exchange tool bar shows the project-only symbol's name, not its bare ID: {bar:?}"
    );
    let centre = (
        (coil.body[0] + coil.body[2]) / 2,
        (coil.body[1] + coil.body[3]) / 2,
    );
    let at = s.canvas().unwrap().page().snapper.page_to_sheet(centre);
    cursor(&mut s, at);
    done(&mut s, "canvas.activate", json!({}));
    done(&mut s, "ui.dismiss", json!({}));
    assert!(
        on_page(&s).0.iter().all(|r| r.symbol_key == his),
        "{:?}",
        on_page(&s).0
    );
    // His part takes the place of another whose main piece is another function, his symbol of it drawn on 4 mm: a
    // command makes no copy on the page's grid, so the device keeps its drawing and the outcome says so.
    done(&mut s, "parts.new", json!({"start": "device"}));
    for (field, value) in [("manufacturer", "Example"), ("part_number", "MY-NC-1")] {
        done(&mut s, "parts.field", json!({"field": field, "value": value}));
    }
    done(&mut s, "parts.row", json!({"table": "pieces"}));
    for (field, value) in [
        ("pieces[0].what", "ew.fn.contact-nc"),
        ("pieces[0].pins", "A1, A2"),
    ] {
        done(&mut s, "parts.field", json!({"field": field, "value": value}));
    }
    done(&mut s, "parts.draw", json!({"piece": 0, "from": "change"}));
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "parts.back", json!({}));
    crate::common::select_ids(&mut s, &[reps[0].id.to_string()]);
    crate::common::give_part(&mut s, "MY-NC-1");
    assert!(
        on_page(&s).0.iter().all(|r| r.symbol_key == his),
        "the drawing stays"
    );
    assert!(
        crate::common::toast(&s).contains(
            "is still drawn as before because the project has no symbol for its new part on page 102"
        ),
        "{}",
        crate::common::toast(&s)
    );
    // A colleague without his library places his part on a page of that grid: with his symbol too.
    done(&mut s, "file.save", json!({}));
    s.shutdown();
    let theirs = LibraryTiers::under(
        &tmp.0.join("their-data"),
        &tmp.0.join("their-cache"),
        Vec::new(),
        Vec::new(),
    );
    let mut s = ShellModel::new(Mode::Headless, tmp.config().with_libraries(Some(theirs)));
    done(&mut s, "file.open", json!({"dir": tmp.0.join("p.ew")}));
    done(&mut s, "page.goto", json!({"folio": "102"}));
    done(&mut s, "tool.place", json!({}));
    done(&mut s, "place.pick", json!({"part": "MY-CON-7"}));
    click(&mut s, (60, 20));
    let placed = on_page(&s).0;
    assert!(
        placed.len() == 3 && placed.iter().all(|r| r.symbol_key == his),
        "{placed:?}"
    );
}

/// A terminal symbol he drew himself on 4 mm goes on a strip of a page of the 2.65 mm grid: on one chosen in the strip
/// chooser and on one made from there, picked alone and for a part without a function. The chooser knows his symbol as
/// the catalogue does, not by the copy the page's grid takes.
#[test]
fn a_terminal_symbol_of_his_own_goes_on_the_strip_chosen_for_it_on_a_page_of_another_grid() {
    let tmp = Tmp::new("drawing-own-terminal-grid");
    let mut s = project(&tmp);
    crate::common::new_drawing(&mut s, "Clamp of his own");
    draw_contact(&mut s);
    done(
        &mut s,
        "parts.field",
        json!({"field": "symbol.what", "value": "ew.fn.terminal"}),
    );
    done(&mut s, "parts.save", json!({}));
    let key = s.symbol_editor().expect("the drawing").draft.key.clone();
    while s.parts_place().is_some() {
        done(&mut s, "parts.back", json!({}));
    }
    // A part without a function asks which symbol draws it.
    done(&mut s, "parts.new", json!({"start": "accessory"}));
    for (field, value) in [("manufacturer", "Example"), ("part_number", "BARE-1")] {
        done(&mut s, "parts.field", json!({"field": field, "value": value}));
    }
    done(&mut s, "parts.save", json!({}));
    while s.parts_place().is_some() {
        done(&mut s, "parts.back", json!({}));
    }
    let fine =
        json!({"number": 102, "title": "Fine", "kind": "multi_line", "grid": {"num": 7_937_500, "den": 3}});
    done(
        &mut s,
        "command.run",
        json!({"cmd": "page.create", "params": fine}),
    );
    done(&mut s, "page.goto", json!({"folio": "102"}));
    done(&mut s, "strip.new", json!({}));
    for (i, (part, new_strip)) in [(false, false), (false, true), (true, false)]
        .into_iter()
        .enumerate()
    {
        if part {
            done(&mut s, "tool.place_part", json!({}));
            done(&mut s, "picker.filter", json!({"text": "BARE-1"}));
            done(&mut s, "picker.choose", json!({}));
            let p = s.picker().expect("its symbols");
            let his = |r: &PickerRow| matches!(r, PickerRow::Symbol(i) if p.catalogue.symbols[*i].name.starts_with("Clamp of his own"));
            let row = p.rows.iter().position(his).expect("his symbol");
            done(&mut s, "picker.row", json!({ "to": row }));
            done(&mut s, "picker.choose", json!({}));
        } else {
            done(&mut s, "place.pick", json!({ "symbol": key }));
        }
        assert_eq!(s.picker().map(|p| p.mode), Some(PickerMode::Strip), "which strip");
        if new_strip {
            done(&mut s, "strip.new", json!({}));
        }
        done(&mut s, "picker.choose", json!({}));
        click(&mut s, (20 + 20 * i as i64, 20));
        done(&mut s, "tool.select", json!({}));
        let keys = placed(&s);
        assert_eq!(keys.len(), i + 1, "{keys:?}");
        assert!(
            keys.iter().all(|k| *k == keys[0]),
            "one copy of his symbol: {keys:?}"
        );
    }
}

/// Terminal…'s Kind offers the terminal symbol he drew on the 4 mm grid on a page of the 2.65 mm grid, and one click
/// places it on the strip: the project then holds one copy of it, drawn on the page's grid. Until that click it holds
/// none: Escape at the strip chooser, or with the terminal floating, leaves no symbol and no undo step. Save says where
/// the symbol is placed from, by what it is.
#[test]
fn terminal_places_a_terminal_symbol_of_his_own_on_a_page_of_another_grid() {
    let tmp = Tmp::new("drawing-own-terminal-form");
    let mut s = project_in(Mode::Gui, &tmp);
    let drawn = |s: &mut ShellModel, name: &str, what: &str| {
        crate::common::new_drawing(s, name);
        draw_contact(s);
        done(s, "parts.field", json!({"field": "symbol.what", "value": what}));
        done(s, "parts.save", json!({}));
        let said = s
            .notifications()
            .visible()
            .last()
            .expect("what Save says")
            .text
            .clone();
        let key = s.symbol_editor().expect("the drawing").draft.key.clone();
        while s.parts_place().is_some() {
            done(s, "parts.back", json!({}));
        }
        (key, said)
    };
    let (_, contact) = drawn(&mut s, "Contact of his own", "ew.fn.contact-no");
    assert!(contact.contains("Draw ▸ Symbol places it"), "{contact}");
    let (key, clamp) = drawn(&mut s, "Clamp of his own", "ew.fn.terminal");
    assert!(clamp.contains("Draw ▸ Terminal… places it"), "{clamp}");
    let fine =
        json!({"number": 102, "title": "Fine", "kind": "multi_line", "grid": {"num": 7_937_500, "den": 3}});
    let page = json!({"cmd": "page.create", "params": fine});
    done(&mut s, "command.run", page);
    done(&mut s, "page.goto", json!({"folio": "102"}));
    done(&mut s, "strip.new", json!({}));
    let before = s.revision();
    // The strip chooser, closed again.
    done(&mut s, "place.pick", json!({ "symbol": key }));
    assert_eq!(s.picker().map(|p| p.mode), Some(PickerMode::Strip), "which strip");
    done(&mut s, "ui.dismiss", json!({}));
    assert_eq!(s.revision(), before, "the strip chooser left");
    // Terminal…: his symbol among the kinds, behind the starter's.
    let pick = |s: &mut ShellModel| {
        done(s, "tool.place_terminal", json!({}));
        let form = crate::common::form(s);
        let kind = form.fields.iter().find(|f| f.name == "kind").expect("Kind");
        let his = kind
            .options
            .iter()
            .position(|(_, w)| w.starts_with("Clamp of his own"));
        let his = his.unwrap_or_else(|| panic!("his symbol is a kind: {:?}", kind.options));
        assert!(
            his > 0 && kind.value == kind.options[0].0,
            "the starter's stays the first"
        );
        let value = kind.options[his].0.clone();
        s.set_form_field("kind", &value);
        // The strip there is, not a new one.
        let strip = form.fields.iter().find(|f| f.name == "strip").expect("Strip");
        s.set_form_field("strip", &strip.options[0].0);
        let form = crate::common::form(s);
        let given = form.fields.iter().map(|f| (f.name.to_string(), json!(f.value)));
        done(
            s,
            "tool.place_terminal",
            serde_json::Value::Object(given.collect()),
        );
        assert_eq!(s.tool().name(), "place");
    };
    pick(&mut s);
    done(&mut s, "ui.dismiss", json!({}));
    assert_eq!(s.revision(), before, "the floating terminal left");
    pick(&mut s);
    click(&mut s, (20, 20));
    done(&mut s, "tool.select", json!({}));
    let laid = tables(&s);
    assert_eq!(laid.reps.len(), 1);
    assert!(
        laid.reps[0].terminal && laid.cps[0].label.contains("X1:"),
        "on the strip: {:?}",
        laid.cps
    );
    let grid = ew_viewmodel::ew_api::symbols::units::Grid::QET_10PX;
    for cp in &laid.cps {
        let on = |v: i64| {
            let n = ew_viewmodel::ew_api::symbols::units::Nm(v);
            grid.at(grid.snap(n)).is_some_and(|g| (g.0 - v).abs() <= 1)
        };
        assert!(on(cp.at.0) && on(cp.at.1), "on the page's grid: {:?}", cp.at);
    }
    assert_eq!(
        s.revision(),
        before.map(|r| r + 1),
        "one step: his symbol comes with it"
    );
    done(&mut s, "tool.place_terminal", json!({}));
    let form = crate::common::form(&s);
    let kind = form.fields.iter().find(|f| f.name == "kind").expect("Kind");
    let his = kind
        .options
        .iter()
        .filter(|(_, w)| w.starts_with("Clamp of his own"));
    assert_eq!(his.count(), 1, "one line for his symbol: {:?}", kind.options);
    done(&mut s, "ui.dismiss", json!({}));
    done(&mut s, "edit.undo", json!({}));
    assert!(placed(&s).is_empty(), "one undo step");
}

/// What the drawing's context menu greys says what the action itself says when it is refused (`Whole::symbol_refusal`):
/// a starter symbol he only views refuses what changes it in the words of its lock and lets Copy go; nothing selected
/// refuses what acts on the selection; Paste is refused until something was copied.
#[test]
fn the_drawing_menu_greys_what_the_drawing_refuses_in_the_actions_own_words() {
    let tmp = Tmp::new("drawing-menu-refusals");
    let mut s = project(&tmp);
    let coil = ew_viewmodel::ew_api::output::starter_piece_symbol("ew.fn.coil").expect("the starter coil");
    done(&mut s, "parts.open", json!({"symbol": coil}));
    let locked = s
        .symbol_editor()
        .and_then(|e| e.locked.as_ref().map(ew_viewmodel::strings::render))
        .expect("a starter symbol is not his");
    done(&mut s, "symbol.select", json!({"items": "all"}));
    for action in ["cut", "paste", "duplicate", "delete"] {
        assert_eq!(
            s.symbol_refusal(action)
                .as_ref()
                .map(ew_viewmodel::strings::render),
            Some(locked.clone()),
            "{action}"
        );
    }
    assert_eq!(s.symbol_refusal("copy"), None, "a view may be copied");
    done(&mut s, "parts.back", json!({"discard": true}));
    // A drawing of his own: nothing selected, nothing copied.
    done(&mut s, "parts.new_symbol", json!({}));
    done(
        &mut s,
        "symbol.draw",
        json!({"tool": "line", "x": 0, "y": 0, "x2": 0, "y2": 4}),
    );
    done(&mut s, "symbol.select", json!({"items": []}));
    for action in ["copy", "cut", "duplicate", "delete"] {
        let said = ew_viewmodel::strings::render(&s.symbol_refusal(action).expect(action));
        assert_eq!(
            said,
            crate::common::failed(&mut s, &format!("symbol.{action}"), json!({})),
            "{action}"
        );
    }
    let nothing_copied =
        ew_viewmodel::strings::render(&s.symbol_refusal("paste").expect("nothing copied yet"));
    assert_eq!(
        crate::common::failed(&mut s, "symbol.paste", json!({})),
        nothing_copied
    );
    assert_eq!(s.symbol_refusal("select"), None);
    done(&mut s, "symbol.select", json!({"items": "all"}));
    done(&mut s, "symbol.copy", json!({}));
    assert_eq!(s.symbol_refusal("paste"), None);
    for action in ["cut", "duplicate", "delete"] {
        assert_eq!(s.symbol_refusal(action), None, "{action}");
    }
}

/// A starter symbol's note and the drawing menu's reasons follow a language switch: they are kept by key and worded
/// where they are drawn, not in the language the symbol was opened in.
#[test]
fn a_starter_symbols_note_and_menu_follow_a_language_switch() {
    let tmp = Tmp::new("drawing-language");
    let mut s = project(&tmp);
    let coil = ew_viewmodel::ew_api::output::starter_piece_symbol("ew.fn.coil").expect("the starter coil");
    done(&mut s, "parts.open", json!({"symbol": coil}));
    done(&mut s, "symbol.select", json!({"items": "all"}));
    let said = |s: &ShellModel| {
        let note = s
            .symbol_editor()
            .and_then(|e| e.locked.as_ref().map(ew_viewmodel::strings::render))
            .expect("a starter symbol is not his");
        let cut = s
            .symbol_refusal("cut")
            .as_ref()
            .map(ew_viewmodel::strings::render);
        (note, cut)
    };
    let (english, cut) = said(&s);
    assert!(english.starts_with("A starter symbol."), "{english}");
    assert_eq!(cut.as_deref(), Some(english.as_str()));
    done(&mut s, "view.language", json!({"value": "nl"}));
    let (dutch, cut) = said(&s);
    assert!(dutch.starts_with("Een startsymbool."), "{dutch}");
    assert_eq!(cut.as_deref(), Some(dutch.as_str()));
    done(&mut s, "view.language", json!({"value": "en"}));
    assert_eq!(said(&s).0, english);
}

/// Save by any way on the drawing is the strip's: Ctrl+S (File ▸ Save) on a starter symbol he only views publishes
/// nothing into My parts and says why, and on a box he arranges finishes the box (Done), never the symbol in hand
/// under it.
#[test]
fn file_save_on_the_drawing_is_the_strip_s_save() {
    let tmp = Tmp::new("drawing-file-save");
    let mut s = project(&tmp);
    let coil = ew_viewmodel::ew_api::output::starter_piece_symbol("ew.fn.coil").expect("the starter coil");
    done(&mut s, "parts.open", json!({"symbol": coil}));
    let locked = s
        .symbol_editor()
        .and_then(|e| e.locked.as_ref().map(ew_viewmodel::strings::render))
        .expect("a starter symbol is not his");
    assert_eq!(crate::common::failed(&mut s, "file.save", json!({})), locked);
    assert!(
        s.settings().symbols_recent.is_empty(),
        "nothing published into My parts"
    );
    done(&mut s, "parts.back", json!({"discard": true}));
    // A symbol in hand, unnamed, under a box he arranges: Ctrl+S is the box's Done.
    done(&mut s, "parts.new_symbol", json!({}));
    done(&mut s, "parts.draw", json!({"done": true}));
    done(&mut s, "parts.new", json!({"start": "box"}));
    done(&mut s, "part.pin", json!({"add": true, "name": "L+"}));
    done(&mut s, "parts.draw", json!({"what": "box"}));
    done(&mut s, "part.pin", json!({"pin": 0, "side": "top"}));
    done(&mut s, "file.save", json!({}));
    assert!(
        s.symbol_editor().and_then(|e| e.device_box()).is_none(),
        "the box is done"
    );
    let open = s.parts_place().and_then(|p| p.sheet.as_ref()).expect("the part");
    assert!(open.sheet.box_.is_some(), "its sheet took the box");
}

/// Leaving a page's drawing never drops a part sheet open in Parts: Parts stepped aside for Test on a page with a part
/// half typed, New symbol on that page, then Save and place: the page shows with the Place tool armed, and Parts
/// comes back with the part and its typing.
#[test]
fn save_and_place_keeps_a_part_sheet_open_in_parts() {
    let tmp = Tmp::new("drawing-place-keeps-sheet");
    let mut s = project(&tmp);
    done(&mut s, "parts.new", json!({"start": "device"}));
    done(
        &mut s,
        "parts.field",
        json!({"field": "part_number", "value": "HALF-TYPED"}),
    );
    done(&mut s, "parts.new_symbol", json!({}));
    done(
        &mut s,
        "parts.field",
        json!({"field": "symbol.name", "value": "Tested"}),
    );
    draw_contact(&mut s);
    done(&mut s, "symbol.scratch", json!({}));
    assert!(s.symbol_editor().is_none(), "the page shows");
    done(&mut s, "parts.new_symbol", json!({"discard": true}));
    done(
        &mut s,
        "parts.field",
        json!({"field": "symbol.name", "value": "Placed"}),
    );
    draw_contact(&mut s);
    done(&mut s, "parts.save", json!({}));
    assert!(s.symbol_editor().is_none(), "the page shows to place it");
    done(&mut s, "parts.open", json!({}));
    let open = s
        .parts_place()
        .and_then(|p| p.sheet.as_ref())
        .expect("the part is still open");
    assert!(open.changed, "with its typing");
    assert_eq!(open.title(), "HALF-TYPED");
}

/// With no project open (Parts from the start page), Done on a piece's new symbol gives the piece the symbol it saved,
/// and the Symbols shelf lists it: the libraries the place reads are those the symbol was saved into.
#[test]
fn a_piece_s_new_symbol_is_given_to_it_with_no_project_open() {
    let tmp = Tmp::new("journey-piece-no-project");
    let mine = LibraryTiers::under(&tmp.0.join("data"), &tmp.0.join("cache"), Vec::new(), Vec::new());
    let mut s = ShellModel::new(Mode::Headless, tmp.config().with_libraries(Some(mine)));
    done(&mut s, "parts.open", json!({}));
    own_contactor(&mut s, "MY-CON-5");
    done(&mut s, "parts.draw", json!({"piece": 0, "from": "new"}));
    done(
        &mut s,
        "symbol.draw",
        json!({"tool": "rectangle", "x": -4, "y": 4, "x2": 12, "y2": 12}),
    );
    done(&mut s, "parts.save", json!({}));
    let open = s.parts_place().and_then(|p| p.sheet.as_ref()).expect("the part");
    let symbol = open.sheet.pieces[0].symbol.clone();
    assert!(
        symbol.starts_with("library:"),
        "the coil names its new symbol: {:?}",
        open.sheet.pieces
    );
    done(
        &mut s,
        "parts.find",
        json!({"shelf": "symbols", "text": "MY-CON-5"}),
    );
    let shelf: Vec<String> = s
        .parts_place()
        .map(|p| p.symbols.iter().map(|f| f.address.clone()).collect())
        .unwrap_or_default();
    assert!(shelf.contains(&symbol), "the shelf lists it: {shelf:?}");
}

/// What it is offers every function a symbol can stand for, also those no piece is: his own symbol for the power
/// supply's function, drawn in Parts with its seven pins, is saved and offered by Place for that function; the
/// starter's supply keeps the starter's symbol of its function (FT-2206).
#[test]
fn his_own_symbol_of_the_supply_s_function_is_offered_beside_the_starter_s() {
    let tmp = Tmp::new("own-psu-symbol");
    let mut s = project(&tmp);
    done(&mut s, "parts.open", json!({}));
    done(&mut s, "parts.new_symbol", json!({}));
    let editor = s.symbol_editor().expect("the drawing");
    let what = editor
        .symbol_rows()
        .into_iter()
        .find(|r| r.key == "what")
        .expect("Function");
    let ew_viewmodel::shell::symbol_document::RowValue::Choice { options, .. } = what.value else {
        panic!("a choice: {:?}", what.value);
    };
    for key in [
        "ew.fn.psu-ac-dc",
        "ew.fn.terminal",
        "ew.fn.pn-port",
        "ew.fn.valve-5-2-sol-spring",
    ] {
        assert!(
            options.iter().any(|(k, _)| k == key),
            "{key} offered: {options:?}"
        );
    }
    let supply = options
        .iter()
        .find(|(k, _)| k == "ew.fn.psu-ac-dc")
        .map(|(_, w)| w.clone())
        .unwrap();
    assert!(!supply.contains("ew."), "in words: {supply}");
    for (field, value) in [("symbol.what", "ew.fn.psu-ac-dc"), ("symbol.name", "Own supply")] {
        done(&mut s, "parts.field", json!({"field": field, "value": value}));
    }
    done(
        &mut s,
        "symbol.draw",
        json!({"tool": "rectangle", "x": -4, "y": 4, "x2": 20, "y2": 28}),
    );
    let pins = [
        (0, 0, "up"),
        (8, 0, "up"),
        (16, 0, "up"),
        (0, 32, "down"),
        (4, 32, "down"),
        (12, 32, "down"),
        (16, 32, "down"),
    ];
    for (fn_cp, (x, y, direction)) in pins.into_iter().enumerate() {
        done(
            &mut s,
            "symbol.cp",
            json!({"x": x, "y": y, "direction": direction, "fn_cp": fn_cp}),
        );
    }
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "parts.back", json!({"discard": true}));
    done(&mut s, "parts.back", json!({}));
    done(&mut s, "tool.place", json!({}));
    let offered = s
        .picker()
        .expect("the browser")
        .catalogue
        .symbols
        .iter()
        .any(|r| r.fndef_key == "ew.fn.psu-ac-dc" && r.name.starts_with("Own supply"));
    assert!(offered, "his symbol offered for the supply's function");
    done(&mut s, "place.pick", json!({"part": "EW-GEN-PSU-1"}));
    click(&mut s, (10, 10));
    assert!(
        placed(&s)
            .iter()
            .any(|k| k == "ew.iec.psu-ac-dc@qet10" || k == "ew.iec.psu-ac-dc"),
        "{:?}",
        placed(&s)
    );
}

/// His own symbol draws a part of a function no starter symbol draws on the page, the first time and the next: the
/// valve terminal's overview function, which the starter draws only on an overview page, drawn in Parts as his own,
/// draws EW-GEN-VTM-1 on the wiring page with his symbol, where it was the Black box tool's.
#[test]
fn his_own_symbol_of_a_function_no_starter_symbol_draws_here_draws_the_part() {
    let tmp = Tmp::new("own-overview-symbol");
    let mut s = project(&tmp);
    done(&mut s, "parts.open", json!({}));
    done(&mut s, "parts.new_symbol", json!({}));
    for (field, value) in [
        ("symbol.what", "ew.fn.overview"),
        ("symbol.name", "Own valve terminal"),
    ] {
        done(&mut s, "parts.field", json!({"field": field, "value": value}));
    }
    done(
        &mut s,
        "symbol.draw",
        json!({"tool": "rectangle", "x": 0, "y": 0, "x2": 24, "y2": 12}),
    );
    let key = s.symbol_editor().unwrap().draft.key.clone();
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "parts.back", json!({"discard": true}));
    done(&mut s, "parts.back", json!({}));
    for at in [(10, 10), (40, 10)] {
        done(&mut s, "tool.place", json!({}));
        done(&mut s, "place.pick", json!({"part": "EW-GEN-VTM-1"}));
        assert_eq!(s.tool().name(), "place", "his symbol, not the Black box tool");
        click(&mut s, at);
    }
    let drawn = placed(&s).iter().filter(|k| **k == key).count();
    assert_eq!(
        drawn,
        2,
        "both valve terminals drawn with his symbol: {:?}",
        placed(&s)
    );
}

/// A symbol's short sheet keeps what the old editor offered: its Version (given on Save, read), its Licence and
/// Source (typed for his own, kept from the source by Make my own from it), and the Drawing tab sets its
/// cross-reference point at the drawing's centre.
#[test]
fn a_symbol_s_version_licence_source_and_centre_are_kept() {
    use ew_viewmodel::shell::symbol_document::RowValue;
    let tmp = Tmp::new("symbol-terms");
    let mut s = project(&tmp);
    let row = |s: &ShellModel, key: &str| {
        let rows = s.symbol_editor().expect("the drawing").terms_rows();
        rows.into_iter()
            .find(|r| r.key == key)
            .unwrap_or_else(|| panic!("{key}"))
    };
    // Make my own from it: the starter's terms come along.
    let coil = ew_viewmodel::ew_api::output::starter_piece_symbol("ew.fn.coil").expect("the starter coil");
    done(&mut s, "parts.open", json!({"symbol": coil}));
    let starter = row(&s, "licence").value;
    assert_ne!(
        starter,
        RowValue::Text(Some(String::new())),
        "the starter has its terms"
    );
    done(&mut s, "parts.own", json!({}));
    assert_eq!(row(&s, "licence").value, starter, "kept by Make my own from it");
    assert!(row(&s, "version").locked.is_some(), "Save gives the version");
    for (field, value) in [("symbol.licence", "CC0-1.0"), ("symbol.source", "my own drawing")] {
        done(&mut s, "parts.field", json!({"field": field, "value": value}));
    }
    done(
        &mut s,
        "symbol.draw",
        json!({"tool": "anchor", "x": 0, "y": 0, "centre": true}),
    );
    assert!(matches!(
        s.symbol_editor().unwrap().draft.symbol.anchor,
        ew_viewmodel::ew_api::symbols::schema::AnchorPolicy::GraphicCentre
    ));
    done(&mut s, "parts.save", json!({}));
    let address = s.settings().symbols_recent.first().cloned().expect("saved");
    done(&mut s, "parts.back", json!({"discard": true}));
    done(&mut s, "parts.open", json!({"symbol": address}));
    assert_eq!(row(&s, "licence").value, RowValue::Text(Some("CC0-1.0".into())));
    assert_eq!(
        row(&s, "source").value,
        RowValue::Text(Some("my own drawing".into()))
    );
}

/// A pin's function pin is chosen in its Properties (Function pin, under More; it was Map to pin): the two pins of a
/// contact swap, Undo takes it back, and a pin the function has not is refused in words, nothing changed.
#[test]
fn a_pin_s_function_pin_is_chosen_in_its_properties() {
    let tmp = Tmp::new("symbol-pin-map");
    let mut s = project(&tmp);
    done(&mut s, "parts.open", json!({}));
    done(&mut s, "parts.new_symbol", json!({}));
    draw_contact(&mut s);
    let fn_of = |s: &ShellModel, i: usize| {
        s.symbol_editor()
            .unwrap()
            .draft
            .symbol
            .cps
            .iter()
            .as_slice()
            .get(i)
            .unwrap()
            .fn_cp
    };
    let (a, b) = (fn_of(&s, 0), fn_of(&s, 1));
    assert_ne!(a, b, "each pin stands for one of the contact's");
    done(&mut s, "symbol.select", json!({"items": ["cp:0"]}));
    done(
        &mut s,
        "symbol.prop",
        json!({"key": "pin", "value": b.to_string()}),
    );
    assert_eq!((fn_of(&s, 0), fn_of(&s, 1)), (b, a), "swapped");
    done(&mut s, "symbol.undo", json!({}));
    assert_eq!((fn_of(&s, 0), fn_of(&s, 1)), (a, b), "Undo takes it back");
    done(&mut s, "symbol.select", json!({"items": ["cp:0"]}));
    let refused = crate::common::failed(&mut s, "symbol.prop", json!({"key": "pin", "value": "65000"}));
    assert!(!refused.is_empty());
    assert_eq!((fn_of(&s, 0), fn_of(&s, 1)), (a, b), "nothing changed");
}

/// A symbol older than the version his library holds is refused in words, in English and in Dutch: Save would replace
/// the newer version.
#[test]
fn an_older_version_of_his_symbol_is_refused_in_both_languages() {
    let tmp = Tmp::new("symbol-older");
    let mut s = project(&tmp);
    done(&mut s, "parts.open", json!({}));
    done(&mut s, "parts.new_symbol", json!({}));
    done(
        &mut s,
        "parts.field",
        json!({"field": "symbol.name", "value": "Older"}),
    );
    draw_contact(&mut s);
    done(&mut s, "parts.save", json!({}));
    let file = tmp.0.join("older.symbol.json");
    std::fs::write(
        &file,
        serde_json::to_vec(&s.symbol_editor().unwrap().draft).unwrap(),
    )
    .unwrap();
    done(
        &mut s,
        "symbol.draw",
        json!({"tool": "rectangle", "x": -4, "y": 4, "x2": 4, "y2": 8}),
    );
    done(&mut s, "parts.save", json!({}));
    for (locale, words) in [("en", "newer version"), ("nl", "nieuwere versie")] {
        assert!(ew_viewmodel::strings::set_locale(locale));
        done(&mut s, "parts.import", json!({"path": file, "discard": true}));
        let message = crate::common::failed(&mut s, "parts.save", json!({}));
        assert!(message.contains(words), "{locale}: {message}");
    }
}

/// Open in Parts on a symbol the page shows opens it as his library holds it now, not as the project embedded it
/// earlier: a later version saved there is the one drawn, his to change. A test copy, which no library holds, opens as
/// the project's copy and says so.
#[test]
fn open_in_parts_opens_the_library_s_current_version_of_a_placed_symbol() {
    let tmp = Tmp::new("open-current-version");
    let mut s = project(&tmp);
    done(&mut s, "parts.new_symbol", json!({}));
    done(
        &mut s,
        "parts.field",
        json!({"field": "symbol.name", "value": "Flow switch"}),
    );
    draw_contact(&mut s);
    // Save and place on 101: the page embeds this version.
    done(&mut s, "parts.save", json!({}));
    click(&mut s, (10, 10));
    let copy = tables(&s).reps[0].symbol;
    let address = s
        .settings()
        .symbols_recent
        .first()
        .cloned()
        .expect("the saved symbol");
    // A later version in his library; the page keeps the one it took.
    done(&mut s, "parts.open", json!({"symbol": address}));
    done(
        &mut s,
        "symbol.draw",
        json!({"tool": "line", "x": 2, "y": 2, "x2": 4, "y2": 2}),
    );
    done(&mut s, "parts.save", json!({}));
    let current = s.symbol_editor().expect("the drawing").draft.clone();
    // The picker's Open in Parts names the page's symbol by its copy.
    done(&mut s, "parts.open", json!({"symbol": format!("id:{copy}")}));
    let editor = s.symbol_editor().expect("the drawing");
    assert_eq!(
        editor.draft.symbol.graphics, current.symbol.graphics,
        "the library's version, with its later line"
    );
    assert!(editor.locked.is_none(), "his own, to change");
    // A test copy is the project's alone.
    done(&mut s, "symbol.scratch", json!({}));
    let test_copy = tables(&s)
        .reps
        .iter()
        .map(|r| r.symbol)
        .find(|c| *c != copy)
        .expect("the test copy");
    done(&mut s, "parts.open", json!({"symbol": format!("id:{test_copy}")}));
    assert_eq!(
        s.symbol_editor()
            .expect("the drawing")
            .locked
            .as_ref()
            .map(ew_viewmodel::strings::render)
            .as_deref(),
        Some(ew_viewmodel::strings::text(ew_viewmodel::key!(
            "parts-symbol-lock-project"
        ))),
    );
}

/// The Version row reads the version a symbol has in its library: his symbol saved twice reads 1.0.1 when opened
/// again (with its Licence and Source), and a symbol not saved yet reads the version Save gives it.
#[test]
fn the_version_row_reads_the_library_s_version() {
    use ew_viewmodel::shell::symbol_document::RowValue;
    let tmp = Tmp::new("symbol-version-row");
    let mut s = project(&tmp);
    let row = |s: &ShellModel, key: &str| {
        let editor = s.symbol_editor().expect("the drawing");
        let mut rows = editor.symbol_rows().into_iter().chain(editor.terms_rows());
        rows.find(|r| r.key == key).map(|r| r.value)
    };
    done(&mut s, "parts.open", json!({}));
    done(&mut s, "parts.new_symbol", json!({}));
    assert_eq!(
        row(&s, "version"),
        Some(RowValue::Text(Some("1.0.0".into()))),
        "what Save gives a new one"
    );
    done(
        &mut s,
        "parts.field",
        json!({"field": "symbol.name", "value": "Versioned"}),
    );
    done(
        &mut s,
        "parts.field",
        json!({"field": "symbol.licence", "value": "CC0-1.0"}),
    );
    draw_contact(&mut s);
    done(&mut s, "parts.save", json!({}));
    done(
        &mut s,
        "symbol.draw",
        json!({"tool": "rectangle", "x": -4, "y": 4, "x2": 4, "y2": 8}),
    );
    done(&mut s, "parts.save", json!({}));
    let address = s.settings().symbols_recent.first().cloned().expect("saved");
    done(&mut s, "parts.back", json!({"discard": true}));
    done(&mut s, "parts.open", json!({"symbol": address}));
    assert_eq!(
        row(&s, "version"),
        Some(RowValue::Text(Some("1.0.1".into()))),
        "its library's version"
    );
    assert_eq!(row(&s, "licence"), Some(RowValue::Text(Some("CC0-1.0".into()))));
}

/// Back without it on a drawing opened from a page returns to that page as it was (its tool, its selection), and a
/// part open in Parts with its typing waits aside, kept: never dropped, never shown in place of the page.
#[test]
fn back_without_it_returns_to_the_page_and_keeps_the_part_aside() {
    let tmp = Tmp::new("drawing-back-to-page");
    let mut s = project(&tmp);
    done(&mut s, "parts.new", json!({"start": "device"}));
    done(
        &mut s,
        "parts.field",
        json!({"field": "part_number", "value": "HALF-TYPED"}),
    );
    done(&mut s, "parts.new_symbol", json!({}));
    done(
        &mut s,
        "parts.field",
        json!({"field": "symbol.name", "value": "Tested"}),
    );
    draw_contact(&mut s);
    done(&mut s, "symbol.scratch", json!({}));
    let page = |s: &ShellModel| {
        (
            s.current_folio().map(str::to_owned),
            format!("{:?}", s.selection()),
            s.tool().name().to_owned(),
        )
    };
    let before = page(&s);
    done(&mut s, "parts.new_symbol", json!({"discard": true}));
    assert!(s.symbol_editor().is_some(), "the page's drawing");
    done(&mut s, "parts.back", json!({}));
    assert!(s.symbol_editor().is_none());
    assert!(
        s.parts_place().is_some_and(|p| p.aside),
        "Parts waits aside, the page shows"
    );
    assert_eq!(page(&s), before, "the page as it was");
    done(&mut s, "parts.open", json!({}));
    let open = s
        .parts_place()
        .and_then(|p| p.sheet.as_ref())
        .expect("the part is kept");
    assert!(open.changed, "with its typing");
    assert_eq!(open.title(), "HALF-TYPED");
}

/// The open sheet's part "On a bus page": its bus symbol, his own or the program's.
fn on_a_bus_page(s: &ShellModel) -> ew_viewmodel::ew_api::output::PartBusSymbol {
    let open = s.parts_place().and_then(|p| p.sheet.as_ref()).expect("the part");
    s.part_bus_symbol(&open.sheet).expect("network ports")
}

/// A coupler of his own on two buses (X1 on PROFINET with two ports, DP on PROFIBUS): its sheet pictures the program's
/// bus symbol "On a bus page"; Make my own from it… opens that symbol as a drawing of his own, what it is "Bus symbol of
/// CPL-PN-DP", with a socket for each port; a text moved into a socket's way out is refused in words and taken back; Done gives the part the symbol, the
/// part's Save keeps it, and the picture is his. With X1 at three ports the picture says X1 P3 is not drawn; Use the
/// program's symbol again drops his own.
#[test]
fn make_my_own_bus_symbol_and_use_the_program_s_again() {
    let tmp = Tmp::new("own-bus-symbol");
    let mut s = project(&tmp);
    done(&mut s, "parts.new", json!({"start": "box"}));
    for (field, value) in [("manufacturer", "Example"), ("part_number", "CPL-PN-DP")] {
        done(&mut s, "parts.field", json!({"field": field, "value": value}));
    }
    for name in ["L+", "M"] {
        done(&mut s, "part.pin", json!({"add": true, "name": name}));
    }
    done(&mut s, "parts.row", json!({"table": "bus"}));
    done(&mut s, "parts.row", json!({"table": "bus"}));
    for (field, value) in [
        ("bus.0.interface", "X1"),
        ("bus.0.bus", "profinet"),
        ("bus.0.ports", "2"),
        ("bus.1.interface", "DP"),
        ("bus.1.bus", "profibus_dp"),
    ] {
        done(&mut s, "parts.field", json!({"field": field, "value": value}));
    }
    done(&mut s, "parts.save", json!({}));
    assert!(!on_a_bus_page(&s).own, "the program's symbol");
    done(&mut s, "parts.draw", json!({"what": "bus_symbol"}));
    let editor = s.symbol_editor().expect("the drawing");
    assert!(
        editor.strip().is_some_and(|t| t.contains("CPL-PN-DP")),
        "{:?}",
        editor.strip()
    );
    let outline = editor.outline();
    let sockets: Vec<&str> = outline.groups[0].rows.iter().map(|r| r.label.as_str()).collect();
    assert!(
        outline.what.contains("Bus symbol of CPL-PN-DP"),
        "{}",
        outline.what
    );
    assert_eq!(outline.groups[0].label, "Sockets");
    assert_eq!(sockets, ["X1 P1", "X1 P2", "DP"]);
    assert!(outline.todo.is_empty(), "{:?}", outline.todo);
    // The tag moved onto X1 P1's way out, above the header.
    let symbol = &editor.draft.symbol;
    let (tag, p1) = (
        symbol.text_slots[0].pos,
        symbol.cps.iter().next().expect("X1 P1").pos,
    );
    let mm = |nm: i64| nm as f64 / 1e6;
    done(&mut s, "symbol.select", json!({"items": ["slot:0"]}));
    let refused = crate::common::failed(
        &mut s,
        "symbol.move",
        json!({"dx": mm(p1.x.0 - tag.x.0) - 1.0, "dy": mm(p1.y.0 - tag.y.0) + 2.0}),
    );
    assert!(
        refused.contains("inside its outline and must not overlap"),
        "{refused}"
    );
    let editor = s.symbol_editor().expect("the drawing");
    assert_eq!(editor.draft.symbol.text_slots[0].pos, tag, "taken back");
    done(&mut s, "parts.save", json!({}));
    let open = s.parts_place().and_then(|p| p.sheet.as_ref()).expect("the part");
    assert!(open.sheet.bus_symbol.starts_with("library:"), "the part names it");
    done(&mut s, "parts.save", json!({}));
    assert!(on_a_bus_page(&s).own, "his own, after the part's Save");
    done(
        &mut s,
        "parts.field",
        json!({"field": "bus.0.ports", "value": "3"}),
    );
    assert_eq!(on_a_bus_page(&s).missing, ["X1 P3"]);
    done(&mut s, "parts.field", json!({"field": "bus_symbol", "value": ""}));
    assert!(!on_a_bus_page(&s).own, "the program's again");
}

/// A new coil symbol of his own that keeps the function's pin names, New part drawn with it…, saved and
/// placed: the page draws his symbol, not the starter's of the same function.
#[test]
fn a_new_part_drawn_with_a_symbol_is_placed_with_that_symbol() {
    let tmp = Tmp::new("journey-drawn-with");
    let mut s = project(&tmp);
    let key = own_symbol(&mut s, "Coil, own", "ew.fn.coil");
    let address = s.settings().symbols_recent.first().cloned().expect("saved");
    done(&mut s, "parts.new", json!({"symbol": address}));
    for (field, value) in [("manufacturer", "Example"), ("part_number", "RLY-OWN")] {
        done(&mut s, "parts.field", json!({"field": field, "value": value}));
    }
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "parts.back", json!({}));
    done(&mut s, "tool.place", json!({}));
    done(&mut s, "place.pick", json!({"part": "RLY-OWN"}));
    click(&mut s, (10, 10));
    assert_eq!(placed(&s), [key]);
}

/// A point placed without a designation, as a click with an empty field places one, is numbered after the highest pin,
/// as a part's next pin is, not by its place among the points.
#[test]
fn a_point_without_a_designation_is_numbered_after_the_highest() {
    let tmp = Tmp::new("journey-point-number");
    let mut s = project(&tmp);
    crate::common::new_drawing(&mut s, "Pins");
    done(
        &mut s,
        "parts.field",
        json!({"field": "symbol.what", "value": "box"}),
    );
    for (y, designation) in [(4, "1"), (8, "5"), (12, "")] {
        done(
            &mut s,
            "symbol.cp",
            json!({"x": 0, "y": y, "designation": designation}),
        );
    }
    let editor = s.symbol_editor().expect("the drawing");
    let names: Vec<String> = (editor.draft.function.cps.iter())
        .map(|p| p.designation.to_string())
        .collect();
    assert_eq!(names, ["1", "5", "6"]);
}

/// A symbol of his own, `name`, of function `what` with two pins, drawn in Parts and saved: its key.
fn own_symbol(s: &mut ShellModel, name: &str, what: &str) -> String {
    crate::common::new_drawing(s, name);
    done(s, "parts.field", json!({"field": "symbol.what", "value": what}));
    draw_contact(s);
    let key = s.symbol_editor().unwrap().draft.key.clone();
    done(s, "parts.save", json!({}));
    key
}

/// A contactor of his own whose contact he drew: Add contact of the placed coil's menu draws his contact.
#[test]
fn add_contact_draws_the_contact_he_drew_for_his_contactor() {
    use ew_viewmodel::command_bar::{MenuSpot, canvas_menu};
    let tmp = Tmp::new("journey-add-contact");
    let mut s = project(&tmp);
    own_contactor(&mut s, "MY-CON-8");
    done(&mut s, "parts.draw", json!({"piece": 1, "from": "change"}));
    let contact = s
        .symbol_editor()
        .expect("the contact's drawing")
        .draft
        .key
        .clone();
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "parts.back", json!({}));
    done(&mut s, "tool.place", json!({}));
    done(&mut s, "place.pick", json!({"part": "MY-CON-8"}));
    click(&mut s, (10, 10));
    done(&mut s, "tool.select", json!({}));
    let coil = tables(&s).reps[0].id.to_string();
    crate::common::select_ids(&mut s, &[coil]);
    let menu = canvas_menu(&s, MenuSpot::Object, None);
    let add = menu
        .iter()
        .find(|i| i.label.starts_with("Add contact"))
        .expect("Add contact");
    assert!(add.enabled, "{:?}", add.reason);
    done(&mut s, add.id, add.params.clone());
    click(&mut s, (30, 10));
    assert!(
        placed(&s).contains(&contact),
        "his contact {contact}: {:?}",
        placed(&s)
    );
}

/// Terminal parts `OWN-TRM` and `OWN-PE` of his own, drawn with a terminal symbol `terminal` and a protective-earth
/// terminal symbol `earth` of his own: the symbols' keys.
fn own_terminals(s: &mut ShellModel, terminal: &str, earth: &str) -> [String; 2] {
    [
        (terminal, "ew.fn.terminal", "OWN-TRM"),
        (earth, "ew.fn.terminal-pe", "OWN-PE"),
    ]
    .map(|(name, what, number)| {
        let key = own_symbol(s, name, what);
        let address = s.settings().symbols_recent.first().cloned().expect("saved");
        done(s, "parts.new", json!({"symbol": address}));
        for (field, value) in [("manufacturer", "Example"), ("part_number", number)] {
            done(s, "parts.field", json!({"field": field, "value": value}));
        }
        done(s, "parts.save", json!({}));
        done(s, "parts.back", json!({}));
        key
    })
}

/// Page 102 on the 2.65 mm grid, another than page 101's and the drawings'.
fn other_grid_page(s: &mut ShellModel) {
    let fine =
        json!({"number": 102, "title": "Fine", "kind": "multi_line", "grid": {"num": 7_937_500, "den": 3}});
    done(s, "command.run", json!({"cmd": "page.create", "params": fine}));
}

/// Every record of the project, as it is stored.
fn records(s: &ShellModel) -> Vec<String> {
    let world = s.world_for_tests().expect("a project");
    let lines = ew_commands::rows::model_lines(&world.model).expect("every record has a JSON form");
    lines.into_iter().map(|(_, line)| line).collect()
}

/// Lays the row Terminal… holds at grid point `k`.
fn lay(s: &mut ShellModel, k: (i64, i64)) {
    let at = crate::common::sheet(s, grid_point(s, k));
    crate::common::click(s, at, json!({"alt": true}));
    done(s, "ui.dismiss", json!({}));
}

/// Terminal… lays a starter part's terminals, and those without a part, with the starter's symbols, whatever terminal
/// symbols of his own there are and wherever their names sort; his own is laid where he chooses it as the Kind.
#[test]
fn starter_terminals_keep_the_starter_s_symbols_beside_his_own() {
    const STARTER: [&str; 2] = ["ew.iec.terminal", "ew.iec.terminal-pe"];
    for (language, terminal, earth) in [
        ("en", "Custom terminal", "Earth, own"),
        ("nl", "Eigen klem", "Aarde, eigen"),
    ] {
        let tmp = Tmp::new("journey-starter-terminal");
        let mut s = project_in(Mode::Gui, &tmp);
        done(&mut s, "view.language", json!({"value": language}));
        let [his, _] = own_terminals(&mut s, terminal, earth);
        done(&mut s, "page.goto", json!({"folio": "101"}));
        done(&mut s, "view.zoom_actual", json!({}));
        for (x, row) in [
            (10, json!({"strip": "new", "from": "1", "part": "EW-GEN-TRM-1"})),
            (20, json!({"from": "2", "part": "EW-GEN-TRM-2"})),
            (30, json!({"from": "L1, PE", "part": "EW-GEN-TRM-1"})),
        ] {
            done(&mut s, "tool.place_terminal", row);
            lay(&mut s, (x, 10));
        }
        let mut laid = placed(&s);
        laid.sort();
        assert_eq!(
            laid,
            [STARTER[0], STARTER[0], STARTER[1], STARTER[1]],
            "{language}"
        );
        done(
            &mut s,
            "tool.place_terminal",
            json!({"from": "N, PE1", "part": "none"}),
        );
        lay(&mut s, (10, 20));
        assert!(!placed(&s).contains(&his), "{language}: {:?}", placed(&s));
        // The form proposes the starter's, and his own is a Kind he can choose, with the part proposed.
        done(&mut s, "tool.place_terminal", json!({}));
        let field = |name: &str| {
            let form = crate::common::form(&s);
            form.fields
                .iter()
                .find(|f| f.name == name)
                .expect("the field")
                .clone()
        };
        let kind = field("kind");
        assert_eq!(
            (kind.value.as_str(), field("earth").value.as_str()),
            (STARTER[0], STARTER[1])
        );
        let (chosen, _) = (kind.options.iter())
            .find(|(_, words)| words.starts_with(terminal))
            .expect("his own");
        done(&mut s, "ui.dismiss", json!({}));
        done(
            &mut s,
            "tool.place_terminal",
            json!({"from": "5", "kind": chosen, "part": "EW-GEN-TRM-1"}),
        );
        lay(&mut s, (30, 20));
        assert!(placed(&s).contains(&his), "{language}: {:?}", placed(&s));
        // On a page of another grid than his symbols' too, and no copy of his comes with them.
        other_grid_page(&mut s);
        done(&mut s, "page.goto", json!({"folio": "102"}));
        done(&mut s, "view.zoom_actual", json!({}));
        for (x, row) in [
            (10, json!({"strip": "new", "from": "1", "part": "EW-GEN-TRM-1"})),
            (20, json!({"from": "2", "part": "EW-GEN-TRM-2"})),
            (30, json!({"from": "3, PE", "part": "none"})),
        ] {
            done(&mut s, "tool.place_terminal", row);
            lay(&mut s, (x, 10));
        }
        let mut laid = placed(&s);
        laid.sort();
        let [feed, pe] = STARTER.map(|k| format!("{k}@qet10"));
        assert_eq!(laid, [&*pe, &*pe, &*feed, &*feed], "{language}");
        let copy = |line: &String| line.contains(".grid.");
        assert!(!records(&s).iter().any(copy), "{language}: a copy of his symbol");
    }
}

/// A terminal part with a symbol of his own is laid with that symbol by Terminal…, a protective-earth one alone and as
/// the PE of a row too, on a page of the symbol's grid and, as a copy, on one of another.
#[test]
fn a_terminal_part_is_laid_with_its_own_symbol() {
    let tmp = Tmp::new("journey-own-terminal");
    let mut s = project(&tmp);
    let [trm, pe] = own_terminals(&mut s, "Terminal, own", "Earth, own");
    other_grid_page(&mut s);
    for folio in ["101", "102"] {
        done(&mut s, "page.goto", json!({"folio": folio}));
        done(&mut s, "view.zoom_actual", json!({}));
        done(
            &mut s,
            "tool.place_terminal",
            json!({"strip": "new", "from": "1", "part": "OWN-PE"}),
        );
        lay(&mut s, (10, 10));
        done(
            &mut s,
            "tool.place_terminal",
            json!({"from": "L1, PE", "part": "OWN-TRM"}),
        );
        // Escape leaves nothing of the row in the project, and one Undo takes it away with its symbols.
        let (before, held) = (s.revision(), records(&s));
        done(&mut s, "ui.dismiss", json!({}));
        assert_eq!(s.revision(), before, "{folio}: the floating row left");
        done(
            &mut s,
            "tool.place_terminal",
            json!({"from": "L1, PE", "part": "OWN-TRM"}),
        );
        lay(&mut s, (20, 10));
        done(&mut s, "edit.undo", json!({}));
        assert_eq!(records(&s), held, "{folio}: one step");
        done(&mut s, "edit.redo", json!({}));
        let laid = placed(&s);
        let of = |own: &str| laid.iter().filter(|k| k.starts_with(own)).count();
        assert_eq!((laid.len(), of(&trm), of(&pe)), (3, 1, 2), "{folio}: {laid:?}");
        assert_eq!(
            laid.contains(&trm),
            folio == "101",
            "{folio}: a copy on another grid"
        );
    }
}

/// Switching the window's language after the place catalogue was built refreshes its symbol names, so Terminal…'s Kind
/// reads in the new language at once instead of keeping the old one's cached names.
#[test]
fn switching_language_refreshes_terminal_kind_names() {
    let tmp = Tmp::new("journey-terminal-language-switch");
    let mut s = project_in(Mode::Gui, &tmp);
    done(&mut s, "page.goto", json!({"folio": "101"}));
    let kind_name = |s: &mut ShellModel| -> String {
        done(s, "tool.place_terminal", json!({}));
        let form = crate::common::form(s);
        let name = form
            .fields
            .iter()
            .find(|f| f.name == "kind")
            .and_then(|f| f.options.iter().find(|(v, _)| v == "ew.iec.terminal"))
            .map(|(_, label)| label.clone())
            .expect("the starter terminal kind");
        done(s, "ui.dismiss", json!({}));
        name
    };
    assert_eq!(kind_name(&mut s), "Terminal");
    done(&mut s, "view.language", json!({"value": "nl"}));
    assert_eq!(kind_name(&mut s), "Klem");
    done(&mut s, "view.language", json!({"value": "en"}));
    assert_eq!(kind_name(&mut s), "Terminal");
}
