// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! An end that goes into another part's port, in the window (doc 11 §2.8): what the Drive card's Details say of a flow
//! control that screws into the cylinder, and Screw it in and Turn it round where a person meets them.

use crate::common::{Tmp, cursor, done, refused, tables, toast};
use crate::drive_cylinder::card;

use ew_viewmodel::command_bar::{MenuSpot, canvas_menu};
use ew_viewmodel::ew_api::output::TableEnd;
use ew_viewmodel::shell::{Mode, ShellModel};
use serde_json::json;

const PAGE: &str = "201";
const SPARE: &str = "-201K1-Q3";

/// The Drive card open on the spare valve, with the actuator and the flow control of these part numbers.
fn drive_with(s: &mut ShellModel, actuator: &str, flow_control: &str) {
    done(s, "select.set", json!({ "refs": [format!("tag:{SPARE}")] }));
    let valve = s.selection().items[0].0.to_string();
    done(s, "fluid.drive", json!({ "valve": valve }));
    done(s, "fluid.drive_set", json!({ "speed": "flow_controls" }));
    let offers = card(s).offers;
    let part = |number: &str| {
        let of = offers.iter().find(|o| o.words.ends_with(&format!("· {number}")));
        of.expect(number).part.to_string()
    };
    let chosen = json!({ "actuator": part(actuator), "speed_part": part(flow_control) });
    done(s, "fluid.drive_set", chosen);
}

fn details(s: &ShellModel) -> Vec<String> {
    s.preview_pane().notices().iter().map(|n| n.words()).collect()
}

/// Rules 19 and 20: the Details say that the flow controls are screwed into the cylinder's ports and count two tubes,
/// in both languages; where the thread is another than the port's, or the port another kind, they say so, and Apply
/// stays.
#[test]
fn the_details_say_what_is_screwed_in_and_what_does_not_fit() {
    let tmp = Tmp::new("joint-details");
    let mut s = tmp.sample_in(Mode::Headless, true, PAGE);
    drive_with(&mut s, "EW-GEN-CYL-1", "EW-GEN-FCV-2");
    let en = details(&s);
    assert!(
        en[0].contains(" (EW-GEN-FCV-2, screwed into the ports of -") && en[0].contains(") and 2 tubes ("),
        "{en:?}"
    );
    assert!(!en.iter().any(|l| l.contains("does not fit")), "{en:?}");
    done(&mut s, "view.language", json!({ "value": "nl" }));
    let nl = details(&s);
    assert!(
        nl[0].contains(" (EW-GEN-FCV-2, in de poorten van -")
            && nl[0].contains(" geschroefd) en 2 slangen ("),
        "{nl:?}"
    );
    done(&mut s, "view.language", json!({ "value": "en" }));
    done(&mut s, "preview.cancel", json!({}));

    drive_with(&mut s, "EW-GEN-GRP-1", "EW-GEN-FCV-2");
    let en = details(&s);
    assert_eq!(
        en[1],
        "The G1/8 thread of EW-GEN-FCV-2 does not fit port A of EW-GEN-GRP-1 (M5)."
    );
    done(&mut s, "preview.apply", json!({}));
    assert!(
        toast(&s).contains("with 2 flow controls (screwed into its ports) and 2 tubes."),
        "{}",
        toast(&s)
    );
}

/// Rule 20: a flow control of one's own with a stem, made from the card's list, at a cylinder whose ports have a
/// thread: the Details say what each is, in both languages.
#[test]
fn the_details_say_that_a_stem_does_not_go_into_a_thread() {
    let tmp = Tmp::new("joint-kinds");
    let mut s = tmp.sample_in(Mode::Headless, true, PAGE);
    drive_with(&mut s, "EW-GEN-CYL-1", "EW-GEN-FCV-2");
    done(&mut s, "fluid.drive_part_new", json!({ "list": "speed_part" }));
    for (field, value) in [
        ("manufacturer", "Example"),
        ("part_number", "OWN-FCV-8"),
        ("sections.fluid.ports[0].connection", "push_in"),
        ("sections.fluid.ports[0].push_in_od", "6"),
        ("sections.fluid.ports[1].connection", "stem"),
        ("sections.fluid.ports[1].push_in_od", "6"),
    ] {
        done(&mut s, "parts.field", json!({ "field": field, "value": value }));
    }
    done(&mut s, "parts.save", json!({}));
    let en = details(&s);
    let words = "OWN-FCV-8 has a stem for a push-in port and port A of EW-GEN-CYL-1 has an internal thread: it does not go \
                 in.";
    assert!(en.iter().any(|l| l == words), "{en:?}");
    done(&mut s, "view.language", json!({ "value": "nl" }));
    let nl = details(&s);
    let words = "OWN-FCV-8 heeft een steeknippel en poort A van EW-GEN-CYL-1 heeft een binnendraad: dat past niet in \
                 elkaar.";
    assert!(nl.iter().any(|l| l == words), "{nl:?}");
}

/// The card takes no part its lists do not offer (rule 15): a sentence, and the choice stands.
#[test]
fn the_card_refuses_a_part_its_list_does_not_offer() {
    let tmp = Tmp::new("drive-part");
    let mut s = tmp.sample_in(Mode::Headless, true, PAGE);
    drive_with(&mut s, "EW-GEN-CYL-1", "EW-GEN-FCV-2");
    let before = details(&s);
    let offers = card(&s).offers;
    let of = |number: &str| {
        let o = offers.iter().find(|o| o.words.ends_with(number));
        o.expect(number).part.to_string()
    };
    // A part no list has, and one that another list of the card has.
    let unknown = "00000000-0000-4000-8000-000000000001".to_owned();
    for (field, part) in [
        ("actuator", unknown.clone()),
        ("speed_part", unknown),
        ("actuator", of("EW-GEN-FCV-2")),
        ("speed_part", of("EW-GEN-CYL-1")),
    ] {
        assert_eq!(
            refused(&mut s, "fluid.drive_set", json!({ field: part })),
            "reason-drive-part"
        );
        assert_eq!(details(&s), before, "{field}");
    }
}

/// Rule 13: Screw it in on a tube with a fitting at each end says in its message which fittings it took off, in both
/// languages, and Undo gives them back.
#[test]
fn screw_it_in_names_the_fittings_it_takes_off() {
    let tmp = Tmp::new("joint-fittings-off");
    let mut s = tmp.sample_in(Mode::Headless, true, PAGE);
    drive_with(&mut s, "EW-GEN-CYL-1", "EW-GEN-FCV-2");
    done(&mut s, "preview.apply", json!({}));
    let joint = {
        let t = tables(&s);
        let c = t.connections.iter().find(|c| {
            (c.screwed_in.as_ref())
                .is_some_and(|(_, place)| place.english().contains(" port 2 in port A of "))
        });
        c.expect("the flow control's joint").id.to_string()
    };
    let tube = json!({ "lines": [joint], "set": { "od": 6_000_000, "id": 4_000_000 } });
    done(
        &mut s,
        "command.run",
        json!({ "cmd": "fluid.tube.set", "params": tube }),
    );
    done(&mut s, "navigator.show", json!({ "kind": "tubes" }));
    done(&mut s, "fluid.propose_fittings", json!({}));
    done(&mut s, "fluid.propose_fittings", json!({ "apply": true }));
    for (language, words) in [
        ("en", " Fitting removed because it is no longer needed there: "),
        ("nl", " Koppeling verwijderd omdat die daar niet meer nodig is: "),
    ] {
        done(&mut s, "view.language", json!({ "value": language }));
        done(&mut s, "select.set", json!({ "refs": [format!("id:{joint}")] }));
        done(&mut s, "fluid.screw_in", json!({}));
        let said = toast(&s);
        let (_, off) = said.split_once(words).unwrap_or_else(|| panic!("{said}"));
        for fitting in ["EW-GEN-FIT-6 ", "EW-GEN-FIT-I-G18-6 "] {
            assert!(off.contains(fitting), "{said}");
        }
        done(&mut s, "edit.undo", json!({}));
    }
}

/// Rules 10, 13 and 15 on what a column drew: the line at the cylinder is no tube and offers no Screw it in; with a
/// length of its own it is a tube again, whose menu and Properties offer it; the flow control's menu offers Turn it
/// round. Each says what it did.
#[test]
fn a_tube_offers_screw_it_in_and_a_device_with_two_ports_turn_it_round() {
    let tmp = Tmp::new("joint-actions");
    let mut s = tmp.sample_in(Mode::Headless, true, PAGE);
    drive_with(&mut s, "EW-GEN-CYL-1", "EW-GEN-FCV-2");
    done(&mut s, "preview.apply", json!({}));
    let (joint, ends) = {
        let t = tables(&s);
        let c = t.connections.iter().find(|c| {
            (c.screwed_in.as_ref())
                .is_some_and(|(_, place)| place.english().contains(" port 2 in port A of "))
        });
        let c = c.expect("the flow control's joint");
        (c.id.to_string(), [c.a, c.b])
    };
    let offers = |s: &ShellModel, id: &str| {
        (canvas_menu(s, MenuSpot::Object, None).iter()).any(|i| i.id == id && i.enabled)
    };
    done(&mut s, "select.set", json!({ "refs": [format!("id:{joint}")] }));
    assert!(!offers(&s, "fluid.screw_in") && s.screw_in_link().is_none());
    assert_eq!(
        refused(&mut s, "fluid.screw_in", json!({})),
        "reason-screw-in-select"
    );

    let length = json!({ "lines": [joint], "length": 300_000_000 });
    done(
        &mut s,
        "command.run",
        json!({ "cmd": "fluid.length.set", "params": length }),
    );
    assert!(offers(&s, "fluid.screw_in") && s.screw_in_link().is_some());
    done(&mut s, "fluid.screw_in", json!({}));
    assert!(
        toast(&s).contains(" is screwed into port A of -") && toast(&s).ends_with(": no tube."),
        "{}",
        toast(&s)
    );
    assert!(s.screw_in_link().is_none());

    let rep = {
        let of = |f: &_| {
            ends.iter()
                .any(|e| matches!(e, TableEnd::Cp { function, .. } if function == f))
        };
        let t = tables(&s);
        let rep =
            (t.reps.iter()).find(|r| r.functions.iter().any(of) && r.symbol_key.contains("flow-control"));
        rep.expect("the flow control").id.to_string()
    };
    done(&mut s, "select.set", json!({ "refs": [format!("id:{rep}")] }));
    assert!(offers(&s, "fluid.turn_round"));
    done(&mut s, "fluid.turn_round", json!({}));
    assert!(
        toast(&s).ends_with(" was turned round. The ports were swapped and no lines were moved."),
        "{}",
        toast(&s)
    );
    // Picked as a device, as the Devices list picks it, it turns too.
    let tag = toast(&s).split(' ').next().expect("its tag").to_owned();
    done(&mut s, "select.set", json!({ "refs": [format!("tag:{tag}")] }));
    done(&mut s, "fluid.turn_round", json!({}));
}

/// Dropping a fluid part onto an existing tube splits the tube and says "tube" ("slang") in the placement toast,
/// never "wire" ("draad").
#[test]
fn a_flow_control_dropped_on_a_tube_says_tube() {
    let tmp = Tmp::new("drop-on-tube-toast");
    let mut s = ShellModel::new(Mode::Headless, tmp.config());
    crate::common::make_project(&mut s, &tmp.0.join("p.ew"), &[("201", "fluid", "Pneumatics")]);
    done(&mut s, "page.goto", json!({ "folio": "201" }));
    // Two 5/2 valves facing each other 16 grid steps apart so autoconnect draws long vertical tubes.
    done(
        &mut s,
        "place.pick",
        json!({ "part": "EW-GEN-VLV-1", "template": 0 }),
    );
    let p1 = crate::common::grid_point(&s, (20, 35));
    cursor(&mut s, p1);
    done(&mut s, "canvas.activate", json!({}));
    done(
        &mut s,
        "place.pick",
        json!({ "part": "EW-GEN-VLV-1", "template": 0 }),
    );
    done(&mut s, "tool.mirror_y", json!({}));
    let p2 = crate::common::grid_point(&s, (20, 19));
    cursor(&mut s, p2);
    done(&mut s, "canvas.activate", json!({}));
    let mid = {
        let t = tables(&s);
        let tube = t
            .connections
            .iter()
            .find(|c| c.line_kind.is_some() && c.polyline.len() == 2 && c.polyline[0].0 == c.polyline[1].0)
            .expect("a vertical fluid tube between the valves");
        let sn = &s.canvas().unwrap().page().snapper;
        let x_idx = sn.snap_grid(sn.page_to_sheet(tube.polyline[0])).grid_index.0 + 2;
        let y0 = sn.snap_grid(sn.page_to_sheet(tube.polyline[0])).grid_index.1;
        let y1 = sn.snap_grid(sn.page_to_sheet(tube.polyline[1])).grid_index.1;
        (sn.page_of_index(x_idx), sn.page_of_index((y0 + y1) / 2 - 2))
    };
    for (lang, ending) in [
        ("en", " and inserted into the tube at that point."),
        ("nl", " en daar in de slang opgenomen."),
    ] {
        done(&mut s, "view.language", json!({ "value": lang }));
        done(
            &mut s,
            "place.pick",
            json!({ "part": "EW-GEN-FCV-1", "template": 0 }),
        );
        done(&mut s, "tool.rotate_cw", json!({}));
        cursor(&mut s, mid);
        done(&mut s, "canvas.activate", json!({}));
        let said = toast(&s);
        assert!(said.ends_with(ending), "{lang}: {said}");
        done(&mut s, "edit.undo", json!({}));
    }
}
