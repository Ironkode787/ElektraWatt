// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A move to another page keeps a device where it is installed (docs/design/06a-texts-window.md §6, "Parts from another
//! page"): the structure boxes of the page are fences, a symbol lands outside every box of another location and in one
//! only where its own location is the box's, and what the page itself changes is said ([`Session::relocated`]).

use crate::common::{self, run_cmd};
use ew_api::Session;
use ew_api::commands::{KeepAsIps, MoveReps};
use ew_api::output::{Landing, Relocated};
use ew_ids::Id;
use ew_schema::{Device, FunctionKind, IpDirection, Page, Representation, StructureNode};
use ew_units::Pt2;
use serde_json::json;
use std::collections::BTreeSet;

const LAMP: &str = "-102E1";

fn page(s: &Session, folio: &str) -> Id<Page> {
    Id::from_uuid(s.page_tables(folio).expect("the page").page)
}

fn device(s: &Session, tag: &str) -> Id<Device> {
    Id::from_uuid(s.resolve_reference(&format!("tag:{tag}")).expect("the device"))
}

/// The lamp's symbol and where it stands.
fn lamp(s: &Session) -> (Id<Representation>, Pt2) {
    let (q, d) = (s.query(), device(s, LAMP));
    let rep = (*q.get::<ew_derive::MainRep>(d)).expect("drawn");
    (rep, q.reps().get(rep).expect("the symbol").pos)
}

/// The move of the lamp to page 104, where [`Session::landing`] puts it.
fn to_104(s: &mut Session) -> Option<(MoveReps, Landing)> {
    let rep = lamp(s).0;
    onto(s, rep, "104")
}

/// The move of the symbol `rep` to page `folio` as the window makes it, where [`Session::landing`] puts it.
pub(crate) fn onto(s: &mut Session, rep: Id<Representation>, folio: &str) -> Option<(MoveReps, Landing)> {
    // The forms of the project's own interruption points, for the wires to what stays behind.
    let q = s.query();
    let form = |way: IpDirection| {
        (q.reps().iter())
            .find(|(_, r)| {
                let f = r.functions.first().and_then(|f| q.functions().get(*f));
                f.is_some_and(|f| matches!(&f.kind, FunctionKind::Ip(ip) if ip.direction == way))
            })
            .expect("an interruption point")
            .1
            .symbol
    };
    let (source, target) = (form(IpDirection::Source), form(IpDirection::Target));
    let mut cmd = MoveReps {
        reps: vec![rep],
        delta: Pt2::ORIGIN,
        page: Some(page(s, folio)),
        steps: None,
        items: Vec::new(),
        routes: Vec::new(),
        connect: Vec::new(),
        into: None,
        keep: Some(KeepAsIps {
            source,
            target,
            copies: Vec::new(),
            alone: false,
        }),
    };
    let landing = s.landing(&cmd)?;
    cmd.delta = landing.delta;
    Some((cmd, landing))
}

/// A box of `location` on the page, its corners in mm.
fn fence(s: &mut Session, folio: &str, location: &str, [x0, y0, x1, y1]: [i64; 4]) {
    let found = s.layout_locations().into_iter().find(|(_, c)| c == location);
    let node: Id<StructureNode> = Id::from_uuid(found.expect("the location").0);
    let mm = 1_000_000;
    run_cmd(
        s,
        "box.structure",
        json!({"page": page(s, folio).to_string(), "style": "dotted", "assigns": {"location": node.to_string()},
            "outline": [[x0 * mm, y0 * mm], [x1 * mm, y0 * mm], [x1 * mm, y1 * mm], [x0 * mm, y1 * mm]]}),
    );
}

/// The lamp's place after `landing`, in whole mm, and a box of 30 mm round it.
fn round_it(s: &Session, landing: Landing) -> [i64; 4] {
    let at = lamp(s).1;
    let [x, y] = [at.x.0 + landing.delta.x.0, at.y.0 + landing.delta.y.0].map(|v| v / 1_000_000);
    [x - 15, y - 15, x + 15, y + 15]
}

fn told(s: &mut Session, cmd: &MoveReps) -> Vec<Relocated> {
    let preview = s.preview(cmd).expect("a preview");
    s.relocated(&preview)
}

/// Whether the lamp's place after the move lies in `[x0, y0, x1, y1]`, mm.
fn inside(s: &Session, landing: Landing, [x0, y0, x1, y1]: [i64; 4]) -> bool {
    let [a, b, c, d] = round_it(s, landing);
    let (x, y) = ((a + c) / 2, (b + d) / 2);
    x >= x0 && x <= x1 && y >= y0 && y <= y1
}

/// The free place lies in a box of another location: the lamp lands outside it, clear, and keeps its own.
#[test]
fn a_box_of_another_location_is_no_place_for_a_moved_device() {
    let mut s = common::sample();
    let (cmd, open) = to_104(&mut s).expect("a place");
    assert!(open.clear);
    assert_eq!(told(&mut s, &cmd), Vec::new());
    let there = round_it(&s, open);
    fence(&mut s, "104", "+FLD", there);
    let (cmd, fenced) = to_104(&mut s).expect("a place");
    assert!(fenced.clear && !inside(&s, fenced, there), "{fenced:?} {there:?}");
    assert_eq!(told(&mut s, &cmd), Vec::new());
    let faults = |s: &Session| s.layout_report(Some("104")).expect("the page")[0].faults;
    let (before, d) = (faults(&s), device(&s, LAMP));
    s.execute(&cmd).expect("the move");
    assert_eq!(faults(&s), before);
    let stands = s.query().get::<ew_derive::StructureOf>(d);
    assert_eq!(
        stands.render_aspect(ew_rds::Aspect::Location, &ew_rds::RdsSyntax::default()),
        "+CAB"
    );
}

/// A lamp whose location a box of its page gives lands in the box of that location, and without one the page gives it
/// its own, which is said.
#[test]
fn a_device_of_a_box_lands_in_the_box_of_its_location() {
    let mut s = common::sample();
    let (_, open) = to_104(&mut s).expect("a place");
    let at = round_it(
        &s,
        Landing {
            delta: Pt2::ORIGIN,
            clear: true,
        },
    );
    fence(&mut s, "102", "+FLD", at);
    let (cmd, bare) = to_104(&mut s).expect("a place");
    assert!(bare.clear);
    let said = [Relocated {
        devices: vec![LAMP.into()],
        from: "+FLD".into(),
        to: "+CAB".into(),
    }];
    assert_eq!(told(&mut s, &cmd), said);
    // A box beside the nearest free place, and one of another location at it.
    let near = round_it(&s, open);
    let [x0, y0, _, y1] = near;
    // Room for the interruption points over and under it too, on the page's own side of the place.
    let own = [x0 - 82, y0 - 40, x0 - 2, y1 + 40];
    fence(&mut s, "104", "+FLD", own);
    let (cmd, landing) = to_104(&mut s).expect("a place");
    assert!(inside(&s, landing, own), "{landing:?} {own:?} {x0}");
    assert_eq!(told(&mut s, &cmd), Vec::new());
}

/// A box of its location too small for the lamp with its texts: the lamp stands in it all the same, across no outline
/// and off every wire, and the preview says that there was no free place.
#[test]
fn a_box_too_small_for_the_texts_still_takes_the_symbol() {
    let mut s = common::sample();
    let (_, open) = to_104(&mut s).expect("a place");
    let stood = Landing {
        delta: Pt2::ORIGIN,
        clear: true,
    };
    let at = round_it(&s, stood);
    fence(&mut s, "102", "+FLD", at);
    let small = round_it(&s, open);
    fence(&mut s, "104", "+FLD", small);
    let (cmd, landing) = to_104(&mut s).expect("a place");
    assert!(!landing.clear, "{landing:?}");
    let rep = lamp(&s).0.as_uuid();
    s.execute(&cmd).expect("the move");
    let draft = s.page_draft("104").expect("the page");
    let body = (draft.parts.iter().find(|p| p.id.0 == rep))
        .expect("the lamp")
        .bounds();
    let grid = s.query().pages().get(page(&s, "104")).expect("the page").grid;
    let mm = |v: i64| ew_units::Nm(v * 1_000_000);
    let [x0, y0, x1, y1] = small;
    let corners = [(x0, y0), (x1, y1)].map(|(x, y)| Pt2::new(mm(x), mm(y)));
    let outline =
        ew_api::routing::Ticks::of(grid).inward(ew_units::Rect::from_points(corners[0], corners[1]));
    assert!(outline.holds(body), "{body:?} in {outline:?}");
}

/// A page without room outside the box of another location: the lamp stands over what is drawn there, not in the box;
/// where the box takes the whole page, nowhere.
#[test]
fn a_page_whose_room_is_another_locations_has_none() {
    let mut s = common::sample();
    let [[x0, y0], [x1, y1]] = s
        .page_area_nm("104")
        .expect("the area")
        .map(|p| p.map(|v| v / 1_000_000));
    // The lamp stands left of this box.
    let x = lamp(&s).1.x.0 / 1_000_000 + 6;
    let right = [x, y0 - 2, x1 + 2, y1 + 2];
    fence(&mut s, "104", "+FLD", right);
    fence(&mut s, "104", "+FLD", [x0 - 2, y0 - 2, x - 12, y1 + 2]);
    let (cmd, landing) = to_104(&mut s).expect("a place");
    assert!(!landing.clear && !inside(&s, landing, right), "{landing:?}");
    assert_eq!(told(&mut s, &cmd), Vec::new());
    fence(&mut s, "104", "+FLD", [x0 - 3, y0 - 3, x1 + 3, y1 + 3]);
    assert_eq!(to_104(&mut s).map(|(_, l)| l), None);
}

/// The faults of the texts and arrows of the points a move made, on `folio`: an arrow or one of its texts on a symbol,
/// and one of its texts on another text or under a wire.
fn point_faults(s: &Session, folio: &str, before: &BTreeSet<ew_ids::Uuid>) -> Vec<String> {
    let draft = s.page_draft(folio).expect("the page");
    let now = drawn(s);
    let made = |p: ew_ids::Uuid| now.contains(&p) && !before.contains(&p);
    let found = ew_drafting::measure(&draft).findings;
    let text = |t: &ew_drafting::TextRef| match t {
        ew_drafting::TextRef::Label(l) => made(l.owner),
        ew_drafting::TextRef::Fixed(o, _) => made(*o),
    };
    let arrows = (found.parts_on_parts.iter())
        .filter(|(a, b)| made(a.0) || b.is_some_and(|b| made(b.0)))
        .map(|p| format!("{p:?}"));
    let on_symbols = (found.texts_on_parts.iter())
        .filter(|(l, _)| made(l.owner))
        .map(|p| format!("{p:?}"));
    let on_texts = (found.texts_on_texts.iter())
        .filter(|(a, b)| text(a) || text(b))
        .map(|p| format!("{p:?}"));
    let under_wires = (found.across_texts.iter())
        .filter(|(_, t, _)| text(t))
        .map(|p| format!("{p:?}"));
    (arrows.chain(on_symbols).chain(on_texts).chain(under_wires)).collect()
}

/// The representations of the project.
fn drawn(s: &Session) -> BTreeSet<ew_ids::Uuid> {
    s.query().reps().ids().map(|r| r.as_uuid()).collect()
}

/// The first representation of `tag` on page `folio`.
fn symbol(s: &Session, tag: &str, folio: &str) -> Id<Representation> {
    let d = s.resolve_reference(&format!("tag:{tag}")).expect("the device");
    let tables = s.page_tables(folio).expect("the page");
    let rep = tables.reps.iter().find(|r| r.device == Some(d));
    Id::from_uuid(rep.expect("its symbol").id)
}

/// A symbol moved to a page with no clear place for it stands where its body is clear, and its interruption points
/// find their places among what that page draws: no arrow and no text of theirs lies on a symbol or a text there. They
/// were placed as on an empty page, three of them on the PLC card.
#[test]
fn the_points_of_a_move_to_a_full_page_keep_off_what_stands_there() {
    let mut s = common::sample();
    let before = drawn(&s);
    let rep = symbol(&s, "-101Q1", "101");
    let (cmd, landing) = onto(&mut s, rep, "104").expect("a place");
    assert!(!landing.clear, "page 104 has no clear place for it");
    s.execute(&cmd).expect("the move");
    assert_eq!(point_faults(&s, "104", &before), Vec::<String>::new());
}

/// The points left behind keep off the texts that stand on their page, not off its symbols and wires alone: the
/// reference of -X1041:5's point stood on a pin's name. (A cable's mark is no symbol's text: what a point does there is
/// the design of docs/design/06a-texts-window.md for the texts a move brings.)
#[test]
fn the_points_left_behind_keep_off_the_texts_of_their_page() {
    let mut s = common::sample();
    let before = drawn(&s);
    let rep = symbol(&s, "-X1041:5", "104");
    let (cmd, _) = onto(&mut s, rep, "102").expect("a place");
    s.execute(&cmd).expect("the move");
    let marks: Vec<String> = (s.query().page_items().iter())
        .filter(|(_, i)| i.kind.wire_marker().is_some())
        .map(|(id, _)| id.to_string())
        .collect();
    let mut faults = point_faults(&s, "104", &before);
    faults.retain(|f| !marks.iter().any(|m| f.contains(m)));
    assert_eq!(faults, Vec::<String>::new());
}

/// The room kept for a point's page reference is as long as the reference prints: the one to page 105.1, two characters
/// longer than one to page 102, lay under a wire. And no point stands on another wire to find that room.
#[test]
fn the_room_of_a_page_reference_follows_the_name_of_the_page() {
    let mut s = common::sample();
    let faults = |s: &Session| s.layout_report(Some("101")).expect("the page")[0].faults;
    let (before, was) = (drawn(&s), faults(&s));
    let rep = symbol(&s, "-101F1", "101");
    let (cmd, _) = onto(&mut s, rep, "105.1").expect("a place");
    s.execute(&cmd).expect("the move");
    assert_eq!(point_faults(&s, "101", &before), Vec::<String>::new());
    assert_eq!(faults(&s), was);
}
