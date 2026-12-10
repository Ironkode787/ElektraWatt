// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What stands beyond the layout's reach (docs/design/06a-measure-model.md §2.1) stands at its edge in the model, not
//! where its record has it: Route and Arrange work no place out from it. Its wires are named, its junctions and marks
//! stay, its parts are named and stay.

use crate::kit::{Page, id, p};
use ew_drafting::{Reason, Rect, Scope, WireEnd, WireId, arrange, jobs, route, route_wire};

/// Two parts wired through a junction beyond the reach, a mark across one of those wires, and a free wire elsewhere.
fn page() -> Page {
    let mut b = Page::new(40, 30);
    b.device("K1", p(4, 2));
    b.device("K2", p(20, 2));
    let j = b.junction("J", p(12, 14));
    let into = b.wire("in", b.pin("K1", "2"), j, &[]);
    b.wire("out", j, b.pin("K2", "2"), &[]);
    let m = b.mark("M", Rect::new(p(11, 8), p(13, 8)), true, &[into]);
    b.device("K3", p(30, 2));
    b.device("K4", p(30, 14));
    b.wire("free", b.pin("K3", "2"), b.pin("K4", "1"), &[]);
    b.page.beyond.extend([id("J"), m.0]);
    b
}

/// Route lays the free wire; the two wires on the junction beyond the reach are named with that reason, and neither
/// the junction nor the mark has a place in the plan.
#[test]
fn route_names_the_wires_of_a_junction_beyond_the_reach() {
    let b = page();
    let plan = route(&b.page, &jobs(&b.page, Scope::Page));
    let wire = |n: &str| WireId(id(n));
    assert_eq!(
        plan.routes.iter().map(|(w, _)| *w).collect::<Vec<_>>(),
        [wire("free")]
    );
    let want = [(wire("in"), Reason::Reach), (wire("out"), Reason::Reach)];
    assert!(
        want.iter().all(|w| plan.unrouted.contains(w)),
        "{:?}",
        plan.unrouted
    );
    assert_eq!(plan.unrouted.len(), want.len(), "{:?}", plan.unrouted);
    assert!(plan.junctions.is_empty() && plan.marks.is_empty());
}

/// Arrange moves no part at an end of those wires and no junction, and names the part beyond the reach as left where
/// it stands; the Wire tool works no route out to it.
#[test]
fn arrange_holds_what_stands_beyond_the_reach() {
    let mut b = page();
    let far = b.device("K5", p(30, 24));
    b.page.beyond.insert(far.0);
    let held = [id("K1"), id("K2"), far.0];
    let a = arrange(&b.page, Scope::Page, &[]);
    assert!(a.moves.iter().all(|(m, _)| !held.contains(&m.0)), "{:?}", a.moves);
    assert!(a.plan.junctions.is_empty() && a.plan.marks.is_empty());
    assert_eq!(a.beyond, [far]);
    let to = WireEnd::Pin(b.pin_id("K5", "1"));
    assert_eq!(
        route_wire(&b.page, WireEnd::Pin(b.pin_id("K4", "2")), to, &[]),
        None
    );
}
