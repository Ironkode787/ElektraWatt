// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The protective earth over devices (doc 08 §3.7): the two earth screws of one device are one earth (EW-POT-008). The
//! devices are a person's own parts.

use crate::common;
use crate::infeeds::{clamps, float};
use crate::own_sources::{back_to_the_page, found, own_box, place, project};
use crate::supply_form::{strip, terminals, wire};

use common::{Tmp, toast};
use ew_viewmodel::shell::{Outcome, ShellModel};
use serde_json::json;

/// Page 101 with a strip of two terminals, the incoming PE at the first, and two devices of one's own, each with two
/// earth screws: the lower clamp of each terminal and the tags of the devices.
fn drawn(tmp: &Tmp) -> (ShellModel, [String; 2], [String; 2]) {
    let mut s = project(tmp);
    own_box(&mut s, "MOTOR", &[("U", ""), ("PE1", "pe"), ("PE2", "pe")]);
    back_to_the_page(&mut s);
    strip(&mut s, &["1", "2"], (16, 14), (24, 0), 0);
    let both = terminals(&s);
    let first = clamps(&s, &both[0])[0].at;
    let params = json!({
        "system": "supply_own",
        "conductors": [{"name": "PE", "conductor": "pe"}],
        "location": "Supply",
        "device": "-X0",
    });
    assert_eq!(float(&mut s, params, first), Outcome::Done, "{}", toast(&s));
    let lower = [0, 1].map(|i| clamps(&s, &both[i])[1].label.clone());
    let motors = [16, 40].map(|x| place(&mut s, "MOTOR", (x, 36)));
    (s, lower, motors)
}

/// What is wired to the second earth screw of a device whose first reaches the earth has its earth; where neither
/// reaches it, the device's earth is one island and not two.
#[test]
fn two_earth_screws_of_a_device_are_one_earth() {
    let tmp = Tmp::new("earth-screws");
    let (mut s, [first, _], [one, two]) = drawn(&tmp);
    wire(&mut s, &[&format!("{one}:PE2"), &format!("{two}:PE1")]);
    let said = found(&tmp, &mut s, "EW-POT-008");
    assert_eq!(said.len(), 1, "{said:?}");
    wire(&mut s, &[&first, &format!("{one}:PE1")]);
    assert_eq!(found(&tmp, &mut s, "EW-POT-008"), Vec::<String>::new());
    s.shutdown();
}
