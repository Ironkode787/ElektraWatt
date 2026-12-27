// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A part of one's own made through the actions of Parts (`parts.new`, `parts.field`, `parts.save`) on new projects:
//! a module part that nothing draws is listed greyed in the next project's station catalogue. Not here: making parts
//! in the window by clicks and keys, placing them and their buses (`ew-ui`'s `own_parts.rs`).

use crate::common::{Tmp, cursor, done, files, grid_point, own_open, tables};
use ew_viewmodel::ew_api::library::LibraryTiers;
use ew_viewmodel::shell::typed::Field;
use ew_viewmodel::shell::{Mode, Outcome, ShellModel};
use serde_json::{Value, json};

/// A shell in the window's mode with the libraries `tiers`, on a new project `name` from the built-in template.
fn new_project(tmp: &Tmp, tiers: LibraryTiers, name: &str) -> ShellModel {
    let mut s = ShellModel::new(Mode::Gui, tmp.config().with_libraries(Some(tiers)));
    crate::common::make_project(&mut s, &tmp.0.join(name), &[]);
    s
}

/// A module part that nothing draws (its channels have no pins, so Parts gave it no function), in a library
/// installed for the next project, which holds no copy of it: the station's catalogue lists it greyed with what to do
/// in Parts, not left out silently, and taking it is refused with the same words. The library is the first
/// project's My parts, installed as the installation's own.
#[test]
fn a_module_part_nothing_draws_is_listed_greyed_with_what_to_do() {
    let tmp = Tmp::new("own-parts-unfit");
    let mine = LibraryTiers::under(&tmp.0.join("data"), &tmp.0.join("cache"), Vec::new(), Vec::new());
    let mut s = new_project(&tmp, mine, "p.ew");
    done(&mut s, "parts.new", json!({"start": "module"}));
    for (field, value) in [
        ("manufacturer", "Acme"),
        ("part_number", "DI-NP"),
        ("description", "Input card without pins"),
        ("plc.kind", "di"),
        ("plc.count", "8"),
        ("plc.pin_of", ""),
    ] {
        done(&mut s, "parts.field", json!({"field": field, "value": value}));
    }
    done(&mut s, "parts.save", json!({}));
    assert!(s.dialog().is_none(), "saved: {:?}", s.dialog());
    s.shutdown();
    drop(s);
    let installed = vec![tmp.0.join("data").join("libraries")];
    let tiers = LibraryTiers::under(&tmp.0.join("next"), &tmp.0.join("cache"), installed, Vec::new());
    let mut s = new_project(&tmp, tiers, "q.ew");
    let world = s.world_for_tests().expect("a project");
    let held = ew_commands::rows::model_lines(&world.model)
        .expect("every record has a JSON form")
        .into_iter()
        .filter_map(|(_, line)| serde_json::from_str::<Value>(&line).ok())
        .any(|v| v["part_number"] == "DI-NP");
    assert!(!held, "the next project holds no copy of it");
    done(&mut s, "plc.new_station", json!({}));
    done(&mut s, "plc.rack_add", json!({"part": "EW-GEN-CPU-1"}));
    let why = "This part cannot be drawn because it has no pins. In Parts, enter a Pin pattern or the supply pins under PLC, then save it.";
    let listed = s
        .station_catalogue()
        .into_iter()
        .find(|p| p.number == "DI-NP")
        .expect("the station's catalogue lists DI-NP");
    assert_eq!(listed.unfit.as_deref(), Some(why));
    assert_eq!(
        s.dispatch("plc.rack_add", &json!({"part": "DI-NP"})),
        Outcome::Failed {
            message: why.to_owned()
        }
    );
    s.shutdown();
}

/// Doc 08 §7.3: on a new cable part the tick Pre-assembled and Sold by the metre never stand together, and the sheet says
/// under the tick which of them the other changed. Doc 08 §7.2: a bus cable, whose cores have no cross-section, is
/// described by its series, once.
#[test]
fn a_new_cable_s_tick_and_sold_by_follow_each_other_and_say_so() {
    let tmp = Tmp::new("own-parts-cable-tick");
    let mine = LibraryTiers::under(&tmp.0.join("data"), &tmp.0.join("cache"), Vec::new(), Vec::new());
    let mut s = new_project(&tmp, mine, "p.ew");
    done(&mut s, "parts.new", json!({"start": "cable"}));
    let set = |s: &mut ShellModel, field: &str, value: &str| {
        done(s, "parts.field", json!({"field": field, "value": value}));
    };
    let shown = |s: &ShellModel| {
        let open = s.parts_place().and_then(|p| p.sheet.as_ref()).expect("the part");
        let line = ew_viewmodel::shell::parts_place_state::tick_and_unit_says(&open.sheet);
        let words = line.map(|l| l.line.split(':').next().unwrap_or_default().to_owned());
        (open.sheet.text("unit").to_owned(), words)
    };
    let is = |unit: &str, says: Option<&str>| (unit.to_owned(), says.map(str::to_owned));
    let tick = "sections.cable.pre_assembled";
    assert_eq!(shown(&s), is("m", None));
    set(&mut s, tick, "true");
    assert_eq!(
        shown(&s),
        is(
            "piece",
            Some("Sales unit is now Piece. A pre-assembled cable is bought whole, not cut from the reel.")
        )
    );
    set(&mut s, "unit", "m");
    assert_eq!(
        shown(&s),
        is(
            "m",
            Some("Pre-assembled is now off. A cable sold by the metre is cut from the reel.")
        )
    );
    for (field, value) in [
        ("manufacturer", "Acme"),
        ("part_number", "BUS-1"),
        ("type_designation", "Bus lead"),
        ("cable.bus", "profibus_dp"),
    ] {
        set(&mut s, field, value);
    }
    done(&mut s, "parts.save", json!({}));
    assert!(s.dialog().is_none(), "saved: {:?}", s.dialog());
    let open = s.parts_place().and_then(|p| p.sheet.as_ref()).expect("the part");
    let said = open.sheet.text("description");
    assert!(said.starts_with("Bus lead \u{b7} "), "{said}");
    s.shutdown();
}

/// FT-2255, FT-2815: a variant row left without its name, and one with the key of another, are refused on Save in words that
/// name the value and the row; rows typed in any order are saved, and the sheet shows them in the order of their keys.
#[test]
fn a_variant_row_is_refused_by_its_place_and_saved_in_any_order() {
    let tmp = Tmp::new("own-parts-row-needs");
    let mine = LibraryTiers::under(&tmp.0.join("data"), &tmp.0.join("cache"), Vec::new(), Vec::new());
    let mut s = new_project(&tmp, mine, "p.ew");
    done(&mut s, "parts.new", json!({"start": "terminal"}));
    for (field, value) in [("manufacturer", "Acme"), ("part_number", "TB-4")] {
        done(&mut s, "parts.field", json!({"field": field, "value": value}));
    }
    done(&mut s, "parts.row", json!({"table": "variants"}));
    done(
        &mut s,
        "parts.field",
        json!({"field": "variants[0].key", "value": "blue"}),
    );
    let words = crate::common::failed(&mut s, "parts.save", json!({}));
    assert!(words.contains("Row 1"), "{words}");
    let foot = s
        .parts_place()
        .and_then(|p| p.sheet.as_ref())
        .and_then(|o| o.foot_message());
    assert!(
        foot.as_deref()
            .is_some_and(|f| f.starts_with("Name of the variant: Row 1")),
        "{foot:?}"
    );
    let set = |s: &mut ShellModel, field: &str, value: &str| {
        done(s, "parts.field", json!({"field": field, "value": value}));
    };
    set(&mut s, "variants[0].name", "Blue");
    for (i, (key, name)) in [(1, ("beige", "Beige")), (2, ("blue", "Light blue"))] {
        done(&mut s, "parts.row", json!({"table": "variants"}));
        set(&mut s, &format!("variants[{i}].key"), key);
        set(&mut s, &format!("variants[{i}].name"), name);
    }
    let words = crate::common::failed(&mut s, "parts.save", json!({}));
    assert_eq!(
        words,
        "Row 3 has the variant blue, the same as an earlier row. Enter a different one."
    );
    set(&mut s, "variants[2].key", "azure");
    done(&mut s, "parts.save", json!({}));
    assert!(s.dialog().is_none(), "saved: {:?}", s.dialog());
    let open = s.parts_place().and_then(|p| p.sheet.as_ref()).expect("the part");
    let rows = &open.sheet.table("variants").expect("its variants").rows;
    let names: Vec<&str> = rows.iter().map(|r| r[1].as_str()).collect();
    assert_eq!(names, ["Light blue", "Beige", "Blue"]);
    // A row added and taken away again, or left empty, is nothing to save: Back asks nothing.
    let changed = |s: &ShellModel| {
        s.parts_place()
            .and_then(|p| p.sheet.as_ref())
            .expect("the part")
            .changed
    };
    done(&mut s, "parts.row", json!({"table": "variants"}));
    done(&mut s, "parts.row", json!({"table": "variants", "remove": 4}));
    assert!(!changed(&s), "added and taken away");
    done(&mut s, "parts.row", json!({"table": "variants"}));
    done(&mut s, "parts.row", json!({"table": "variants", "remove": 1}));
    assert!(changed(&s), "a variant taken away");
    done(&mut s, "parts.discard", json!({}));
    done(&mut s, "parts.row", json!({"table": "variants"}));
    done(&mut s, "parts.back", json!({}));
    s.shutdown();
}

/// A part of his own, the input card DI-4S, placed with its supply pin L+ wired to a pushbutton, opened in Parts with its
/// supply pins taken away: the wire would lose its pin.
fn take_a_wired_pin_away(s: &mut ShellModel) {
    done(s, "parts.new", json!({"start": "module"}));
    for (field, value) in [
        ("manufacturer", "Example"),
        ("part_number", "DI-4S"),
        ("plc.kind", "di"),
        ("plc.count", "4"),
        ("plc.pin_of", "{n+1}"),
        ("plc.l_plus", "L+"),
        ("plc.m", "M"),
    ] {
        done(s, "parts.field", json!({"field": field, "value": value}));
    }
    done(s, "parts.save", json!({}));
    done(s, "tool.place", json!({}));
    done(s, "place.pick", json!({"part": "DI-4S"}));
    for k in [(20, 20), (40, 30)] {
        let p = grid_point(s, k);
        cursor(s, p);
        done(s, "canvas.activate", json!({}));
    }
    done(s, "tool.select", json!({}));
    let p = grid_point(s, (60, 50));
    cursor(s, p);
    done(s, "tool.place", json!({}));
    done(s, "place.pick", json!({"part": "EW-GEN-PB-1", "letter": "S"}));
    done(s, "canvas.activate", json!({"alt": true}));
    done(s, "tool.select", json!({}));
    let t = tables(s);
    let from = t.cps.iter().find(|c| c.label.ends_with(":L+")).expect("L+").at;
    let to = t.cps.iter().find(|c| c.label.ends_with(":13")).expect("13").at;
    done(s, "tool.wire", json!({}));
    for at in [from, to] {
        cursor(s, at);
        done(s, "canvas.activate", json!({}));
    }
    done(s, "tool.select", json!({}));
    done(s, "parts.open", json!({"part": "DI-4S"}));
    done(s, "parts.field", json!({"field": "plc.l_plus", "value": ""}));
    done(s, "parts.field", json!({"field": "plc.m", "value": ""}));
}

/// Doc 14 §5.2.3 rule 8: a Save that takes away a pin a wire is on asks first and says what stays: the project's card
/// keeps its box whole with the wire, named by its device, the wire and the pin; My parts takes the change. A script is
/// refused in the same words until it confirms, and then the toast says them.
#[test]
fn a_save_that_takes_a_wired_pin_keeps_the_project_s_piece_and_says_so() {
    let tmp = Tmp::new("own-parts-save-stays");
    let mine = LibraryTiers::under(&tmp.0.join("data"), &tmp.0.join("cache"), Vec::new(), Vec::new());
    let mut s = new_project(&tmp, mine, "p.ew");
    take_a_wired_pin_away(&mut s);
    let before = (s.revision(), files(&tmp.0.join("data")));
    done(&mut s, "parts.save", json!({}));
    let dialog = s.dialog().expect("Save asks first");
    let spec = ew_viewmodel::dialogs::spec(dialog, &s);
    assert!(spec.primary.disabled.is_none(), "{:?}", spec.primary);
    let Some(ew_viewmodel::shell::Dialog::Parts(ew_viewmodel::shell::parts::dialogs::PartsDialog::SavePart(
        card,
    ))) = s.dialog()
    else {
        panic!("Save's question");
    };
    let said = ew_viewmodel::shell::parts::dialogs::save_part_lines(card).join(" ");
    let stays = |t: &str| t.contains("stays unchanged in this project") && t.contains("at pin L+");
    assert!(stays(&said) && said.contains("A1 has wire"), "{said}");
    assert_eq!((s.revision(), files(&tmp.0.join("data"))), before, "nothing yet");
    done(&mut s, "parts.save", json!({"confirm": true}));
    assert_eq!(s.revision(), before.0, "the project's copy is as it was");
    assert_ne!(files(&tmp.0.join("data")), before.1, "My parts has the change");
    let toast = s.toast().map(|t| t.text.clone()).unwrap_or_default();
    assert!(stays(&toast), "{toast}");
    s.shutdown();
}

/// A text still in a field of the sheet that gives its text when it is left is something to save: Save and Discard are
/// not greyed while it is the only change, and Save takes it (the first click on Save took the text alone, and
/// Ctrl+Enter did nothing). Every other field of the sheet gives each keystroke (`parts.field`).
#[test]
fn a_text_still_in_a_pins_field_is_something_to_save() {
    let tmp = Tmp::new("own-parts-typed");
    let mine = LibraryTiers::under(&tmp.0.join("data"), &tmp.0.join("cache"), Vec::new(), Vec::new());
    let mut s = new_project(&tmp, mine, "p.ew");
    own_open(&mut s, "EW-GEN-PSU-1", "PSU-T");
    let greyed = |s: &ShellModel, id: &str| {
        let action = ew_viewmodel::actions::find(id).expect("an action");
        action.enabled_now(s).is_err()
    };
    for (field, text) in [
        (Field::PinName { pin: 3 }, "+24V"),
        (Field::PinGives { pin: 3 }, "24 V DC"),
    ] {
        assert!(
            greyed(&s, "parts.save") && greyed(&s, "parts.discard"),
            "as saved"
        );
        s.type_text(field, text, "Pin");
        assert!(
            !greyed(&s, "parts.save") && !greyed(&s, "parts.discard"),
            "{text}"
        );
        done(&mut s, "parts.save", json!({}));
    }
    let sheet = s.parts_place().and_then(|p| p.sheet.as_ref()).expect("a sheet");
    let pin = sheet.sheet.pins.iter().find(|p| p.idx == 3).expect("the pin");
    assert_eq!((pin.name.as_str(), pin.gives.as_str()), ("+24V", "24 V DC"));
    s.shutdown();
}
