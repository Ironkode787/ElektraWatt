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

/// FT-2370: a Save in Parts refused by the project's update command reports the command's refusal in window words,
/// never `" could not be written: command ..."` or with a missing library/file name.
#[test]
fn refused_part_save_reports_refusal_in_window_words_without_unnamed_write() {
    let tmp = Tmp::new("own-parts-save-refusal");
    let mut s = blank_project(&tmp);
    done(&mut s, "parts.new", json!({"start": "module"}));
    for (field, value) in [
        ("manufacturer", "Example"),
        ("part_number", "DI-4S"),
        ("plc.kind", "di"),
        ("plc.count", "4"),
        ("plc.pin_of", "{n+1}"),
        ("plc.l_plus", "L+"),
        ("plc.m", "M"),
    ] {
        done(&mut s, "parts.field", json!({"field": field, "value": value}));
    }
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "tool.place", json!({}));
    done(&mut s, "place.pick", json!({"part": "DI-4S"}));
    for k in [(20, 20), (40, 30)] {
        let p = grid_point(&s, k);
        cursor(&mut s, p);
        done(&mut s, "canvas.activate", json!({}));
    }
    done(&mut s, "tool.select", json!({}));
    let p = grid_point(&s, (60, 50));
    cursor(&mut s, p);
    done(&mut s, "tool.place", json!({}));
    done(
        &mut s,
        "place.pick",
        json!({"part": "EW-GEN-PB-1", "letter": "S"}),
    );
    done(&mut s, "canvas.activate", json!({"alt": true}));
    done(&mut s, "tool.select", json!({}));
    let t = tables(&s);
    let from = t.cps.iter().find(|c| c.label.ends_with(":L+")).expect("L+").at;
    let to = t.cps.iter().find(|c| c.label.ends_with(":13")).expect("13").at;
    done(&mut s, "tool.wire", json!({}));
    for at in [from, to] {
        cursor(&mut s, at);
        done(&mut s, "canvas.activate", json!({}));
    }
    done(&mut s, "tool.select", json!({}));
    done(&mut s, "parts.open", json!({"part": "DI-4S"}));
    done(&mut s, "parts.field", json!({"field": "plc.l_plus", "value": ""}));
    done(&mut s, "parts.field", json!({"field": "plc.m", "value": ""}));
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
