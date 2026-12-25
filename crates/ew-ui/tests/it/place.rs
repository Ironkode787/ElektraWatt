// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! In the window without rendering: the terminal step on folio
//! 103 from the keyboard with the ghost's predicted tag after the window's dwell, the picker popup driven by keys,
//! and the exact `Session` counts of the place tool, the picker and a move in the window. The accessible-name walker
//! runs after every step.

use crate::support;

use egui::{Key, Modifiers, Pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use ew_ui::app::App;
use ew_viewmodel::shell::Outcome;
use serde_json::json;
use support::{Scripted, Tmp, dispatch, on_sample, screen, settle, wait_for_page};

fn press(h: &mut Harness<'_, App>, key: Key) {
    h.key_press(key);
    settle(h);
}

fn reps(h: &Harness<'_, App>) -> usize {
    h.state().shell().canvas().unwrap().page().tables.reps.len()
}

#[test]
fn a_terminal_joins_x1031_from_the_keyboard_with_the_predicted_tag_after_the_dwell() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "103");
    let before = reps(&h);
    // The terminal symbol armed for strip -X1031 (the picker's headless twin; the window's popup lists the same rows).
    dispatch(
        &mut h,
        "place.pick",
        json!({"symbol": "ew.iec.terminal@qet10", "strip": "-X1031", "designation": "30"}),
    );
    settle(&mut h);
    assert_eq!(h.state().shell().tool().name(), "place");
    // The arrow keys move the grid cursor; the ghost follows it.
    press(&mut h, Key::ArrowRight);
    press(&mut h, Key::ArrowRight);
    let ghost = h.state().shell().tool_ghost().expect("a ghost");
    assert!(format!("{ghost:?}").contains("terminal"), "{ghost:?}");
    // The window's dwell timer previews the command after 80 ms of rest; the ghost then shows the predicted tag.
    // The rest is the action `canvas.dwell`: dispatched as the window's dwell timer dispatches it, so the test
    // reads no clock and sleeps nowhere.
    dispatch(&mut h, "canvas.dwell", json!({"ms": 80}));
    settle(&mut h);
    let Some(ew_viewmodel::tools::Ghost::Place { tag: Some(tag), .. }) = h.state().shell().tool_ghost()
    else {
        panic!("no predicted tag after the rest");
    };
    assert!(h.state().shell().session_calls().preview_with >= 1);
    assert_eq!(tag, "-X1031:30");
    // The label names the terminal's strip and designation, its predicted tag not added again.
    assert!(
        h.state()
            .shell()
            .tool_overlay()
            .labels()
            .any(|l| l == "terminal 30 on -X1031"),
        "the ghost's label names {tag}"
    );
    assert!(
        support::hud_value(&h).contains("-X1031:30"),
        "the HUD names the target"
    );
    settle(&mut h);
    // Enter commits; the tool stays armed with the next designation; Ctrl+Z takes the terminal back.
    press(&mut h, Key::Enter);
    assert_eq!(reps(&h), before + 1);
    assert_eq!(h.state().shell().tool().name(), "place");
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    settle(&mut h);
    assert_eq!(reps(&h), before);
    press(&mut h, Key::Escape);
    assert_eq!(h.state().shell().tool().name(), "select");
    h.state_mut().shell_mut().shutdown();
}

#[test]
fn the_picker_popup_is_driven_by_its_keys_and_floats_a_starter_symbol() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "101");
    // I opens the picker on the canvas; the filter field has the focus.
    press(&mut h, Key::I);
    assert!(h.state().shell().picker().is_some(), "I opens the picker");
    h.get_all_by_role(egui::Role::TextInput)
        .next()
        .expect("the filter field")
        .type_text("contact-no@qet10");
    settle(&mut h);
    assert_eq!(h.state().shell().picker().unwrap().filter, "contact-no@qet10");
    assert_eq!(h.state().shell().picker().unwrap().rows.len(), 1);
    // Enter chooses the starter row: the symbol floats without a commit (the placement embeds it, one undo
    // step); the letter comes from its category (K for a contact of the identifier set).
    let rev = h.state().shell().revision();
    press(&mut h, Key::Enter);
    let shell = h.state().shell();
    assert!(shell.picker().is_none());
    assert_eq!(shell.tool().name(), "place");
    assert_eq!(shell.revision(), rev, "choosing commits nothing");
    // Escape returns to Select without a change; the menu's Insert items are registry entries.
    press(&mut h, Key::Escape);
    assert_eq!(h.state().shell().tool().name(), "select");
    assert_eq!(h.state().shell().revision(), rev);
    h.state_mut().shell_mut().shutdown();
}

/// The picker opened by `tool.place` takes the keyboard from the first key; text typed in
/// the frame that first shows it reaches its filter field ("relay", not "elay"). Also with
/// a navigator focused (it paints before the picker and takes typed text as its type-ahead).
#[test]
fn the_picker_filter_keeps_the_first_typed_character() {
    for navigator_focused in [false, true] {
        let tmp = Tmp::new();
        let mut h = on_sample(&tmp, "101");
        if navigator_focused {
            dispatch(&mut h, "navigator.show", json!({"kind": "connections"}));
            settle(&mut h);
            assert!(
                matches!(
                    h.state().shell().focus(),
                    Some(ew_viewmodel::shell::Focus::Navigator(_))
                ),
                "the navigator has the focus"
            );
        }
        dispatch(&mut h, "tool.place", json!({}));
        assert!(
            h.state().shell().picker().is_some(),
            "tool.place opens the picker (navigator focused: {navigator_focused})"
        );
        // No frame between the action and the typing: the first frame that paints the picker carries the text.
        h.event(egui::Event::Text("r".to_owned()));
        h.step();
        h.event(egui::Event::Text("elay".to_owned()));
        settle(&mut h);
        assert_eq!(
            h.state().shell().picker().unwrap().filter,
            "relay",
            "navigator focused: {navigator_focused}"
        );
        h.state_mut().shell_mut().shutdown();
    }
}

#[test]
fn exact_counts_of_place_move_and_the_picker_in_the_window() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "101");
    dispatch(&mut h, "place.pick", json!({"symbol": "ew.iec.mcb-1p@qet10"}));
    settle(&mut h);
    let calls = h.state().shell().session_calls();
    let memo = h.state().shell().memo_totals().unwrap();
    // Pointer moves over the canvas with the place tool armed, as the window dispatches them (no frame in between,
    // so the window's dwell timer does not fire): no Session read, no memo re-execution.
    let (w, hh) = h.state().shell().canvas().unwrap().sheet();
    for i in 0..30i64 {
        let p = (w / 4 + i * 1_300_000, hh / 3 + (i % 5) * 900_000);
        dispatch(
            &mut h,
            "canvas.pointer",
            json!({"x_mm": p.0 as f64 / 1e6, "y_mm": p.1 as f64 / 1e6}),
        );
    }
    let _ = screen(&h, (w / 2, hh / 2));
    // Key transforms of the ghost.
    for action in [
        "tool.rotate_cw",
        "tool.mirror_x",
        "tool.next_variant",
        "tool.mirror_y",
    ] {
        dispatch(&mut h, action, json!({}));
    }
    let after = h.state().shell().session_calls();
    assert_eq!(after.page_content, calls.page_content, "{after:?}");
    assert_eq!(after.page_tables, calls.page_tables);
    assert_eq!(after.page_cps, calls.page_cps);
    assert_eq!(after.symbol_shape, calls.symbol_shape);
    assert_eq!(after.place_catalogue, calls.place_catalogue);
    assert_eq!(
        h.state().shell().memo_totals().unwrap().1,
        memo.1,
        "no memo re-execution"
    );
    // A dwell that changes the command previews exactly once.
    dispatch(&mut h, "canvas.dwell", json!({"ms": 80}));
    dispatch(&mut h, "canvas.dwell", json!({"ms": 200}));
    let previewed = h.state().shell().session_calls();
    assert_eq!(previewed.preview_with, after.preview_with + 1);
    // A commit: exactly one commit (of the fresh preview) or execute; the next frame reads the page once and the
    // floating symbol's shape once (a new revision).
    dispatch(&mut h, "canvas.press", json!({"x_mm": 120.0, "y_mm": 120.0}));
    let committed = h.state().shell().session_calls();
    assert_eq!(
        committed.commit + committed.execute_with,
        previewed.commit + previewed.execute_with + 1
    );
    settle(&mut h);
    let next = h.state().shell().session_calls();
    assert_eq!(next.page_content, previewed.page_content + 1, "{next:?}");
    assert_eq!(next.page_tables, previewed.page_tables + 1);
    assert_eq!(next.symbol_shape, previewed.symbol_shape + 1);
    assert_eq!(
        next.run_script, previewed.run_script,
        "the window commits through the session, not a log"
    );
    // The picker: filtering and its row keys make no Session call but the shape of each symbol its picture shows.
    press(&mut h, Key::Escape);
    press(&mut h, Key::I);
    let opened = h.state().shell().session_calls();
    for text in ["m", "c", "b"] {
        h.get_all_by_role(egui::Role::TextInput)
            .next()
            .expect("the filter field")
            .type_text(text);
        h.run_ok();
        h.key_press(Key::ArrowDown);
        h.run_ok();
    }
    let shown = h.state().shell().session_calls();
    assert_eq!(
        ew_viewmodel::shell::SessionCalls {
            symbol_shape: opened.symbol_shape,
            ..shown
        },
        opened,
        "the picker filters without a Session call"
    );
    h.state_mut().shell_mut().shutdown();
}

/// Four button events at one point, all in one frame: a double click by the window's clock (no sleep decides it).
fn double_click(h: &mut Harness<'_, App>, pos: Pos2) {
    h.event(egui::Event::PointerMoved(pos));
    for pressed in [true, false, true, false] {
        h.event(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
    }
    settle(h);
}

/// The double-click rule: the Place tool defines no finish on a double click, so two quick clicks are two
/// plain presses (the window used to turn the second into `tool.finish`). The second lands exactly on the
/// first's twin (same symbol, point and orientation) and is refused in words; one grid step away places again.
#[test]
fn two_quick_clicks_with_the_place_tool_place_once_and_refuse_the_stacked_twin() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "101");
    dispatch(&mut h, "place.pick", json!({"symbol": "ew.iec.mcb-1p@qet10"}));
    settle(&mut h);
    let before = reps(&h);
    let (w, hh) = h.state().shell().canvas().unwrap().sheet();
    let at = (w * 3 / 4, hh * 3 / 4);
    let pos = screen(&h, at);
    let _ = support::sent(&mut h);
    double_click(&mut h, pos);
    let sent = support::sent_ids(&mut h);
    assert!(!sent.iter().any(|a| a == "tool.finish"), "{sent:?}");
    assert_eq!(
        sent.iter().filter(|a| *a == "canvas.press").count(),
        2,
        "two plain presses: {sent:?}"
    );
    assert_eq!(reps(&h), before + 1, "the stacked twin is refused");
    assert_eq!(
        h.state().shell().tool_notice().as_deref(),
        Some("An identical symbol already stands here; move the pointer to place another"),
        "{sent:?}"
    );
    // The HUD says it over the Place ghost.
    assert_eq!(
        ew_viewmodel::command_bar::hud(h.state().shell()).prompt,
        "An identical symbol already stands here; move the pointer to place another"
    );
    assert_eq!(h.state().shell().tool().name(), "place");
    // Two grid steps to the right is not a twin.
    let grid = h.state().shell().canvas().unwrap().page().tables.grid;
    let step = (grid.0 / grid.1.max(1)).max(1);
    let next = screen(&h, (at.0 + step * 2, at.1));
    h.event(egui::Event::PointerMoved(next));
    settle(&mut h);
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos: next,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
    }
    settle(&mut h);
    assert_eq!(reps(&h), before + 2, "a placement off the twin's point places");
    h.state_mut().shell_mut().shutdown();
}

/// The Wire tool finishes on a double click (doc 16's keymap): the second press is `tool.finish`, its release
/// is dropped, and the tool sees one press.
#[test]
fn a_double_click_with_the_wire_tool_is_its_finish() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "101");
    dispatch(&mut h, "tool.wire", json!({}));
    settle(&mut h);
    assert!(h.state().shell().tool().finishes_on_double_click());
    let (w, hh) = h.state().shell().canvas().unwrap().sheet();
    let pos = screen(&h, (w * 3 / 4, hh * 3 / 4));
    let _ = support::sent(&mut h);
    double_click(&mut h, pos);
    let sent = support::sent_ids(&mut h);
    assert!(sent.iter().any(|a| a == "tool.finish"), "{sent:?}");
    assert_eq!(
        sent.iter().filter(|a| *a == "canvas.press").count(),
        1,
        "the second press is the finish: {sent:?}"
    );
    assert_eq!(h.state().shell().tool().name(), "wire");
    h.state_mut().shell_mut().shutdown();
}

/// In a project without terminal strips, a PE terminal chosen in the
/// device browser, Place and a click on the page left nothing and said nothing (the empty strip chooser that had
/// opened took the click). The terminal now goes on a new strip made for it: Place arms it and the click places it.
#[test]
fn a_terminal_chosen_without_strips_is_placed_on_a_new_strip() {
    use ew_viewmodel::shell::{Mode, ShellModel};
    let tmp = Tmp::new();
    let dir = tmp.0.join("blank.ew");
    let mut shell = ShellModel::new(Mode::Gui, tmp.config());
    for (action, params) in [
        (
            "file.new",
            json!({"dir": dir.to_string_lossy(), "template": "builtin"}),
        ),
        (
            "page.new",
            json!({"folio": "101", "type": "multi_line", "title": "Power"}),
        ),
    ] {
        assert_eq!(shell.dispatch(action, &params), Outcome::Done, "{action}");
    }
    let mut h: Harness<'static, App> = support::harness_with(shell, Scripted::default(), None);
    settle(&mut h);
    wait_for_page(&mut h);
    let before = reps(&h);
    // The device browser filtered to the PE terminal part, its row, then its Place button.
    dispatch(&mut h, "tool.place_part", json!({}));
    dispatch(&mut h, "picker.filter", json!({"text": "EW-GEN-TRM-2"}));
    settle(&mut h);
    h.get_by_role_and_label(egui::Role::Button, "Place").click();
    settle(&mut h);
    assert!(h.state().shell().picker().is_none(), "no strip chooser");
    assert_eq!(h.state().shell().tool().name(), "place");
    let (w, hh) = h.state().shell().canvas().unwrap().sheet();
    let pos = screen(&h, (w / 2, hh / 2));
    h.event(egui::Event::PointerMoved(pos));
    settle(&mut h);
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
    }
    settle(&mut h);
    assert_eq!(reps(&h), before + 1, "the terminal is placed");
    let placed = h
        .state()
        .shell()
        .canvas()
        .unwrap()
        .page()
        .tables
        .reps
        .iter()
        .any(|r| r.terminal);
    assert!(placed, "a terminal on the page");
    h.state_mut().shell_mut().shutdown();
}

/// The key chord bound to action `id` in the effective keymap, as egui's key and modifiers.
fn chord_of(h: &Harness<'_, App>, id: &str) -> (Key, Modifiers) {
    let meta = ew_viewmodel::actions::find(id).expect("the action");
    let text = h.state().shell().shortcut_text(meta);
    let (key, mods) = ew_ui::visual::parse_chord(&text).unwrap_or_else(|e| panic!("`{text}`: {e}"));
    (key.expect("a key"), mods)
}

/// The Device button (`tool.place_part`, Shift+I by default) opens a dialog titled "Insert device"; the
/// Symbol tool (`tool.place`, I) keeps "Insert symbol". Both keys are read from the keymap.
#[test]
fn the_device_picker_is_titled_insert_device_and_the_symbol_picker_insert_symbol() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "101");
    let (key, mods) = chord_of(&h, "tool.place_part");
    h.key_press_modifiers(mods, key);
    settle(&mut h);
    assert!(h.state().shell().picker().is_some(), "the device picker opens");
    assert!(
        h.query_by_label("Insert device").is_some(),
        "titled Insert device"
    );
    assert!(h.query_by_label("Insert symbol").is_none());
    press(&mut h, Key::Escape);
    assert!(h.state().shell().picker().is_none());
    let (key, mods) = chord_of(&h, "tool.place");
    h.key_press_modifiers(mods, key);
    settle(&mut h);
    assert!(h.state().shell().picker().is_some(), "the symbol picker opens");
    assert!(
        h.query_by_label("Insert symbol").is_some(),
        "titled Insert symbol"
    );
    assert!(h.query_by_label("Insert device").is_none());
    h.state_mut().shell_mut().shutdown();
}

/// On the sample with the test tables' A9F78116 imported (a project copy that has no function template), folio 102,
/// Draw ▸ Place ▸ Device from part… (its key from the keymap) filtered by `A9F78116` lists the project's own copy;
/// choosing it asks for its symbol, and the MCB symbol places -102F2 (beside the sample's -102F1) with its part, in one
/// undo step.
#[test]
fn device_from_part_places_an_imported_a9f78116_as_102f2() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "102");
    // The place cursor starts at the middle of Fit page's view (the first view is fit-width).
    dispatch(&mut h, "view.fit_page", json!({}));
    settle(&mut h);
    support::import_parts(&mut h, &tmp, &[support::table_part("A9F78116")]);
    let (key, mods) = chord_of(&h, "tool.place_part");
    h.key_press_modifiers(mods, key);
    settle(&mut h);
    assert!(
        h.query_by_label("Insert device").is_some(),
        "titled Insert device"
    );
    h.get_all_by_role(egui::Role::TextInput)
        .next()
        .expect("the filter field")
        .type_text("A9F78116");
    settle(&mut h);
    let picker = h.state().shell().picker().expect("the picker");
    let rows: Vec<String> = picker.rows.iter().map(|r| picker.row_line(*r)).collect();
    assert_eq!(rows, ["row part \"A9F78116\" symbol"]);
    assert!(
        h.query_all_by_label_contains("Miniature circuit breaker 1P")
            .any(|n| n.accesskit_node().role() == egui::Role::Button),
        "the row leads with the part's description"
    );
    press(&mut h, Key::Enter);
    assert!(
        h.query_by_label("Choose a symbol for A9F78116").is_some(),
        "the symbols for the part"
    );
    h.get_all_by_role(egui::Role::TextInput)
        .next()
        .expect("the filter field")
        .type_text("mcb-1p@");
    settle(&mut h);
    let picker = h.state().shell().picker().expect("the picker");
    let rows: Vec<String> = picker.rows.iter().map(|r| picker.row_line(*r)).collect();
    assert_eq!(
        rows.first().map(String::as_str),
        Some("row symbol \"mcb-1p\" embedded \"ew.iec.mcb-1p@qet10\"")
    );
    // The row names the symbol by its name in words, never by its key.
    assert!(
        h.query_all_by_label_contains("Miniature circuit breaker, 1 pole")
            .any(|n| n.accesskit_node().role() == egui::Role::Button),
        "the symbol by its name"
    );
    assert!(h.query_by_label_contains("mcb-1p").is_none(), "no key on show");
    let before = reps(&h);
    press(&mut h, Key::Enter);
    assert_eq!(h.state().shell().tool().name(), "place");
    press(&mut h, Key::ArrowRight);
    press(&mut h, Key::Enter);
    assert_eq!(reps(&h), before + 1);
    assert_eq!(
        h.state().shell().toast().map(|t| t.text.clone()).as_deref(),
        Some("Placed -102F2 at 102-E8.")
    );
    // The placed device is selected; opening Parts and Technical data reveals its part use and technical rows too.
    dispatch(
        &mut h,
        "props.category",
        json!({"category": "parts", "expanded": true}),
    );
    dispatch(
        &mut h,
        "props.category",
        json!({"category": "technical", "expanded": true}),
    );
    let describe = h.state().shell().describe();
    let lines: Vec<&str> = describe.lines().filter(|l| l.contains("A9F78116")).collect();
    assert_eq!(
        lines,
        [
            "    row \"device/parts\" \"Parts\" \"A9F78116 × 1\" authored actions edit clear",
            // The imported part's use under Parts, its technical values under Technical data.
            "    row \"device/parts[0].part\" \"Part\" \"A9F78116 (Schneider Electric)\" library \"A9F78116 v1.0.0\" actions edit",
            "    row \"device/derived.tech.rated_current\" \"Rated current\" \"16 A\" inherited \"A9F78116\" actions edit",
            "    row \"device/derived.tech.characteristic\" \"Characteristic\" \"B\" inherited \"A9F78116\" actions edit"
        ]
    );
    // One undo step takes the device and its part use back.
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    settle(&mut h);
    assert_eq!(reps(&h), before);
    h.state_mut().shell_mut().shutdown();
}

/// With the test tables' A9F78116 imported, its row (a part without a symbol), clicked, and its Choose a symbol… open
/// its symbol chooser with a line under the title that says why it asks, its filter with the keyboard focus (the click
/// had moved it to the row), and a press on the page does nothing while it is open, as with the strip chooser.
#[test]
fn the_symbol_chooser_of_a_part_says_why_takes_the_keys_and_holds_the_page() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "102");
    support::import_parts(&mut h, &tmp, &[support::table_part("A9F78116")]);
    let (key, mods) = chord_of(&h, "tool.place_part");
    h.key_press_modifiers(mods, key);
    settle(&mut h);
    h.get_all_by_role(egui::Role::TextInput)
        .next()
        .expect("the filter field")
        .type_text("A9F78116");
    settle(&mut h);
    let note = "This part has no symbol of its own: choose the symbol to place it with.";
    assert!(
        h.query_by_label(note).is_none(),
        "no line before the part is chosen"
    );
    // A click makes the row current; its Choose a symbol… asks for the symbol.
    h.query_all_by_label_contains("Miniature circuit breaker 1P")
        .find(|n| n.accesskit_node().role() == egui::Role::Button)
        .expect("the part's row")
        .click();
    settle(&mut h);
    h.get_by_label("Choose a symbol…").click();
    settle(&mut h);
    assert!(
        h.query_by_label("Choose a symbol for A9F78116").is_some(),
        "the title stays"
    );
    assert!(h.query_by_label(note).is_some(), "the line under the title");
    let filter = h
        .get_all_by_role(egui::Role::TextInput)
        .find(|n| n.accesskit_node().placeholder() == Some("Search names, part numbers and keywords"))
        .expect("the chooser's filter");
    assert!(filter.accesskit_node().is_focused(), "the filter has the keys");
    let press = h
        .state_mut()
        .shell_mut()
        .dispatch("canvas.press", &json!({"x_mm": 150, "y_mm": 100}));
    assert_eq!(
        press,
        Outcome::refused(ew_viewmodel::key!("reason-choose-symbol"))
    );
    assert!(h.state().shell().picker().is_some(), "the chooser stays open");
    h.state_mut().shell_mut().shutdown();
}
