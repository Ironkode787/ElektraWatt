// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A remote I/O head made in Parts as a box of its own pins, then given a station's channels (doc 07 §5.4): its own
//! pin PE stays the person's, added, named and removed with the pins beside the channels', and Ready for follows the
//! pins as they are typed.

use crate::common::{Tmp, done};
use ew_viewmodel::ew_api::library::LibraryTiers;
use ew_viewmodel::ew_api::part_fields::{Feature, Readiness};
use ew_viewmodel::shell::{Mode, ShellModel};
use serde_json::json;

fn sheet(s: &ShellModel) -> &ew_viewmodel::shell::parts::parts_place::OpenSheet {
    s.parts_place()
        .and_then(|p| p.sheet.as_ref())
        .expect("a part open")
}

/// Whether Ready for says the Clamp check has no pins to read.
fn clamp_check_sees_no_pins(s: &ShellModel) -> bool {
    sheet(s)
        .ready
        .iter()
        .any(|r| r.feature == Feature::ClampFit && matches!(r.state, Readiness::NotHere(_)))
}

#[test]
fn a_station_keeps_its_own_pin_and_ready_for_follows_the_pins() {
    let tmp = Tmp::new("station-own-pins");
    let mine = LibraryTiers::under(&tmp.0.join("data"), &tmp.0.join("cache"), Vec::new(), Vec::new());
    let mut s = ShellModel::new(Mode::Headless, tmp.config().with_libraries(Some(mine)));
    crate::common::make_project(&mut s, &tmp.0.join("p.ew"), &[]);
    done(&mut s, "parts.new", json!({"start": "box"}));
    for (field, value) in [("manufacturer", "Example"), ("part_number", "RIO-16")] {
        done(&mut s, "parts.field", json!({"field": field, "value": value}));
    }
    assert!(clamp_check_sees_no_pins(&s), "no pins yet");
    for name in ["L+", "M"] {
        done(&mut s, "part.pin", json!({"add": true, "name": name}));
    }
    assert!(
        !clamp_check_sees_no_pins(&s),
        "Ready for reads the pins as they are added"
    );
    // A box with pins is drawn as a box: What it is asks nothing (its warning stood with no field to mend it).
    let what_it_is: Vec<&str> = (sheet(&s).lacks.iter())
        .flat_map(|l| l.fields.iter().map(|f| f.path))
        .filter(|p| p.starts_with("function_template"))
        .collect();
    assert!(what_it_is.is_empty(), "{what_it_is:?}");
    for (field, value) in [
        ("plc.role", "station"),
        ("plc.kind", "di"),
        ("plc.count", "16"),
        ("plc.pin_of", "{n+1}"),
        ("plc.l_plus", "L+"),
        ("plc.m", "M"),
    ] {
        done(&mut s, "parts.field", json!({"field": field, "value": value}));
    }
    // PE added beside the channels: the person's own pin, named and given what it carries.
    done(&mut s, "part.pin", json!({"add": true, "name": "PE"}));
    let pe = sheet(&s)
        .sheet
        .pins
        .iter()
        .find(|p| p.name == "PE")
        .map(|p| p.idx)
        .expect("PE");
    done(&mut s, "part.pin", json!({"pin": pe, "role": "pe"}));
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "parts.back", json!({}));
    done(&mut s, "parts.open", json!({"part": "RIO-16"}));
    let pins: Vec<(String, String)> = sheet(&s)
        .sheet
        .pins
        .iter()
        .map(|p| (p.name.clone(), p.role.clone()))
        .collect();
    assert!(pins.contains(&("PE".to_owned(), "pe".to_owned())), "{pins:?}");
    assert!(
        pins.iter().any(|(n, _)| n == "16"),
        "the channels' pins: {pins:?}"
    );
    // A channel's pin is the form's: its name is changed under PLC.
    let one = sheet(&s)
        .sheet
        .pins
        .iter()
        .find(|p| p.name == "1")
        .map(|p| p.idx)
        .expect("1");
    assert!(!matches!(
        s.dispatch("part.pin", &json!({"pin": one, "name": "IN1"})),
        ew_viewmodel::shell::Outcome::Done
    ));
}
