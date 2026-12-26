// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Auto-fill rail lets the person choose which devices go on the rail. Its form lists the cabinet's unplaced
//! devices and the devices without a location: those whose part mounts on a rail ticked, the others with the reason and
//! without a tick; they are neither given the cabinet's location nor placed. A script names the devices or takes the
//! ticked ones.

use crate::common;

use common::{Tmp, done};
use ew_api::output::{PanelTables, Uuid};
use ew_viewmodel::shell::{Dialog, Mode, Outcome, ShellModel};
use serde_json::json;

fn panel(s: &ShellModel) -> std::sync::Arc<PanelTables> {
    s.panel_tables().expect("a panel page with a surface view")
}

/// The sample's devices printed as `tags` (the IDs are the fixture's, alike in every copy).
fn devices(tmp: &Tmp, tags: &[&str]) -> Vec<Uuid> {
    let (session, _) = ew_api::Session::open_read_only(&tmp.sample_copy(), "test").expect("the sample");
    tags.iter()
        .map(|tag| {
            session
                .resolve_reference(&format!("tag:{tag}"))
                .unwrap_or_else(|_| panic!("{tag}"))
        })
        .collect()
}

/// Whether `tag` stands on the page.
fn placed(s: &ShellModel, tag: &str) -> bool {
    panel(s).placements.iter().any(|p| p.tag == tag)
}

/// Whether `tag` waits in the cabinet's Unplaced devices: it has the cabinet's location and no placement.
fn in_cabinet(s: &ShellModel, tag: &str) -> bool {
    panel(s).unplaced.iter().any(|u| u.label == tag)
}

/// 902 with the breakers -102F1 and -103F1 taken off rail 1, and -103F1, the position switch -104B1 and the cylinder
/// -201M1 without a location; the rail -103F1 stood on (rail 1, which has room for both breakers).
fn set_up(tmp: &Tmp, s: &mut ShellModel) -> String {
    let t = panel(s);
    let rail = t
        .placements
        .iter()
        .find(|p| p.tag == "-103F1")
        .and_then(|p| p.carrier)
        .and_then(|c| t.carrier(c))
        .map(|c| c.label.english())
        .expect("-103F1 on a rail");
    for tag in ["-102F1", "-103F1"] {
        let p = t.placements.iter().find(|p| p.tag == tag).expect(tag).id;
        done(
            s,
            "command.run",
            json!({"cmd": "layout.remove", "params": {"placement": p.to_string()}}),
        );
    }
    let targets: Vec<String> = devices(tmp, &["-103F1", "-104B1", "-201M1"])
        .iter()
        .map(ToString::to_string)
        .collect();
    done(
        s,
        "command.run",
        json!({"cmd": "fields.set", "params": {"kind": "device", "targets": targets,
            "path": "structure.location", "value": "none"}}),
    );
    assert!(in_cabinet(s, "-102F1") && !in_cabinet(s, "-103F1"));
    rail
}

#[test]
fn the_form_ticks_the_cabinets_devices_and_leaves_the_field_unticked() {
    let tmp = Tmp::new("fill-choice");
    let mut s = tmp.sample_in(Mode::Gui, true, "902");
    let rail = set_up(&tmp, &mut s);
    done(&mut s, "layout.auto_fill_rail", json!({"rail": rail}));
    let Some(Dialog::Form(form)) = s.dialog().cloned() else {
        panic!("{:?}", s.dialog())
    };
    // With devices to tick the dialog says which are ticked, and Fill can be pressed.
    let spec = ew_viewmodel::dialogs::spec(&Dialog::Form(form.clone()), &s);
    let ticked = ew_viewmodel::strings::text(ew_viewmodel::key!("auto-fill-devices-all"));
    assert_eq!(
        (spec.body.as_slice(), spec.primary.disabled),
        (&[ticked.to_owned()][..], None)
    );
    let table = form.table.expect("the devices with their ticks");
    let tick = |tag: &str| {
        table
            .rows
            .iter()
            .find(|r| r.key.split(':').next() == Some(tag))
            .map(|r| r.cells[0] == "yes")
            .unwrap_or_else(|| panic!("{tag} is listed: {:?}", table.rows))
    };
    assert!(tick("-102F1"), "the cabinet's own breaker");
    assert!(
        tick("-103F1"),
        "a breaker without a location whose part goes on the rail"
    );
    assert!(!tick("-104B1"), "a position switch: its part mounts on no rail");
    assert!(
        !table.rows.iter().any(|r| r.key == "-201M1"),
        "a cylinder stands on the machine: no rail takes it"
    );

    assert_eq!(s.submit_form(), Outcome::Done);
    // -103F1 is placed in the cabinet's space, so it took the cabinet's location (the fill places no other).
    assert!(placed(&s, "-102F1") && placed(&s, "-103F1"));
    assert!(!placed(&s, "-104B1") && !placed(&s, "-201M1"));
    assert!(!in_cabinet(&s, "-104B1"), "the field device took no location");
    // The location and the fill are one undo step.
    done(&mut s, "edit.undo", json!({}));
    // Its page is the layout page it placed on: the Undo stays there.
    assert_eq!(s.current_folio(), Some("902"));
    assert!(!placed(&s, "-103F1") && !in_cabinet(&s, "-103F1"));
    assert!(in_cabinet(&s, "-102F1"));
    s.shutdown();
}

/// Give location… lists a cylinder for the sensors on it, which stand where it stands, and starts it unticked as it is on
/// the machine; the sensors themselves are not listed.
#[test]
fn give_location_lists_the_cylinder_for_its_sensors() {
    let tmp = Tmp::new("locate-machine");
    let mut s = tmp.sample_in(Mode::Gui, true, "902");
    set_up(&tmp, &mut s);
    done(&mut s, "layout.locate_devices", json!({}));
    let rows = common::form(&s).table.expect("the devices").rows;
    let listed: Vec<(&str, bool)> = (rows.iter())
        .map(|r| (r.key.as_str(), r.cells[0] == ew_viewmodel::shell::TICKED))
        .collect();
    assert_eq!(listed, [("-103F1", true), ("-104B1", false), ("-201M1", false)]);
    s.shutdown();
}

/// Only a device whose part is known to mount on a rail can be ticked. One whose part, made by the person himself, does
/// not say what it mounts on, and one screwed to the plate, stand in the list with the reason and cannot be ticked;
/// a script that names one is refused in the same words.
#[test]
fn a_part_not_known_to_mount_on_a_rail_is_listed_with_the_reason() {
    let tmp = Tmp::new("fill-unknown");
    let mut s = tmp.sample_in(Mode::Gui, true, "902");
    let rail = set_up(&tmp, &mut s);
    for (tag, own, mount) in [("-102F1", "MY-MCB", ""), ("-103F1", "MY-BLOCK", "screw")] {
        common::own_open(&mut s, "EW-GEN-MCB-1", own);
        done(
            &mut s,
            "parts.field",
            json!({"field": "mech.mount_kind", "value": mount}),
        );
        done(&mut s, "parts.save", json!({}));
        done(&mut s, "parts.back", json!({}));
        done(&mut s, "select.set", json!({"refs": [format!("tag:{tag}")]}));
        common::give_part(&mut s, own);
    }
    done(&mut s, "page.goto", json!({"folio": "902"}));
    done(&mut s, "layout.auto_fill_rail", json!({"rail": rail}));
    let rows = common::form(&s).table.expect("the devices").rows;
    let unknown = "-102F1: its part MY-MCB does not say what it mounts on: set Mounts on in Parts";
    for said in [unknown, "-103F1: screw-mounted, not on a rail"] {
        let i = (rows.iter().position(|r| r.key == said)).unwrap_or_else(|| panic!("{said}: {rows:?}"));
        s.set_form_table_cell(i, Some(0), ew_viewmodel::shell::TICKED);
        assert_ne!(
            common::form(&s).table.unwrap().rows[i].cells[0],
            ew_viewmodel::shell::TICKED,
            "{said}"
        );
    }
    let Outcome::Failed { message } = s.submit_form() else {
        panic!("nothing can be ticked")
    };
    assert!(
        message.contains("no unplaced device with a part that"),
        "{message}"
    );
    done(&mut s, "ui.dismiss", json!({}));
    let params = json!({"rail": rail, "order": "dt", "devices": ["-102F1"]});
    let Outcome::Failed { message } = s.dispatch("layout.auto_fill_rail", &params) else {
        panic!("refused")
    };
    assert_eq!(message, unknown);
    assert!(!placed(&s, "-102F1") && !placed(&s, "-103F1"));
    s.shutdown();
}

#[test]
fn a_script_names_the_devices_or_takes_the_guess() {
    let tmp = Tmp::new("fill-script");
    let mut s = tmp.sample_in(Mode::Headless, true, "902");
    let rail = set_up(&tmp, &mut s);
    // Named: only -103F1, which takes the cabinet's location with it.
    done(
        &mut s,
        "layout.auto_fill_rail",
        json!({"rail": rail, "order": "dt", "devices": ["-103F1"]}),
    );
    assert!(placed(&s, "-103F1") && !placed(&s, "-102F1"));
    // A device it does not offer (now placed) is refused in words.
    let Outcome::Failed { message } = s.dispatch(
        "layout.auto_fill_rail",
        &json!({"rail": rail, "order": "dt", "devices": ["-103F1"]}),
    ) else {
        panic!("a placed device is refused")
    };
    assert!(
        message.starts_with("Auto-fill rail cannot place -103F1 here"),
        "{message}"
    );
    // The guess: -102F1, and not the field devices.
    done(
        &mut s,
        "layout.auto_fill_rail",
        json!({"rail": rail, "order": "dt"}),
    );
    assert!(placed(&s, "-102F1"));
    assert!(!placed(&s, "-104B1") && !placed(&s, "-201M1"));
    assert!(!in_cabinet(&s, "-201M1"));
    s.shutdown();
}

/// With every device of the cabinet placed there is nothing to tick: the dialog says so, its Fill cannot be pressed, and
/// a script is refused in the same words (it was told to tick the devices that go on the rail).
#[test]
fn with_nothing_to_offer_the_fill_says_so_and_cannot_be_pressed() {
    let tmp = Tmp::new("fill-nothing");
    let mut s = tmp.sample_in(Mode::Gui, true, "902");
    done(&mut s, "layout.auto_fill_rail", json!({}));
    let dialog = s.dialog().cloned().expect("the dialog");
    let spec = ew_viewmodel::dialogs::spec(&dialog, &s);
    let why = spec.primary.disabled.clone().expect("Fill cannot be pressed");
    assert!(why.ends_with(" is already placed."), "{why}");
    assert_eq!(spec.body, std::slice::from_ref(&why));
    done(&mut s, "ui.dismiss", json!({}));
    let Outcome::Failed { message } = s.dispatch("layout.auto_fill_rail", &json!({"order": "dt"})) else {
        panic!("nothing to place is refused")
    };
    assert_eq!(message, why);
    s.shutdown();
}
