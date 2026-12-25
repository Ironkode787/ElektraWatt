// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The protective earth over devices (doc 08 §3.7): a clamp of a device that carries it on to another one is a finding
//! that says where to join instead (EW-POT-026), the program's own order of a junction makes no such chain, and the two
//! earth screws of one device are one earth (EW-POT-008). The devices are a person's own parts.

use crate::common;
use crate::infeeds::{clamps, float};
use crate::own_sources::{back_to_the_page, found, own_box, place, project};
use crate::supply_form::{strip, terminals, wire};

use common::{Tmp, cursor, done, tables, toast};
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

/// The motor's earth over the clamp of another device is named with both devices and the terminal to join at; taken from
/// the terminal it is no finding, nor is a chain over a terminal.
#[test]
fn an_earth_over_a_devices_clamp_is_a_finding() {
    let tmp = Tmp::new("earth-chain");
    let (mut s, [first, second], [one, two]) = drawn(&tmp);
    let screw = format!("{one}:PE1");
    wire(&mut s, &[&first, &screw]);
    wire(&mut s, &[&screw, &format!("{two}:PE1")]);
    let said = found(&tmp, &mut s, "EW-POT-026");
    let terminal = first.split('/').next().expect("a terminal");
    assert!(
        said.len() == 1
            && [screw.as_str(), &two, terminal]
                .iter()
                .all(|x| said[0].contains(x)),
        "{terminal}: {said:?}"
    );
    done(&mut s, "edit.undo", json!({}));
    wire(&mut s, &[&first, &second]);
    wire(&mut s, &[&second, &format!("{two}:PE1")]);
    assert_eq!(found(&tmp, &mut s, "EW-POT-026"), Vec::<String>::new());
    s.shutdown();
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

/// A wire drawn onto the wire between a terminal and a device: to a second terminal the device comes last in the
/// chain, and to a second device both start from the terminal, as a dot.
#[test]
fn a_junction_of_an_earth_leads_through_no_device() {
    let tmp = Tmp::new("earth-junction");
    for to_terminal in [true, false] {
        let (mut s, [first, second], [one, two]) = drawn(&tmp);
        wire(&mut s, &[&first, &format!("{one}:PE1")]);
        let from = if to_terminal { second } else { format!("{two}:PE1") };
        let line = tables(&s)
            .connections
            .iter()
            .max_by_key(|c| c.polyline.iter().map(|p| p.1).max())
            .cloned()
            .expect("the wire");
        let (a, b) = (line.polyline.windows(2))
            .map(|p| (p[0], p[1]))
            .max_by_key(|(a, b)| (a.0 - b.0).abs() + (a.1 - b.1).abs())
            .expect("a line");
        done(&mut s, "tool.wire", json!({}));
        done(&mut s, "cursor.set", json!({ "pin": from }));
        done(&mut s, "canvas.activate", json!({}));
        cursor(&mut s, (a.0.midpoint(b.0), a.1.midpoint(b.1)));
        done(&mut s, "canvas.activate", json!({}));
        done(&mut s, "tool.select", json!({}));
        assert_eq!(tables(&s).junctions.len(), 1, "a junction");
        assert_eq!(
            found(&tmp, &mut s, "EW-POT-026"),
            Vec::<String>::new(),
            "{to_terminal}"
        );
        s.shutdown();
        std::fs::remove_dir_all(tmp.0.join("new.ew")).expect("the project goes");
    }
}
