// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A part of one's own made through the actions of Parts (`parts.new`, `parts.field`, `parts.save`) on new projects:
//! a module part that nothing draws is listed greyed in the next project's station catalogue. Not here: making parts
//! in the window by clicks and keys, placing them and their buses (`ew-ui`'s `own_parts.rs`).

use crate::common::{Tmp, cursor, done, failed, grid_point, new_project as blank_project, tables};
use ew_viewmodel::ew_api::library::LibraryTiers;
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
    let why = "Not offered: nothing draws this part, as it has no pins. In Parts, give it a Pin pattern or \
               its supply pins under PLC, then save it";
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
    assert_eq!(shown(&s), is("piece", Some("Sold by is now Piece")));
    set(&mut s, "unit", "m");
    assert_eq!(shown(&s), is("m", Some("Pre-assembled is now off")));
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

/// FT-2255: a variant row left without its name is refused on Save in words that name the value and the row.
#[test]
fn a_variant_row_left_without_its_name_is_refused_naming_it() {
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
    s.shutdown();
}

/// A part of his own, the input card DI-4S, placed with its supply pin L+ wired to a pushbutton, opened in Parts with its
/// supply pins taken away: a Save the project refuses (the wire would lose its pin).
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

/// FT-2370: a Save in Parts refused by the project's update command reports the command's refusal in window words,
/// never `" could not be written: command ..."` or with a missing library/file name.
#[test]
fn refused_part_save_reports_refusal_in_window_words_without_unnamed_write() {
    let tmp = Tmp::new("own-parts-save-refusal");
    let mut s = blank_project(&tmp);
    take_a_wired_pin_away(&mut s);
    let words = failed(&mut s, "parts.save", json!({}));
    assert!(!words.starts_with(' '), "leading space / missing name: {words:?}");
    assert!(
        !words.contains("could not be written") && !words.contains("command `"),
        "raw write/command leak: {words:?}"
    );
    assert!(
        words.starts_with("The update takes away pins that something is connected to;")
            || words.starts_with("the update takes away pins that something is connected to;"),
        "{words:?}"
    );
    s.shutdown();
}

/// Every file under `dir` with its bytes, in a fixed order: what My parts holds on disk.
fn files(dir: &std::path::Path) -> Vec<(std::path::PathBuf, Vec<u8>)> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else {
                out.push((p.clone(), std::fs::read(&p).unwrap_or_default()));
            }
        }
    }
    out.sort();
    out
}

/// Save and change is all or nothing (doc 07 §5.4): where the project would refuse the change (a pin that goes while a
/// wire is on it), the question says it in the error colour, naming the pin, and its button stands greyed; a confirmed
/// Save is refused in the same words; nothing is written to My parts or the project. Save was refused on the sheet,
/// with no question that said what the change was.
#[test]
fn a_save_the_project_refuses_asks_greyed_and_writes_nothing() {
    let tmp = Tmp::new("own-parts-save-blocked");
    let mine = LibraryTiers::under(&tmp.0.join("data"), &tmp.0.join("cache"), Vec::new(), Vec::new());
    let mut s = new_project(&tmp, mine, "p.ew");
    take_a_wired_pin_away(&mut s);
    let before = (s.revision(), files(&tmp.0.join("data")));
    assert!(matches!(
        s.dispatch("parts.save", &json!({})),
        Outcome::Refused { .. }
    ));
    let dialog = s.dialog().expect("Save asks first");
    let spec = ew_viewmodel::dialogs::spec(dialog, &s);
    let why = spec
        .primary
        .disabled
        .clone()
        .expect("Save and change stands greyed");
    assert!(why.contains(":L+"), "names the pin: {why}");
    assert_eq!(
        s.dialog_refusal().as_deref(),
        Some(why.as_str()),
        "said in the error colour"
    );
    let words = failed(&mut s, "parts.save", json!({"confirm": true}));
    assert_eq!(words, why, "a confirmed Save is refused in the same words");
    assert_eq!(
        (s.revision(), files(&tmp.0.join("data"))),
        before,
        "nothing is written"
    );
    s.shutdown();
}
