// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The text field with the keyboard gives its text before a command acts on the project (doc 16 §6.3): Save's key, Quit,
//! the window's close button. Each kind of field is typed in and never left by the test itself.

use crate::cell_editor_text::channel;
use crate::grid_typing::{row_key, row_text};
use crate::support::{Tmp, dispatch, driver_on_sample, on_sample, settle, texts};

use egui::{Event, Key, Modifiers, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use ew_ui::app::App;
use ew_ui::headless::{HeadlessArgs, ScriptSource};
use ew_ui::visual::{Geometry, run_driver};
use ew_viewmodel::navigators::NavKind;
use ew_viewmodel::shell::Dialog;
use ew_viewmodel::shell::parts::dialogs::PartsDialog;
use serde_json::json;

type Window = Harness<'static, App>;

/// Replaces the text of the field with the keyboard by `text`, a frame per character.
fn retype(h: &mut Harness<'_, App>, text: &str) {
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.run_ok();
    for c in text.chars() {
        h.event(Event::Text(c.to_string()));
        h.run_ok();
    }
}

pub(crate) fn save(h: &mut Harness<'_, App>) {
    h.key_press_modifiers(Modifiers::COMMAND, Key::S);
    settle(h);
}

/// The window's close button.
pub(crate) fn close(h: &mut Window) {
    let events = |h: &mut Window, events: Vec<egui::ViewportEvent>| {
        let window = h.input_mut().viewports.entry(egui::ViewportId::ROOT);
        window.or_default().events = events;
    };
    events(h, vec![egui::ViewportEvent::Close]);
    h.step();
    events(h, Vec::new());
    settle(h);
}

/// The row of page 101 in the page list, and the page's title in its table.
pub(crate) fn page_101(h: &Harness<'_, App>) -> (String, String) {
    let shell = h.state().shell();
    let rows = shell.shown_rows(NavKind::Pages);
    let row = rows.iter().find(|r| r.name.starts_with("101"));
    let key = row.expect("page 101").key.clone();
    let pages = shell
        .nav(NavKind::Pages)
        .and_then(|n| n.table())
        .expect("the pages");
    let title = pages.columns.iter().position(|c| c.key == "title");
    let node = pages.nodes.iter().find(|n| n.key == key).expect("its row");
    (key, node.cells[title.expect("Title")].clone())
}

/// Opens page 101's Title in the page table and types `text` in it.
pub(crate) fn in_page_table(h: &mut Harness<'_, App>, text: &str) {
    dispatch(h, "navigator.show", json!({"kind": "pages"}));
    dispatch(h, "navigator.table", json!({"kind": "pages", "on": true}));
    settle(h);
    let cell = json!({"kind": "pages", "row": page_101(h).0, "column": "title"});
    dispatch(h, "table.edit", cell);
    settle(h);
    retype(h, text);
}

/// Opens the project's Document title in Properties and types `text` in it; its row.
fn in_properties(h: &mut Window, text: &str) -> String {
    dispatch(h, "props.project", json!({}));
    settle(h);
    settle(h);
    let row = row_key(h, "Document title");
    dispatch(h, "props.edit", json!({ "row": row }));
    settle(h);
    retype(h, text);
    row
}

/// Ctrl+S with a text in the field saved the project without it, and the project then counted as saved.
#[test]
fn save_s_key_takes_the_text_of_the_field_it_is_pressed_in() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "102");
    in_page_table(&mut h, "Typed page");
    save(&mut h);
    assert_eq!(page_101(&h).1, "Typed page", "a cell of the page table");
    assert!(!h.state().shell().is_dirty(), "and saved");

    let row = in_properties(&mut h, "Typed title");
    save(&mut h);
    assert_eq!(row_text(&h, &row), "Typed title", "a row of Properties");
    assert!(!h.state().shell().is_dirty(), "and saved");

    dispatch(&mut h, "navigator.show", json!({"kind": "devices"}));
    settle(&mut h);
    let named = |h: &Window, name: &str| {
        let rows = h.state().shell().shown_rows(NavKind::Devices);
        rows.iter()
            .find(|r| r.name.starts_with(name))
            .map(|r| r.key.clone())
    };
    let device = named(&h, "-102").expect("a device");
    dispatch(&mut h, "navigator.row", json!({"kind": "devices", "key": device}));
    dispatch(&mut h, "navigator.rename", json!({"kind": "devices"}));
    settle(&mut h);
    retype(&mut h, "-102K77");
    save(&mut h);
    assert!(named(&h, "-102K77").is_some(), "a name in the device list");
    assert!(!h.state().shell().is_dirty(), "and saved");
    h.state_mut().shell_mut().shutdown();
}

/// The same in the rack: a channel's Symbol name and its Function text, the station's name.
#[test]
fn save_s_key_takes_the_text_of_a_rack_s_field() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "102");
    dispatch(&mut h, "navigator.show", json!({"kind": "plc"}));
    settle(&mut h);
    let (_, channel, module, station, _) = channel(&h);
    dispatch(&mut h, "plc.rack_editor", json!({"station": station}));
    dispatch(&mut h, "plc.rack_select", json!({"card": module}));
    settle(&mut h);
    let cell = |column: &str| json!({"channel": channel, "column": column});
    for (open, params, text) in [
        ("plc.rack_channel", cell("symbol"), "Valve_1_open"),
        ("plc.rack_channel", cell("function_text"), "Start left"),
        ("plc.rack_rename", json!({"device": station}), "-102K9"),
    ] {
        dispatch(&mut h, open, params);
        settle(&mut h);
        retype(&mut h, text);
        save(&mut h);
        let tab = h.state().shell().station_tab().expect("the rack");
        assert!(
            tab.channel.is_none() && tab.rename.is_none(),
            "{text}: the field closed"
        );
        let shown = texts(&h).iter().any(|t| t.galley.text() == text);
        assert!(shown, "{text} is on the rack");
        assert!(!h.state().shell().is_dirty(), "{text}: and saved");
    }
    h.state_mut().shell_mut().shutdown();
}

/// A kind of field: its name, and what opens it and types in it.
type Field<'f> = (&'f str, &'f dyn Fn(&mut Window));

/// The window's close button with a text typed closed the window without a question.
#[test]
fn the_close_button_asks_about_a_text_still_in_its_field() {
    let in_text_style = |h: &mut Window| {
        dispatch(h, "text_styles.open", json!({"style": "marker"}));
        settle(h);
        let field = h.get_all_by_role(Role::TextInput).find(|n| {
            let height = n.accesskit_node().value().unwrap_or_default();
            height.parse::<f64>().is_ok()
        });
        let at = field.expect("a style's height").rect().center();
        h.hover_at(at);
        for pressed in [true, false] {
            h.event(Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            });
        }
        settle(h);
        retype(h, "7.5");
    };
    let fields: [Field<'_>; 3] = [
        ("Properties", &|h| {
            in_properties(h, "Typed title");
        }),
        ("the page table", &|h| in_page_table(h, "Typed page")),
        ("a text style's height", &in_text_style),
    ];
    for (field, typed) in fields {
        let tmp = Tmp::new();
        let mut h = on_sample(&tmp, "102");
        typed(&mut h);
        assert!(
            !h.state().shell().is_dirty(),
            "{field}: only the field has the text"
        );
        assert!(h.ctx.text_edit_focused(), "{field} is typed in");
        close(&mut h);
        assert!(!h.state().shell().should_quit(), "{field}: it asks first");
        assert!(
            matches!(h.state().shell().dialog(), Some(Dialog::ConfirmDiscard { .. })),
            "{field}"
        );
        assert!(h.state().shell().is_dirty(), "{field}: the project has the text");
        h.state_mut().shell_mut().shutdown();
    }
}

/// Parts' sheet has each letter as it is typed and keeps it until its Save: Quit dropped them without a question.
#[test]
fn quit_asks_about_a_part_typed_and_not_saved() {
    let tmp = Tmp::new();
    for (answer, quits) in [("Stay", false), ("Discard", true)] {
        let mut h = on_sample(&tmp, "102");
        dispatch(&mut h, "parts.open", json!({}));
        dispatch(&mut h, "parts.new", json!({"start": "device"}));
        let typed = json!({"field": "part_number", "value": "OWN-1"});
        dispatch(&mut h, "parts.field", typed);
        settle(&mut h);
        close(&mut h);
        assert!(!h.state().shell().should_quit(), "it asks first");
        assert!(matches!(
            h.state().shell().dialog(),
            Some(Dialog::Parts(PartsDialog::ConfirmLeavePart { .. }))
        ));
        // Over the sheet, whose own Discard stands under it.
        let button = h.get_all_by_role_and_label(Role::Button, answer).last();
        button.expect("the answer").click();
        settle(&mut h);
        assert_eq!(h.state().shell().should_quit(), quits, "{answer}");
        h.state_mut().shell_mut().shutdown();
    }
}

/// A script's Quit with a text typed is the window's: it ended without a question.
#[test]
fn a_command_of_a_script_waits_for_the_field_too() {
    let tmp = Tmp::new();
    let row = {
        let mut h = on_sample(&tmp, "102");
        dispatch(&mut h, "props.project", json!({}));
        settle(&mut h);
        let row = row_key(&h, "Document title");
        h.state_mut().shell_mut().shutdown();
        row
    };
    let mut d = driver_on_sample(&tmp, "102");
    let script = tmp.0.join("quit.uiscript");
    let lines = [
        r#"{"$schema":"ew.uiscript/1"}"#.to_owned(),
        r#"{"action":"props.project"}"#.to_owned(),
        r#"{"input":"wait","ms":100}"#.to_owned(),
        json!({"action": "props.edit", "params": {"row": row}}).to_string(),
        r#"{"input":"type","text":"Typed title"}"#.to_owned(),
        r#"{"action":"app.quit"}"#.to_owned(),
    ];
    std::fs::write(&script, lines.join("\n")).unwrap();
    let args = HeadlessArgs {
        script: ScriptSource::File(script),
        record: None,
        config_dir: None,
        keep_going: false,
        visual: true,
        frames: None,
        no_frames: true,
        geometry: Geometry::DEFAULT,
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let _ = run_driver(&mut d, &args, &mut std::io::empty(), &mut out, &mut err);
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&out),
        String::from_utf8_lossy(&err)
    );
    assert!(!d.closed(), "it asks first: {said}");
    assert!(d.shell_mut().is_dirty(), "the project has the text: {said}");
    d.shell_mut().shutdown();
}

/// A slow frame has the last characters and Enter in one: the cell was set without them, and the whole text went to
/// the row below. In Properties they were lost.
#[test]
fn a_character_and_enter_in_one_frame_both_reach_the_cell() {
    let titles = |h: &Window| -> Vec<String> {
        let shell = h.state().shell();
        let pages = shell
            .nav(NavKind::Pages)
            .and_then(|n| n.table())
            .expect("the pages");
        let title = pages.columns.iter().position(|c| c.key == "title");
        let title = title.expect("Title");
        pages
            .nodes
            .iter()
            .filter_map(|n| n.cells.get(title).cloned())
            .collect()
    };
    let end = |h: &mut Window| {
        // Straight into the frame's input: the harness gives an event of its own queue a frame each.
        h.input_mut().events.extend([
            Event::Text("ne".into()),
            Event::Key {
                key: Key::Enter,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            },
        ]);
        settle(h);
    };
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "102");
    in_page_table(&mut h, "Page o");
    let before = titles(&h);
    end(&mut h);
    assert_eq!(page_101(&h).1, "Page one");
    // The row below, which Enter opened, holds its own text.
    save(&mut h);
    let changed = titles(&h).iter().zip(&before).filter(|(a, b)| a != b).count();
    assert_eq!(changed, 1, "the row below keeps its title");

    let row = in_properties(&mut h, "Title o");
    end(&mut h);
    assert_eq!(row_text(&h, &row), "Title one");
    h.state_mut().shell_mut().shutdown();
}
