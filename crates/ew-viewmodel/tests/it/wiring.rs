// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! In the view model: the
//! Wire tool by keyboard (CP, junction and segment ends, bends, Backspace, the committed route equal to the ghost),
//! FR-CON-006's drawing order, the autoconnect proposals of a placement and of a move, route edit (pointer and
//! keyboard) and the split of a routed wire on insert, the junction sequence editor, the crossings setting, the
//! transcript members and the describe lines with their 21 words, and the exact `Session` counts of the Wire tool.
//! Every test works on a writable temporary copy of the sample.

use crate::common;
use ew_viewmodel::key;

use common::{
    Tmp, actual_size, at, canvas, click_at, cursor, describe_line, done, grid_point, refused, sheet, tables,
};
use ew_api::output::{PageTables, TableConnection, TableCp, TableEnd};
use ew_viewmodel::shell::ShellModel;
use ew_viewmodel::shell::cabinet::dialogs::CabinetOrigin;
use ew_viewmodel::tools::route_edit::GripMove;
use ew_viewmodel::tools::{MarkerKind, OverlayItem, WireKind};
use serde_json::{Value, json};

/// The CP with `label` (the first in ID order).
fn cp(s: &ShellModel, label: &str) -> TableCp {
    tables(s)
        .cps
        .iter()
        .find(|c| c.label == label)
        .unwrap_or_else(|| panic!("no CP {label}"))
        .clone()
}

/// The label of a connection end on the page (`@` for a junction).
fn end_label(t: &PageTables, e: &TableEnd) -> String {
    match e {
        TableEnd::Cp { function, idx } => t
            .cps
            .iter()
            .find(|c| c.function == *function && c.idx == *idx)
            .map(|c| c.label.clone())
            .unwrap_or_default(),
        TableEnd::Junction { .. } => "@".to_owned(),
    }
}

/// The connections that are new in `after` against `before`.
fn new_connections(before: &PageTables, after: &PageTables) -> Vec<TableConnection> {
    after
        .connections
        .iter()
        .filter(|c| !before.connections.iter().any(|b| b.id == c.id))
        .cloned()
        .collect()
}

/// The deduplicated polyline of a connection row.
fn line(c: &TableConnection) -> Vec<(i64, i64)> {
    let mut out: Vec<(i64, i64)> = Vec::new();
    for p in &c.polyline {
        if out.last() != Some(p) {
            out.push(*p);
        }
    }
    out
}

fn orthogonal(r: &[(i64, i64)]) -> bool {
    r.windows(2).all(|w| w[0].0 == w[1].0 || w[0].1 == w[1].1)
}

/// Folio 102 at actual size with [`common::place_free_button`]'s -102S3, whose two CPs no wire reaches.
fn with_free_cps(tmp: &Tmp) -> ShellModel {
    let mut s = actual_size(tmp, "102");
    common::place_free_button(&mut s);
    s
}

/// The page point `k` grid steps from the grid point nearest the sheet point (200, 60) mm: folio 102's empty right
/// half.
fn right_half(s: &ShellModel, k: (i64, i64)) -> (i64, i64) {
    let sn = &s.canvas().unwrap().page().snapper;
    let base = sn.sheet_to_page((200_000_000, 60_000_000));
    (
        sn.page_of_index(sn.grid_index_of(base.0) + k.0),
        sn.page_of_index(sn.grid_index_of(base.1) + k.1),
    )
}

/// The page point `k` grid steps from the page point `p`, which lies on the grid.
fn steps_from(s: &ShellModel, p: (i64, i64), k: (i64, i64)) -> (i64, i64) {
    let sn = &s.canvas().unwrap().page().snapper;
    (
        sn.page_of_index(sn.grid_index_of(p.0) + k.0),
        sn.page_of_index(sn.grid_index_of(p.1) + k.1),
    )
}

/// The connection between the CPs labelled `a` and `b`, either way round.
fn wire_between(s: &ShellModel, a: &str, b: &str) -> TableConnection {
    let t = tables(s);
    t.connections
        .iter()
        .find(|c| {
            let ends = [end_label(&t, &c.a), end_label(&t, &c.b)];
            ends.contains(&a.to_owned()) && ends.contains(&b.to_owned())
        })
        .unwrap_or_else(|| panic!("no wire {a} to {b}"))
        .clone()
}

// ---------------------------------------------------------------------------------------------------------------
// The Wire tool (WR2, WR3's view-model part)

#[test]
fn the_wire_tool_draws_a_routed_connection_from_cp_to_cp_by_keyboard() {
    let tmp = Tmp::new("wire");
    let mut s = with_free_cps(&tmp);
    let (a, b) = (cp(&s, "-102F1:2"), cp(&s, "-102S3:13"));
    let before = tables(&s);
    let rev = s.revision();
    done(&mut s, "tool.wire", json!({}));
    assert_eq!(s.tool().name(), "wire");
    assert_eq!(s.tool().state(), "armed");
    cursor(&mut s, a.at);
    assert_eq!(canvas(&s)["snap"]["kind"], "cp");
    done(&mut s, "canvas.activate", json!({}));
    assert_eq!(s.tool().state(), "routing");
    let announced = s.tool_announcement().unwrap_or_default().to_owned();
    assert!(
        announced.starts_with("Wire: routing from -102F1:2."),
        "{announced}"
    );
    assert_eq!(canvas(&s)["route"]["from"], "-102F1:2");
    cursor(&mut s, b.at);
    let route = canvas(&s)["route"].clone();
    assert_eq!(route["end"], "-102S3:13");
    assert_eq!(route["bends"], 0);
    let line_text = describe_line(&s, "canvas route ").expect("the route line");
    assert!(
        line_text.starts_with("canvas route from \"-102F1:2\" bends 0 points ")
            && line_text.ends_with(" end \"-102S3:13\""),
        "{line_text}"
    );
    // The ghost is drawn and its length is read out.
    assert!(
        s.tool_overlay()
            .items
            .iter()
            .any(|i| matches!(i, OverlayItem::Polyline { .. }))
    );
    assert!(s.tool_overlay().labels().any(|l| l.ends_with(" mm")));
    // The preview is the very command, with the ghost's route.
    done(&mut s, "canvas.dwell", json!({"ms": 80}));
    let preview = s.preview_state().expect("a preview");
    assert_eq!(preview.name, "connection.draw");
    assert!(preview.result.is_ok(), "{:?}", preview.result.as_ref().err());
    let ghost: Vec<(i64, i64)> = preview.command["route"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| (p[0].as_i64().unwrap(), p[1].as_i64().unwrap()))
        .collect();
    done(&mut s, "canvas.activate", json!({}));
    assert_eq!(s.revision(), rev.map(|r| r + 1), "one commit");
    assert_eq!(s.tool().state(), "armed", "the tool stays armed");
    let after = tables(&s);
    let new = new_connections(&before, &after);
    assert_eq!(new.len(), 1, "exactly one new connection");
    let c = &new[0];
    assert!(c.stored_route);
    let mut ends = [end_label(&after, &c.a), end_label(&after, &c.b)];
    ends.sort();
    assert_eq!(ends, ["-102F1:2".to_owned(), "-102S3:13".to_owned()]);
    // The committed route is the ghost, ends exact, orthogonal.
    assert_eq!(line(c), ghost);
    assert_eq!(ghost.first(), Some(&a.at));
    assert_eq!(ghost.last(), Some(&b.at));
    assert!(orthogonal(&ghost), "{ghost:?}");
    // Escape returns to Select.
    done(&mut s, "ui.dismiss", json!({}));
    assert_eq!(s.tool().name(), "select");
}

#[test]
fn bends_back_junction_and_segment_ends_and_an_empty_grid_start() {
    let tmp = Tmp::new("ends");
    let mut s = with_free_cps(&tmp);
    done(&mut s, "tool.wire", json!({}));
    // A wire needs two endpoints: Enter on the empty grid does not start one, and is refused in words.
    let empty = right_half(&s, (12, 30));
    let rev = s.revision();
    cursor(&mut s, empty);
    assert_eq!(canvas(&s)["snap"]["kind"], "grid");
    assert_eq!(
        common::refused(&mut s, "canvas.activate", json!({})),
        "reason-wire-start-free"
    );
    assert_eq!(s.tool().state(), "armed");
    assert_eq!(s.revision(), rev);
    // From a free CP, a bend on the grid, Backspace, the bend again, then onto a junction.
    let start = cp(&s, "-102S3:13");
    click_at(&mut s, start.at);
    let bend = right_half(&s, (4, 0));
    click_at(&mut s, bend);
    assert_eq!(canvas(&s)["route"]["bends"], 1);
    done(&mut s, "tool.back", json!({}));
    assert_eq!(canvas(&s)["route"]["bends"], 0);
    done(&mut s, "tool.back", json!({}));
    assert_eq!(
        s.tool().state(),
        "routing",
        "Backspace without a bend does nothing"
    );
    let bend = right_half(&s, (4, 0));
    click_at(&mut s, bend);
    let junction = tables(&s)
        .junctions
        .iter()
        .find(|j| j.sequence.len() >= 3)
        .expect("a junction of three wires on 102")
        .clone();
    // A junction that already joins three wires is no end, and the hint says so.
    assert!(junction.sequence.len() >= 3);
    cursor(&mut s, junction.at);
    // The snap falls past it: to a point on one of its wires or to the grid, never to the junction itself.
    let label = canvas(&s)["snap"]["label"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    assert!(!label.starts_with('@') || label.contains(" -> "), "{label}");
    assert_eq!(
        s.tool_hint(),
        "This junction already joins three wires: end on a wire to make a new junction."
    );
    done(&mut s, "ui.dismiss", json!({}));
    assert_eq!(s.tool().state(), "armed");
    // From another free CP onto a point of a wire: a junction there and the wire split. The PELV wire from -X1021:8
    // to PE runs along the bottom of the page: a grid point of its horizontal stretch.
    let before = tables(&s);
    let w = wire_between(&s, "-X1021:8/b", "PE");
    let along = line(&w)
        .windows(2)
        .filter(|p| p[0].1 == p[1].1)
        .max_by_key(|p| (p[0].0 - p[1].0).abs())
        .map(|p| (p[0], p[1]))
        .expect("a horizontal stretch");
    let sn = s.canvas().unwrap().page().snapper.clone();
    let x = sn.page_of_index((sn.grid_index_of(along.0.0) + sn.grid_index_of(along.1.0)) / 2);
    let point = (x, along.0.1);
    let free = cp(&s, "-102S3:14");
    click_at(&mut s, free.at);
    cursor(&mut s, point);
    assert_eq!(
        canvas(&s)["snap"]["kind"],
        "junction",
        "a split point shows the junction marker"
    );
    done(&mut s, "canvas.activate", json!({}));
    let after = tables(&s);
    assert_eq!(after.junctions.len(), before.junctions.len() + 1);
    assert_eq!(after.connections.len(), before.connections.len() + 2);
    let nj = after
        .junctions
        .iter()
        .find(|x| !before.junctions.iter().any(|b| b.id == x.id))
        .unwrap();
    assert_eq!(nj.at, point);
    assert_eq!(nj.sequence.len(), 3);
    assert!(
        nj.sequence.contains(&w.id),
        "the split wire keeps its ID on one side: {:?} vs {}",
        nj.sequence,
        w.id
    );
}

/// Fix round item 2: Backspace after two collinear bends removes only the last one (the earlier bend, cleaned out of
/// the straight route, comes back).
#[test]
fn backspace_after_two_collinear_bends_keeps_the_first() {
    let tmp = Tmp::new("bends");
    let mut s = with_free_cps(&tmp);
    done(&mut s, "tool.wire", json!({}));
    let start = cp(&s, "-102S3:13");
    click_at(&mut s, start.at);
    // Bends straight above the CP, on rows no wire runs along.
    let (b1, b2) = (
        steps_from(&s, start.at, (0, -5)),
        steps_from(&s, start.at, (0, -6)),
    );
    click_at(&mut s, b1);
    click_at(&mut s, b2);
    assert_eq!(canvas(&s)["route"]["bends"], 2);
    done(&mut s, "tool.back", json!({}));
    assert_eq!(canvas(&s)["route"]["bends"], 1);
    let aside = steps_from(&s, b2, (6, 0));
    cursor(&mut s, aside);
    let ghost = s.wire_ghost_route().expect("routing");
    assert!(
        ghost.contains(&(start.at.0, b1.1)),
        "the first bend stays: {ghost:?}"
    );
    assert!(
        !ghost.contains(&(start.at.0, b2.1)),
        "the second bend is gone: {ghost:?}"
    );
}

/// Fix round item 1: the Wire tool draws the page type's connection kind (doc 06 §2.2): a bus line on a bus-topology
/// page (folio 105), refused on a generated report page (folio 908, with the page type's reason), a fluid line
/// on a fluid page (folio 201), a wire (no `kind` sent) on a multi-line page. (The sample has no assembly overview,
/// whose kind is `overview`.)
#[test]
fn the_wire_tool_draws_the_page_types_kind_or_is_refused() {
    let tmp = Tmp::new("kinds");
    let mut s = actual_size(&tmp, "105");
    assert_eq!(s.wire_kind(), Ok(Some(WireKind::Bus)), "a bus-topology page");
    done(&mut s, "tool.wire", json!({}));
    assert_eq!(s.tool().name(), "wire");
    done(&mut s, "ui.dismiss", json!({}));
    done(&mut s, "page.goto", json!({"folio": "908"}));
    assert_eq!(
        refused(&mut s, "tool.wire", json!({})),
        "reason-page-type-no-symbols"
    );
    assert!(s.describe().contains("item tool.wire \"Wire\" [W] disabled: "));
    done(&mut s, "page.goto", json!({"folio": "201"}));
    assert_eq!(s.wire_kind(), Ok(Some(WireKind::Fluid)), "a fluid page");
    done(&mut s, "tool.wire", json!({}));
    assert_eq!(s.tool().name(), "wire");
    done(&mut s, "ui.dismiss", json!({}));
    done(&mut s, "page.goto", json!({"folio": "102"}));
    assert_eq!(s.wire_kind(), Ok(None));
    done(&mut s, "view.zoom_actual", json!({}));
    common::place_free_button(&mut s);
    done(&mut s, "tool.wire", json!({}));
    let t = tables(&s);
    let (a, b) = (cp(&s, "-102S3:13"), cp(&s, "-102S3:14"));
    click_at(&mut s, a.at);
    click_at(&mut s, b.at);
    let new = new_connections(&t, &tables(&s));
    assert_eq!(new.len(), 1);
    assert_eq!(new[0].kind, "wire");
}

#[test]
fn fr_con_006_two_wires_to_one_cp_are_listed_in_drawing_order() {
    let tmp = Tmp::new("order");
    let mut s = with_free_cps(&tmp);
    let target = cp(&s, "-102F1:1");
    done(&mut s, "tool.wire", json!({}));
    let mut drawn = Vec::new();
    for from in ["-102S3:13", "-102S3:14"] {
        let before = tables(&s);
        let start = cp(&s, from);
        click_at(&mut s, start.at);
        click_at(&mut s, target.at);
        let new = new_connections(&before, &tables(&s));
        assert_eq!(new.len(), 1, "{from}");
        drawn.push(new[0].id);
    }
    let listed = cp(&s, "-102F1:1").connections;
    let pos = |id| listed.iter().position(|x| *x == id).unwrap();
    assert!(pos(drawn[0]) < pos(drawn[1]), "drawing order: {listed:?}");
}

// ---------------------------------------------------------------------------------------------------------------
// Autoconnect (WR4, FR-CON-003)

/// The connection points the place ghost shows, relative to the ghost's insertion point `p` (page nm).
fn ghost_cps(s: &ShellModel, p: (i64, i64)) -> Vec<(i64, i64)> {
    let page = s.canvas().unwrap().page();
    s.tool_overlay()
        .items
        .iter()
        .filter_map(|i| match i {
            OverlayItem::Marker {
                at,
                kind: MarkerKind::Cp,
            } => {
                let q = page.snapper.sheet_to_page(*at);
                Some((q.0 - p.0, q.1 - p.1))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn a_contact_between_two_facing_free_cps_proposes_two_connections_and_alt_commits_none() {
    let tmp = Tmp::new("auto");
    let mut s = actual_size(&tmp, "102");
    done(
        &mut s,
        "place.pick",
        json!({"symbol": "ew.iec.contact-no@qet10", "letter": "K"}),
    );
    // The contact's CP 1 lies `span` grid rows below its CP 0.
    let p0 = right_half(&s, (0, 0));
    cursor(&mut s, p0);
    // A ghost with no proposal has nothing for Tab to step: the key is the window's.
    assert!(
        !s.canvas_steps(1),
        "no proposal yet: Tab hands the keyboard to the next pane"
    );
    let rel = ghost_cps(&s, p0);
    assert_eq!(rel.len(), 2, "{rel:?}");
    let g = s.canvas().unwrap().page().snapper.page_of_index(1);
    let span = (rel[1].1 - rel[0].1).abs().div_euclid(g).max(1) + 1;
    // A above, B below, the ghost between them.
    let before = tables(&s).connections.len();
    done(&mut s, "canvas.activate", json!({}));
    // B with Alt (Ctrl+Enter, the keyboard's Alt click): its CP 0 would autoconnect to A's CP 1.
    let pb = right_half(&s, (0, 3 * span + 2));
    cursor(&mut s, pb);
    done(&mut s, "canvas.activate_alt", json!({}));
    assert_eq!(tables(&s).connections.len(), before, "nothing to connect yet");
    let mid = right_half(&s, (0, span + 1));
    cursor(&mut s, mid);
    assert_eq!(canvas(&s)["ghost"]["hints"], 2, "{}", s.describe());
    let line_text = describe_line(&s, "canvas proposals ").expect("the proposals line");
    assert!(line_text.starts_with("canvas proposals 2 "), "{line_text}");
    assert!(s.canvas_steps(1), "two proposals are to step");
    // Tab cycles each ray to its next hit (one hit each: the same proposals).
    done(&mut s, "tool.next_proposal", json!({}));
    assert_eq!(canvas(&s)["ghost"]["hints"], 2);
    // The preview runs the command with the two hints.
    done(&mut s, "canvas.dwell", json!({"ms": 80}));
    let preview = s.preview_state().unwrap();
    assert!(preview.result.is_ok(), "{:?}", preview.result.as_ref().err());
    assert_eq!(preview.command["connect"].as_array().map(Vec::len), Some(2));
    // Alt at the commit sends none.
    let rev = s.revision();
    let q = sheet(&s, mid);
    done(&mut s, "canvas.press", at(q, json!({"alt": true})));
    assert_eq!(s.revision(), rev.map(|r| r + 1));
    assert_eq!(tables(&s).connections.len(), before, "Alt commits no connection");
    // Undo; without Alt the placement brings its two connections.
    done(&mut s, "edit.undo", json!({}));
    click_at(&mut s, mid);
    assert_eq!(tables(&s).connections.len(), before + 2);
    done(&mut s, "ui.dismiss", json!({}));
    // Undo again and place the middle contact with Alt: a drag of it shows the proposals and commits none.
    done(&mut s, "edit.undo", json!({}));
    done(
        &mut s,
        "place.pick",
        json!({"symbol": "ew.iec.contact-no@qet10", "letter": "K"}),
    );
    cursor(&mut s, mid);
    let q = sheet(&s, mid);
    done(&mut s, "canvas.press", at(q, json!({"alt": true})));
    done(&mut s, "ui.dismiss", json!({}));
    let t = tables(&s);
    let c = t
        .reps
        .iter()
        .find(|r| r.pos == mid)
        .expect("the middle contact")
        .clone();
    let centre = sheet(&s, ((c.body[0] + c.body[2]) / 2, (c.body[1] + c.body[3]) / 2));
    let right = sheet(&s, ((c.body[0] + c.body[2]) / 2 + g, (c.body[1] + c.body[3]) / 2));
    // The contact moved a step right, off the facing CPs, connects nothing.
    let n = tables(&s).connections.len();
    done(&mut s, "canvas.press", at(centre, json!({})));
    done(&mut s, "canvas.pointer", at(right, json!({})));
    done(&mut s, "canvas.release", at(right, json!({})));
    assert_eq!(tables(&s).connections.len(), n);
    // Dragged back onto them, the move shows its two proposals and connects them on release, in one undo step.
    let drag_back = |s: &mut ShellModel| {
        done(s, "canvas.press", at(right, json!({})));
        done(s, "canvas.pointer", at(centre, json!({})));
        assert_eq!(s.tool().state(), "dragging");
    };
    drag_back(&mut s);
    let line_text = describe_line(&s, "canvas proposals ").expect("a move's proposals");
    assert!(line_text.ends_with(" connect all"), "{line_text}");
    let rev = s.revision();
    done(&mut s, "canvas.release", at(centre, json!({})));
    assert_eq!(s.revision(), rev.map(|r| r + 1), "one step");
    assert_eq!(
        tables(&s).connections.len(),
        n + 2,
        "the move connects its proposals"
    );
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(
        tables(&s).connections.len(),
        n,
        "the undo takes the move and its wires"
    );
    // With Alt held at the release: none.
    drag_back(&mut s);
    done(&mut s, "canvas.release", at(centre, json!({"alt": true})));
    assert_eq!(
        tables(&s).connections.len(),
        n,
        "Alt at the release connects none"
    );
    done(&mut s, "edit.undo", json!({}));
    // `tool.connect_on_move` turns it off for the session, and the status bar says so with the key.
    done(&mut s, "tool.connect_on_move", json!({}));
    assert_eq!(s.tool_notice().as_deref(), Some("C Connect on move: off"));
    drag_back(&mut s);
    let line_text = describe_line(&s, "canvas proposals ").expect("a move's proposals");
    assert!(line_text.ends_with(" connect none"), "{line_text}");
    done(&mut s, "canvas.release", at(centre, json!({})));
    assert_eq!(tables(&s).connections.len(), n, "connect on move off");
}

/// On an empty stretch of the sample's folio 103, coils -103K1 and -103K2 side by side joined twice,
/// under the A2s and over the A1s, and -103K3 below between them. A drag of the first two four steps down would carry
/// the lower wire through -103K3: the release re-solves it in the same undo step, and the upper wire, clean where it
/// follows, keeps its vertices translated.
#[test]
fn a_move_re_solves_a_followed_route_that_would_cross_a_symbol_and_keeps_a_clean_one() {
    use ew_api::drafting::measure;
    let tmp = Tmp::new("rm1");
    let mut s = actual_size(&tmp, "103");
    for k in [(55, 20), (65, 20), (60, 29)] {
        done(
            &mut s,
            "place.pick",
            json!({"symbol": "ew.iec.coil@qet10", "letter": "K"}),
        );
        let p = grid_point(&s, k);
        click_at(&mut s, p);
        done(&mut s, "ui.dismiss", json!({}));
    }
    let page = tables(&s).page.to_string();
    let pin = |s: &ShellModel, label: &str| {
        let c = cp(s, label);
        json!({"cp": {"function": c.function.to_string(), "idx": c.idx}})
    };
    let route = |s: &ShellModel, points: &[(i64, i64)]| -> Value {
        points
            .iter()
            .map(|k| {
                let p = grid_point(s, *k);
                json!([p.0, p.1])
            })
            .collect()
    };
    for (a, b, points) in [
        ("-103K1:A2", "-103K2:A2", [(55, 24), (55, 26), (65, 26), (65, 24)]),
        ("-103K1:A1", "-103K2:A1", [(55, 20), (55, 17), (65, 17), (65, 20)]),
    ] {
        let params = json!({"a": pin(&s, a), "b": pin(&s, b), "page": page, "route": route(&s, &points)});
        done(
            &mut s,
            "command.run",
            json!({"cmd": "connection.draw", "params": params}),
        );
    }
    let wire = |s: &ShellModel, a: &str| -> TableConnection {
        let t = tables(s);
        let f = t.cps.iter().find(|c| c.label == a).expect("the CP").clone();
        t.connections
            .iter()
            .find(|c| {
                c.a == TableEnd::Cp {
                    function: f.function,
                    idx: f.idx,
                }
            })
            .expect("the wire")
            .clone()
    };
    let upper = wire(&s, "-103K1:A1").polyline;
    let centre = |s: &ShellModel, tag: &str| {
        let t = tables(s);
        let r = t
            .reps
            .iter()
            .find(|r| {
                t.cps
                    .iter()
                    .any(|c| c.rep == r.id && c.label == format!("{tag}:A1"))
            })
            .expect("the coil")
            .clone();
        sheet(s, ((r.body[0] + r.body[2]) / 2, (r.body[1] + r.body[3]) / 2))
    };
    let (k1, k2) = (centre(&s, "-103K1"), centre(&s, "-103K2"));
    done(&mut s, "canvas.press", at(k1, json!({})));
    done(&mut s, "canvas.release", at(k1, json!({})));
    done(&mut s, "canvas.press", at(k2, json!({"shift": true})));
    done(&mut s, "canvas.release", at(k2, json!({"shift": true})));
    let d = grid_point(&s, (0, 24)).1 - grid_point(&s, (0, 20)).1;
    let down = sheet(&s, (0, d)).1 - sheet(&s, (0, 0)).1;
    let rev = s.revision();
    done(&mut s, "canvas.press", at(k2, json!({})));
    done(&mut s, "canvas.pointer", at((k2.0, k2.1 + down), json!({})));
    done(&mut s, "canvas.release", at((k2.0, k2.1 + down), json!({})));
    assert_eq!(s.revision(), rev.map(|r| r + 1), "one undo step");
    // The upper wire: its route translated, vertex for vertex.
    let moved: Vec<(i64, i64)> = upper.iter().map(|p| (p.0, p.1 + d)).collect();
    assert_eq!(wire(&s, "-103K1:A1").polyline, moved);
    // The lower wire: routed again, through no symbol, and the page breaks no hard rule.
    let lower = wire(&s, "-103K1:A2");
    let draft = s.canvas().unwrap().page().draft.clone();
    let m = measure(&draft);
    let f = &m.findings;
    assert_eq!(
        (
            f.through_points.len(),
            f.on_wires.len(),
            f.through_parts.len(),
            f.across_texts.len()
        ),
        (0, 0, 0, 0),
        "{:?}",
        lower.polyline
    );
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(wire(&s, "-103K1:A1").polyline, upper, "the undo restores both");
}

/// An unrouted connection's dashed line is no wire, so a moved wire whose followed route lies
/// along it stays clean and keeps its route vertex for vertex. On folio 103, -103K1:A2 → -103K2:A2 is unrouted along
/// row 24, and the routed -103K3:A1 → -103K4:A1 runs along row 24 between them; -103K4 moves one step right.
#[test]
fn a_followed_route_along_an_unrouted_line_is_kept() {
    let tmp = Tmp::new("rt3");
    let mut s = actual_size(&tmp, "103");
    coils_and_wires(
        &mut s,
        &[(55, 20), (65, 20), (58, 30), (62, 30)],
        &[
            ("-103K1:A2", "-103K2:A2", &[]),
            (
                "-103K3:A1",
                "-103K4:A1",
                &[(58, 30), (58, 24), (62, 24), (62, 30)],
            ),
        ],
    );
    let routed = |s: &ShellModel| -> Vec<(i64, i64)> {
        let t = tables(s);
        t.connections
            .iter()
            .find(|c| end_label(&t, &c.a) == "-103K3:A1")
            .expect("the routed wire")
            .polyline
            .clone()
    };
    let k4 = {
        let t = tables(&s);
        let r = t
            .reps
            .iter()
            .find(|r| t.cps.iter().any(|c| c.rep == r.id && c.label == "-103K4:A1"))
            .expect("-103K4")
            .clone();
        sheet(&s, ((r.body[0] + r.body[2]) / 2, (r.body[1] + r.body[3]) / 2))
    };
    let step = sheet(&s, grid_point(&s, (1, 0))).0 - sheet(&s, grid_point(&s, (0, 0))).0;
    done(&mut s, "canvas.press", at(k4, json!({})));
    done(&mut s, "canvas.pointer", at((k4.0 + step, k4.1), json!({})));
    done(
        &mut s,
        "canvas.release",
        at((k4.0 + step, k4.1), json!({"alt": true})),
    );
    let expected: Vec<(i64, i64)> = [(58, 30), (58, 24), (63, 24), (63, 30)]
        .iter()
        .map(|k| grid_point(&s, *k))
        .collect();
    assert_eq!(routed(&s), expected, "followed, not routed again");
}

/// ADR-0007 decision 4: a contact dragged onto a routed wire, its two CPs on the wire facing its ends,
/// lists no proposal, since a move never splits a wire; the release changes no connection.
#[test]
fn a_move_onto_a_wire_lists_no_split() {
    let tmp = Tmp::new("rt12");
    let mut s = actual_size(&tmp, "103");
    coils_and_wires(
        &mut s,
        &[(60, 20), (60, 40)],
        &[("-103K1:A2", "-103K2:A1", &[(60, 24), (60, 40)])],
    );
    done(
        &mut s,
        "place.pick",
        json!({"symbol": "ew.iec.contact-no@qet10", "letter": "K"}),
    );
    let p = grid_point(&s, (70, 30));
    cursor(&mut s, p);
    done(&mut s, "canvas.activate_alt", json!({}));
    done(&mut s, "ui.dismiss", json!({}));
    let t = tables(&s);
    let c = t.reps.iter().find(|r| r.pos == p).expect("the contact").clone();
    let n = t.connections.len();
    let centre = sheet(&s, ((c.body[0] + c.body[2]) / 2, (c.body[1] + c.body[3]) / 2));
    let left = sheet(&s, grid_point(&s, (0, 0))).0 - sheet(&s, grid_point(&s, (10, 0))).0;
    done(&mut s, "canvas.press", at(centre, json!({})));
    done(
        &mut s,
        "canvas.pointer",
        at((centre.0 + left, centre.1), json!({})),
    );
    assert_eq!(s.tool().state(), "dragging");
    assert_eq!(describe_line(&s, "canvas proposals "), None);
    done(
        &mut s,
        "canvas.release",
        at((centre.0 + left, centre.1), json!({})),
    );
    assert_eq!(tables(&s).connections.len(), n, "no split, no wire");
}

/// The connect-on-move key pressed during a drag turns the state the move's prompt
/// shows at once and keeps its readout; no notice takes the prompt's place.
#[test]
fn the_connect_on_move_key_keeps_the_move_s_readout() {
    use ew_viewmodel::command_bar::hud;
    let tmp = Tmp::new("c2");
    let mut s = actual_size(&tmp, "103");
    coils_and_wires(&mut s, &[(60, 20)], &[]);
    let t = tables(&s);
    let r = t
        .reps
        .iter()
        .find(|r| t.cps.iter().any(|c| c.rep == r.id && c.label == "-103K1:A1"))
        .expect("-103K1")
        .clone();
    let centre = sheet(&s, ((r.body[0] + r.body[2]) / 2, (r.body[1] + r.body[3]) / 2));
    let step = sheet(&s, grid_point(&s, (1, 0))).0 - sheet(&s, grid_point(&s, (0, 0))).0;
    done(&mut s, "canvas.press", at(centre, json!({})));
    done(
        &mut s,
        "canvas.pointer",
        at((centre.0 + step, centre.1), json!({})),
    );
    let readout = match s.tool_ghost() {
        Some(ew_viewmodel::tools::Ghost::Move { readout, .. }) => readout,
        other => panic!("a move's ghost: {other:?}"),
    };
    assert_eq!(hud(&s).prompt, format!("{readout} \u{b7} C Connect on move: on"));
    done(&mut s, "tool.connect_on_move", json!({}));
    assert_eq!(s.tool_notice(), None);
    assert_eq!(hud(&s).prompt, format!("{readout} \u{b7} C Connect on move: off"));
    done(&mut s, "tool.connect_on_move", json!({}));
    assert_eq!(hud(&s).prompt, format!("{readout} \u{b7} C Connect on move: on"));
}

/// A wire to draw: its two CP labels and its route's grid indices.
type WireSpec<'a> = (&'a str, &'a str, &'a [(i64, i64)]);

/// Coils at the grid indices `ks` on folio 103 (`-103K1`, `-103K2`, … in this order) and the wires `(a, b, route)`
/// between their CPs, each route a list of grid indices (empty: unrouted), drawn by `connection.draw`.
fn coils_and_wires(s: &mut ShellModel, ks: &[(i64, i64)], wires: &[WireSpec<'_>]) {
    for k in ks {
        done(
            s,
            "place.pick",
            json!({"symbol": "ew.iec.coil@qet10", "letter": "K"}),
        );
        let p = grid_point(s, *k);
        // With Alt: the coils join only by the wires given, never by autoconnect.
        cursor(s, p);
        done(s, "canvas.activate_alt", json!({}));
        done(s, "ui.dismiss", json!({}));
    }
    let page = tables(s).page.to_string();
    for (a, b, points) in wires {
        let pin = |label: &str| {
            let c = cp(s, label);
            json!({"cp": {"function": c.function.to_string(), "idx": c.idx}})
        };
        let route: Vec<Value> = points
            .iter()
            .map(|k| {
                let p = grid_point(s, *k);
                json!([p.0, p.1])
            })
            .collect();
        let params = json!({"a": pin(a), "b": pin(b), "page": page, "route": route});
        done(
            s,
            "command.run",
            json!({"cmd": "connection.draw", "params": params}),
        );
    }
}

/// The card line of the describe text, while a card is open.
fn card_line(s: &ShellModel) -> String {
    describe_line(s, "card ").expect("a card")
}

/// On folio 103 with two unrouted wires, one between two free coils and one from a CP whose stub ends in another coil,
/// Route routes what it can at once in one undo step, names the wire it routed with Undo and says what is in the
/// other's way, in en-GB and nl-NL; a second Route changes nothing and says that the folio's wires the person drew keep
/// their routes (they would run better routed anew, so it offers that).
#[test]
fn route_applies_at_once_names_the_wires_and_says_what_stands_in_the_way() {
    let tmp = Tmp::new("rw1");
    let mut s = actual_size(&tmp, "103");
    coils_and_wires(
        &mut s,
        &[(55, 20), (55, 29), (70, 20), (70, 24)],
        &[("-103K1:A2", "-103K2:A1", &[]), ("-103K3:A2", "-103K2:A2", &[])],
    );
    done(&mut s, "ui.dismiss", json!({}));
    let rev = s.revision();
    done(&mut s, "layout.route", json!({}));
    assert_eq!(describe_line(&s, "card "), None, "no card: Route acts at once");
    assert_eq!(s.revision(), rev.map(|r| r + 1), "one undo step");
    let said = s.toast().map(|t| t.text.clone()).unwrap_or_default();
    assert!(said.starts_with("Routed 1 wire: "), "{said}");
    assert!(
        said.contains(" No way for -103K3:A2 → -103K2:A2: symbols are in its way."),
        "{said}"
    );
    let t = tables(&s);
    let routed: Vec<bool> = t
        .connections
        .iter()
        .filter(|c| c.polyline.len() > 1 && cp_label_at(&t, c).starts_with("-103K"))
        .map(|c| c.stored_route)
        .collect();
    assert_eq!(routed.iter().filter(|r| **r).count(), 1, "{routed:?}");
    // Nothing changes, and it says the person's wires keep their routes, in both languages: on the sample's 103 the one
    // the first Route found no way for and the sample's wire to the earth stud, drawn with a corner (the sample's other
    // wires are the route tool's).
    let rev = s.revision();
    done(&mut s, "layout.route", json!({}));
    assert_eq!(s.revision(), rev, "nothing committed");
    let said = s.toast().map(|t| t.text.clone()).unwrap_or_default();
    assert!(
        said.starts_with("Nothing changed: ") && said.contains("2 wires keep the routes they have."),
        "{said}"
    );
    done(&mut s, "view.language", json!({"value": "nl"}));
    done(&mut s, "layout.route", json!({}));
    let said = s.toast().map(|t| t.text.clone()).unwrap_or_default();
    assert!(
        said.starts_with("Niets veranderd: ") && said.contains("2 draden houden de route die ze hebben."),
        "{said}"
    );
}

/// A route the person drew that is broken (it runs through another coil) is replaced by a page-wide Route only after a
/// preview (docs/design/06a-drafting.md §7.2): the card names the wire, the canvas draws the planned route, nothing
/// changes until Apply, and Apply stores it in one step.
#[test]
fn route_previews_a_broken_route_the_person_drew() {
    let tmp = Tmp::new("rw3");
    let mut s = actual_size(&tmp, "103");
    coils_and_wires(
        &mut s,
        &[(55, 20), (55, 29), (60, 29)],
        &[(
            "-103K1:A2",
            "-103K3:A2",
            &[(55, 24), (55, 36), (60, 36), (60, 33)],
        )],
    );
    done(&mut s, "ui.dismiss", json!({}));
    let rev = s.revision();
    done(&mut s, "layout.route", json!({}));
    assert_eq!(s.revision(), rev, "nothing changed yet");
    let card = card_line(&s);
    assert!(card.contains("\"layout.apply\""), "{card}");
    assert!(card.contains("You drew this wire and it is broken"), "{card}");
    let group = s.area().unwrap().focused;
    assert!(!s.route_preview(group).is_empty(), "the canvas draws the plan");
    done(&mut s, "preview.apply", json!({}));
    assert_eq!(s.revision(), rev.map(|r| r + 1), "one undo step");
    assert!(s.route_preview(group).is_empty(), "the plan goes with the card");
}

/// The Route card of a broken route the person drew keeps its lead and its rows as keyed texts, and the page it names by
/// its folio: after a language switch they read in Dutch, and back in English as they did.
#[test]
fn a_route_card_follows_the_language() {
    use ew_viewmodel::shell::CardOrigin;
    let tmp = Tmp::new("rw-nl");
    let mut s = actual_size(&tmp, "103");
    coils_and_wires(
        &mut s,
        &[(55, 20), (55, 29), (60, 29)],
        &[(
            "-103K1:A2",
            "-103K3:A2",
            &[(55, 24), (55, 36), (60, 36), (60, 33)],
        )],
    );
    done(&mut s, "ui.dismiss", json!({}));
    done(&mut s, "layout.route", json!({}));
    let said = |s: &ShellModel| {
        let Some(CardOrigin::Route {
            lead, rows, folio, ..
        }) = s.property_grid().card().map(|c| c.origin.clone())
        else {
            panic!("a Route card")
        };
        assert_eq!(folio, "103", "the toast names the page by its folio");
        let render = ew_viewmodel::strings::render;
        let mut lines = vec![render(&lead)];
        lines.extend(rows.iter().map(render));
        lines
    };
    let english = said(&s);
    done(&mut s, "view.language", json!({"value": "nl"}));
    let dutch = said(&s);
    done(&mut s, "view.language", json!({"value": "en"}));
    assert_eq!(said(&s), english);
    assert_eq!(dutch.len(), english.len());
    for (en, nl) in english.iter().zip(&dutch) {
        assert_ne!(en, nl, "a statement left in English: {english:?} {dutch:?}");
    }
}

/// The label of a connection's end `a`.
fn cp_label_at(t: &PageTables, c: &TableConnection) -> String {
    end_label(t, &c.a)
}

/// Route with one wire the person drew selected routes it again, at once and in one undo step, and names it; the
/// page's other wires keep their routes. With nothing selected, a page-wide Route leaves his route alone.
#[test]
fn route_routes_a_selected_wire_again_and_leaves_his_route_alone_otherwise() {
    let tmp = Tmp::new("rw2");
    let mut s = actual_size(&tmp, "103");
    coils_and_wires(
        &mut s,
        &[(55, 20), (65, 20)],
        &[(
            "-103K1:A2",
            "-103K2:A2",
            &[(55, 24), (55, 31), (60, 31), (60, 26), (65, 26), (65, 24)],
        )],
    );
    let before = tables(&s);
    let wire = before
        .connections
        .iter()
        .find(|c| end_label(&before, &c.a) == "-103K1:A2")
        .expect("the wire")
        .clone();
    // Nothing selected: his route is no job.
    done(&mut s, "ui.dismiss", json!({}));
    let rev = s.revision();
    done(&mut s, "layout.route", json!({}));
    assert_eq!(s.revision(), rev, "his route is left alone");
    let mid = sheet(
        &s,
        (wire.polyline[1].0, (wire.polyline[1].1 + wire.polyline[2].1) / 2),
    );
    done(&mut s, "canvas.press", at(mid, json!({})));
    done(&mut s, "canvas.release", at(mid, json!({})));
    done(&mut s, "layout.route", json!({}));
    assert_eq!(describe_line(&s, "card "), None, "no card");
    assert_eq!(s.revision(), rev.map(|r| r + 1), "one step");
    // It says that the selection was the scope, and how to route the page.
    let said = s.toast().map(|t| t.text.clone()).unwrap_or_default();
    assert!(said.starts_with("Routed 1 selected wire: "), "{said}");
    assert!(
        said.ends_with(" Select nothing to route the whole page."),
        "{said}"
    );
    let after = tables(&s);
    let now = after
        .connections
        .iter()
        .find(|c| c.id == wire.id)
        .expect("the wire");
    assert_ne!(now.polyline, wire.polyline, "routed again");
    let others = |t: &PageTables| -> Vec<(ew_api::output::Uuid, Vec<(i64, i64)>)> {
        t.connections
            .iter()
            .filter(|c| c.id != wire.id)
            .map(|c| (c.id, c.polyline.clone()))
            .collect()
    };
    assert_eq!(others(&after), others(&before), "nothing else changes");
    // Again on the same wire: nothing to route in the selection, and the same way to the page.
    done(&mut s, "layout.route", json!({}));
    assert_eq!(
        s.toast().map(|t| t.text.clone()).unwrap_or_default(),
        "Nothing to route in the 1 selected item: no wire would run better. Select nothing to route the whole page."
    );
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(
        tables(&s).connections,
        before.connections,
        "one undo takes it back"
    );
}

/// A page whose routes carry no `computed` mark, as in a project made before it: a page-wide Route changes nothing,
/// says so with the number of wires that keep their routes (never that every wire runs as well as the rules allow),
/// and offers Route these too…, which opens the preview card; nothing changes until Apply, and Apply is one undo step
/// that gives the person's detour a new route.
#[test]
fn route_names_the_wires_it_left_as_the_person_s_and_offers_to_route_them_too() {
    let tmp = Tmp::new("rw4");
    let mut s = actual_size(&tmp, "103");
    coils_and_wires(
        &mut s,
        &[(55, 20), (65, 20)],
        &[(
            "-103K1:A2",
            "-103K2:A2",
            &[(55, 24), (55, 31), (60, 31), (60, 26), (65, 26), (65, 24)],
        )],
    );
    let before = tables(&s);
    let wire = before
        .connections
        .iter()
        .find(|c| end_label(&before, &c.a) == "-103K1:A2")
        .expect("the wire")
        .clone();
    done(&mut s, "ui.dismiss", json!({}));
    let rev = s.revision();
    done(&mut s, "layout.route", json!({}));
    assert_eq!(s.revision(), rev, "nothing changes");
    let toast = s.toast().cloned().expect("a toast");
    assert!(toast.text.starts_with("Nothing changed: "), "{}", toast.text);
    assert!(
        toast.text.contains(" keep the routes they have."),
        "{}",
        toast.text
    );
    assert!(
        !toast.text.contains("as well as the rules allow"),
        "{}",
        toast.text
    );
    assert_eq!(
        ew_viewmodel::strings::text(ew_viewmodel::key!("note-action-route-his")),
        "Route these too…"
    );
    done(
        &mut s,
        "notifications.run",
        json!({"entry": toast.serial, "action": "route_his"}),
    );
    assert_eq!(s.revision(), rev, "nothing changed yet");
    let card = card_line(&s);
    assert!(card.contains("\"layout.apply\""), "{card}");
    assert!(card.contains(" you drew get"), "{card}");
    done(&mut s, "preview.apply", json!({}));
    assert_eq!(s.revision(), rev.map(|r| r + 1), "one undo step");
    let now = tables(&s);
    let now = now
        .connections
        .iter()
        .find(|c| c.id == wire.id)
        .expect("the wire");
    assert_ne!(now.polyline, wire.polyline, "routed anew");
}

/// The selected wire's handles by keyboard: Tab gives the first handle the focus and it shows as hot, an
/// arrow moves it one grid step in one undo step and the focus stays on it, Shift+Tab goes back round to the last,
/// and Esc gives the focus back to the wire, which stays selected.
#[test]
fn tab_and_the_arrows_move_a_handle_of_the_selected_wire() {
    let tmp = Tmp::new("rh1");
    let mut s = actual_size(&tmp, "103");
    coils_and_wires(
        &mut s,
        &[(55, 20), (65, 20)],
        &[(
            "-103K1:A2",
            "-103K2:A2",
            &[(55, 24), (55, 31), (60, 31), (60, 26), (65, 26), (65, 24)],
        )],
    );
    let t = tables(&s);
    let wire = t
        .connections
        .iter()
        .find(|c| end_label(&t, &c.a) == "-103K1:A2")
        .expect("the wire")
        .clone();
    let mid = sheet(
        &s,
        (wire.polyline[1].0, (wire.polyline[1].1 + wire.polyline[2].1) / 2),
    );
    // Nothing to step: Tab is the window's, and moves the focus on.
    assert!(!s.canvas_steps(1), "Select idle with nothing selected");
    assert_eq!(s.shortcut_action("tool.next_proposal").0, "ui.focus_next");
    done(&mut s, "canvas.press", at(mid, json!({})));
    done(&mut s, "canvas.release", at(mid, json!({})));
    assert!(s.canvas_steps(1), "the selected wire's handles are to step");
    // The pointer away from the wire, so that only the keyboard's handle is hot.
    let away = sheet(&s, grid_point(&s, (20, 10)));
    done(&mut s, "canvas.pointer", at(away, json!({})));
    let key = |s: &mut ShellModel, action: &'static str| {
        let (a, p) = s.shortcut_action(action);
        assert!(a.starts_with("route.handle"), "{action} → {a}");
        done(s, a, p);
    };
    let hot = |s: &ShellModel| -> Vec<(i64, i64)> {
        s.tool_overlay()
            .items
            .iter()
            .filter_map(|i| match i {
                OverlayItem::Grip { at, hot: true } => Some(*at),
                _ => None,
            })
            .collect()
    };
    assert!(hot(&s).is_empty(), "no handle has the focus yet");
    let prompt = |s: &ShellModel| ew_viewmodel::command_bar::hud(s).prompt;
    assert_eq!(
        prompt(&s),
        "1 selected · Tab chooses a handle for the arrow keys · Del deletes"
    );
    let mid = |s: &ShellModel, a: (i64, i64), b: (i64, i64)| {
        sheet(s, (a.0 + (b.0 - a.0) / 2, a.1 + (b.1 - a.1) / 2))
    };
    let p = wire.polyline.clone();
    // Tab: the first handle, the middle of the wire's first segment.
    key(&mut s, "tool.next_proposal");
    assert_eq!(hot(&s), [mid(&s, p[0], p[1])]);
    assert!(prompt(&s).starts_with("Handle 1 of "), "{}", prompt(&s));
    // Shift+Tab from the first does not go round to the last: the walk ends, the keyboard leaves the canvas for the
    // pane before it, and the handle lets go.
    assert_eq!(s.shortcut_action("layout.previous").0, "ui.focus_previous");
    // Tab on to the bend after the first handle; Down moves it a step, one undo step, and the focus stays on it.
    key(&mut s, "tool.next_proposal");
    assert_eq!(hot(&s), [sheet(&s, p[1])]);
    key(&mut s, "tool.next_proposal");
    let rev = s.revision();
    key(&mut s, "cursor.down");
    assert_eq!(s.revision(), rev.map(|r| r + 1), "one step");
    let moved = tables(&s)
        .connections
        .iter()
        .find(|c| c.id == wire.id)
        .expect("the wire")
        .polyline
        .clone();
    assert_eq!(
        (moved[1], moved[2]),
        (grid_point(&s, (55, 32)), grid_point(&s, (60, 32))),
        "{moved:?}"
    );
    assert_eq!(hot(&s), [mid(&s, moved[1], moved[2])]);
    // Esc gives the focus back to the wire, which stays selected; the arrows move the grid cursor again.
    done(&mut s, "ui.dismiss", json!({}));
    assert!(hot(&s).is_empty());
    assert!(s.selection().contains(ew_dl::EntityRef(wire.id)));
    assert_eq!(s.shortcut_action("cursor.right").0, "cursor.right");
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(
        tables(&s)
            .connections
            .iter()
            .find(|c| c.id == wire.id)
            .map(|c| c.polyline.clone()),
        Some(wire.polyline.clone()),
        "one undo takes it back"
    );
    // A second Esc deselects the wire (the first gave its handle back): the walk over, nothing is held.
    done(&mut s, "ui.dismiss", json!({}));
    assert!(!s.selection().contains(ew_dl::EntityRef(wire.id)));
    // Tab walks the handles to the last and the next Tab leaves the canvas: it does not go round.
    let on_wire = mid(&s, p[0], p[1]);
    done(&mut s, "canvas.press", at(on_wire, json!({})));
    done(&mut s, "canvas.release", at(on_wire, json!({})));
    let mut steps = 0;
    while s.canvas_steps(1) {
        key(&mut s, "tool.next_proposal");
        steps += 1;
        assert!(steps < 50, "the walk ends");
    }
    assert!(steps >= 2, "the wire has handles to walk: {steps}");
    assert_eq!(s.shortcut_action("tool.next_proposal").0, "ui.focus_next");
    done(&mut s, "route.handle", json!({"step": 1}));
    assert_eq!(s.focus(), Some(ew_viewmodel::shell::Focus::Properties));
    done(&mut s, "canvas.pointer", at(away, json!({})));
    assert!(hot(&s).is_empty(), "the handle let go");
}

/// Tab must not land on a handle at the wire's far end, and an arrow that cannot move the handle must say so. A wire
/// drawn from its right end to its left: the first Tab takes the handle
/// at the end a person reads first (the left one), the status line names it (its place and the arrows that move it),
/// and an arrow along its segment moves nothing and says so in the status line.
#[test]
fn tab_starts_at_the_wires_left_end_and_an_arrow_that_cannot_move_says_so() {
    let tmp = Tmp::new("rh2");
    let mut s = actual_size(&tmp, "103");
    coils_and_wires(
        &mut s,
        &[(55, 20), (65, 20)],
        &[(
            "-103K2:A2",
            "-103K1:A2",
            &[(65, 24), (65, 26), (60, 26), (60, 31), (55, 31), (55, 24)],
        )],
    );
    let t = tables(&s);
    let wire = t
        .connections
        .iter()
        .find(|c| end_label(&t, &c.a) == "-103K2:A2")
        .expect("the wire")
        .clone();
    let p = wire.polyline.clone();
    let at_seg = |s: &ShellModel, a: (i64, i64), b: (i64, i64)| {
        sheet(s, (a.0 + (b.0 - a.0) / 2, a.1 + (b.1 - a.1) / 2))
    };
    let mid = at_seg(&s, p[1], p[2]);
    done(&mut s, "canvas.press", at(mid, json!({})));
    done(&mut s, "canvas.release", at(mid, json!({})));
    let away = sheet(&s, grid_point(&s, (20, 10)));
    done(&mut s, "canvas.pointer", at(away, json!({})));
    let hot = |s: &ShellModel| -> Vec<(i64, i64)> {
        s.tool_overlay()
            .items
            .iter()
            .filter_map(|i| match i {
                OverlayItem::Grip { at, hot: true } => Some(*at),
                _ => None,
            })
            .collect()
    };
    let key = |s: &mut ShellModel, action: &'static str| {
        let (a, p) = s.shortcut_action(action);
        done(s, a, p);
    };
    // The first Tab: the upright segment at the left end, -103K1:A2's.
    key(&mut s, "tool.next_proposal");
    let n = p.len();
    assert_eq!(hot(&s), [at_seg(&s, p[n - 2], p[n - 1])]);
    let prompt = ew_viewmodel::command_bar::hud(&s).prompt;
    assert!(
        prompt.starts_with("Handle 1 of 9, a vertical segment: \u{2190} and \u{2192} move it"),
        "{prompt}"
    );
    // Up along it moves nothing and says why where the person looks.
    let rev = s.revision();
    key(&mut s, "cursor.up");
    assert_eq!(s.revision(), rev, "nothing moved");
    assert_eq!(
        s.status_note().as_deref(),
        Some("This handle moves left and right only: press \u{2190} or \u{2192}.")
    );
    // Tab goes on along the wire: the bend after it.
    key(&mut s, "tool.next_proposal");
    assert_eq!(hot(&s), [sheet(&s, p[n - 2])]);
}

/// Route with nothing selected routes the page's wires, the unrouted one included.
#[test]
fn route_with_nothing_selected_takes_the_page() {
    let tmp = Tmp::new("rt6");
    let mut s = actual_size(&tmp, "103");
    coils_and_wires(&mut s, &[(55, 20), (55, 29)], &[("-103K1:A2", "-103K2:A1", &[])]);
    done(&mut s, "ui.dismiss", json!({}));
    assert!(s.selection().is_empty());
    let routed = |s: &ShellModel| {
        let t = tables(s);
        t.connections
            .iter()
            .find(|c| end_label(&t, &c.a) == "-103K1:A2")
            .expect("the wire")
            .stored_route
    };
    assert!(!routed(&s));
    done(&mut s, "layout.route", json!({}));
    assert!(routed(&s), "routed");
}

// ---------------------------------------------------------------------------------------------------------------
// Route edit and the split on insert (WR5)

#[test]
fn a_stored_route_and_a_contact_inserted_split_the_wire() {
    let tmp = Tmp::new("split");
    let mut s = actual_size(&tmp, "101");
    // The wire from -101G1:PE up to a junction, routed by the sample's script.
    let e55 = cp(&s, "-101G1:PE");
    let at_e55 = |e: &TableEnd| matches!(e, TableEnd::Cp { function, idx } if *function == e55.function && *idx == e55.idx);
    let w13 = tables(&s)
        .connections
        .iter()
        .find(|c| {
            (matches!(c.a, TableEnd::Junction { .. }) && at_e55(&c.b))
                || (matches!(c.b, TableEnd::Junction { .. }) && at_e55(&c.a))
        })
        .expect("W13")
        .clone();
    let drawn = line(&w13);
    // W13's printed number before the insert.
    let number_before = {
        let (sample, _) = ew_api::Session::open_read_only(&tmp.0.join("sample.ew"), "test").unwrap();
        sample
            .property_sheet(&[w13.id.to_string().parse().unwrap()])
            .header
            .title
    };
    // An override first, so the split shows it copied (FR-CON-008), and a ring lug set by hand at -101G1:PE.
    done(
        &mut s,
        "command.run",
        json!({"cmd": "fields.set", "params": {
            "kind": "connection", "targets": [w13.id.to_string()], "path": "overrides.csa", "value": "1.5"
        }}),
    );
    let end = if at_e55(&w13.a) {
        "overrides.end_a"
    } else {
        "overrides.end_b"
    };
    done(
        &mut s,
        "command.run",
        json!({"cmd": "fields.set", "params": {
            "kind": "connection", "targets": [w13.id.to_string()], "path": end, "value": {"treatment": "ring_lug"}
        }}),
    );
    // The drawn polyline stored as the wire's route.
    let route: Vec<Value> = drawn.iter().map(|p| json!([p.0, p.1])).collect();
    done(
        &mut s,
        "command.run",
        json!({"cmd": "connection.route", "params": {"connection": w13.id.to_string(), "route": route}}),
    );
    let routed = tables(&s)
        .connections
        .iter()
        .find(|c| c.id == w13.id)
        .unwrap()
        .clone();
    assert!(routed.stored_route);
    assert_eq!(line(&routed), drawn);
    // A contact dropped onto its longest vertical segment, its CPs facing the ends: one split proposal, no hint.
    let seg = drawn
        .windows(2)
        .filter(|w| w[0].0 == w[1].0)
        .max_by_key(|w| (w[0].1 - w[1].1).abs())
        .expect("a vertical segment");
    let x = seg[0].0;
    let (y0, y1) = (seg[0].1.min(seg[1].1), seg[0].1.max(seg[1].1));
    let sn = s.canvas().unwrap().page().snapper.clone();
    let k = (sn.grid_index_of(y0) + sn.grid_index_of(y1)) / 2 - 2;
    let p = (x, sn.page_of_index(k));
    done(
        &mut s,
        "place.pick",
        json!({"symbol": "ew.iec.contact-no@qet10", "letter": "K"}),
    );
    cursor(&mut s, p);
    let line_text = describe_line(&s, "canvas proposals ").expect("the split proposal");
    assert!(line_text.ends_with(" -> segment"), "{line_text}");
    assert_eq!(canvas(&s)["ghost"]["hints"], 1);
    let before = tables(&s);
    done(&mut s, "canvas.activate", json!({}));
    let after = tables(&s);
    assert_eq!(
        after.connections.len(),
        before.connections.len() + 1,
        "W13 split in two"
    );
    let kept = after
        .connections
        .iter()
        .find(|c| c.id == w13.id)
        .expect("W13 keeps its ID");
    let new = new_connections(&before, &after);
    assert_eq!(new.len(), 1);
    // W13 keeps one of its ends (the one its number is counted from, FR-CON-008) and the new half the other.
    let ends = |c: &TableConnection| [end_label(&after, &c.a), end_label(&after, &c.b)];
    let (kept_ends, new_ends) = (ends(kept), ends(&new[0]));
    let w13_ends = [end_label(&before, &w13.a), end_label(&before, &w13.b)];
    assert!(
        (kept_ends.contains(&w13_ends[0]) && new_ends.contains(&w13_ends[1]))
            || (kept_ends.contains(&w13_ends[1]) && new_ends.contains(&w13_ends[0])),
        "{w13_ends:?}: kept {kept_ends:?}, new {new_ends:?}"
    );
    // The records: W13's number spec stays on the kept side, both halves carry the override, the new half's number is
    // unassigned. (The sample prints connection-oriented numbers derived for every wire, so the new half prints the
    // next derived number, not `?`: `?` is the text of an unassigned number with online wire numbering off.)
    done(&mut s, "file.save", json!({}));
    let (session, _) = ew_api::Session::open_read_only(&tmp.0.join("sample.ew"), "test").unwrap();
    let q = session.query();
    let rec = |id: &str| {
        let (_, c) = q
            .connections()
            .iter()
            .find(|(cid, _)| cid.to_string() == id)
            .expect("the connection");
        serde_json::to_value(&**c).unwrap()
    };
    let (kept, half) = (rec(&w13.id.to_string()), rec(&new[0].id.to_string()));
    // The wire's end set by hand at -101G1:PE stays with the half that lands there.
    let without_end = |o: &Value| {
        let mut o = o.clone();
        o.as_object_mut().map(|m| [m.remove("end_a"), m.remove("end_b")]);
        o
    };
    assert_eq!(without_end(&kept["overrides"]), json!({"csa": "1.5"}), "{kept}");
    assert_eq!(
        without_end(&half["overrides"]),
        without_end(&kept["overrides"]),
        "the same overrides on both halves"
    );
    let ends = [&kept, &half].map(|c| c["overrides"].get(&end["overrides.".len()..]).is_some());
    assert_eq!(ends.iter().filter(|e| **e).count(), 1, "{kept} {half}");
    // The wire that lands on -101G1:PE keeps its ring lug there, beside the sample's one at its earth stud.
    let t = session.navigator_table(ew_api::output::NavKind::Connections);
    let col = |k: &str| t.columns.iter().position(|c| c.key == k).expect("a column");
    let rings: Vec<(String, String)> = (t.nodes.iter().filter(|n| n.table_row))
        .flat_map(|n| {
            [("from", "from_cp", "from_end"), ("to", "to_cp", "to_end")]
                .into_iter()
                .filter(|(_, _, e)| n.cells[col(e)].starts_with("ring lug"))
                .map(|(d, c, _)| (n.cells[col(d)].clone(), n.cells[col(c)].clone()))
                .collect::<Vec<_>>()
        })
        .collect();
    assert!(
        rings.contains(&("-101G1".to_owned(), "PE".to_owned())),
        "{rings:?}"
    );
    assert!(
        kept.get("number").and_then(|n| n.get("assigned")).is_some(),
        "W13 keeps its number on the part with its From end: {kept}"
    );
    assert!(
        half.get("number").and_then(|n| n.get("assigned")).is_some(),
        "the new half is a new wire with the next free number: {half}"
    );
    drop(q);
    let printed = |id: &str| session.property_sheet(&[id.parse().unwrap()]).header.title;
    let (kept_number, half_number) = (printed(&w13.id.to_string()), printed(&new[0].id.to_string()));
    // FR-CON-008 keeps W13's record on the side of the end its number is counted from, so W13 prints the number the
    // page printed for it and the new half the next one.
    assert_eq!(
        kept_number, number_before,
        "{number_before}: kept {kept_number}, new half {half_number}"
    );
    assert!(
        half_number.starts_with("101.") && half_number != kept_number,
        "{half_number}"
    );
}

#[test]
fn route_edit_drags_a_middle_segment_of_a_selected_connection() {
    let tmp = Tmp::new("drag");
    let mut s = actual_size(&tmp, "102");
    // -102F1:2 to -X1021:1/a (one bend) given a Z route with a middle segment four grid rows above its upper end.
    let w = wire_between(&s, "-102F1:2", "-X1021:1/a");
    let pts = line(&w);
    assert_eq!(pts.len(), 3, "{pts:?}");
    let sn = s.canvas().unwrap().page().snapper.clone();
    let top = sn.grid_index_of(pts[0].1.min(pts[2].1)) - 4;
    let row = sn.page_of_index(top);
    let z = [pts[0], (pts[0].0, row), (pts[2].0, row), pts[2]];
    let route: Vec<Value> = z.iter().map(|p| json!([p.0, p.1])).collect();
    done(
        &mut s,
        "command.run",
        json!({"cmd": "connection.route", "params": {"connection": w.id.to_string(), "route": route}}),
    );
    done(&mut s, "select.set", json!({"ids": [w.id.to_string()]}));
    let on = sheet(&s, ((pts[0].0 + pts[2].0) / 2, row));
    let down = sheet(&s, ((pts[0].0 + pts[2].0) / 2, sn.page_of_index(top + 2)));
    // The selected wire shows a round handle on each segment and bend; the one under the pointer is hot, and
    // the pointer says the middle segment moves up and down.
    done(&mut s, "canvas.pointer", at(on, json!({})));
    let grips: Vec<bool> = s
        .tool_overlay()
        .items
        .iter()
        .filter_map(|i| match i {
            OverlayItem::Grip { hot, .. } => Some(*hot),
            _ => None,
        })
        .collect();
    assert_eq!(grips.len(), 5, "three segments and two bends: {grips:?}");
    assert_eq!(grips.iter().filter(|h| **h).count(), 1, "one hot handle");
    assert_eq!(s.grip_under_pointer(), Some(GripMove::UpDown));
    // Escape during a drag puts the wire back.
    let rev = s.revision();
    done(&mut s, "canvas.press", at(on, json!({})));
    done(&mut s, "canvas.pointer", at(down, json!({})));
    assert_eq!(s.tool().state(), "dragging");
    done(&mut s, "ui.dismiss", json!({}));
    done(&mut s, "canvas.release", at(down, json!({})));
    assert_eq!(s.revision(), rev, "Escape keeps the route");
    done(&mut s, "select.set", json!({"ids": [w.id.to_string()]}));
    done(&mut s, "canvas.press", at(on, json!({})));
    done(&mut s, "canvas.pointer", at(down, json!({})));
    assert_eq!(s.tool().state(), "dragging");
    assert!(s.tool_overlay().labels().any(|l| l.starts_with("dx 0.000 dy ")));
    done(&mut s, "canvas.dwell", json!({"ms": 80}));
    assert_eq!(s.preview_state().unwrap().name, "connection.route");
    done(&mut s, "canvas.release", at(down, json!({})));
    let moved = tables(&s)
        .connections
        .iter()
        .find(|c| c.id == w.id)
        .unwrap()
        .clone();
    let new_row = sn.page_of_index(top + 2);

    assert_eq!(
        line(&moved),
        vec![pts[0], (pts[0].0, new_row), (pts[2].0, new_row), pts[2]]
    );
    // WR6 (FR-CON-007): saved and reopened, the route is the same to the nm.
    let dragged = line(&moved);
    done(&mut s, "file.save", json!({}));
    done(&mut s, "file.close", json!({}));
    let dir = tmp.0.join("sample.ew");
    done(&mut s, "file.open", json!({"dir": dir.to_string_lossy()}));
    done(&mut s, "page.goto", json!({"folio": "102"}));
    let reopened = tables(&s)
        .connections
        .iter()
        .find(|c| c.id == w.id)
        .unwrap()
        .clone();
    assert_eq!(
        line(&reopened),
        dragged,
        "the same route after a save and a reopen"
    );
    // The first segment drags too (a route is edited with the mouse, on every
    // section of the wire): its end stays on the connection point with a stub of one grid step, and the wire jogs
    // after it. A press that does not move is a click, which selects.
    done(&mut s, "select.set", json!({"ids": [w.id.to_string()]}));
    let mid = (pts[0].1 + new_row) / 2;
    let first = sheet(&s, (pts[0].0, mid));
    done(&mut s, "canvas.press", at(first, json!({})));
    done(&mut s, "canvas.release", at(first, json!({})));
    assert_eq!(s.tool().state(), "idle");
    assert_eq!(line(&reopened), dragged, "a click moves nothing");
    let aside = sheet(&s, (sn.page_of_index(sn.grid_index_of(pts[0].0) + 2), mid));
    done(&mut s, "canvas.press", at(first, json!({})));
    done(&mut s, "canvas.pointer", at(aside, json!({})));
    assert_eq!(s.tool().state(), "dragging");
    done(&mut s, "canvas.release", at(aside, json!({})));
    let jogged = line(tables(&s).connections.iter().find(|c| c.id == w.id).unwrap());
    assert_eq!(
        (jogged.first(), jogged.last()),
        (dragged.first(), dragged.last()),
        "the ends stay"
    );
    assert!(jogged.len() > dragged.len(), "a stub and a jog: {jogged:?}");
    assert_eq!(
        jogged[0].0, jogged[1].0,
        "the stub leaves the end along the old segment"
    );
    assert!(
        jogged.windows(2).all(|w| w[0].0 == w[1].0 || w[0].1 == w[1].1),
        "a diagonal: {jogged:?}"
    );
}

// ---------------------------------------------------------------------------------------------------------------
// The junction sequence editor (WR7)

#[test]
fn the_junction_editor_lists_reorders_and_restyles() {
    let tmp = Tmp::new("junction");
    let mut s = actual_size(&tmp, "101");
    // The junction of the power supply's two + pins and the 24V source (the sample's script).
    let f55 = cp(&s, "-101G1:+1");
    let j1 = tables(&s)
        .junctions
        .iter()
        .find(|j| {
            j.sequence.first().is_some_and(|c| {
                tables(&s).connections.iter().any(|x| {
                    x.id == *c
                        && [x.a, x.b].iter().any(
                            |e| matches!(e, TableEnd::Cp { function, idx } if *function == f55.function && *idx == f55.idx),
                        )
                })
            })
        })
        .expect("J1")
        .clone();
    done(&mut s, "select.set", json!({"ids": [j1.id.to_string()]}));
    let calls = s.session_calls();
    // Enter on the selected junction opens the editor.
    done(&mut s, "canvas.activate", json!({}));
    let e = s.junction_editor().expect("the editor");
    assert_eq!(e.sequence_labels(), ["-101G1:+1", "24V", "-101G1:+2"]);
    assert_eq!(e.style, "bevel");
    assert_eq!(e.wiring, "chain");
    // The physical wires run on through the 24V source to its two targets on 102 and 104.
    assert_eq!(e.wires.len(), 3);
    assert_eq!(s.session_calls().junction_wires, calls.junction_wires + 1);
    let editor = canvas(&s)["junction_editor"].clone();
    assert_eq!(editor["sequence"], json!(["-101G1:+1", "24V", "-101G1:+2"]));
    let cell = editor["junction"].as_str().unwrap();
    assert!(cell.len() < 12 && !cell.is_empty(), "a cell, no UUID: {cell}");
    let text = s.describe();
    let head = text.lines().find(|l| l.starts_with("canvas junction ")).unwrap();
    assert!(
        head.ends_with("style bevel wiring chain sequence \"-101G1:+1\" \"24V\" \"-101G1:+2\""),
        "{head}"
    );
    assert_eq!(text.lines().filter(|l| l.starts_with("  wire \"")).count(), 3);
    // A reorder: one `junction.edit`, the editor follows, the wires follow (chain: the order is the run).
    let wires_before = e.wires.clone();
    let rev = s.revision();
    let runs = s.session_calls().run_script;
    done(&mut s, "junction.member", json!({"from": 0, "to": 2}));
    assert_eq!(s.revision(), rev.map(|r| r + 1));
    assert_eq!(s.session_calls().run_script, runs + 1, "one commit");
    let e = s.junction_editor().unwrap();
    assert_eq!(e.sequence_labels(), ["24V", "-101G1:+2", "-101G1:+1"]);

    assert_eq!(e.row, 2, "the moved member stays focused");
    assert_ne!(e.wires, wires_before, "the physical wires follow");
    // Style and wiring.
    done(&mut s, "junction.style", json!({"style": "bevel", "orient": 1}));
    let e = s.junction_editor().unwrap();
    assert_eq!(
        (e.style.as_str(), e.bevel_orient, e.wiring.as_str()),
        ("bevel", 1, "chain")
    );
    done(&mut s, "junction.wiring", json!({"wiring": "star"}));
    let e = s.junction_editor().unwrap();
    assert!(e.explicit_wiring && e.wiring == "star");
    assert_eq!(
        refused(&mut s, "junction.member", json!({"from": 0, "to": 9})),
        "reason-junction-member"
    );
    done(&mut s, "ui.dismiss", json!({}));
    assert!(s.junction_editor().is_none());
    assert_eq!(
        refused(&mut s, "junction.style", json!({"style": "dot"})),
        "reason-no-junction-editor"
    );
}

// ---------------------------------------------------------------------------------------------------------------
// Crossings, the 21 words and the exact counts (WR8's toggle, WR9, WR10)

#[test]
fn crossings_toggle_the_drawing_setting() {
    let tmp = Tmp::new("hops");
    let mut s = actual_size(&tmp, "103");
    assert!(!s.crossings_hops());
    assert!(describe_line(&s, "canvas crossings").is_none());
    done(&mut s, "project.crossings", json!({}));
    assert!(s.crossings_hops());
    assert_eq!(
        describe_line(&s, "canvas crossings").as_deref(),
        Some("canvas crossings hops")
    );
    assert!(
        s.describe()
            .contains("item project.crossings \"Show crossings as hops\" (checked) enabled")
    );
    done(&mut s, "project.crossings", json!({"on": false}));
    assert!(!s.crossings_hops());
    assert!(
        describe_line(&s, "canvas crossings").is_none(),
        "off removes the member"
    );
    done(
        &mut s,
        "command.run",
        json!({"cmd": "project.settings.set", "params": {"member": "drawing", "value": {"crossings": "plain"}}}),
    );
    assert_eq!(
        describe_line(&s, "canvas crossings").as_deref(),
        Some("canvas crossings plain")
    );
}

#[test]
fn the_wire_tool_routes_once_per_changed_target_and_reads_nothing() {
    let tmp = Tmp::new("counts");
    let mut s = actual_size(&tmp, "102");
    done(&mut s, "tool.wire", json!({}));
    let a = cp(&s, "-102F1:2");
    click_at(&mut s, a.at);
    let calls = s.session_calls();
    let routes = s.wire_route_calls().unwrap();
    // Ten cursor steps: ten changed targets, ten routes; the same point again routes nothing.
    for k in 0..10 {
        let q = right_half(&s, (k, 0));
        cursor(&mut s, q);
    }
    assert_eq!(s.wire_route_calls().unwrap(), routes + 10);
    let q = right_half(&s, (9, 0));
    cursor(&mut s, q);
    assert_eq!(
        s.wire_route_calls().unwrap(),
        routes + 10,
        "an unchanged target is not routed again"
    );
    let b = cp(&s, "-102E1:X1");
    cursor(&mut s, b.at);
    let after = s.session_calls();
    assert_eq!(after.page_content, calls.page_content);
    assert_eq!(after.page_tables, calls.page_tables);
    assert_eq!(after.page_cps, calls.page_cps);
    assert_eq!(after.symbol_shape, calls.symbol_shape);
    assert_eq!(after.preview_with, calls.preview_with);
    // A dwell previews once; a second dwell of the same command previews nothing.
    done(&mut s, "canvas.dwell", json!({"ms": 80}));
    done(&mut s, "canvas.dwell", json!({"ms": 200}));
    assert_eq!(s.session_calls().preview_with, calls.preview_with + 1);
}

// ---------------------------------------------------------------------------------------------------------------
// The rubber band of a move is the route the command stores

#[test]
fn the_rubber_band_of_a_move_is_the_route_rep_move_stores() {
    let tmp = Tmp::new("band");
    let mut s = actual_size(&tmp, "102");
    // The routed wire from the 24V target to -102F1:1, then -102F1 moved one step right: the far end stays and the
    // wire's route follows, in the rubber band and in the stored route alike.
    let a = cp(&s, "-102F1:1");
    let target = cp(&s, "24V");
    let wire = wire_between(&s, "-102F1:1", "24V");
    assert!(wire.stored_route);
    let t = tables(&s);

    let rep = t.reps.iter().find(|r| r.id == a.rep).unwrap().clone();
    let centre = sheet(
        &s,
        ((rep.body[0] + rep.body[2]) / 2, (rep.body[1] + rep.body[3]) / 2),
    );
    let sn = s.canvas().unwrap().page().snapper.clone();
    let right = (
        centre.0 + sn.sheet_of_index(1, 0) - sn.sheet_of_index(0, 0),
        centre.1,
    );
    done(&mut s, "canvas.press", at(centre, json!({})));
    done(&mut s, "canvas.pointer", at(right, json!({})));
    let band: Vec<(i64, i64)> = s
        .tool_overlay()
        .items
        .iter()
        .filter_map(|i| match i {
            OverlayItem::Polyline { points, .. } => Some(points.clone()),
            _ => None,
        })
        .find(|pts| pts.last() == Some(&sheet(&s, target.at)) || pts.first() == Some(&sheet(&s, target.at)))
        .expect("the wire's rubber band");
    done(&mut s, "canvas.release", at(right, json!({})));
    let stored: Vec<(i64, i64)> = line(tables(&s).connections.iter().find(|c| c.id == wire.id).unwrap())
        .iter()
        .map(|p| sheet(&s, *p))
        .collect();
    assert_eq!(band, stored);
}

/// Window check, items 7 and 3: Edit ▸ Junction sequence… is disabled with the reason naming what to select; an undo drops the tool's marks (overlay and preview) of the revision it leaves.
#[test]
fn junction_and_route_entries_name_what_to_select_and_undo_drops_the_marks() {
    let tmp = Tmp::new("window");
    let mut s = actual_size(&tmp, "102");
    // Headless: without a selection `junction.open` is refused with the reason naming what to select.
    assert_eq!(refused(&mut s, "junction.open", json!({})), "reason-one-junction");
    assert_eq!(
        ew_viewmodel::strings::text(key!("reason-one-junction")),
        "Select exactly one junction"
    );
    let text = s.describe();
    assert!(
        text.contains("item junction.open \"Junction sequence…\" disabled: Select exactly one junction"),
        "{text}"
    );
    let w = tables(&s).connections[0].id;
    done(&mut s, "select.set", json!({"ids": [w.to_string()]}));
    assert_eq!(refused(&mut s, "junction.open", json!({})), "reason-one-junction");
    let j = tables(&s).junctions[0].id;
    done(&mut s, "select.set", json!({"ids": [j.to_string()]}));
    assert!(
        s.describe()
            .contains("item junction.open \"Junction sequence…\" enabled")
    );
    done(&mut s, "junction.open", json!({}));
    assert!(
        s.junction_editor().is_some(),
        "one junction selected: the editor opens"
    );
    done(&mut s, "ui.dismiss", json!({}));
    // A placement with the floating ghost, then an undo: no overlay and no preview stand.
    done(
        &mut s,
        "place.pick",
        json!({"symbol": "ew.iec.mcb-1p@qet10", "letter": "F"}),
    );
    let p = grid_point(&s, (20, 60));
    cursor(&mut s, p);
    done(&mut s, "canvas.dwell", json!({"ms": 80}));
    done(&mut s, "canvas.activate_alt", json!({}));
    let q = grid_point(&s, (24, 60));
    cursor(&mut s, q);
    done(&mut s, "canvas.dwell", json!({"ms": 80}));
    assert!(!s.tool_overlay().is_empty() && s.preview_state().is_some());
    done(&mut s, "edit.undo", json!({}));
    assert!(
        s.tool_overlay().is_empty(),
        "the overlay of the undone revision goes"
    );
    assert!(s.preview_state().is_none(), "and its preview");
}

/// Window check (r23): after the keyboard wiring of folio 103 (W, `]`, Enter, `]`, `]`, Enter, Escape) and after Ctrl+Z no
/// tool mark stands; the keyboard grid cursor stays where it was (a keyboard user's position does not
/// vanish when a tool ends or a step is undone).
#[test]
fn escape_and_undo_leave_no_tool_mark_and_keep_the_grid_cursor() {
    let tmp = Tmp::new("marks");
    let mut s = actual_size(&tmp, "103");
    done(&mut s, "tool.wire", json!({}));
    done(&mut s, "cp.next", json!({}));
    done(&mut s, "canvas.activate", json!({}));
    done(&mut s, "cp.next", json!({}));
    done(&mut s, "cp.next", json!({}));
    done(&mut s, "canvas.activate", json!({}));
    let cursor_at = canvas(&s)["cursor_nm"].clone();
    done(&mut s, "ui.dismiss", json!({}));
    assert_eq!(s.tool().name(), "select");
    assert!(s.tool_overlay().is_empty(), "no snap mark or ghost");
    assert!(s.snap_indicator().is_none());
    assert_eq!(canvas(&s)["cursor_nm"], cursor_at, "the grid cursor stays");
    done(&mut s, "edit.undo", json!({}));
    assert!(s.tool_overlay().is_empty(), "no mark after the undo");
    assert_eq!(canvas(&s)["cursor_nm"], cursor_at, "the grid cursor stays");
}

/// A two-pole breaker placed under a two-pole switch whose poles stand closer together must not have only one pole
/// wired. Both poles are now joined, the one out of line by a wire that jogs over halfway, and both wires are
/// routed.
#[test]
fn a_two_pole_breaker_under_a_narrower_two_pole_switch_gets_both_poles_wired() {
    let tmp = Tmp::new("two-pole");
    let mut s = actual_size(&tmp, "103");
    for (pick, k, activate) in [
        (
            json!({"symbol": "ew.iec.switch-2p-manual@qet10", "letter": "Q"}),
            (60, 20),
            "canvas.activate_alt",
        ),
        (
            json!({"symbol": "ew.iec.mcb-2p@qet10", "letter": "F"}),
            (60, 30),
            "canvas.activate",
        ),
    ] {
        done(&mut s, "place.pick", pick);
        let p = grid_point(&s, k);
        cursor(&mut s, p);
        done(&mut s, activate, json!({}));
        done(&mut s, "tool.select", json!({}));
    }
    let t = tables(&s);
    let first = grid_point(&s, (60, 30));
    let breaker = t
        .cps
        .iter()
        .find(|c| c.at == first)
        .expect("the breaker's first pole")
        .rep;
    let up = Some(ew_api::geometry::Dir::Up);
    let poles: Vec<&TableCp> = t.cps.iter().filter(|c| c.rep == breaker && c.dir == up).collect();
    assert_eq!(poles.len(), 2);
    for pole in poles {
        let [w] = pole.connections.as_slice() else {
            panic!("{} has no wire", pole.label);
        };
        let wire = t.connections.iter().find(|c| c.id == *w).unwrap();
        assert!(
            wire.stored_route && orthogonal(&line(wire)),
            "{} {:?}",
            pole.label,
            wire.polyline
        );
    }
}

/// Arrange and route (docs/design/06a-drafting.md §7.3) on folio 103: a preview card with a ticked row per symbol that
/// moves, and nothing changes; the canvas shows the page as it would become with the moves; unticking the first row
/// plans again with that symbol where it stands; Apply stores the plan in one step and one Undo takes it back.
#[test]
fn arrange_previews_its_moves_plans_again_on_an_untick_and_applies_in_one_step() {
    let tmp = Tmp::new("ar1");
    let mut s = actual_size(&tmp, "103");
    coils_and_wires(
        &mut s,
        &[(55, 20), (56, 30)],
        &[(
            "-103K1:A2",
            "-103K2:A1",
            &[(55, 24), (55, 27), (56, 27), (56, 30)],
        )],
    );
    done(&mut s, "ui.dismiss", json!({}));
    let rev = s.revision();
    let places = |s: &ShellModel| -> Vec<(i64, i64)> { tables(s).reps.iter().map(|r| r.pos).collect() };
    let before = places(&s);
    done(&mut s, "layout.arrange", json!({}));
    assert_eq!(s.revision(), rev, "nothing changed yet");
    let card = card_line(&s);
    assert!(card.contains(" arrange "), "{card}");
    assert!(
        card.contains("[x] \""),
        "a ticked row names a symbol that moves: {card}"
    );
    let group = s.area().unwrap().focused;
    assert!(!s.arrange_moves(group).is_empty(), "the canvas marks the move");
    assert!(
        s.arrange_page(group).is_some(),
        "the canvas shows the page as it would become"
    );
    // Unticked, the coil stays: it is listed unticked, or nothing is left to arrange.
    done(&mut s, "layout.arrange_tick", json!({"row": 0}));
    assert_eq!(s.revision(), rev);
    if let Some(card) = describe_line(&s, "card ") {
        assert!(card.contains("[ ] \""), "{card}");
        done(&mut s, "preview.cancel", json!({}));
    }
    done(&mut s, "layout.arrange", json!({}));
    done(&mut s, "preview.apply", json!({}));
    assert_eq!(s.revision(), rev.map(|r| r + 1), "one undo step");
    assert_ne!(places(&s), before, "a coil moved");
    assert!(s.arrange_page(group).is_none(), "the preview goes with the card");
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(places(&s), before, "one Undo restores every place");
}

/// The coils of the Arrange and route tests: the second a step out of line with the first, the wire between them drawn
/// by the person with a step in it.
fn coils_out_of_line(tmp: &Tmp) -> ShellModel {
    let mut s = actual_size(tmp, "103");
    coils_and_wires(
        &mut s,
        &[(55, 20), (56, 30)],
        &[(
            "-103K1:A2",
            "-103K2:A1",
            &[(55, 24), (55, 27), (56, 27), (56, 30)],
        )],
    );
    done(&mut s, "ui.dismiss", json!({}));
    s
}

/// The Arrange and route card keeps its lead, its figures now and then, what happens to each row and the wires without a
/// way as keyed texts, and a row's name as a name or a keyed text: after a language switch they read in Dutch, and back in
/// English as they did.
#[test]
fn an_arrange_card_follows_the_language() {
    use ew_viewmodel::shell::CardOrigin;
    let tmp = Tmp::new("ar-nl");
    let mut s = coils_out_of_line(&tmp);
    done(&mut s, "layout.arrange", json!({}));
    let said = |s: &ShellModel| {
        let Some(CardOrigin::Cabinet(CabinetOrigin::Arrange(a))) =
            s.property_grid().card().map(|c| c.origin.clone())
        else {
            panic!("an Arrange and route card")
        };
        let render = ew_viewmodel::strings::render;
        let mut lines = vec![render(&a.lead), render(&a.now), render(&a.then)];
        lines.extend(
            a.parts
                .iter()
                .chain(&a.wires)
                .chain(&a.left)
                .map(|r| render(&r.words)),
        );
        lines.extend(a.ways.iter().map(render));
        lines
    };
    let english = said(&s);
    assert!(english.len() > 3, "a row says what happens to it: {english:?}");
    done(&mut s, "view.language", json!({"value": "nl"}));
    let dutch = said(&s);
    done(&mut s, "view.language", json!({"value": "en"}));
    assert_eq!(said(&s), english);
    assert_eq!(dutch.len(), english.len());
    for (en, nl) in english.iter().zip(&dutch) {
        assert_ne!(en, nl, "a statement left in English: {english:?} {dutch:?}");
    }
}

/// Arrange and route's lead counts the wires the person drew that get a new route (doc 06a §7.3); the heading of their rows
/// unticks them all at once, which plans again with each kept as it runs (a second pair of coils, wired by the
/// program, still has a move), and ticks them all again.
#[test]
fn arrange_counts_the_wires_you_drew_and_unticks_them_all_at_once() {
    let tmp = Tmp::new("ar2");
    let mut s = coils_out_of_line(&tmp);
    coils_and_wires(&mut s, &[(70, 20), (71, 30)], &[("-103K3:A2", "-103K4:A1", &[])]);
    done(&mut s, "ui.dismiss", json!({}));
    done(&mut s, "layout.arrange", json!({}));
    let card = card_line(&s);
    assert!(card.contains(" of them drawn by you."), "{card}");
    assert!(card.contains("\"gets a new route\""), "{card}");
    done(&mut s, "layout.arrange_tick", json!({"all": false}));
    let card = card_line(&s);
    assert!(!card.contains("drawn by you"), "{card}");
    assert!(card.contains("[ ] \"-103K1:A2"), "{card}");
    assert!(card.contains("\"keeps its route (you unticked it)\""), "{card}");
    done(&mut s, "layout.arrange_tick", json!({"all": true}));
    let card = card_line(&s);
    assert!(card.contains(" of them drawn by you."), "{card}");
    done(&mut s, "view.language", json!({"value": "nl"}));
    done(&mut s, "layout.arrange", json!({}));
    let card = card_line(&s);
    assert!(card.contains(" door u getekend."), "{card}");
}

/// When every row of an Arrange and route card is unticked nothing is left to apply: the card closes and the toast
/// says that, not that the page is already arranged (doc 06a §7.3), in both languages.
#[test]
fn arrange_says_that_nothing_is_left_when_every_row_is_unticked() {
    let said = |s: &ShellModel| s.toast().map(|t| t.text.clone()).unwrap_or_default();
    for (language, words) in [("en", "Nothing is left to apply"), ("nl", "Er blijft niets over")] {
        let tmp = Tmp::new("ar6");
        let mut s = coils_out_of_line(&tmp);
        done(&mut s, "view.language", json!({"value": language}));
        done(&mut s, "layout.arrange", json!({}));
        // Each untick plans again; the first ticked row goes until the card does. The rows are the symbols that move
        // and the wires you drew that get a new route, which Arrange's plan gives such a wire though Route keeps it
        // (the sample's -X1031:SH/a → -103M1:PE, two bends fewer), so one untick per row of the first card
        // closes it.
        let rows = describe_line(&s, "card ").map_or(0, |c| c.matches(" [x] \"").count());
        for _ in 0..=rows {
            let Some(card) = describe_line(&s, "card ") else {
                break;
            };
            let ticked = card.find(" [x] \"").expect("a ticked row while the card is open");
            let row = card[..ticked].matches(" [ ] \"").count();
            done(&mut s, "layout.arrange_tick", json!({"row": row}));
        }
        assert_eq!(describe_line(&s, "card "), None, "the card closed");
        assert!(said(&s).starts_with(words), "{}", said(&s));
    }
}

/// Arrange and route that finds no better plan says what stands in the way (doc 06a §4.9), not that the page is
/// arranged as well as the rules allow: here, with the far coil selected, the wire of a coil whose lower pin another
/// coil stands on, in both languages.
#[test]
fn arrange_without_a_better_plan_says_what_stands_in_the_way() {
    let said = |s: &ShellModel| s.toast().map(|t| t.text.clone()).unwrap_or_default();
    for (language, words) in [
        (
            "en",
            "-103K3:A2 → -103K2:A2 has no route: it is drawn as a dashed line.",
        ),
        (
            "nl",
            "-103K3:A2 → -103K2:A2 heeft geen route: hij is als gestreepte lijn getekend.",
        ),
    ] {
        let tmp = Tmp::new("ar7");
        let mut s = actual_size(&tmp, "103");
        coils_and_wires(
            &mut s,
            &[(55, 20), (55, 29), (70, 20), (70, 24)],
            &[("-103K3:A2", "-103K2:A2", &[])],
        );
        done(&mut s, "ui.dismiss", json!({}));
        done(&mut s, "view.language", json!({"value": language}));
        let far = cp(&s, "-103K2:A2").rep.to_string();
        done(&mut s, "select.set", json!({"ids": [far]}));
        done(&mut s, "layout.arrange", json!({}));
        assert_eq!(describe_line(&s, "card "), None, "no plan");
        assert!(said(&s).contains(words), "{}", said(&s));
        assert!(!said(&s).contains(" rules "), "{}", said(&s));
    }
}

/// The undo step of Arrange and route is named "Arrange and route" when symbols moved; Route's, which moves none,
/// "Route wires" (doc 06a §7.3), in both languages.
#[test]
fn the_undo_step_says_arrange_and_route_when_symbols_moved_and_route_wires_when_none_did() {
    let said = |s: &ShellModel| s.toast().map(|t| t.text.clone()).unwrap_or_default();
    let tmp = Tmp::new("ar3");
    let mut s = coils_out_of_line(&tmp);
    done(&mut s, "layout.arrange", json!({}));
    done(&mut s, "preview.apply", json!({}));
    done(&mut s, "edit.undo", json!({}));
    assert!(said(&s).starts_with("Undone: Arrange and route"), "{}", said(&s));
    done(&mut s, "view.language", json!({"value": "nl"}));
    done(&mut s, "edit.redo", json!({}));
    assert!(said(&s).contains("Schikken en routeren"), "{}", said(&s));
    let tmp = Tmp::new("ar4");
    let mut s = actual_size(&tmp, "103");
    coils_and_wires(&mut s, &[(55, 20), (55, 29)], &[("-103K1:A2", "-103K2:A1", &[])]);
    done(&mut s, "ui.dismiss", json!({}));
    done(&mut s, "layout.route", json!({}));
    done(&mut s, "edit.undo", json!({}));
    assert!(said(&s).starts_with("Undone: Route wires"), "{}", said(&s));
    done(&mut s, "view.language", json!({"value": "nl"}));
    done(&mut s, "edit.redo", json!({}));
    assert!(said(&s).contains("Draden routeren"), "{}", said(&s));
}

/// The canvas fitted when Arrange and route opens its card fits the page again once the card is gone and its pane
/// gives the room back, though the person zoomed in while the card was open (doc 06a §7.3).
#[test]
fn the_canvas_fits_again_after_the_arrange_preview_closes() {
    let tmp = Tmp::new("ar5");
    let mut s = coils_out_of_line(&tmp);
    let pane =
        |s: &mut ShellModel, h: f64| done(s, "view.canvas_resize", json!({"width": 1200.0, "height": h}));
    pane(&mut s, 900.0);
    done(&mut s, "view.fit_page", json!({}));
    done(&mut s, "layout.arrange", json!({}));
    pane(&mut s, 500.0);
    done(&mut s, "view.zoom_in", json!({}));
    assert!(!s.canvas().unwrap().is_fitted());
    done(&mut s, "preview.cancel", json!({}));
    pane(&mut s, 900.0);
    assert!(s.canvas().unwrap().is_fitted(), "the page fits the pane again");
}

/// A zoomed page fits when Arrange and route opens its card, and fits again into what the card's pane leaves: the
/// proposal is the whole page.
#[test]
fn a_zoomed_page_fits_when_the_arrange_preview_opens() {
    let tmp = Tmp::new("ar6");
    let mut s = coils_out_of_line(&tmp);
    let pane =
        |s: &mut ShellModel, h: f64| done(s, "view.canvas_resize", json!({"width": 1200.0, "height": h}));
    pane(&mut s, 900.0);
    done(&mut s, "view.zoom_in", json!({}));
    assert!(!s.canvas().unwrap().is_fitted());
    done(&mut s, "layout.arrange", json!({}));
    assert!(s.canvas().unwrap().is_fitted(), "fitted as the card opens");
    pane(&mut s, 500.0);
    let c = s.canvas().unwrap();
    assert_eq!(c.zoom(), c.fit_zoom(), "the whole page in what the pane leaves");
}
