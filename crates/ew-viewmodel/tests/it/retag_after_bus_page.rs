// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A station placed first on a bus page takes its tag from that page; its box placed later on a schematic page takes
//! that page's, as a device's tag names the page that draws its main function. The tag changes, and the toast
//! says so with both tags and why.

use crate::common::{self, Tmp, cursor, done, grid_point, new_project, tables, toast};
use ew_viewmodel::navigators::NavKind;
use ew_viewmodel::shell::{Mode, ShellModel};
use serde_json::json;

/// Two corners of a box at grid indices `a` and `b` of the page shown.
fn two_corners(s: &mut ew_viewmodel::shell::ShellModel, a: (i64, i64), b: (i64, i64)) {
    for k in [a, b] {
        let p = grid_point(s, k);
        cursor(s, p);
        done(s, "canvas.activate", json!({}));
    }
}

#[test]
fn a_station_s_box_on_a_schematic_page_says_its_new_tag() {
    let tmp = Tmp::new("retag-after-bus-page");
    let mut s = new_project(&tmp);
    done(
        &mut s,
        "page.new",
        json!({"folio": "102", "type": "bus_topology", "title": "Bus"}),
    );
    done(&mut s, "page.goto", json!({"folio": "102"}));
    done(&mut s, "tool.place", json!({}));
    done(&mut s, "place.pick", json!({"part": "EW-GEN-CPU-2"}));
    // On the bus page the station is its bus symbol: one click (its rack then opens in a tab).
    let p = grid_point(&s, (10, 10));
    cursor(&mut s, p);
    done(&mut s, "canvas.activate", json!({}));
    done(&mut s, "page.goto", json!({"folio": "102"}));
    let station = tables(&s)
        .reps
        .iter()
        .find_map(|r| r.device.filter(|_| r.rep_type == "topology"))
        .expect("the station's bus symbol");
    done(&mut s, "page.goto", json!({"folio": "101"}));
    done(&mut s, "plc.module_place", json!({"device": station.to_string()}));
    two_corners(&mut s, (10, 10), (24, 22));
    let said = toast(&s);
    let (pair, why) = said.split_once(": ").unwrap_or_else(|| panic!("{said:?}"));
    let (was, now) = pair.split_once(" is now ").unwrap_or_else(|| panic!("{said:?}"));
    assert_ne!(was, now, "{said}");
    assert_eq!(
        why,
        "a device takes its tag from the page that draws its own box, not from a bus page, which shows its interfaces."
    );
}

/// A parts librarian's run: his own remote I/O head stood on a bus page; placing the same part from the device browser
/// on a schematic page made a second station with addresses of its own. The browser asks first, as it does on a bus
/// page: "Put <station> here" chosen, and the box drawn there is that station's (its tag follows the page), no second
/// station; once it is drawn, the part places a new one without asking.
#[test]
fn a_station_on_a_bus_page_is_offered_when_its_part_is_placed_on_a_schematic_page() {
    use ew_viewmodel::navigators::{NavKind, NavRole};
    use ew_viewmodel::shell::{Dialog, Mode, ShellModel};
    let tmp = Tmp::new("station-offered-on-schematic");
    let mut s = ShellModel::new(Mode::Gui, tmp.config());
    crate::common::make_project(&mut s, &tmp.0.join("p.ew"), &[]);
    // The person's own head station: sixteen inputs and a PROFINET port, made in Parts.
    done(&mut s, "parts.new", json!({"start": "cpu"}));
    for (field, value) in [
        ("manufacturer", "Example"),
        ("part_number", "RIO-16"),
        ("plc.role", "station"),
        ("plc.kind", "di"),
        ("plc.count", "16"),
        ("plc.pin_of", "{n+1}"),
    ] {
        done(&mut s, "parts.field", json!({"field": field, "value": value}));
    }
    done(&mut s, "parts.save", json!({}));
    assert!(s.dialog().is_none(), "saved: {:?}", s.dialog());
    for (folio, kind) in [("102", "bus_topology"), ("101", "multi_line")] {
        done(
            &mut s,
            "page.new",
            json!({"folio": folio, "type": kind, "title": folio}),
        );
    }
    done(&mut s, "page.goto", json!({"folio": "102"}));
    done(&mut s, "place.pick", json!({"part": "RIO-16"}));
    let p = grid_point(&s, (10, 10));
    cursor(&mut s, p);
    done(&mut s, "canvas.activate", json!({}));
    done(&mut s, "tool.select", json!({}));
    let stations = |s: &ShellModel| -> Vec<String> {
        s.shown_rows(NavKind::Plc)
            .into_iter()
            .filter(|r| r.role == NavRole::Station.word())
            .map(|r| r.key)
            .collect()
    };
    done(&mut s, "navigator.show", json!({"kind": "plc"}));
    assert_eq!(stations(&s).len(), 1, "the head on the bus page");
    let station = tables(&s)
        .reps
        .iter()
        .find_map(|r| r.device.filter(|_| r.rep_type == "topology"))
        .expect("the station's bus symbol");
    // On the schematic page the device browser asks before it makes a second station.
    let browse = |s: &mut ShellModel| {
        done(s, "tool.place_part", json!({}));
        done(s, "picker.filter", json!({"text": "RIO-16"}));
        done(s, "picker.choose", json!({}));
    };
    done(&mut s, "page.goto", json!({"folio": "101"}));
    browse(&mut s);
    let (options, chosen) = match s.dialog() {
        Some(Dialog::Form(f)) if f.action == "bus.put_station" => {
            (f.fields[0].options.clone(), f.fields[0].value.clone())
        }
        other => panic!("no Put a station form: {other:?}"),
    };
    assert_eq!(chosen, station.to_string(), "{options:?}");
    assert!(
        options.iter().any(|(v, w)| v == "new" && w == "A new station"),
        "{options:?}"
    );
    // Put here: the station's box on the pointer, placed with one click.
    done(&mut s, "bus.put_station", json!({"station": station.to_string()}));
    assert!(s.dialog().is_none());
    two_corners(&mut s, (10, 10), (30, 22));
    done(&mut s, "tool.select", json!({}));
    assert_eq!(stations(&s).len(), 1, "no second station");
    assert!(
        tables(&s).reps.iter().any(|r| r.device == Some(station)),
        "its box stands on the schematic page"
    );
    // Drawn now, the part places a new station without asking.
    browse(&mut s);
    assert!(s.dialog().is_none(), "{:?}", s.dialog());
    assert_eq!(s.tool().name(), "black_box");
}

/// A relay whose contact was drawn first takes the tag of the page its coil is placed on, and the placement says the new
/// tag. The relay's own row, dropped
/// on a page, says which row to drag instead of naming a station.
#[test]
fn placing_a_coil_says_the_tag_its_relay_takes() {
    let tmp = Tmp::new("coil-retag");
    let mut s = tmp.new_project_in(
        Mode::Headless,
        &[
            ("101", "multi_line", "multi_line"),
            ("102", "multi_line", "multi_line"),
        ],
    );
    let place = |s: &mut ShellModel, folio: &str, params: serde_json::Value| {
        done(s, "page.goto", json!({ "folio": folio }));
        done(s, "place.pick", params);
        let at = common::grid_point(s, (30, 20));
        common::cursor(s, at);
        done(s, "canvas.activate_alt", json!({}));
        done(s, "tool.select", json!({}));
    };
    place(&mut s, "101", json!({"part": "EW-GEN-RLY-1", "template": 1}));
    assert!(
        !common::toast(&s).contains("is now"),
        "a new device's tag did not change"
    );
    done(&mut s, "navigator.show", json!({"kind": "devices"}));
    let t = s
        .nav(NavKind::Devices)
        .and_then(|n| n.table())
        .expect("Devices")
        .clone();
    let coil = t
        .nodes
        .iter()
        .find_map(ew_viewmodel::navigators::undrawn_function);
    let relay = common::tables(&s).reps[0].device.expect("the relay").to_string();
    let message = common::failed(&mut s, "bus.put_station", json!({ "station": relay }));
    assert!(
        message.starts_with("The row of -101K1 is the whole device"),
        "{message}"
    );
    place(
        &mut s,
        "102",
        json!({ "function": coil.expect("the coil").to_string() }),
    );
    let said = common::toast(&s);
    assert!(
        said.contains("-101K1 is now -102K1: a tag follows the page its device is drawn on."),
        "{said}"
    );
}
