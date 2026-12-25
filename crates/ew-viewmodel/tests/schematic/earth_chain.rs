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

/// The middle of the longest stretch of the wires drawn that `of` takes by its ends.
fn longest(s: &ShellModel, of: impl Fn(&[(i64, i64)]) -> bool) -> (i64, i64) {
    let t = tables(s);
    let stretches = (t.connections.iter())
        .filter(|c| of(&c.polyline))
        .flat_map(|c| c.polyline.windows(2).map(|p| (p[0], p[1])));
    let (a, b) = stretches
        .max_by_key(|(a, b)| (a.0 - b.0).abs() + (a.1 - b.1).abs())
        .expect("a line");
    (a.0.midpoint(b.0), a.1.midpoint(b.1))
}

/// A wire from the pin `from` onto the wire at `on`.
fn tap(s: &mut ShellModel, from: &str, on: (i64, i64)) {
    done(s, "tool.wire", json!({}));
    done(s, "cursor.set", json!({ "pin": from }));
    done(s, "canvas.activate", json!({}));
    cursor(s, on);
    done(s, "canvas.activate", json!({}));
    done(s, "tool.select", json!({}));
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
/// chain, and to a second device both start from the terminal, as a dot. A device tapped off the wire between two
/// terminals, a branch between the feed and the rest of its line, comes last too.
#[test]
fn a_junction_of_an_earth_leads_through_no_device() {
    for (line_to_terminal, tap_from_terminal) in [(false, true), (false, false), (true, false)] {
        let tmp = Tmp::new(&format!("earth-junction-{line_to_terminal}-{tap_from_terminal}"));
        let (mut s, [first, second], [one, two]) = drawn(&tmp);
        let to = if line_to_terminal {
            second.clone()
        } else {
            format!("{one}:PE1")
        };
        wire(&mut s, &[&first, &to]);
        let from = if tap_from_terminal {
            second
        } else {
            format!("{two}:PE1")
        };
        let on = longest(&s, |_| true);
        tap(&mut s, &from, on);
        assert_eq!(tables(&s).junctions.len(), 1, "a junction");
        assert_eq!(
            found(&tmp, &mut s, "EW-POT-026"),
            Vec::<String>::new(),
            "{line_to_terminal} {tap_from_terminal}"
        );
        s.shutdown();
    }
}

/// Devices tapped one after another off one earth wire, from a terminal to the first of them, each onto the stretch that
/// ends at the first device: none of the junctions leads the earth through a device, also after the fourth. One that a
/// person ordered by hand keeps that order when the next is tapped.
#[test]
fn an_earth_trunk_with_a_tap_for_each_device_leads_through_none() {
    let tmp = Tmp::new("earth-trunk");
    let (mut s, [first, _], [one, two]) = drawn(&tmp);
    let more = [64, 76, 88].map(|x| place(&mut s, "MOTOR", (x, 36)));
    let clamp = format!("{one}:PE1");
    wire(&mut s, &[&first, &clamp]);
    let end = |s: &ShellModel| {
        tables(s)
            .cps
            .iter()
            .find(|c| c.label == clamp)
            .expect("the clamp")
            .at
    };
    for (n, tag) in [&two, &more[0], &more[1]].into_iter().enumerate() {
        let at = end(&s);
        let on = longest(&s, |line| line.first() == Some(&at) || line.last() == Some(&at));
        tap(&mut s, &format!("{tag}:PE1"), on);
        assert_eq!(tables(&s).junctions.len(), n + 1, "a junction for each");
        assert_eq!(found(&tmp, &mut s, "EW-POT-026"), Vec::<String>::new(), "{tag}");
        assert_eq!(found(&tmp, &mut s, "EW-POT-011"), Vec::<String>::new(), "{tag}");
        assert_eq!(found(&tmp, &mut s, "EW-POT-008"), Vec::<String>::new(), "{tag}");
    }
    let terminal = tables(&s)
        .cps
        .iter()
        .find(|c| c.label == first)
        .expect("the terminal")
        .at;
    let nearest = |s: &ShellModel| {
        let t = tables(s);
        let ends = |line: &[(i64, i64)]| [line[0], line[line.len() - 1]];
        let feed = (t.connections.iter())
            .find(|c| c.polyline.len() > 1 && ends(&c.polyline).contains(&terminal))
            .expect("the wire at the terminal");
        let j = (t.junctions.iter())
            .find(|j| ends(&feed.polyline).contains(&j.at))
            .expect("the junction next to the terminal");
        (j.id, j.sequence.clone())
    };
    let (junction, mut by_hand) = nearest(&s);
    by_hand.rotate_left(1);
    let order = json!({"junction": junction, "sequence": by_hand});
    done(
        &mut s,
        "command.run",
        json!({"cmd": "junction.edit", "params": order}),
    );
    let at = end(&s);
    let on = longest(&s, |line| line.first() == Some(&at) || line.last() == Some(&at));
    tap(&mut s, &format!("{}:PE1", more[2]), on);
    assert_eq!(nearest(&s), (junction, by_hand), "the order set by hand");
    s.shutdown();
}

/// Three devices joined before any terminal is: the wire that brings the earth orders the junction it does not end at too.
#[test]
fn an_earth_brought_last_orders_the_junctions_before_it() {
    let tmp = Tmp::new("earth-last");
    let (mut s, [first, _], [one, two]) = drawn(&tmp);
    let three = place(&mut s, "MOTOR", (64, 36));
    wire(&mut s, &[&format!("{one}:PE1"), &format!("{two}:PE1")]);
    let on = longest(&s, |_| true);
    tap(&mut s, &format!("{three}:PE1"), on);
    let clamp = format!("{one}:PE1");
    let at = tables(&s)
        .cps
        .iter()
        .find(|c| c.label == clamp)
        .expect("the clamp")
        .at;
    let on = longest(&s, |line| line.first() == Some(&at) || line.last() == Some(&at));
    tap(&mut s, &first, on);
    assert_eq!(tables(&s).junctions.len(), 2, "two junctions");
    assert_eq!(found(&tmp, &mut s, "EW-POT-011"), Vec::<String>::new());
    assert_eq!(found(&tmp, &mut s, "EW-POT-026"), Vec::<String>::new());
    s.shutdown();
}

/// Protective earth brought onto a second page over an interruption point from a PE terminal on the first: devices
/// tapped one after another off that earth wire lead the earth through no device.
#[test]
fn an_earth_tapped_after_an_interruption_point_leads_through_no_device() {
    let tmp = Tmp::new("earth-xpage");
    let (mut s, [first, _], _) = drawn(&tmp);
    let at_k = |s: &ShellModel, k: (i64, i64)| {
        let page = std::sync::Arc::clone(s.canvas().unwrap().page());
        (page.snapper.page_of_index(k.0), page.snapper.page_of_index(k.1))
    };
    // Place the arriving target IP on page 102 first so page 101's IP tool pairs with it automatically.
    done(
        &mut s,
        "page.new",
        json!({"folio": "102", "type": "multi_line", "title": "Field"}),
    );
    done(&mut s, "tool.ip", json!({}));
    done(&mut s, "tool.ip_direction", json!({"direction": "target"}));
    let p2_ip = at_k(&s, (16, 14));
    cursor(&mut s, p2_ip);
    done(&mut s, "canvas.activate", json!({}));
    done(&mut s, "tool.select", json!({}));

    done(&mut s, "page.goto", json!({"folio": "101"}));
    done(&mut s, "tool.ip", json!({}));
    let p1_ip = at_k(&s, (40, 14));
    cursor(&mut s, p1_ip);
    done(&mut s, "canvas.activate", json!({}));
    done(&mut s, "tool.select", json!({}));
    done(&mut s, "tool.wire", json!({}));
    done(&mut s, "cursor.set", json!({"pin": first}));
    done(&mut s, "canvas.activate", json!({}));
    cursor(&mut s, p1_ip);
    done(&mut s, "canvas.activate", json!({}));
    done(&mut s, "tool.select", json!({}));

    done(&mut s, "page.goto", json!({"folio": "102"}));
    let motors = [16, 40, 64].map(|x| place(&mut s, "MOTOR", (x, 36)));
    let clamp = format!("{}:PE1", motors[0]);
    done(&mut s, "tool.wire", json!({}));
    cursor(&mut s, p2_ip);
    done(&mut s, "canvas.activate", json!({}));
    done(&mut s, "cursor.set", json!({"pin": clamp}));
    done(&mut s, "canvas.activate", json!({}));
    done(&mut s, "tool.select", json!({}));
    let end = |s: &ShellModel| {
        tables(s)
            .cps
            .iter()
            .find(|c| c.label == clamp)
            .expect("the clamp")
            .at
    };
    for (n, tag) in [&motors[1], &motors[2]].into_iter().enumerate() {
        let at = end(&s);
        let on = longest(&s, |line| line.first() == Some(&at) || line.last() == Some(&at));
        tap(&mut s, &format!("{tag}:PE1"), on);
        assert_eq!(tables(&s).junctions.len(), n + 1, "a junction for each");
        assert_eq!(found(&tmp, &mut s, "EW-POT-026"), Vec::<String>::new(), "{tag}");
        assert_eq!(found(&tmp, &mut s, "EW-POT-011"), Vec::<String>::new(), "{tag}");
        assert_eq!(found(&tmp, &mut s, "EW-POT-008"), Vec::<String>::new(), "{tag}");
    }
    s.shutdown();
}
