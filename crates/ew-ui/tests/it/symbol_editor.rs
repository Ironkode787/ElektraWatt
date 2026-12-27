// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The symbol editor's screen through the window: what a person learned on a page works on its drawing (a
//! selection rectangle, the arrow keys whatever was clicked last, Select all, Delete, the clipboard), its panels show
//! the same selection, and a part's device box is laid out with the pointer.

use crate::support::{self, dispatch, settle};

use egui::{Modifiers, PointerButton, Role};
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use ew_ui::visual::{Driver, Input, parse_chord};
use ew_viewmodel::shell::Outcome;
use serde_json::{Value, json};
use support::Tmp;

fn click(at: (i64, i64)) -> Input {
    Input::Click {
        at,
        button: PointerButton::Primary,
        mods: Modifiers::NONE,
    }
}

fn drag(from: (i64, i64), to: (i64, i64)) -> Input {
    Input::Drag {
        from,
        to,
        button: PointerButton::Primary,
        mods: Modifiers::NONE,
    }
}

fn key(chord: &str) -> Input {
    let (key, mods) = parse_chord(chord).unwrap();
    Input::Key { key, mods, repeat: 1 }
}

fn done(d: &mut Driver, action: &str, params: Value) {
    assert_eq!(d.shell_mut().dispatch(action, &params), Outcome::Done, "{action}");
}

fn selection(d: &mut Driver) -> Vec<String> {
    d.shell_mut()
        .symbol_editor()
        .unwrap()
        .selection
        .iter()
        .map(|i| i.word())
        .collect()
}

fn graphics(d: &mut Driver) -> Value {
    serde_json::to_value(&d.shell_mut().symbol_editor().unwrap().draft.symbol.graphics).unwrap()
}

/// Parts on a new drawing named `name`.
fn drawing(tmp: &Tmp, name: &str) -> Driver {
    let mut d = Driver::in_folder(tmp.config(), None, tmp.0.clone()).unwrap();
    d.enable_accesskit();
    done(&mut d, "parts.open", json!({}));
    done(&mut d, "parts.new_symbol", json!({}));
    done(
        &mut d,
        "parts.field",
        json!({"field": "symbol.name", "value": name}),
    );
    d.settle();
    d
}

/// The drawing with two small squares, a filled one around the origin (taken by its face) and one right of it that
/// is not filled (taken by its line), nothing selected, and nothing else: the texts its kind brings are deleted. The
/// drawing's centre is the symbol's origin (a new drawing is fitted around it).
fn two_squares(tmp: &Tmp) -> (Driver, (i64, i64)) {
    let mut d = drawing(tmp, "Window");
    done(&mut d, "symbol.select", json!({"items": "all"}));
    done(&mut d, "symbol.delete", json!({}));
    done(
        &mut d,
        "symbol.draw",
        json!({"tool": "rectangle", "x": -2, "y": -2, "x2": 2, "y2": 2}),
    );
    done(&mut d, "symbol.select", json!({"items": ["graphic:0"]}));
    done(&mut d, "symbol.prop", json!({"key": "fill", "value": true}));
    done(
        &mut d,
        "symbol.draw",
        json!({"tool": "rectangle", "x": 6, "y": -2, "x2": 10, "y2": 2}),
    );
    done(&mut d, "symbol.select", json!({"items": []}));
    d.settle();
    let centre = d.find("Drawing of Window").expect("the drawing");
    (d, centre)
}

/// The owner's first fault: a rectangle dragged over empty paper selects the things inside it; dragged to the left it
/// takes what it touches; a click on empty paper clears the selection.
#[test]
fn a_rectangle_dragged_over_empty_paper_selects_what_lies_inside_it() {
    let tmp = Tmp::new();
    let (mut d, (cx, cy)) = two_squares(&tmp);
    // To the right, around both squares (the view shows at most 24 points per millimetre).
    d.input(&drag((cx - 150, cy - 150), (cx + 300, cy + 150)));
    assert_eq!(selection(&mut d), ["graphic:0", "graphic:1"]);
    // The panels show the same selection.
    assert!(
        d.find("Width (mm) of 2 objects selected").is_some(),
        "{:?}",
        d.labels()
    );
    d.input(&click((cx - 150, cy - 150)));
    assert!(selection(&mut d).is_empty(), "a click on empty paper clears");
    // To the left, from between the squares into the first: the band takes what it touches.
    d.input(&drag((cx + 47, cy - 150), (cx, cy)));
    assert_eq!(selection(&mut d), ["graphic:0"]);
    d.shell_mut().shutdown();
}

/// The owner's second fault: the arrow keys move the selection by the grid step whatever was clicked last (a row of
/// the outline, a list of Properties), as do Select all, Duplicate and Delete; Escape clears the selection.
#[test]
fn the_arrow_keys_move_the_selection_whatever_was_clicked_last() {
    let tmp = Tmp::new();
    let (mut d, (cx, cy)) = two_squares(&tmp);
    d.input(&click((cx, cy)));
    assert_eq!(selection(&mut d), ["graphic:0"]);
    d.input(&key("Right"));
    assert_eq!(
        graphics(&mut d)[0]["rect"]["rect"][0],
        json!([-1_500_000, -2_000_000])
    );
    // A row of the outline selects the other square; the arrows move it, never the list's cursor.
    let row = d.find("Rectangle 2").expect("the outline's row");
    d.input(&click(row));
    assert_eq!(selection(&mut d), ["graphic:1"]);
    d.input(&key("Down"));
    assert_eq!(
        graphics(&mut d)[1]["rect"]["rect"][0],
        json!([6_000_000, -1_500_000])
    );
    // After a list of Properties was used (Fill shape), the keys still act on the drawing.
    let fill = d.find("Fill shape of Rectangle 2").expect("the row's check box");
    d.input(&click(fill));
    assert_eq!(graphics(&mut d)[1]["rect"]["fill"], json!("by_layer"));
    d.input(&key("Left"));
    assert_eq!(
        graphics(&mut d)[1]["rect"]["rect"][0],
        json!([5_500_000, -1_500_000])
    );
    d.input(&key("ctrl+a"));
    assert_eq!(selection(&mut d).len(), 2);
    d.input(&key("ctrl+d"));
    assert_eq!(graphics(&mut d).as_array().unwrap().len(), 4);
    d.input(&key("Delete"));
    assert_eq!(graphics(&mut d).as_array().unwrap().len(), 2);
    d.input(&key("ctrl+z"));
    assert_eq!(
        graphics(&mut d).as_array().unwrap().len(),
        4,
        "Ctrl+Z is the editor's undo"
    );
    d.input(&click((cx, cy)));
    d.input(&key("Escape"));
    assert!(selection(&mut d).is_empty());
    d.shell_mut().shutdown();
}

/// A drag on a thing moves the selection by the grid step, and a selected shape's handle drags its corner.
#[test]
fn a_drag_moves_the_selection_and_a_handle_reshapes_a_shape() {
    let tmp = Tmp::new();
    let (mut d, (cx, cy)) = two_squares(&tmp);
    let before = graphics(&mut d)[0]["rect"]["rect"].clone();
    d.input(&drag((cx, cy), (cx + 60, cy)));
    assert_eq!(selection(&mut d), ["graphic:0"], "the dragged thing is selected");
    let after = graphics(&mut d)[0]["rect"]["rect"].clone();
    let moved = after[0][0].as_i64().unwrap() - before[0][0].as_i64().unwrap();
    assert!(
        moved > 0 && moved % 500_000 == 0,
        "moved right on the drawing grid: {moved}"
    );
    assert_eq!(after[0][1], before[0][1]);
    assert_eq!(
        after[1][0].as_i64().unwrap() - before[1][0].as_i64().unwrap(),
        moved,
        "the whole shape moved"
    );
    d.shell_mut().shutdown();
}

/// A shape that is not filled is taken by its line, as on a page: a drag that starts inside it is a selection rectangle
/// and leaves it where it is, and a rectangle dragged to the left takes it where it touches its line.
#[test]
fn a_drag_inside_a_shape_that_is_not_filled_is_a_selection_rectangle() {
    let tmp = Tmp::new();
    let (mut d, (cx, cy)) = two_squares(&tmp);
    done(&mut d, "symbol.select", json!({"items": ["graphic:0"]}));
    done(&mut d, "symbol.prop", json!({"key": "fill", "value": false}));
    done(&mut d, "symbol.select", json!({"items": []}));
    let before = graphics(&mut d);
    d.input(&click((cx, cy)));
    assert!(selection(&mut d).is_empty(), "a click inside takes nothing");
    // From inside the square down and to the left, over its bottom line.
    d.input(&drag((cx, cy), (cx - 10, cy + 150)));
    assert_eq!(graphics(&mut d), before, "the square stays where it is");
    assert_eq!(selection(&mut d), ["graphic:0"], "the band touched its line");
    d.shell_mut().shutdown();
}

/// Ctrl+C and Ctrl+V through the window copy and paste what is selected, after a row of the outline was clicked
/// too: a shape, a text and a connection point; in a device box, a pin.
#[test]
fn ctrl_c_and_ctrl_v_copy_and_paste_shapes_texts_points_and_pins() {
    let tmp = Tmp::new();
    let (mut d, _) = two_squares(&tmp);
    let count = |d: &mut Driver| {
        let e = d.shell_mut().symbol_editor().unwrap();
        (e.draft.symbol.graphics.len(), e.draft.symbol.cps.len())
    };
    d.input(&Input::Wait { ms: 100 });
    d.input(&click(d.find("Rectangle 2").expect("the outline's row")));
    d.input(&key("ctrl+c"));
    d.input(&key("ctrl+v"));
    assert_eq!(count(&mut d), (3, 0));
    assert_eq!(selection(&mut d), ["graphic:2"], "the pasted square is selected");
    done(
        &mut d,
        "symbol.cp",
        json!({"x": 0, "y": -4, "designation": "1", "direction": "up"}),
    );
    done(
        &mut d,
        "symbol.draw",
        json!({"tool": "text", "x": 0, "y": 4, "text": "P"}),
    );
    done(&mut d, "symbol.select", json!({"items": ["cp:0", "graphic:3"]}));
    d.input(&key("ctrl+c"));
    d.input(&key("ctrl+v"));
    assert_eq!(count(&mut d), (5, 2), "the text and the point pasted");
    d.shell_mut().shutdown();

    let tmp = Tmp::new();
    let mut d = box_with_three_pins(&tmp);
    done(&mut d, "part.box_select", json!({"pins": [0]}));
    let first = box_now(&mut d).1[0].clone();
    d.input(&key("ctrl+c"));
    d.input(&key("ctrl+v"));
    let pins = box_now(&mut d).1;
    assert_eq!(pins.len(), 4);
    assert!(
        pins.iter().filter(|p| p.0 == first.0 && p.1 == first.1).count() == 2,
        "a pin of the same name on the same edge: {pins:?}"
    );
    d.shell_mut().shutdown();
}

/// New symbol in Parts opens the drawing at once, no question first, with its tools, its short sheet and its outline.
#[test]
fn new_symbol_in_parts_opens_the_drawing_at_once() {
    let tmp = Tmp::new();
    let mut d = Driver::in_folder(tmp.config(), None, tmp.0.clone()).unwrap();
    d.enable_accesskit();
    done(&mut d, "parts.open", json!({}));
    d.settle();
    assert!(d.find("Line").is_none(), "no tools before a drawing is open");
    d.input(&click(d.find("New symbol").expect("New symbol in Parts")));
    d.settle();
    assert!(d.shell_mut().symbol_editor().is_some());
    for name in ["Line", "Pin", "What it is of New symbol"] {
        assert!(d.find(name).is_some(), "{name}: {:?}", d.labels());
    }
    // Its version and terms wait in a group of their own under its things, closed until opened.
    assert!(d.find("Licence of New symbol").is_none(), "{:?}", d.labels());
    d.input(&click(d.find("Version and licence").expect("the terms' group")));
    d.settle();
    for name in [
        "Version of New symbol",
        "Licence of New symbol",
        "Source of New symbol",
    ] {
        assert!(d.find(name).is_some(), "{name}: {:?}", d.labels());
    }
    d.shell_mut().shutdown();
}

/// The banner above the drawing says why the last action did nothing as a sentence of its own: a reader's refusal is a
/// part of a message (it reads lowercase after the action's name elsewhere), so the banner never starts with it; it
/// stands after the file it refuses.
#[test]
fn the_banner_over_the_drawing_never_starts_with_a_lowercase_refusal() {
    let tmp = Tmp::new();
    let mut d = Driver::in_folder(tmp.config(), None, tmp.0.clone()).unwrap();
    d.enable_accesskit();
    done(&mut d, "parts.open", json!({}));
    done(&mut d, "parts.new_symbol", json!({}));
    let mut draft = serde_json::to_value(&d.shell_mut().symbol_editor().unwrap().draft).unwrap();
    draft["symbol"]["arrangements"] = json!([{"name": "tag", "slots": [0, 0]}]);
    let file = tmp.0.join("twice.json");
    std::fs::write(&file, serde_json::to_vec(&draft).unwrap()).unwrap();
    let outcome = d
        .shell_mut()
        .dispatch("parts.import", &json!({"path": file.to_string_lossy()}));
    assert!(matches!(outcome, Outcome::Failed { .. }), "{outcome:?}");
    d.settle();
    let texts = d.texts();
    assert!(
        texts.iter().any(|l| l.starts_with(
            "twice.json cannot be read as a symbol: slot 0 appears twice in text arrangement “tag”"
        )),
        "{texts:?}"
    );
    assert!(
        !texts.iter().any(|l| l.starts_with("text arrangement")),
        "{texts:?}"
    );
    d.shell_mut().shutdown();
}

/// The tools draw as on a page: Line by two clicks, Rectangle by a drag, Text typed where it was clicked and made by
/// Enter, a connection point on the connection grid with the next number; Escape returns to Select. What was drawn
/// last is selected, so its rows show.
#[test]
fn the_tools_draw_with_the_pointer_and_escape_returns_to_select() {
    let tmp = Tmp::new();
    let mut d = drawing(&tmp, "Tools");
    let (cx, cy) = d.find("Drawing of Tools").expect("the drawing");
    d.input(&click(d.find("Line").unwrap()));
    d.input(&click((cx - 100, cy - 100)));
    d.input(&click((cx + 100, cy - 100)));
    d.input(&click(d.find("Rectangle").unwrap()));
    d.input(&drag((cx - 100, cy - 60), (cx + 100, cy + 60)));
    assert_eq!(selection(&mut d), ["graphic:1"], "the rectangle just drawn");
    assert!(d.find("Width (mm) of Rectangle 2").is_some(), "{:?}", d.labels());
    d.input(&click(d.find("Text").unwrap()));
    d.input(&click((cx, cy)));
    d.input(&Input::Type {
        text: "K1".to_owned(),
    });
    d.input(&key("Enter"));
    d.input(&click(d.find("Pin").unwrap()));
    d.input(&click((cx - 100, cy + 100)));
    d.input(&click((cx + 100, cy + 100)));
    let g = graphics(&mut d);
    assert!(g[0]["line"].is_object() && g[1]["rect"].is_object(), "{g}");
    assert_eq!(g[2]["text"]["text"]["en"], json!("K1"));
    {
        let draft = &d.shell_mut().symbol_editor().unwrap().draft;
        let names: Vec<String> = draft
            .function
            .cps
            .iter()
            .map(|p| p.designation.to_string())
            .collect();
        assert_eq!(names, ["13", "14"], "a first symbol draws the contact's pins");
        assert!(
            draft
                .symbol
                .cps
                .iter()
                .all(|c| c.pos.x.0 % 4_000_000 == 0 && c.pos.y.0 % 4_000_000 == 0),
            "on the connection grid"
        );
    }
    assert_eq!(
        d.shell_mut().symbol_editor().unwrap().tool,
        "cp",
        "the tool stays for the next point"
    );
    d.input(&key("Escape"));
    assert_eq!(d.shell_mut().symbol_editor().unwrap().tool, "select");
    d.shell_mut().shutdown();
}

/// A new drawing opened while the Pin tool is still chosen proposes a number, as choosing the tool does; its field was
/// empty.
#[test]
fn the_pin_tool_proposes_a_number_on_a_new_drawing() {
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "101");
    dispatch(&mut h, "parts.open", json!({}));
    dispatch(&mut h, "parts.new_symbol", json!({}));
    settle(&mut h);
    dispatch(&mut h, "symbol.tool", json!({"tool": "cp"}));
    for drawing in ["the tool chosen", "a new drawing"] {
        settle(&mut h);
        let field = h.get_by_role_and_label(Role::TextInput, "Designation");
        assert_eq!(field.accesskit_node().value().as_deref(), Some("13"), "{drawing}");
        dispatch(&mut h, "parts.new_symbol", json!({"discard": true}));
    }
    h.state_mut().shell_mut().shutdown();
}

/// After a point the Pin tool proposes what the pins drawn give, never a number a pin has: a 3 typed among 1, 2 and 5 is
/// followed by 6, then 7; a contact begun with a typed 1 goes on with 2 and 3, and one begun with 12 leaves out the 14
/// its function still has.
#[test]
fn the_pin_tool_proposes_no_number_a_pin_has() {
    pins_after("box", &["1", "2", "5"], "3", &["1", "2", "5", "3", "6", "7"]);
    pins_after("ew.fn.contact-no", &[], "1", &["1", "2", "3"]);
    pins_after("ew.fn.contact-no", &[], "12", &["12", "13", "15"]);
}

/// Draws a symbol that is a `what` with the pins `first`, types `typed` at the Pin tool, clicks three points and reads
/// the numbers drawn.
fn pins_after(what: &str, first: &[&str], typed: &str, drawn: &[&str]) {
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "101");
    dispatch(&mut h, "parts.open", json!({}));
    dispatch(&mut h, "parts.new_symbol", json!({}));
    dispatch(
        &mut h,
        "parts.field",
        json!({"field": "symbol.what", "value": what}),
    );
    for (i, number) in first.iter().enumerate() {
        let pin = json!({"x": 0, "y": 4 * (i + 1), "designation": number, "direction": "left"});
        dispatch(&mut h, "symbol.cp", pin);
    }
    dispatch(&mut h, "symbol.tool", json!({"tool": "cp"}));
    settle(&mut h);
    h.get_by_role_and_label(Role::TextInput, "Designation").click();
    settle(&mut h);
    h.key_press_modifiers(Modifiers::COMMAND, egui::Key::A);
    h.event(egui::Event::Text(typed.to_owned()));
    settle(&mut h);
    let canvas = h.get_by_label_contains("Drawing of").rect().center();
    for x in [-150.0, 80.0, 150.0] {
        let at = canvas + egui::vec2(x, -80.0);
        h.event(egui::Event::PointerMoved(at));
        for pressed in [true, false] {
            h.event(egui::Event::PointerButton {
                pos: at,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            });
        }
        settle(&mut h);
    }
    let editor = h.state_mut().shell_mut().symbol_editor().unwrap();
    let pins = &editor.draft.function.cps;
    let numbers: Vec<&str> = (editor.draft.symbol.cps.iter())
        .filter_map(|c| pins.iter().find(|p| p.idx == c.fn_cp))
        .map(|p| p.designation.as_str())
        .collect();
    assert_eq!(numbers, drawn, "{what}");
    h.state_mut().shell_mut().shutdown();
}

fn right_click(at: (i64, i64)) -> Input {
    Input::Click {
        at,
        button: PointerButton::Secondary,
        mods: Modifiers::NONE,
    }
}

/// How many nodes of the screen carry the label `name`.
fn labelled(d: &Driver, name: &str) -> usize {
    d.labels().iter().filter(|(label, _)| label == name).count()
}

/// A right-click on the drawing opens its context menu, as on a page's canvas: the thing under it is selected first and
/// the menu offers the drawing's tools, Cut, Copy, Duplicate, Paste, Delete, Select all and Fit drawing; Paste is greyed
/// with its reason until something was copied, then pastes; over empty paper the selection goes and what acts on a
/// selection is not offered; Shift+F10 opens it at the selection; with a tool other than Select a right-click is Escape.
#[test]
fn a_right_click_on_the_drawing_opens_its_menu() {
    let tmp = Tmp::new();
    let (mut d, (cx, cy)) = two_squares(&tmp);
    // The rows carry their keys in their names.
    let (cut, copy, paste) = ("Cut Ctrl+X", "Copy Ctrl+C", "Paste Ctrl+V");
    assert!(d.find(cut).is_none(), "no menu yet");
    d.input(&right_click((cx, cy)));
    d.settle();
    assert_eq!(selection(&mut d), ["graphic:0"], "the square under the click");
    for name in [
        "Draw",
        cut,
        copy,
        "Duplicate Ctrl+D",
        paste,
        "Delete Del",
        "Select all Ctrl+A",
    ] {
        assert!(d.find(name).is_some(), "{name}: {:?}", d.labels());
    }
    assert_eq!(
        labelled(&d, "Fit drawing"),
        2,
        "the corner's button and the menu's row"
    );
    let nothing = "Nothing has been copied yet.";
    let says = |d: &Driver| d.texts().iter().any(|t| t.starts_with(nothing));
    assert!(says(&d), "Paste says why it is greyed: {:?}", d.texts());
    // The tools are in the Draw submenu.
    assert!(d.find("Polygon").is_none(), "{:?}", d.labels());
    d.input(&click(d.find("Draw").unwrap()));
    d.settle();
    assert!(d.find("Polygon").is_some(), "{:?}", d.labels());
    // A click on a row closes the menu; Copy fills the clipboard.
    d.input(&click(d.find(copy).unwrap()));
    d.settle();
    assert!(d.find(cut).is_none(), "a click on a row closes the menu");
    // Empty paper clears the selection and offers no Cut, but Paste, which now works.
    d.input(&right_click((cx - 150, cy - 150)));
    d.settle();
    assert!(selection(&mut d).is_empty(), "empty paper clears the selection");
    assert!(
        d.find(cut).is_none() && d.find("Delete Del").is_none(),
        "{:?}",
        d.labels()
    );
    assert!(
        d.find("Select all Ctrl+A").is_some() && !says(&d),
        "{:?}",
        d.labels()
    );
    d.input(&click(d.find(paste).unwrap()));
    d.settle();
    assert_eq!(
        graphics(&mut d).as_array().map(Vec::len),
        Some(3),
        "the copy is pasted"
    );
    // Shift+F10 opens the menu at the selection (the pasted square), Escape closes it.
    assert_eq!(selection(&mut d), ["graphic:2"]);
    d.input(&key("Shift+F10"));
    d.settle();
    assert!(d.find(cut).is_some(), "the menu key: {:?}", d.labels());
    d.input(&key("Escape"));
    d.settle();
    assert!(d.find(cut).is_none(), "Escape closes it");
    // A tool other than Select: a right-click is Escape and opens no menu.
    done(&mut d, "symbol.tool", json!({"tool": "rectangle"}));
    d.input(&right_click((cx, cy)));
    d.settle();
    assert_eq!(d.shell_mut().symbol_editor().unwrap().tool, "select");
    assert!(d.find(cut).is_none(), "{:?}", d.labels());
    d.shell_mut().shutdown();
}

/// A text typed on the drawing is made when a click elsewhere leaves its field, as by Enter; the click dropped it. Escape
/// makes none.
#[test]
fn a_text_typed_on_the_drawing_is_made_when_its_field_is_left() {
    let tmp = Tmp::new();
    let (mut d, (cx, cy)) = two_squares(&tmp);
    let count = |d: &mut Driver| graphics(d).as_array().map_or(0, Vec::len);
    let before = count(&mut d);
    for (keep, made) in [(false, before), (true, before + 1)] {
        done(&mut d, "symbol.tool", json!({"tool": "text"}));
        d.input(&click((cx - 60, cy + 120)));
        d.settle();
        d.input(&Input::Type { text: "START".into() });
        d.settle();
        d.input(&if keep {
            click((cx - 60, cy - 160))
        } else {
            key("Escape")
        });
        d.settle();
        assert_eq!(count(&mut d), made, "left by a click: {keep}");
    }
    d.shell_mut().shutdown();
}

/// A row of Properties commits on Enter as one undo step, a name typed on the short sheet and not left is saved by a
/// click on Save, and Back leaves the drawing.
#[test]
fn a_row_commits_once_and_save_takes_what_was_typed() {
    let tmp = Tmp::new();
    let (mut d, _) = two_squares(&tmp);
    done(&mut d, "symbol.cp", json!({"x": 0, "y": 4, "designation": "1"}));
    done(&mut d, "symbol.select", json!({"items": ["graphic:0"]}));
    d.input(&Input::Wait { ms: 50 });
    let x = d
        .find("x (mm) of Rectangle 1")
        .unwrap_or_else(|| panic!("{:?}", d.labels()));
    d.input(&click(x));
    d.input(&key("ctrl+a"));
    d.input(&Input::Type {
        text: "12".to_owned(),
    });
    d.input(&key("Enter"));
    assert_eq!(
        graphics(&mut d)[0]["rect"]["rect"][0],
        json!([12_000_000, -2_000_000])
    );
    d.input(&key("ctrl+z"));
    assert_eq!(
        graphics(&mut d)[0]["rect"]["rect"][0],
        json!([-2_000_000, -2_000_000]),
        "one step"
    );
    // The symbol's own rows on its short sheet; the name is typed, then Save is clicked without leaving the field.
    done(&mut d, "symbol.select", json!({"items": []}));
    d.input(&Input::Wait { ms: 50 });
    d.input(&click(d.find("Name of Window").unwrap()));
    d.input(&key("ctrl+a"));
    d.input(&Input::Type {
        text: "Lamp".to_owned(),
    });
    let save = d.labels().into_iter().rfind(|(l, _)| l == "Save").unwrap().1;
    d.input(&click(save));
    {
        let editor = d.shell_mut().symbol_editor().unwrap();
        assert_eq!(editor.error, None);
        assert!(editor.stored(), "saved into My parts");
        assert_eq!(
            serde_json::to_value(&editor.draft.symbol.name).unwrap()["en"],
            json!("Lamp")
        );
    }
    // The save's message stands over the header: he closes it.
    let dismiss = d
        .find(ew_viewmodel::strings::text(ew_viewmodel::key!("toast-dismiss")))
        .expect("the message's Close");
    d.input(&click(dismiss));
    assert!(
        d.shell_mut().notifications().visible().is_empty(),
        "the message is gone"
    );
    d.input(&click(d.find("Back").unwrap()));
    assert!(d.shell_mut().symbol_editor().is_none());
    d.shell_mut().shutdown();
}

/// The box of a new part DRV-1, opened by Arrange… in Parts, with three pins added by Add pin.
fn box_with_three_pins(tmp: &Tmp) -> Driver {
    let mut d = Driver::in_folder(tmp.config(), None, tmp.0.clone()).unwrap();
    d.enable_accesskit();
    done(
        &mut d,
        "file.new",
        json!({"dir": tmp.0.join("p.ew"), "template": "builtin"}),
    );
    done(&mut d, "parts.new", json!({"start": "box"}));
    done(
        &mut d,
        "parts.field",
        json!({"field": "manufacturer", "value": "Example"}),
    );
    done(
        &mut d,
        "parts.field",
        json!({"field": "part_number", "value": "DRV-1"}),
    );
    d.settle();
    // The pins are a section of the editor (picture A): a click shows it.
    crate::own_parts::press(&mut d, "On the schematic section");
    d.input(&click(d.find("Arrange\u{2026}").expect("the sheet's button")));
    assert!(d.shell_mut().dialog().is_none(), "Parts gave way");
    for _ in 0..3 {
        let add = d.labels().into_iter().find(|(l, _)| l == "Add a pin").unwrap().1;
        d.input(&click(add));
    }
    // The name the last pin came with is not typed: the keys go to the drawing.
    d.input(&click(d.find("Device box of DRV-1").expect("the box's drawing")));
    d
}

/// A pin of the device box: its name, its edge and its steps along it.
type PinPlace = (String, &'static str, i64);

/// The device box's size in grid steps and its pins.
fn box_now(d: &mut Driver) -> ((i64, i64), Vec<PinPlace>) {
    let b = d
        .shell_mut()
        .symbol_editor()
        .unwrap()
        .device_box()
        .expect("the device box");
    let steps = b.steps();
    let pins = b
        .pin_table()
        .into_iter()
        .map(|l| {
            (
                l.name,
                ew_viewmodel::shell::symbol_document::side_word(&l.side),
                l.at,
            )
        })
        .collect();
    ((steps.w, steps.h), pins)
}

/// The pins table reads a pin's place along its edge as a length ("4 mm"), as Properties and the box's size read
/// lengths; a length typed there moves the pin as before.
#[test]
fn the_pins_table_reads_a_pin_s_place_as_a_length() {
    let tmp = Tmp::new();
    let mut d = box_with_three_pins(&tmp);
    d.settle();
    let (_, pins) = box_now(&mut d);
    let (name, _, at) = pins[0].clone();
    assert_eq!(
        d.value(&format!("Distance from the corner {name}")),
        Some(format!("{} mm", at * 4))
    );
}

/// The pin table by hand: a click in a row marks its pin, so what is typed is its; Enter goes to the same cell of the row
/// below, its text selected; Add a pin puts a pin after the marked one and opens its name to be typed over.
#[test]
fn the_pin_table_is_typed_from_row_to_row() {
    let tmp = Tmp::new();
    let mut d = box_with_three_pins(&tmp);
    let marked = |d: &mut Driver| {
        let b = d.shell_mut().symbol_editor().unwrap().device_box().unwrap();
        b.selection.clone()
    };
    done(&mut d, "part.box_select", json!({"pins": [2]}));
    d.settle();
    let name = d.find("Name 1").expect("the first pin's name");
    d.input(&click(name));
    assert_eq!(marked(&mut d), [0], "the pin of the row clicked");
    d.input(&key("ctrl+a"));
    for text in ["L1", "L2"] {
        d.input(&Input::Type { text: text.into() });
        d.input(&key("Enter"));
    }
    let names = |d: &mut Driver| -> Vec<String> { box_now(d).1.into_iter().map(|p| p.0).collect() };
    assert_eq!(names(&mut d), ["L1", "L2", "3"]);
    assert_eq!(marked(&mut d), [2], "the row the keys are in");
    done(&mut d, "part.box_select", json!({"pins": [0]}));
    d.settle();
    let add = d.labels().into_iter().find(|(l, _)| l == "Add a pin").unwrap().1;
    d.input(&click(add));
    d.settle();
    d.input(&Input::Type { text: "PE".into() });
    d.input(&key("Enter"));
    let listed: Vec<String> = {
        let b = d.shell_mut().symbol_editor().unwrap().device_box().unwrap();
        b.draft.pins.iter().map(|p| p.name.clone()).collect()
    };
    assert_eq!(listed, ["L1", "PE", "L2", "3"], "after the marked pin");
    d.shell_mut().shutdown();
}

/// The box through the window: Arrange… in Parts opens it on the part being made; Add pin puts
/// a pin on the box; a pin dragged to the right edge stands there.
#[test]
fn a_pin_is_added_and_dragged_onto_another_edge_of_the_box() {
    let tmp = Tmp::new();
    let mut d = box_with_three_pins(&tmp);
    let pins = |d: &mut Driver| -> Vec<(String, &'static str)> {
        let b = d
            .shell_mut()
            .symbol_editor()
            .unwrap()
            .device_box()
            .expect("the device box");
        b.pin_table()
            .into_iter()
            .map(|l| (l.name, ew_viewmodel::shell::symbol_document::side_word(&l.side)))
            .collect()
    };
    assert_eq!(
        pins(&mut d),
        [
            ("1".to_owned(), "top"),
            ("2".to_owned(), "top"),
            ("3".to_owned(), "bottom")
        ]
    );
    // The box stands in the middle of its drawing, four grid steps wide and five high: pin 3 in the middle of its
    // bottom edge, two and a half steps under the centre, is dragged to the right edge, two steps right of it.
    let (cx, cy) = d.find("Device box of DRV-1").expect("the box's drawing");
    let pin = d.find("Pin 3").expect("pin 3 on the box");
    let step = (pin.1 - cy) * 2 / 5;
    assert!(
        step > 0 && (pin.0 - cx).abs() <= 2,
        "{pin:?} under {:?}",
        (cx, cy)
    );
    let size = {
        let b = d
            .shell_mut()
            .symbol_editor()
            .unwrap()
            .device_box()
            .unwrap()
            .steps();
        (b.w, b.h)
    };
    assert_eq!(size, (4, 5));
    d.input(&drag(pin, (cx + 2 * step, cy + step / 2)));
    let after = pins(&mut d);
    assert!(
        after.contains(&("3".to_owned(), "right")),
        "pin 3 went from the bottom edge to the right edge: {after:?}"
    );
    d.shell_mut().shutdown();
}

/// Every edge of the device box sizes it: the left edge dragged out two steps widens the box to the left, the pins on
/// the top and bottom edges staying where they stand (two steps further from the left corner); dragged in past them
/// it stops one step before the first; the top edge dragged up a step makes the box a step higher.
#[test]
fn every_edge_of_the_box_sizes_it_and_the_pins_stay_where_they_stand() {
    let tmp = Tmp::new();
    let mut d = box_with_three_pins(&tmp);
    let places =
        |pins: &[PinPlace]| -> Vec<(&'static str, i64)> { pins.iter().map(|p| (p.1, p.2)).collect() };
    let (size, before) = box_now(&mut d);
    assert_eq!(size, (4, 5));
    assert_eq!(places(&before), [("top", 1), ("top", 2), ("bottom", 2)]);
    // The box stands in the middle of its drawing; pin 3 in the middle of its bottom edge gives the grid step.
    let geometry = |d: &mut Driver| {
        let centre = d.find("Device box of DRV-1").expect("the box's drawing");
        let pin = d.find("Pin 3").expect("pin 3 on the box");
        (centre, (pin.1 - centre.1) * 2 / 5)
    };
    let ((cx, cy), step) = geometry(&mut d);
    assert!(step > 0);
    d.input(&drag((cx - 2 * step, cy), (cx - 4 * step, cy)));
    let (size, wider) = box_now(&mut d);
    assert_eq!(size, (6, 5), "two steps wider");
    assert_eq!(places(&wider), [("top", 3), ("top", 4), ("bottom", 4)]);
    // Dragged in to the far right, the left edge stops a step before the first top pin.
    let ((cx, cy), step) = geometry(&mut d);
    d.input(&drag((cx - 3 * step, cy), (cx + 4 * step, cy)));
    let (size, narrow) = box_now(&mut d);
    assert_eq!(size, (4, 5), "no narrower than the pins need");
    assert_eq!(places(&narrow), [("top", 1), ("top", 2), ("bottom", 2)]);
    // The top edge, half the box's height above the centre, dragged a step up a step right of the centre (pin 2
    // stands on the centre).
    let ((cx, cy), step) = geometry(&mut d);
    d.input(&drag(
        (cx + step, cy - 5 * step / 2),
        (cx + step, cy - 7 * step / 2),
    ));
    let (size, higher) = box_now(&mut d);
    assert_eq!(size, (4, 6), "a step higher");
    assert_eq!(places(&higher), places(&narrow), "the pins keep their places");
    d.shell_mut().shutdown();
}

/// The symbol editor on a new drawing with one square, "Window" typed in its Name and the field not left.
fn named(tmp: &Tmp) -> Driver {
    let mut d = Driver::in_folder(tmp.config(), None, tmp.0.clone()).unwrap();
    d.enable_accesskit();
    done(&mut d, "parts.open", json!({}));
    done(&mut d, "parts.new_symbol", json!({}));
    done(&mut d, "symbol.select", json!({"items": "all"}));
    done(&mut d, "symbol.delete", json!({}));
    let square = json!({"tool": "rectangle", "x": -2, "y": -2, "x2": 2, "y2": 2});
    done(&mut d, "symbol.draw", square);
    done(&mut d, "symbol.select", json!({"items": []}));
    d.settle();
    let name = d
        .find("Name of New symbol")
        .unwrap_or_else(|| panic!("the Name field: {:?}", d.labels()));
    d.input(&click(name));
    d.input(&key("ctrl+a"));
    d.input(&Input::Type {
        text: "Window".into(),
    });
    d
}

/// After its Name was typed, the drawing took no Delete and no tool's letter: a press on it left the keyboard with the
/// panel.
#[test]
fn a_press_on_the_symbol_s_drawing_gives_it_the_keys() {
    let tmp = Tmp::new();
    let mut d = named(&tmp);
    let labels = d.labels();
    let drawing = labels.iter().find(|(l, _)| l.starts_with("Drawing of"));
    let (x, y) = drawing.expect("the drawing").1;
    d.input(&click((x + 150, y + 150)));
    d.input(&key("l"));
    let tool = d.shell_mut().symbol_editor().unwrap().tool;
    assert_eq!(tool, "line", "a tool's letter");
    d.input(&key("Escape"));
    done(&mut d, "symbol.select", json!({"items": ["graphic:0"]}));
    d.input(&key("Delete"));
    let symbol = &d.shell_mut().symbol_editor().unwrap().draft.symbol;
    assert!(symbol.graphics.is_empty(), "Delete");
    d.shell_mut().shutdown();
}

/// The editor's save keys from its Name field: Ctrl+S saved the old name, Ctrl+Enter was refused as another screen's,
/// from the panel beside the drawing too.
#[test]
fn both_save_keys_take_the_symbol_s_name_from_its_field() {
    use ew_viewmodel::shell::{Focus, Stop};
    for (chord, panel) in [("ctrl+s", false), ("ctrl+enter", false), ("ctrl+enter", true)] {
        let tmp = Tmp::new();
        let mut d = named(&tmp);
        if panel {
            d.input(&key("Enter"));
            let properties = Focus::Stop(Stop::EditorProperties).params();
            done(&mut d, "ui.focus", properties);
            d.settle();
        }
        d.input(&key(chord));
        d.settle();
        if let Some(e) = d.shell_mut().symbol_editor() {
            assert!(!e.dirty(), "{chord}: saved, {:?}", e.error);
        }
        let files: Vec<String> = walk(&tmp.0)
            .into_iter()
            .filter(|f| f.contains("\"Window\""))
            .collect();
        assert!(!files.is_empty(), "{chord}: the symbol is saved as Window");
        d.shell_mut().shutdown();
    }
}

/// The text of every file under `dir`.
fn walk(dir: &std::path::Path) -> Vec<String> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        if e.path().is_dir() {
            out.extend(walk(&e.path()));
        } else {
            out.extend(std::fs::read_to_string(e.path()));
        }
    }
    out
}
