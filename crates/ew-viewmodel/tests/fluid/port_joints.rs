// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! An end that goes into another part's port, in the window (doc 11 §2.8): what the Drive card's Details say of a flow
//! control that screws into the cylinder, and Screw it in and Turn it round where a person meets them.

use crate::common::{Tmp, done, refused, tables, toast};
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
/// in both languages; where the thread is another than the port's they say so, and Apply stays.
#[test]
fn the_details_say_what_is_screwed_in_and_what_does_not_fit() {
    let tmp = Tmp::new("joint-details");
    let mut s = tmp.sample_in(Mode::Headless, true, PAGE);
    drive_with(&mut s, "EW-GEN-CYL-1", "EW-GEN-FCV-2");
    let en = details(&s);
    assert!(
        en[0].contains(" (EW-GEN-FCV-2), screwed into its ports and 2 tubes ("),
        "{en:?}"
    );
    assert!(!en.iter().any(|l| l.contains("does not fit")), "{en:?}");
    done(&mut s, "view.language", json!({ "value": "nl" }));
    let nl = details(&s);
    assert!(
        nl[0].contains(" (EW-GEN-FCV-2), in zijn poorten geschroefd en 2 slangen ("),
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
        toast(&s).ends_with(" turned round: its ports changed places and no line moved."),
        "{}",
        toast(&s)
    );
    // Picked as a device, as the Devices list picks it, it turns too.
    let tag = toast(&s).split(' ').next().expect("its tag").to_owned();
    done(&mut s, "select.set", json!({ "refs": [format!("tag:{tag}")] }));
    done(&mut s, "fluid.turn_round", json!({}));
}
