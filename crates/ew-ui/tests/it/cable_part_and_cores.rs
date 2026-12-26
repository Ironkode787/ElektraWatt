// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Cables, by the window's own path: the cable's mark clicked shows the
//! cable, its Part row takes a catalogue cable whose cores replace the old ones, a cable is made of every selected
//! wire or the form says which wire cannot, and a wire of a cable says where its cross-section is changed.

use crate::support::Tmp;
use crate::wires_and_cables::{
    banner, click, key, named_wires, new_project, page_pixel, page_texts, select_both, state, tables,
    two_wires, typed,
};

use ew_ui::visual::{Driver, Input};
use ew_viewmodel::navigators::{NavKind, NavRole};
use ew_viewmodel::properties::{find_row, what_words};
use ew_viewmodel::shell::{Dialog, Outcome};
use serde_json::json;

/// Cable… on the selected wires, the form's proposal applied.
fn cable_of_selection(d: &mut Driver) {
    d.input(&click(d.find("Cable").expect("Cable on the Draw tab")));
    d.settle();
    d.input(&click(d.find("Apply").unwrap()));
    d.settle();
    assert!(d.shell_mut().dialog().is_none(), "{}", banner(d));
    d.input(&key("escape"));
    d.settle();
}

/// Clicks the cable's mark on the page by its tag.
fn click_mark(d: &mut Driver, pixel: &impl Fn((i64, i64)) -> (i64, i64)) {
    let mark = tables(d)
        .items
        .iter()
        .find(|i| i.kind == "wire_marker")
        .expect("the cable's mark")
        .id;
    let r = d
        .shell_mut()
        .canvas()
        .unwrap()
        .page()
        .texts
        .iter()
        .find(|t| t.rep == mark)
        .copied()
        .expect("the tag's box")
        .rect;
    let middle = ((r.min().x.0 + r.max().x.0) / 2, (r.min().y.0 + r.max().y.0) / 2);
    let at = page_pixel(d, pixel, middle);
    d.input(&Input::Hover { at });
    d.input(&click(at));
    d.settle();
}

/// The type line the cable's mark prints under its tag (the text after the tag `-1W1`).
fn type_line(d: &mut Driver) -> String {
    let texts = page_texts(d);
    let at = texts.iter().position(|t| t == "-1W1").expect("the cable's tag");
    texts[at + 1].clone()
}

/// The cable's mark clicked selected a raw "wire marker" with its internals in Properties, and the
/// Devices list called the cable on the page "not drawn". Now the mark is the cable's: Properties shows the cable's
/// rows under its tag and says it is its mark, and the Devices list counts the cable drawn where its cores run.
#[test]
fn the_cables_mark_shows_the_cable_and_the_cable_is_drawn() {
    let tmp = Tmp::new();
    let mut d = new_project(&tmp);
    let pixel = two_wires(&mut d);
    select_both(&mut d, &pixel);
    cable_of_selection(&mut d);
    click_mark(&mut d, &pixel);
    let sheet = d.shell_mut().property_grid().sheet().expect("a sheet").clone();
    assert_eq!(sheet.header.title, "-1W1");
    assert_eq!(
        what_words(sheet.header.what.as_ref().expect("what it is")),
        "Mark of the cable"
    );
    assert!(find_row(&sheet, "device/parts").is_some(), "the cable's rows");
    assert_eq!(
        d.shell_mut()
            .dispatch("navigator.show", &json!({ "kind": "devices" })),
        Outcome::Done
    );
    d.settle();
    let shell = d.shell_mut();
    let t = shell.nav(NavKind::Devices).and_then(|n| n.table()).unwrap();
    let row = t
        .nodes
        .iter()
        .find(|n| n.role == NavRole::Device && n.label == "-1W1")
        .expect("the cable's row");
    assert!(row.badges.is_empty(), "{:?}", row.badges);
    d.shell_mut().shutdown();
}

/// The cable's Part row refused a catalogue cable's number, and a part swapped there left the old
/// cores and a mark that read both types at once. Now the Part row takes the catalogue cable: its cores replace the
/// cable's (the wires stay cores, the neutral's blue core becomes the new type's black one), the mark reads the new type
/// only, and one Undo takes it all back.
#[test]
fn a_cables_part_row_takes_a_catalogue_cable_and_its_cores_follow() {
    let tmp = Tmp::new();
    let mut d = new_project(&tmp);
    let pixel = two_wires(&mut d);
    select_both(&mut d, &pixel);
    cable_of_selection(&mut d);
    let before = type_line(&mut d);
    assert!(page_texts(&mut d).iter().any(|t| t == "BU"), "N on blue");
    click_mark(&mut d, &pixel);
    let steps = d.shell_mut().recorded_commands().len();
    // Enter on the Part row opens the part dialog (doc 07 §5.11); the catalogue cable is chosen there.
    assert_eq!(
        d.shell_mut()
            .dispatch("props.edit", &json!({"row": "device/parts[0].part"})),
        Outcome::Done
    );
    assert_eq!(
        d.shell_mut()
            .dispatch("part.pick", &json!({"part": "EW-GEN-CBL-11"})),
        Outcome::Done,
        "{}",
        banner(&mut d)
    );
    d.settle();
    assert_eq!(d.shell_mut().recorded_commands().len(), steps + 1, "one step");
    assert_eq!(type_line(&mut d), "4G1.5", "the new type only");
    let texts = page_texts(&mut d);
    assert!(
        texts.iter().any(|t| t == "BK") && !texts.iter().any(|t| t == "BU"),
        "the new cores: {texts:?}"
    );
    assert_eq!(d.shell_mut().dispatch("edit.undo", &json!({})), Outcome::Done);
    d.settle();
    assert_eq!(type_line(&mut d), before, "one Undo");
    d.shell_mut().shutdown();
}

/// Three wires selected, the cable's form listed three but its type gave the third no core, the toast
/// said "made from 2 wires" and nothing said why. The form offers only types with a core for every wire; a type
/// typed that leaves a wire without one says which wire and why before Apply, and Apply makes nothing then. The
/// cable's Part row refuses a part with fewer cores than its wires in a sentence.
#[test]
fn every_selected_wire_becomes_a_core_or_the_form_says_which_cannot() {
    let tmp = Tmp::new();
    let mut d = new_project(&tmp);
    let pixel = named_wires(&mut d, &["L1", "L2", "L3"]);
    for (i, mods) in [
        egui::Modifiers::NONE,
        egui::Modifiers::SHIFT,
        egui::Modifiers::SHIFT,
    ]
    .into_iter()
    .enumerate()
    {
        let at = crate::wires_and_cables::on_wire(&mut d, &pixel, i);
        d.input(&Input::Hover { at });
        d.input(&Input::Click {
            at,
            button: egui::PointerButton::Primary,
            mods,
        });
        d.settle();
    }
    d.input(&click(d.find("Cable").expect("Cable on the Draw tab")));
    d.settle();
    let cores = |d: &mut Driver| match d.shell_mut().dialog() {
        Some(Dialog::Form(f)) => f
            .table
            .as_ref()
            .unwrap()
            .rows
            .iter()
            .map(|r| r.cells[0].clone())
            .collect::<Vec<_>>(),
        other => panic!("not the Cable form: {other:?}"),
    };
    match d.shell_mut().dialog().cloned() {
        Some(Dialog::Form(f)) => {
            let part = &f.fields[0];
            let choosable_unshielded_3g = part.options.iter().any(|o| {
                !d.shell_mut().form_option_disabled(&f, &part.name, &o.0)
                    && o.1.contains(" \u{b7} 3G")
                    && !o.1.contains("shielded")
            });
            assert!(
                !choosable_unshielded_3g,
                "an unshielded 3G cable is not choosable for three non-PE wires: {:?}",
                part.options
            );
            assert!(
                part.options.iter().any(|o| {
                    d.shell_mut().form_option_disabled(&f, &part.name, &o.0)
                        && o.1.contains(" \u{b7} 3G")
                        && o.1.contains("2 cores available, 3 needed")
                }),
                "a 3G cable is listed disabled with its reason: {:?}",
                part.options
            );
            assert!(f.error.is_none(), "{:?}", f.error);
        }
        other => panic!("not the Cable form: {other:?}"),
    }
    assert!(cores(&mut d).iter().all(|c| !c.is_empty()), "{:?}", cores(&mut d));
    // 3G1.5 typed: the third wire gets no core, and the form says so before Apply.
    d.input(&key("tab"));
    d.input(&typed("3G1.5"));
    d.settle();
    assert_eq!(cores(&mut d)[2], "");
    let said = match d.shell_mut().dialog() {
        Some(Dialog::Form(f)) => f
            .error
            .as_ref()
            .and_then(ew_viewmodel::strings::Kept::words)
            .unwrap_or_default(),
        _ => String::new(),
    };
    assert!(
        said.contains("No core is free for") && said.contains("green-yellow"),
        "{said}"
    );
    d.input(&click(d.find("Apply").unwrap()));
    d.settle();
    assert!(d.shell_mut().dialog().is_some(), "nothing made");
    // A type with a core for each: the cable of all three.
    d.shell_mut().set_form_field("type", "3X1.5");
    d.input(&Input::Hover { at: (4, 4) });
    d.settle();
    d.input(&click(d.find("Apply").unwrap()));
    d.settle();
    assert!(d.shell_mut().dialog().is_none(), "{}", banner(&mut d));
    let toast = state(&mut d)["toast"].to_string();
    assert!(toast.contains("from 3 wires"), "{toast}");
    d.input(&key("escape"));
    d.settle();
    // The cable's Part row: a two-core cable for three wires is refused in a sentence.
    click_mark(&mut d, &pixel);
    let _ = d.shell_mut().dispatch("part.choose", &json!({}));
    let out = d
        .shell_mut()
        .dispatch("part.pick", &json!({"part": "EW-GEN-CBL-4"}));
    match out {
        Outcome::Failed { message } => {
            assert!(message.contains("2 cores available, 3 needed"), "{message}");
        }
        other => panic!("not refused: {other:?}"),
    }
    d.shell_mut().shutdown();
}

/// A cable's wire clicked, its cross-section clicked, double-clicked and typed into did nothing and
/// said nothing. Now an edit there says that the cable sets it, and its button goes to the cable.
#[test]
fn a_wire_of_a_cable_says_its_cross_section_is_changed_at_the_cable() {
    let tmp = Tmp::new();
    let mut d = new_project(&tmp);
    let pixel = two_wires(&mut d);
    select_both(&mut d, &pixel);
    cable_of_selection(&mut d);
    let at = crate::wires_and_cables::on_wire(&mut d, &pixel, 0);
    d.input(&Input::Hover { at });
    d.input(&click(at));
    d.settle();
    // Typed into the row: the sentence under it.
    assert_eq!(
        d.shell_mut()
            .dispatch("props.row", &json!({"to": "connection/derived.csa"})),
        Outcome::Done
    );
    let out = d.shell_mut().dispatch("props.input", &json!({"text": "2"}));
    match out {
        Outcome::Failed { message } => {
            assert!(
                message.starts_with("This is set by the part or type of cable -1W1"),
                "{message}"
            );
        }
        other => panic!("{other:?}"),
    }
    d.input(&Input::Hover { at: (4, 4) });
    d.settle();
    let button = d
        .find("Change it at cable -1W1")
        .expect("the button under the row");
    d.input(&click(button));
    d.settle();
    let sheet = d.shell_mut().property_grid().sheet().expect("a sheet").clone();
    assert_eq!(sheet.header.title, "-1W1", "the cable's sheet");
    assert_eq!(
        d.shell_mut().properties_row().as_deref(),
        Some("device/parts"),
        "its Parts row"
    );
    d.shell_mut().shutdown();
}

/// Cable… on several wires asked no length and read otherwise than a bus line's form. Now its
/// rows are the bus line's (tag, cable type, length, then the cores), the Length row says it can wait and what then
/// reports it, and a length typed is the cable's.
#[test]
fn the_cable_form_asks_the_length_as_a_bus_lines_does() {
    let tmp = Tmp::new();
    let mut d = new_project(&tmp);
    let pixel = two_wires(&mut d);
    select_both(&mut d, &pixel);
    assert_eq!(
        d.shell_mut().dispatch("cable.from_wires", &json!({})),
        Outcome::Done
    );
    d.settle();
    let Some(Dialog::Form(form)) = d.shell_mut().dialog().cloned() else {
        panic!("the Cable form");
    };
    let names: Vec<&str> = form.fields.iter().map(|f| f.name.as_ref()).collect();
    assert_eq!(names, ["part", "tag", "type", "length", "pre_assembled"]);
    let note = d.shell_mut().form_note(&form, "length").unwrap_or_default();
    assert!(note.contains("Check project"), "{note}");
    // A cable part without an outer diameter says under it that no gland is proposed for the cable, before it is made;
    // no part, and a cable whose maker made its ends, which is asked no gland, say nothing.
    let said = |d: &mut Driver, part: &str, tick: &str| {
        d.shell_mut().set_form_field("part", part);
        d.shell_mut().set_form_field("pre_assembled", tick);
        d.settle();
        let Some(Dialog::Form(form)) = d.shell_mut().dialog().cloned() else {
            panic!("the Cable form");
        };
        d.shell_mut().form_note(&form, "part")
    };
    assert_eq!(said(&mut d, "", "false"), None);
    assert_eq!(said(&mut d, "EW-GEN-CBL-6", "false"), None, "6.5 mm");
    let note = said(&mut d, "EW-GEN-CBL-7", "false").unwrap_or_default();
    assert!(
        note.contains("outer diameter") && note.contains("gland"),
        "{note}"
    );
    assert_eq!(said(&mut d, "EW-GEN-CBL-7", "true"), None);
    assert_eq!(said(&mut d, "", "false"), None);
    d.shell_mut().set_form_field("length", "7.5");
    assert_eq!(d.shell_mut().submit_form(), Outcome::Done);
    d.settle();
    let world = d.shell_mut().world_for_tests().expect("a project");
    let lengths: Vec<String> = ew_commands::rows::model_lines(&world.model)
        .expect("lines")
        .into_iter()
        .map(|(_, l)| l)
        .filter(|l| l.contains("\"cable\":{\"length\""))
        .collect();
    assert!(
        lengths.iter().any(|l| l.contains("\"manual\":7500000000")),
        "{lengths:?}"
    );
}
