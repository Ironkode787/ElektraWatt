// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Wire tool's straight line (docs/design/06a-drafting.md §7.4): a wire drawn between two ends in line that
//! nothing stands between stays straight, one step over a row of pins included, wired or not, and its taps drop to those
//! pins; a line that a part, a pin or a wire's corner stands on still goes round. The router's search crosses there too.

use crate::kit::{Page, p, s};
use ew_drafting::{Pt, Scope, WireEnd, geom, jobs, measure, route, route_wire};

/// Four upright devices in a row, their upper pins on line 10, and a mark at each end of line 9: one step over them.
fn row() -> Page {
    let mut b = Page::new(40, 30);
    for (k, x) in [10, 14, 18, 22].into_iter().enumerate() {
        b.device(&format!("K{}", k + 1), p(x, 10));
    }
    b.mark_in("in", p(4, 9));
    b.mark_out("out", p(28, 9));
    b
}

#[test]
fn a_wire_drawn_one_step_over_a_row_of_pins_stays_straight_and_its_taps_drop_onto_it() {
    let mut b = row();
    let rail = route_wire(
        &b.page,
        WireEnd::Pin(b.pin_id("in", "1")),
        WireEnd::Pin(b.pin_id("out", "1")),
        &[],
    )
    .expect("a route");
    assert_eq!(rail.route, [p(4, 9), p(28, 9)], "the rail as drawn");
    let id = b.wire("rail", b.pin("in", "1"), b.pin("out", "1"), &rail.route);
    for k in ["K1", "K3"] {
        let pin = b.at(b.pin(k, "1"));
        let on_rail = Pt::new(pin.x, s(9));
        let tap = route_wire(
            &b.page,
            WireEnd::Pin(b.pin_id(k, "1")),
            WireEnd::OnWire(id, on_rail),
            &[],
        )
        .expect("a tap");
        assert_eq!(
            tap.route,
            [pin, on_rail],
            "{k}'s tap drops straight onto the rail"
        );
    }
}

#[test]
fn a_straight_line_that_a_part_or_a_pin_stands_on_goes_round_without_a_fault() {
    // A device whose body reaches over line 9, and one whose upper pin stands on it.
    for (name, at) in [("body", p(25, 8)), ("pin", p(25, 9))] {
        let mut b = row();
        b.device(name, at);
        let (from, to) = (b.pin("in", "1"), b.pin("out", "1"));
        let found = route_wire(
            &b.page,
            WireEnd::Pin(b.pin_id("in", "1")),
            WireEnd::Pin(b.pin_id("out", "1")),
            &[],
        )
        .expect("a route");
        assert!(
            !geom::corners(&geom::clean(&found.route)).is_empty(),
            "{name}: {:?}",
            found.route
        );
        b.wire("rail", from, to, &found.route);
        let q = measure(&b.page);
        assert_eq!(q.faults, 0, "{name}: {:?}", q.findings);
    }
}

/// [`row`] with each device's upper pin wired straight up to a device above it.
fn wired_row() -> Page {
    let mut b = row();
    for (k, x) in [10, 14, 18, 22].into_iter().enumerate() {
        let (above, name) = (format!("T{}", k + 1), format!("K{}", k + 1));
        b.device(&above, p(x, 2));
        b.run(
            &above.replace('T', "w"),
            b.pin(&above, "2"),
            b.pin(&name, "1"),
            &[],
        );
    }
    b
}

/// A crossing one step outside a pin is a plain crossing: the rail over four wired pins is as straight as over four
/// free ones, by hand and by Route.
#[test]
fn a_wire_crosses_the_wires_of_a_row_one_step_outside_its_pins() {
    let mut b = wired_row();
    let ends = (b.pin("in", "1"), b.pin("out", "1"));
    let rail = route_wire(
        &b.page,
        WireEnd::Pin(b.pin_id("in", "1")),
        WireEnd::Pin(b.pin_id("out", "1")),
        &[],
    );
    assert_eq!(rail.expect("a route").route, [p(4, 9), p(28, 9)], "the Wire tool");
    let id = b.wire("rail", ends.0, ends.1, &[]);
    let plan = route(&b.page, &jobs(&b.page, Scope::Page));
    let laid = plan
        .routes
        .iter()
        .find(|(w, _)| *w == id)
        .expect("Route takes it");
    assert_eq!(laid.1, [p(4, 9), p(28, 9)], "Route");
    assert_eq!((plan.after.faults, plan.after.counts.crossings), (0, 4));
}

/// Only a crossing at a right angle is one: where a wire turns on the line, or ends there, the line goes round.
#[test]
fn a_wire_never_crosses_on_a_corner_of_another() {
    let mut b = row();
    b.device("T", p(12, 2));
    // From T down to line 9 and over it to K1's pin: a corner on the rail's line, one step outside the pin.
    b.run("w", b.pin("T", "2"), b.pin("K1", "1"), &[p(12, 8), p(10, 8)]);
    b.run(
        "v",
        b.pin("K3", "1"),
        b.pin("T", "2"),
        &[p(18, 9), p(16, 9), p(16, 7), p(12, 7)],
    );
    let found = route_wire(
        &b.page,
        WireEnd::Pin(b.pin_id("in", "1")),
        WireEnd::Pin(b.pin_id("out", "1")),
        &[],
    )
    .expect("a route");
    b.wire("rail", b.pin("in", "1"), b.pin("out", "1"), &found.route);
    let q = measure(&b.page);
    let rail = ew_drafting::WireId(crate::kit::id("rail"));
    assert!(
        !geom::corners(&geom::clean(&found.route)).is_empty(),
        "{:?}",
        found.route
    );
    assert!(
        q.findings.false_joints.iter().all(|(w, _)| !w.contains(&rail))
            && q.findings.through_points.iter().all(|(w, _, _)| *w != rail)
            && q.findings.on_wires.iter().all(|(w, _)| !w.contains(&rail)),
        "{:?}",
        q.findings
    );
}
