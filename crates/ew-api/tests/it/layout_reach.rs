// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A page the format allows draws, however far its points lie in the layout's ticks (docs/design/06a-measure-model.md
//! §2.1, the layout's reach): a page given the finest grid, and a symbol placed far out inside the drawable range. Both
//! once overflowed the text placer (the command fuzzer's long run, seed 11). And no plan is worked out from a point
//! beyond the reach: Arrange, Route, a move's re-solve and the Wire tool leave such a symbol and its wire as they stand
//! and say so.

use ew_api::drafting::{DraftPage, PartId, Reason, Scope, WireId, arrange, jobs, route};
use ew_api::output::{ExportOptions, PageTables, TableEnd, Uuid};
use ew_api::routing::{ToolEnd, move_routes, route_wire, wire_clear};
use ew_api::{AnyCommand, NewProjectKind, ProjectTemplate, Session, SessionOptions};
use ew_testids::seeded_ids;
use serde_json::{Value, json};

/// The column of a symbol 64 grid steps beyond the layout's reach (2¹⁶ steps) on the QET grid.
const FAR: i64 = (1 << 16) + 64;

/// The point of the QET grid at column `c` and row `r` of grid steps (7 937 500 / 3 nm, rounded to the nm).
fn qet(c: i64, r: i64) -> (i64, i64) {
    ((c * 7_937_500 + 1) / 3, (r * 7_937_500 + 1) / 3)
}

fn run(s: &mut Session, name: &str, params: Value) {
    s.execute(&AnyCommand {
        name: name.into(),
        params,
    })
    .unwrap_or_else(|e| panic!("{name}: {e}"));
}

/// A new project with its page `1` (the QET grid) and the starter coil embedded: the session, the page and the coil.
fn project() -> (Session, String, String) {
    let mut s = Session::new_project(
        ProjectTemplate::Builtin,
        NewProjectKind::Schematic,
        SessionOptions {
            ids: Some(seeded_ids(1817)),
            ..SessionOptions::default()
        },
    )
    .expect("a new project");
    if let Some(embed) = s.starter_embed("ew.iec.coil@qet10") {
        run(&mut s, "library.embed", json!(embed));
    }
    let coil = s
        .starter_symbol_copy("ew.iec.coil@qet10")
        .expect("the starter coil")
        .to_string();
    let page = page(&s).page.to_string();
    (s, page, coil)
}

/// Page `1`'s tables. (Asked once a far coil stands on the page, each change builds the page's texts again, which is
/// slow over the gap: the tests ask after their last command.)
fn page(s: &Session) -> PageTables {
    s.page_tables("1").expect("page 1")
}

/// A coil placed on `page` with its A1 at column `c`, row `r`: its function.
fn place(s: &mut Session, page: &str, coil: &str, c: i64, r: i64) -> Uuid {
    let before: Vec<Uuid> = s.query().functions().ids().map(|f| f.as_uuid()).collect();
    let (x, y) = qet(c, r);
    run(
        s,
        "device.place",
        json!({"page": page, "symbol": coil, "pos": [x, y], "target": {"new_device": {"letter": "K"}}}),
    );
    (s.query().functions().ids().map(|f| f.as_uuid()))
        .find(|f| !before.contains(f))
        .expect("the coil's function")
}

/// K1 at column `c`, row 20, its A2 wired to the A1 of K2 at column `d`, row `r`: the session, K1, K2 and the wire.
fn pair(c: i64, (d, r): (i64, i64)) -> (Session, Uuid, Uuid, Uuid) {
    let (mut s, page_id, coil) = project();
    let k1 = place(&mut s, &page_id, &coil, c, 20);
    let k2 = place(&mut s, &page_id, &coil, d, r);
    run(
        &mut s,
        "connection.draw",
        json!({"a": {"cp": {"function": k1, "idx": 1}}, "b": {"cp": {"function": k2, "idx": 0}}, "page": page_id}),
    );
    let wire = page(&s).connections[0].id;
    (s, k1, k2, wire)
}

/// The representation of `function` and its position.
fn rep_of(t: &PageTables, function: Uuid) -> (Uuid, (i64, i64)) {
    let rep = t.cps.iter().find(|c| c.function == function).expect("a CP").rep;
    (rep, t.reps.iter().find(|r| r.id == rep).expect("its symbol").pos)
}

/// Page `1` as the layout sees it, without its texts: the measure is slow over the gap to a far symbol's texts (a
/// cause of its own), and the texts play no part in what is tested here.
fn bare(s: &Session) -> DraftPage {
    let mut draft = s.page_draft("1").expect("page 1");
    draft.labels.clear();
    draft.fixed_texts.clear();
    draft
}

/// The stored point of a wire's end.
fn end_at(t: &PageTables, e: &TableEnd) -> Option<(i64, i64)> {
    match e {
        TableEnd::Cp { function, idx } => (t.cps.iter())
            .find(|c| c.function == *function && c.idx == *idx)
            .map(|c| c.at),
        TableEnd::Junction { id } => t.junctions.iter().find(|j| j.id == *id).map(|j| j.at),
    }
}

/// A page given a grid of one nanometre, the format's finest, draws with its coil: a tick is a sixteenth of a
/// nanometre there, and the coil stands far beyond the layout's reach.
#[test]
fn a_page_of_the_finest_grid_draws() {
    let (mut s, page_id, coil) = project();
    place(&mut s, &page_id, &coil, 60, 30);
    run(
        &mut s,
        "page.set_grid",
        json!({"page": page_id, "grid": {"num": 1, "den": 1}}),
    );
    let svg = s.export_svg(&ExportOptions::default()).expect("the pages");
    assert!(!svg.files.is_empty());
}

/// A coil placed about 4 500 km out, inside the drawable range (±(2⁵³ − 1) nm), draws on its page of the QET grid.
#[test]
fn a_symbol_far_inside_the_drawable_range_draws() {
    let (mut s, page_id, coil) = project();
    place(&mut s, &page_id, &coil, (1_i64 << 52) * 3 / 7_937_500, 30);
    let svg = s.export_svg(&ExportOptions::default()).expect("the pages");
    assert!(!svg.files.is_empty());
}

/// Arrange and route stores nothing worked out from a symbol beyond the reach: the symbol, its wire and the symbol at
/// the wire's other end stand byte for byte where they stood, and the plan names the far symbol.
#[test]
fn arrange_leaves_a_symbol_beyond_the_reach_and_names_it() {
    let (mut s, k1, k2, wire) = pair(20, (FAR, 20));
    let before = page(&s);
    let arranged = arrange(&bare(&s), Scope::Page, &[]);
    let (far, _) = rep_of(&before, k2);
    assert_eq!(arranged.beyond, [PartId(far)]);
    if let Some(params) = s.plan_params(&before, &arranged.plan, &arranged.moves) {
        s.execute(&params).expect("layout.apply");
    }
    let after = page(&s);
    for f in [k1, k2] {
        assert_eq!(rep_of(&after, f), rep_of(&before, f));
    }
    let route = |t: &PageTables| {
        t.connections
            .iter()
            .find(|c| c.id == wire)
            .map(|c| c.polyline.clone())
    };
    assert_eq!(route(&after), route(&before));
}

/// Route of the wire of [`pair`]`(c, d)`: it is named as left as it is, and no route is laid.
fn route_names(c: i64, d: (i64, i64)) {
    let (s, _, _, wire) = pair(c, d);
    let draft = bare(&s);
    let plan = route(&draft, &jobs(&draft, Scope::Page));
    assert_eq!(plan.unrouted, [(WireId(wire), Reason::Reach)]);
    assert!(plan.routes.is_empty(), "{:?}", plan.routes);
}

/// Route names a wire to a symbol beyond the reach as left as it is.
#[test]
fn route_names_a_wire_to_a_symbol_beyond_the_reach() {
    route_names(20, (FAR, 20));
}

/// Route names a wire with both ends beyond the reach as left as it is (it once dropped it without a word).
#[test]
fn route_names_a_wire_wholly_beyond_the_reach() {
    route_names(FAR, (FAR + 3, 45));
}

/// A move of a symbol beyond the reach does not lay its wire again: both coils stand at the reach's edge in the
/// layout, one above the other, where a straight route between them would be one worked out from that edge.
#[test]
fn a_move_does_not_lay_a_wire_beyond_the_reach() {
    let (s, k1, _, wire) = pair(FAR, (FAR + 3, 45));
    let t = page(&s);
    let draft = bare(&s);
    let (rep, _) = rep_of(&t, k1);
    let down = (0, qet(0, 2).1);
    let route = t.connections[0].polyline.clone();
    let laid = move_routes(&t, &draft, &[(rep, down)], &[(wire, route)], |e| end_at(&t, e));
    assert!(laid.iter().all(|(w, _)| *w != wire), "{laid:?}");
}

/// The Wire tool works no route out to a symbol beyond the reach, nor to a point there: it draws the wire without one.
/// (Both coils, and a point in the row of one on the sheet, stand in line at the reach's edge in the layout.)
#[test]
fn the_wire_tool_routes_nothing_beyond_the_reach() {
    let (s, k1, k2, _) = pair(FAR, (FAR + 3, 45));
    let t = page(&s);
    let draft = bare(&s);
    let at = |function, idx| end_at(&t, &TableEnd::Cp { function, idx }).expect("a CP");
    let point = |c| (ToolEnd::Point(qet(c, 40)), qet(c, 40));
    for (from, to) in [
        (
            (ToolEnd::Cp { function: k1, idx: 1 }, at(k1, 1)),
            (ToolEnd::Cp { function: k2, idx: 0 }, at(k2, 0)),
        ),
        (point(20), point(FAR)),
    ] {
        assert_eq!(route_wire(&draft, t.grid, from, to, &[]), None, "{to:?}");
        assert!(!wire_clear(
            &draft,
            t.grid,
            (from.0, to.0),
            None,
            &[],
            &[from.1, to.1]
        ));
    }
}
