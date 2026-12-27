// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A valve terminal drawn in parts over several fluid pages (doc 11 §3.2, *A terminal over several pages*), each with
//! his own terminal VT-32, a copy of EW-GEN-VTM-2 made in 8 to 32 positions: placed in parts, its parts redrawn by
//! `valve_terminal.draw_parts` with a valve's tubes kept through pairs of interruption points and drawn whole again,
//! each refusal in words, its count raised onto a new page and lowered off it, and a terminal drawn before as it was.

use ew_api::{Origin, Session};
use ew_derive::TubeLength;
use ew_ids::{Id, Uuid};
use serde_json::{Value, json};

use crate::common::library_part;
use crate::moved_points;
use crate::valve_count::{
    fluid_page, notices, own_terminal, place_part, project, run, set_positions, tag, valve,
};

/// 7.9375 mm: three steps of the fluid page's connection grid.
const STEP: i64 = 7_937_500;

/// Where the terminal is placed on 201: at the drawing area's left edge, where eight cells fit beside the supply end.
const AT: (i64, i64) = (20_000_000, 40_000_000);

/// VT-32 placed with `count` positions on 201 as its first part (`box.black` beginning at 1): the terminal.
fn place_vt32(s: &mut Session, count: u16) -> Uuid {
    let (_, doc) = own_terminal(s, "VT-32", Some((8, 32)), 8);
    place_part(s, &doc, Some(count), AT, Some(1)).expect("the first part")
}

/// `valve_terminal.draw_parts` of `terminal` in `parts`, each `(first, page)` (`None`: a new page).
pub(crate) fn draw_parts(
    s: &mut Session,
    terminal: Uuid,
    parts: &[(u32, Option<Uuid>)],
) -> Result<ew_api::Receipt, String> {
    let parts: Vec<Value> = parts
        .iter()
        .map(|(first, page)| match page {
            Some(p) => json!({"first": first, "page": p.to_string()}),
            None => json!({"first": first}),
        })
        .collect();
    let mut params = json!({"terminal": terminal.to_string(), "parts": parts});
    if let Some(keep) = keep(s) {
        params["keep"] = keep;
    }
    run(s, "valve_terminal.draw_parts", params)
}

/// The fluid interruption points' forms, as the window's Move to page keeps a line with them.
fn keep(s: &Session) -> Option<Value> {
    let source = s.starter_symbol_copy("ew.iso.ip@qet10")?;
    let target = s.starter_symbol_copy("ew.iso.ip-target@qet10")?;
    let mut copies: Vec<Value> = Vec::new();
    for key in ["ew.iso.ip@qet10", "ew.iso.ip-target@qet10"] {
        for c in s.starter_embed(key).map_or_else(Vec::new, |e| e.copies) {
            if !copies.contains(&c) {
                copies.push(c);
            }
        }
    }
    Some(json!({"source": source.to_string(), "target": target.to_string(), "copies": copies}))
}

/// The terminal's boxes in ID order: each box's page folio and the position it begins at.
fn parts(s: &Session, terminal: Uuid) -> Vec<(String, Option<u32>)> {
    let q = s.query();
    let mut boxes: Vec<(Uuid, String, Option<u32>)> = ew_derive::terminal_parts(&q, Id::from_uuid(terminal))
        .into_iter()
        .map(|p| {
            let folio = q
                .pages()
                .get(p.page)
                .map(|p| ew_derive::folio_label(p))
                .unwrap_or_default();
            (p.rep.as_uuid(), folio, p.first_position)
        })
        .collect();
    boxes.sort();
    boxes.into_iter().map(|(_, f, first)| (f, first)).collect()
}

/// The folios of the project's pages, in number order.
fn folios(s: &Session) -> Vec<String> {
    let q = s.query();
    let mut pages: Vec<(u32, String)> = q
        .pages()
        .iter()
        .map(|(_, p)| (p.folio.number, ew_derive::folio_label(p)))
        .collect();
    pages.sort();
    pages.into_iter().map(|(_, f)| f).collect()
}

fn page_of(s: &Session, folio: &str) -> Uuid {
    s.page_tables(folio).expect("the page").page
}

/// Rule 10 and rule 7: VT-32 placed with 32 positions on 201 is drawn in four parts, positions 1–8 there and the rest
/// on three new pages after it, titled as 201, the boxes beginning at 1, 9, 17 and 25 in ID order; the step's lines
/// name each part; one undo takes the new pages back.
#[test]
fn his_terminal_of_32_positions_is_drawn_on_four_pages() {
    let mut s = project(2301);
    let t = place_vt32(&mut s, 32);
    let p201 = fluid_page(&s);
    let r =
        draw_parts(&mut s, t, &[(1, Some(p201)), (9, None), (17, None), (25, None)]).expect("drawn in parts");
    assert_eq!(
        parts(&s, t),
        [
            ("201".to_owned(), Some(1)),
            ("202".to_owned(), Some(9)),
            ("203".to_owned(), Some(17)),
            ("204".to_owned(), Some(25))
        ]
    );
    let said = notices(&r);
    for line in [
        "positions 1–8 on 201",
        "positions 9–16 on a new page 202",
        "positions 25–32 on a new page 204",
    ] {
        assert!(said.iter().any(|n| n == line), "{line}: {said:?}");
    }
    let title = |s: &Session, folio: &str| {
        let q = s.query();
        let page = q
            .pages()
            .iter()
            .find(|(_, p)| ew_derive::folio_label(p) == folio)
            .map(|(_, p)| p.title.clone());
        page.expect("the page")
    };
    assert_eq!(title(&s, "203"), title(&s, "201"), "titled as the page before");
    s.undo(&Origin::Gui).expect("undo");
    assert_eq!(parts(&s, t), [("201".to_owned(), Some(1))]);
    assert_eq!(folios(&s), ["1", "201"], "one undo takes the pages back");
}

/// Rule 7 and the fault of a rule of the command's own: a new part's page is numbered as a card's further pages are,
/// by the one rule ([`ew_api::free_folios`], which the window's card split calls), so a sub-page 202.1 leaves 202 free.
/// The command took 203, a number the card split would not.
#[test]
fn a_new_part_page_takes_the_number_a_sub_page_leaves_free() {
    let mut s = project(2315);
    let t = place_vt32(&mut s, 16);
    let p201 = fluid_page(&s);
    run(
        &mut s,
        "page.create",
        json!({"kind": "fluid", "number": 202, "label": "202.1"}),
    )
    .expect("the sub-page");
    assert_eq!(
        ew_api::free_folios(&s.query(), (0, u32::MAX), 201, 1),
        [202],
        "the card's rule"
    );
    draw_parts(&mut s, t, &[(1, Some(p201)), (9, None)]).expect("drawn in parts");
    assert_eq!(
        parts(&s, t),
        [("201".to_owned(), Some(1)), ("202".to_owned(), Some(9))]
    );
}

/// Rule 8: each refusal in words, nothing written: parts that do not begin at 1 and rise, a page that is no fluid page,
/// two parts on one page, and a part that leaves its page.
#[test]
fn parts_that_break_the_rules_are_refused_in_words() {
    let mut s = project(2302);
    let t = place_vt32(&mut s, 16);
    let p201 = fluid_page(&s);
    let name = tag(&s, t);
    let before = parts(&s, t);
    for bad in [
        vec![(2, Some(p201))],
        vec![(1, Some(p201)), (1, None)],
        vec![(1, Some(p201)), (40, None)],
    ] {
        let e = draw_parts(&mut s, t, &bad).expect_err("not rising");
        assert!(
            e.contains(&format!(
                "the parts of {name} must start at position 1, follow each other in order and stay within the 16 positions"
            )),
            "{e}"
        );
    }
    run(
        &mut s,
        "page.create",
        json!({"kind": "multi_line", "number": 105}),
    )
    .expect("page 105");
    let p105 = page_of(&s, "105");
    let e = draw_parts(&mut s, t, &[(1, Some(p201)), (9, Some(p105))]).expect_err("not fluid");
    assert!(e.contains("page 105 is not a fluid page"), "{e}");
    let e = draw_parts(&mut s, t, &[(1, Some(p201)), (9, Some(p201))]).expect_err("one page");
    assert!(e.contains(&format!("two parts of {name} would be on 201")), "{e}");
    let e = draw_parts(&mut s, t, &[(1, Some(p201)), (16, None)]).expect_err("1 to 15 do not fit");
    assert!(
        e.contains(&format!(
            "positions 1–15 of {name} do not fit at the location of the part on 201. There is room for 8"
        )),
        "{e}"
    );
    assert_eq!(parts(&s, t), before, "nothing written");
    assert_eq!(folios(&s), ["1", "105", "201"], "only page 105 was made");
}

/// The fluid function of the valve on position `p` of `terminal`, and its device.
fn valve_at(s: &Session, terminal: Uuid, p: usize) -> (Id<ew_schema::Function>, Id<ew_schema::Device>) {
    let q = s.query();
    let slots = q.get::<ew_derive::ValveSlots>(Id::from_uuid(terminal));
    let Some(ew_derive::ValveSlot::Valve { device, .. }) = slots.slots.get(p - 1).cloned() else {
        panic!("a valve on {p}");
    };
    let f = ew_derive::valve_functions(&q, device)
        .into_iter()
        .find(|f| q.idx().reps_of_function(*f).next().is_some())
        .expect("its drawn function");
    (f, device)
}

/// The index of the connection point `designation` of function `f`.
fn cp(s: &Session, f: Id<ew_schema::Function>, designation: &str) -> u16 {
    let q = s.query();
    let cps = q.get::<ew_derive::FunctionCps>(f);
    cps.iter()
        .find(|c| c.designation == designation)
        .map(|c| c.idx)
        .unwrap_or_else(|| panic!("CP {designation}"))
}

/// The page folio of the representation of `f`.
fn drawn_on(s: &Session, f: Id<ew_schema::Function>) -> Vec<String> {
    let q = s.query();
    q.idx()
        .reps_of_function(f)
        .filter_map(|r| q.reps().get(r).map(|r| r.page))
        .filter_map(|p| q.pages().get(p).map(|p| ew_derive::folio_label(p)))
        .collect()
}

/// The tubes as the lists read them: each one's typed length, the fittings at its ends and its lines, in length order.
fn tubes(s: &Session) -> Vec<(Option<i64>, usize, usize)> {
    let q = s.query();
    let mut out: Vec<(Option<i64>, usize, usize)> = q
        .get::<ew_derive::TubeRows>(())
        .iter()
        .map(|r| {
            let typed = match r.length {
                TubeLength::Typed(n) => Some(n.0),
                _ => None,
            };
            let fittings = usize::from(r.from.fitting.is_some()) + usize::from(r.to.fitting.is_some());
            (typed, fittings, r.constituents.len())
        })
        .collect();
    out.sort();
    out
}

/// What Propose fittings… offers on every tube: the open ends it proposes a fitting for, each a line's end at a port
/// (an interruption point's is none), and the ports it lists instead.
fn proposed(s: &Session) -> (Vec<(Uuid, bool)>, Vec<String>) {
    let proposal = s.propose_fittings(&[]);
    let ends: Vec<(Uuid, bool)> = proposal.groups.iter().flat_map(|g| g.ends.clone()).collect();
    let q = s.query();
    for (line, at_a) in &ends {
        let c = q.connections().get(Id::from_uuid(*line)).expect("the line");
        let ew_schema::Endpoint::Cp(f, _) = (if *at_a { &c.a } else { &c.b }) else {
            panic!("an end at a port")
        };
        let kind = q.functions().get(*f).map(|f| f.kind.clone());
        assert!(
            !matches!(kind, Some(ew_schema::FunctionKind::Ip(_))),
            "{line}: an interruption point's end"
        );
    }
    let mut once = ends.clone();
    once.sort();
    once.dedup();
    assert_eq!(once.len(), ends.len(), "each end once: {ends:?}");
    (ends, proposal.listed.into_iter().map(|(port, _)| port).collect())
}

/// VT-32 of 12 positions in two parts, 1 to 8 on 201 and 9 to 12 on 202, a valve on each position, tubes numbered per
/// page, and a cylinder on 201 with a tube to each of its ports from position 8's valve.
struct Cut {
    s: Session,
    terminal: Uuid,
    pages: [Uuid; 2],
    valve8: Id<ew_schema::Function>,
    device8: Id<ew_schema::Device>,
    cylinder: Uuid,
    lines: Vec<String>,
}

impl Cut {
    fn new(seed: u64) -> Cut {
        let mut s = project(seed);
        run(
            &mut s,
            "project.settings.set",
            json!({"member": "fluid", "value": {"line_tags": "page_counter"}}),
        )
        .expect("tags");
        let t = place_vt32(&mut s, 12);
        let p201 = fluid_page(&s);
        draw_parts(&mut s, t, &[(1, Some(p201)), (9, None)]).expect("two parts");
        let p202 = page_of(&s, "202");
        let v = valve(&s);
        let rows: Vec<(u32, Value)> = (1..=12).map(|p| (p, v.clone())).collect();
        set_positions(&mut s, t, &rows).expect("filled");
        let (valve8, device8) = valve_at(&s, t, 8);
        assert_eq!(drawn_on(&s, valve8), ["201"]);
        let cylinder = place_cylinder(&mut s, p201);
        let mut lines = Vec::new();
        for (port, end) in [("2", 0u16), ("4", 1u16)] {
            let idx = cp(&s, valve8, port);
            lines.push(draw_tube(&mut s, p201, (valve8.as_uuid(), idx), (cylinder, end)));
        }
        Cut {
            s,
            terminal: t,
            pages: [p201, p202],
            valve8,
            device8,
            cylinder,
            lines,
        }
    }

    /// Position 8's valve moved to 202 (`first` 8) or back to 201 (`first` 9), by where the second part begins.
    fn cut_at(&mut self, first: u32) -> ew_api::Receipt {
        let [p201, p202] = self.pages;
        let parts = [(1, Some(p201)), (first, Some(p202))];
        draw_parts(&mut self.s, self.terminal, &parts).expect("the cut moved by one")
    }
}

/// A cylinder of its own on `page`: its function.
fn place_cylinder(s: &mut Session, page: Uuid) -> Uuid {
    let key = "ew.iso.cylinder-double-acting@qet10";
    let copies = s.starter_embed(key).map_or_else(Vec::new, |c| c.copies);
    let symbol = s.starter_symbol_copy(key).expect("the cylinder");
    let r = run(
        s,
        "device.place",
        json!({"page": page.to_string(), "symbol": symbol.to_string(), "pos": [24 * STEP, 30 * STEP],
            "target": {"new_device": {"letter": "M"}}, "copies": copies}),
    )
    .expect("the cylinder");
    r.created
        .iter()
        .find(|k| k.0 == ew_schema::Kind::Function)
        .map(|k| k.1.as_uuid())
        .expect("its function")
}

/// A tube on `page` between two connection points: its line.
fn draw_tube(s: &mut Session, page: Uuid, a: (Uuid, u16), b: (Uuid, u16)) -> String {
    let r = run(
        s,
        "connection.draw",
        json!({"a": {"cp": {"function": a.0.to_string(), "idx": a.1}},
            "b": {"cp": {"function": b.0.to_string(), "idx": b.1}}, "page": page.to_string(),
            "kind": {"fluid": {}}}),
    )
    .expect("a tube");
    r.outcome.primary.expect("the line").1.to_string()
}

/// Rule 9 and the fault of a cut: position 8's valve moved to 202 by a cut moved by one stands in its cell there, its
/// two tubes to the cylinder on 201 kept through pairs of interruption points; each tube is still one, its typed
/// length summed unchanged and each fitting counted once, the new line numbered on 202 and the line said; moved back,
/// each pair goes and the line ends at the valve's port again.
#[test]
fn a_cut_moved_by_one_keeps_the_valves_tubes_through_pairs() {
    // A typed length and a fitting at each end of one of the two tubes.
    let Cut {
        mut s,
        terminal: t,
        pages: [p201, p202],
        valve8,
        device8,
        lines,
        ..
    } = Cut::new(2303);
    run(
        &mut s,
        "fluid.length.set",
        json!({"lines": [lines[0]], "length": 400_000_000}),
    )
    .expect("400 mm");
    let fit = library_part(&s, "EW-GEN-FIT-6");
    let copies = s.module_part_copies(fit);
    run(&mut s, "library.embed", json!({"copies": copies})).expect("the fitting");
    for path in ["fitting_a", "fitting_b"] {
        run(
            &mut s,
            "fields.set",
            json!({"kind": "connection", "targets": [lines[0]], "path": path, "value": {"copy": fit.to_string()}}),
        )
        .expect(path);
    }
    assert_eq!(tubes(&s), [(None, 0, 1), (Some(400_000_000), 2, 1)]);

    let numbers = |s: &Session| -> Vec<String> {
        let printed = |l: &String| {
            let line = ew_ids::Id::from_uuid(l.parse().expect("an ID"));
            ew_derive::connection_number(&s.query(), line).expect("numbered")
        };
        lines.iter().map(printed).collect()
    };
    let before = numbers(&s);

    let r = draw_parts(&mut s, t, &[(1, Some(p201)), (8, Some(p202))]).expect("the cut moved by one");
    assert_eq!(drawn_on(&s, valve8), ["202"]);
    assert_eq!(
        tubes(&s),
        [(None, 0, 2), (Some(400_000_000), 2, 2)],
        "each tube one through its pair, its length and fittings once"
    );
    let said = notices(&r);
    let name = tag(&s, device8.as_uuid());
    assert!(
        said.contains(&format!("position 8: {name} moves to 202")),
        "{said:?}"
    );
    let kept: Vec<&String> = said
        .iter()
        .filter(|n| n.contains("continues through the pair"))
        .collect();
    assert_eq!(kept.len(), 2, "{said:?}");
    // The tube has one number, that of its line on 202, which the line that stays on 201 prints too.
    for (was, now) in before.iter().zip(&numbers(&s)) {
        assert!(now.starts_with("202."), "{now}");
        let words = (format!("tube {was} to "), format!("is now numbered {now}"));
        assert!(
            kept.iter().any(|n| n.contains(&words.0) && n.contains(&words.1)),
            "{words:?}: {kept:?}"
        );
    }
    let ips = |s: &Session| {
        s.query()
            .functions()
            .iter()
            .filter(|(_, f)| matches!(f.kind, ew_schema::FunctionKind::Ip(_)))
            .count()
    };
    assert_eq!(ips(&s), 4, "two pairs");

    let r = draw_parts(&mut s, t, &[(1, Some(p201)), (9, Some(p202))]).expect("moved back");
    assert_eq!(drawn_on(&s, valve8), ["201"]);
    assert_eq!(ips(&s), 0, "the pairs go");
    assert_eq!(
        tubes(&s),
        [(None, 0, 1), (Some(400_000_000), 2, 1)],
        "each tube one line again"
    );
    assert_eq!(
        notices(&r)
            .iter()
            .filter(|n| n.contains("is drawn in one piece on 201 again"))
            .count(),
        2,
        "{:?}",
        notices(&r)
    );
}

/// Doc 06a §6.1 rule 8: the points of the tubes that a redrawn part cuts are chosen on the drawn pages too, and what a
/// page draws worse than before is said as Check project finds it.
#[test]
fn the_points_of_a_cut_tube_are_judged_on_the_drawn_pages() {
    // Tubes that are not drawn have no other place: their two numbers meet, and it is said.
    let mut cut = Cut::new(2320);
    let found = moved_points::findings(&cut.s);
    let r = cut.cut_at(8);
    assert!(!moved_points::says_its_new_faults(&cut.s, &found, &r).is_empty());

    let mut cut = Cut::new(2321);
    // The cylinder on its page, its tubes drawn.
    let cylinder = cut
        .s
        .query()
        .idx()
        .reps_of_function(Id::from_uuid(cut.cylinder))
        .next();
    let up = json!({"reps": [cylinder.expect("drawn").to_string()], "delta": [0, -14 * STEP]});
    run(&mut cut.s, "rep.move", up).expect("onto the page");
    let plan = cut.s.route_plan("201", &ew_api::routing::RouteScope::Page);
    let routes = plan.expect("the page").params.expect("routes");
    cut.s.execute(&routes).expect("drawn");
    let (faults, found) = (moved_points::faults(&cut.s), moved_points::findings(&cut.s));
    let r = cut.cut_at(8);
    for (folio, now) in moved_points::faults(&cut.s) {
        assert!(now <= faults[&folio], "{folio}: {now} faults");
    }
    assert!(moved_points::says_its_new_faults(&cut.s, &found, &r).is_empty());
}

/// Rule 9: what a person set for a tube through a pair, on the line the lists name it by, is there when the tube is
/// drawn whole again: its length, its tube, the fitting at the valve and a number of his own.
#[test]
fn a_tube_drawn_whole_again_keeps_what_was_set_on_it_while_it_ran_through_a_pair() {
    let mut c = Cut::new(2316);
    c.cut_at(8);
    let parts: Vec<Value> = ["EW-GEN-TUB-8", "EW-GEN-FIT-6"]
        .into_iter()
        .map(|p| {
            let id = library_part(&c.s, p);
            let copies = c.s.module_part_copies(id);
            run(&mut c.s, "library.embed", json!({"copies": copies})).expect(p);
            json!({"copy": id.to_string()})
        })
        .collect();
    let port = ew_schema::Endpoint::Cp(c.valve8, cp(&c.s, c.valve8, "2"));
    let near = {
        let q = c.s.query();
        q.connections()
            .iter()
            .find(|(_, l)| l.a == port || l.b == port)
            .map(|(id, l)| (id.to_string(), l.a == port))
            .expect("the line at the valve")
    };
    let fitting = if near.1 { "fitting_a" } else { "fitting_b" };
    for (path, value) in [
        ("tube_length", json!(7_000_000_000i64)),
        ("tube_part", parts[0].clone()),
        (fitting, parts[1].clone()),
        ("number", json!({"frozen": "GRIP-1"})),
    ] {
        run(
            &mut c.s,
            "fields.set",
            json!({"kind": "connection", "targets": [near.0], "path": path, "value": value}),
        )
        .expect(path);
    }
    let valve8 = c.valve8;
    let named = |s: &Session| {
        let q = s.query();
        let rows = q.get::<ew_derive::TubeRows>(());
        let r = rows
            .iter()
            .find(|r| r.tag == "GRIP-1")
            .expect("the tube by its number");
        let port = ew_derive::cp_label(&q, ew_derive::CpRef::new(valve8, cp(s, valve8, "2")));
        let end = [&r.from, &r.to]
            .into_iter()
            .find(|e| e.text == port)
            .expect("at the valve");
        (
            r.constituents.len(),
            r.length,
            r.props.od.as_ref().map(|o| o.value.0),
            end.fitting.is_some(),
        )
    };
    let set = |lines| {
        (
            lines,
            TubeLength::Typed(ew_units::Nm(7_000_000_000)),
            Some(8_000_000),
            true,
        )
    };
    assert_eq!(named(&c.s), set(2));
    c.cut_at(9);
    assert_eq!(drawn_on(&c.s, c.valve8), ["201"]);
    assert_eq!(named(&c.s), set(1), "drawn whole again");
}

/// Rule 9: a pair whose source has another target is not taken away with the tube of the valve that goes back: the
/// other target keeps its source, the valve's own target goes along with it, and the step says so. Moved on to a third
/// page, the valve keeps the pair likewise.
#[test]
fn a_pair_that_feeds_another_place_stays_when_the_valve_goes_back() {
    let mut c = Cut::new(2317);
    c.cut_at(8);
    let points = |s: &Session| -> Vec<(Uuid, String, bool, String)> {
        let q = s.query();
        q.functions()
            .iter()
            .filter_map(|(id, f)| match &f.kind {
                ew_schema::FunctionKind::Ip(i) => Some((
                    id.as_uuid(),
                    i.name.to_string(),
                    i.direction == ew_schema::IpDirection::Source,
                    drawn_on(s, id).concat(),
                )),
                _ => None,
            })
            .collect()
    };
    // The pair of the first tube, fed on to a second cylinder on 202.
    let name = points(&c.s)[0].1.clone();
    let symbol =
        c.s.starter_symbol_copy("ew.iso.ip-target@qet10")
            .expect("the target");
    let r = run(
        &mut c.s,
        "ip.place",
        json!({"page": c.pages[1].to_string(), "symbol": symbol.to_string(), "pos": [50 * STEP, 20 * STEP],
            "name": name, "direction": "target"}),
    )
    .expect("the second target");
    let second = r
        .created
        .iter()
        .find(|k| k.0 == ew_schema::Kind::Function)
        .map(|k| k.1.as_uuid())
        .expect("its function");
    let other = place_cylinder(&mut c.s, c.pages[1]);
    draw_tube(&mut c.s, c.pages[1], (second, 0), (other, 0));
    let r = c.cut_at(9);
    assert_eq!(drawn_on(&c.s, c.valve8), ["201"]);
    let now = points(&c.s);
    assert!(
        now.iter().any(|p| p.0 == second) && now.iter().any(|p| p.1 == name && p.2 && p.3 == "201"),
        "the source and its second target stay: {now:?}"
    );
    let said = notices(&r);
    let port = {
        let q = c.s.query();
        ew_derive::cp_label(&q, ew_derive::CpRef::new(c.valve8, cp(&c.s, c.valve8, "2")))
    };
    assert!(
        said.contains(&format!(
            "the tube at {port} keeps the pair {name} because its source also has another target"
        )),
        "{said:?}"
    );
    let feeds = |a: Uuid, b: Uuid| {
        let q = c.s.query();
        let at = |f: Uuid| ew_model::EndpointKey::Cp(Id::from_uuid(f), 0);
        let nets = q.get::<ew_derive::FluidNets>(());
        nets.net_of(at(a)).map(|n| n.id) == nets.net_of(at(b)).map(|n| n.id)
    };
    assert!(feeds(c.cylinder, other), "both cylinders at the one line still");
    c.cut_at(8);
    let p201 = c.pages[0];
    draw_parts(&mut c.s, c.terminal, &[(1, Some(p201)), (8, None)]).expect("the second part on a third page");
    assert_eq!(drawn_on(&c.s, c.valve8), ["203"]);
    let valve = c.valve8.as_uuid();
    let q = c.s.query();
    let nets = q.get::<ew_derive::FluidNets>(());
    let net = |f: Uuid, i: u16| {
        let at = ew_model::EndpointKey::Cp(Id::from_uuid(f), i);
        nets.net_of(at).map(|n| n.id)
    };
    assert_eq!(net(valve, cp(&c.s, c.valve8, "2")), net(c.cylinder, 0));
    assert_eq!(net(valve, cp(&c.s, c.valve8, "4")), net(c.cylinder, 1));
}

/// On the sample's pages (a 10 px grid, whose steps are a third of a nanometre off a whole number) a valve and the target
/// point of its tube move by differences that part by 1 nm: the point stands on the grid with its tube drawn to the
/// port, on the first part's page and on a third, and the terminal is drawn whole. Once with a second target on the pair, once with
/// the valve on a page of its own first.
#[test]
fn a_kept_pair_goes_along_on_a_10_px_page() {
    for third_page in [false, true] {
        let mut s = crate::common::sample();
        let t = s.resolve_reference("tag:-201K1").expect("the sample's terminal");
        let p201 = page_of(&s, "201");
        let targets = |s: &Session| -> Vec<(Uuid, String)> {
            let q = s.query();
            let mut points: Vec<(Uuid, String)> = q
                .functions()
                .iter()
                .filter_map(|(id, f)| match &f.kind {
                    ew_schema::FunctionKind::Ip(i) if i.direction == ew_schema::IpDirection::Target => {
                        Some((id.as_uuid(), i.name.to_string()))
                    }
                    _ => None,
                })
                .collect();
            points.sort();
            points
        };
        let before = targets(&s);
        draw_parts(&mut s, t, &[(1, Some(p201)), (2, None)]).expect("cut at 2");
        let p202 = page_of(&s, "202");
        let at_valve: Vec<(Uuid, String)> = targets(&s).into_iter().filter(|p| !before.contains(p)).collect();
        assert!(!at_valve.is_empty(), "the cut keeps the tubes through pairs");
        let whole = if third_page {
            draw_parts(&mut s, t, &[(1, Some(p201)), (2, None), (3, Some(p202))])
                .expect("position 2 on its own page");
            p202
        } else {
            let symbol = s
                .starter_symbol_copy("ew.iso.ip-target@qet10")
                .expect("the target");
            for (n, (_, name)) in at_valve.iter().enumerate() {
                let x = (24 + 4 * i64::try_from(n).expect("few")) * STEP;
                run(
                    &mut s,
                    "ip.place",
                    json!({"page": p202.to_string(), "symbol": symbol.to_string(), "pos": [x, 6 * STEP],
                        "name": name, "direction": "target"}),
                )
                .expect("a second target");
            }
            p201
        };
        draw_parts(&mut s, t, &[(1, Some(whole))]).expect("drawn whole");
        // Every point that went along stands where its tube, drawn to the valve's port, begins.
        let q = s.query();
        let mut along = 0;
        for (id, name) in &at_valve {
            let point = ew_schema::Endpoint::Cp(Id::from_uuid(*id), 0);
            for (_, line) in q.connections().iter() {
                if line.a != point && line.b != point {
                    continue;
                }
                let page = line.page.expect("drawn");
                let at = |e: &ew_schema::Endpoint| match e {
                    ew_schema::Endpoint::Cp(f, i) => ew_derive::cp_point(&q, *f, *i, page),
                    _ => None,
                };
                assert_eq!(page.as_uuid(), whole, "{name}");
                let drawn = [line.route.first(), line.route.last()].map(|p| p.copied());
                let ends = [at(&line.a), at(&line.b)];
                assert!(
                    ends.iter().all(|e| e.is_some_and(|p| drawn.contains(&Some(p)))),
                    "{name}: {ends:?} {drawn:?}"
                );
                let grid = q.pages().get(page).expect("the page").grid;
                let on = |v: ew_units::Nm| grid.at(grid.snap(v)) == Some(v);
                assert!(
                    ends.iter().flatten().all(|p| on(p.x) && on(p.y)),
                    "{name}: {ends:?}"
                );
                along += 1;
            }
        }
        assert!(along > 0, "a pair is kept");
    }
}

/// Rule 11: a count raised past the last part's room flows on onto the new page given, the parts before keeping
/// their beginnings; lowered again, the part that then holds no position goes with its page.
#[test]
fn a_raised_count_flows_onto_a_new_page_and_a_lowered_one_takes_it_back() {
    let mut s = project(2304);
    let (_, doc) = own_terminal(&s, "VT-32", Some((8, 32)), 8);
    let t = place_part(&mut s, &doc, Some(8), AT, None).expect("placed whole");
    assert_eq!(parts(&s, t), [("201".to_owned(), None)]);
    let e = run(
        &mut s,
        "valve_terminal.set_count",
        json!({"terminal": t.to_string(), "count": 12}),
    )
    .expect_err("a script without new pages");
    assert!(
        e.contains("do not fit at the location of the box on 201. There is room for"),
        "{e}"
    );
    let r = run(
        &mut s,
        "valve_terminal.set_count",
        json!({"terminal": t.to_string(), "count": 12, "new_pages": [{}]}),
    )
    .expect("raised onto a new page");
    assert_eq!(
        parts(&s, t),
        [("201".to_owned(), Some(1)), ("202".to_owned(), Some(9))]
    );
    assert!(
        notices(&r)
            .iter()
            .any(|n| n == "positions 9–12 on a new page 202"),
        "{:?}",
        notices(&r)
    );
    let r = run(
        &mut s,
        "valve_terminal.set_count",
        json!({"terminal": t.to_string(), "count": 8}),
    )
    .expect("lowered");
    assert_eq!(parts(&s, t), [("201".to_owned(), None)]);
    assert_eq!(folios(&s), ["1", "201"], "the emptied page goes");
    assert!(
        notices(&r)
            .iter()
            .any(|n| n == "page 202 is empty after the move and is deleted"),
        "{:?}",
        notices(&r)
    );
}

/// Rule 1: a terminal drawn before, its boxes carrying no first position, holds every cell in each: it is not drawn in
/// parts, and every box is a whole drawing as before.
#[test]
fn a_terminal_drawn_before_holds_every_cell_in_each_box() {
    let s = crate::common::sample();
    let k1 = s.resolve_reference("-201K1").expect("-201K1");
    let q = s.query();
    let drawn = ew_derive::terminal_parts(&q, Id::from_uuid(k1));
    assert!(!ew_derive::is_split(&drawn));
    let n = ew_derive::terminal_cells(&q, Id::from_uuid(k1)).len();
    assert!(drawn.iter().all(|p| p.cells == (0..n)), "{drawn:?}");
}

/// The EW-FL-021 findings of a check: at a release (`release`), else while drawing.
fn found(s: &Session, release: bool) -> Vec<ew_api::checks::Finding> {
    let mode = if release {
        ew_api::checks::CheckMode::Release
    } else {
        ew_api::checks::CheckMode::Online
    };
    s.check(&ew_api::checks::PRE_DELIVERY, mode)
        .findings
        .into_iter()
        .filter(|f| f.rule == "EW-FL-021")
        .collect()
}

/// A 5/3 valve of the person's own for a terminal (V53-OWN, a copy of the starter EW-GEN-VLV-53): its ID and the copies
/// the window sends with it put on `terminal`'s positions.
fn own_valve_53(s: &Session, terminal: Uuid) -> (Uuid, Vec<Value>) {
    let starter = library_part(s, "EW-GEN-VLV-53");
    let copy = s
        .library_parts()
        .into_iter()
        .find(|c| c.id == Id::from_uuid(starter))
        .expect("the starter 5/3 valve");
    let mut doc = serde_json::to_value(ew_schema::LibDocument::Part(copy)).expect("JSON");
    let library = Uuid::from_u128(0x5e47_0000_0000_4000_8000_0000_0000_0d01);
    let item = Uuid::from_u128(0x5e47_0000_0000_4000_8000_0000_0000_0d53);
    let id: Id<ew_schema::Part> = ew_ids::v5::lib_copy_id(library, item);
    doc["id"] = json!(id.to_string());
    doc["library_id"] = json!(library.to_string());
    doc["item_id"] = json!(item.to_string());
    doc["part_number"] = json!("V53-OWN");
    let parsed = ew_schema::LibDocument::from_value(doc.clone()).expect("a part document");
    doc["sha256"] = json!(ew_schema::Sha256(ew_format::library_copy_hash(&parsed).unwrap()).to_string());
    let mut copies: Vec<Value> = crate::valve_count::valve_copies(s, terminal, starter)
        .into_iter()
        .filter(|c| c["id"] != json!(starter.to_string()))
        .collect();
    copies.push(doc);
    (id.as_uuid(), copies)
}

/// VT-32 placed whole with 8 positions on 201, each filled with his own 5/3 valve, whose cells are wider than a 5/2's:
/// the terminal and its name.
fn filled_with_53(s: &mut Session) -> (Uuid, String) {
    let (_, doc) = own_terminal(s, "VT-32", Some((8, 32)), 8);
    let t = place_part(s, &doc, Some(8), AT, None).expect("placed whole");
    let (v53, copies) = own_valve_53(s, t);
    let rows: Vec<Value> = (1..=8)
        .map(|p| json!({"position": p, "holds": {"valve": {"state": "used", "part": v53.to_string()}}}))
        .collect();
    run(
        s,
        "valve.set_positions",
        json!({"terminal": t.to_string(), "rows": rows, "copies": copies}),
    )
    .expect("filled");
    let name = tag(s, t);
    (t, name)
}

/// Rule 13 (EW-FL-021) and its fault: his own 5/3 valves filled into the eight positions of VT-32's box widen their
/// cells past the drawing area of 201, which nothing reported. The check names the positions and how many fit, in
/// both languages, a warning while drawing and an error at a release; Continue the drawing flows the positions that
/// do not fit onto a new page, and the finding is gone.
#[test]
fn a_box_filled_past_its_page_is_found_and_its_drawing_continued() {
    let mut s = project(2305);
    let (t, name) = filled_with_53(&mut s);
    let f = found(&s, true);
    assert_eq!(f.len(), 1, "{f:#?}");
    let en = ew_checks::render(&f[0], "en-GB");
    assert!(
        en.starts_with(&format!(
            "positions 1–8 of {name} extend beyond the drawing area of 201. Only "
        )) && en.ends_with(" fit there."),
        "{en}"
    );
    let nl = ew_checks::render(&f[0], "nl-NL");
    assert!(
        nl.starts_with(&format!(
            "posities 1–8 van {name} vallen buiten het tekenvlak van 201. Er passen er "
        )),
        "{nl}"
    );
    assert_eq!(f[0].severity, ew_checks::Severity::Error, "an error at a release");
    assert_eq!(
        found(&s, false)[0].severity,
        ew_checks::Severity::Warning,
        "a warning while drawing"
    );
    let fix = f[0].fix.clone().expect("Continue the drawing");
    assert_eq!(fix.label.english(), "Continue the drawing");
    run(&mut s, &fix.command, fix.params).expect("continued");
    let drawn = parts(&s, t);
    assert_eq!(drawn.first(), Some(&("201".to_owned(), Some(1))), "{drawn:?}");
    assert_eq!(drawn.get(1).map(|p| p.0.as_str()), Some("202"), "{drawn:?}");
    assert!(found(&s, true).is_empty());
}

/// Rule 13 (EW-FL-021) and the fault of `valve_terminal.draw_slots`: a free box of VT-32 with 32 positions drawn as its
/// positions on 201 is wider than the page, which nothing reported. The check names its positions and the 8 that fit
/// there; Continue the drawing draws it in four parts, on 201 and three new pages.
#[test]
fn an_older_box_drawn_as_its_positions_past_its_page_is_found_and_continued() {
    let mut s = project(2306);
    let (_, doc) = own_terminal(&s, "VT-32", Some((8, 32)), 8);
    let starter = library_part(&s, "EW-GEN-VTM-2");
    let key = "ew.gen.blackbox";
    let mut copies: Vec<Value> = s
        .starter_embed_part(starter, key)
        .expect("closure")
        .map_or_else(Vec::new, |e| e.copies)
        .into_iter()
        .filter(|c| c["id"] != json!(starter.to_string()))
        .collect();
    copies.push(doc.clone());
    let symbol = s.starter_symbol_copy(key).expect("the black box");
    let page = fluid_page(&s);
    let (pos, _) = s.slot_box(page, AT, 1).expect("a point");
    let r = run(
        &mut s,
        "box.black",
        json!({"page": page.to_string(), "symbol": symbol.to_string(), "pos": [pos.0, pos.1],
            "box": {"outline": [[0, 0], [8 * STEP, 0], [8 * STEP, 4 * STEP], [0, 4 * STEP]]},
            "target": {"from_part": {"part": doc["id"], "template": 0, "letter": "K"}}, "copies": copies,
            "positions": 32}),
    )
    .expect("a free box");
    let free = r
        .created
        .iter()
        .find(|k| k.0 == ew_schema::Kind::Representation)
        .map(|k| k.1)
        .expect("the box");
    run(
        &mut s,
        "valve_terminal.draw_slots",
        json!({"rep": free.to_string()}),
    )
    .expect("drawn as its positions");
    let t = s
        .query()
        .reps()
        .get(Id::from_uuid(free.as_uuid()))
        .and_then(|r| r.functions.first().copied())
        .and_then(|f| s.query().functions().get(f).and_then(|f| f.device))
        .expect("the terminal")
        .as_uuid();
    let name = tag(&s, t);
    let f = found(&s, true);
    assert_eq!(
        f.iter()
            .map(|f| ew_checks::render(f, "en-GB"))
            .collect::<Vec<_>>(),
        [format!(
            "positions 1–32 of {name} extend beyond the drawing area of 201. Only 8 fit there."
        )]
    );
    let fix = f[0].fix.clone().expect("Continue the drawing");
    run(&mut s, &fix.command, fix.params).expect("continued");
    assert_eq!(
        parts(&s, t),
        [
            ("201".to_owned(), Some(1)),
            ("202".to_owned(), Some(9)),
            ("203".to_owned(), Some(17)),
            ("204".to_owned(), Some(25))
        ]
    );
    assert!(found(&s, true).is_empty());
}

/// Rule 13 (EW-FL-021): where the section has no free page number after the terminal's last part, the message says so
/// and no Continue the drawing is offered.
#[test]
fn a_terminal_whose_section_is_full_is_found_without_a_fix() {
    let mut s = crate::common::new_project(2307);
    let r = run(
        &mut s,
        "section.create",
        json!({"number": 9, "folio_range": [201, 202]}),
    )
    .expect("a section");
    let section = crate::common::made(&r);
    for n in [201, 202] {
        run(
            &mut s,
            "page.create",
            json!({"kind": "fluid", "number": n, "section": section.to_string()}),
        )
        .expect("a fluid page");
    }
    let (_, name) = filled_with_53(&mut s);
    let f = found(&s, true);
    assert_eq!(f.len(), 1, "{f:#?}");
    let en = ew_checks::render(&f[0], "en-GB");
    assert!(
        en.ends_with("fit there. The section has no free page number after 201."),
        "{en}"
    );
    assert!(en.starts_with(&format!("positions 1–8 of {name}")), "{en}");
    assert!(
        ew_checks::render(&f[0], "nl-NL").ends_with(". De sectie heeft na 201 geen vrij paginanummer."),
        "{f:#?}"
    );
    assert!(f[0].fix.is_none());
}

/// Rule 13 (EW-FL-021), the forms a file can hold: the sample's terminal, drawn before parts existed, holds no
/// finding; its box alone beginning at position 2 (as a copy of a page that held a later part draws one), a second
/// box before it in ID order beginning at 1, or a second part on its page, is named in words. The box alone is mended by
/// Continue the drawing, which draws it from position 1; the command refused it.
#[test]
fn parts_out_of_order_or_on_one_page_are_found_in_words() {
    assert!(
        found(&crate::common::sample(), true).is_empty(),
        "a terminal drawn before is whole"
    );
    let edited = |second: Option<u32>, first: u32| {
        let (project, mut records, lib) = crate::common::sample_records();
        let at = records
            .iter()
            .position(|r| matches!(r, ew_schema::Record::Representation(r) if r.box_.as_ref().is_some_and(|b| b.slots.is_some())))
            .expect("the terminal's box");
        let ew_schema::Record::Representation(r) = &mut records[at] else {
            unreachable!()
        };
        let slots = r.box_.as_mut().and_then(|b| b.slots.as_mut()).expect("slots");
        slots.first_position = Some(first);
        if let Some(n) = second {
            let mut again = r.clone();
            // The highest ID: the second box in ID order.
            again.id = Id::from_uuid(Uuid::from_u128(0xffff_ffff_ffff_7fff_bfff_ffff_ffff_fff0));
            if let Some(s) = again.box_.as_mut().and_then(|b| b.slots.as_mut()) {
                s.first_position = Some(n);
            }
            records.push(ew_schema::Record::Representation(again));
        }
        crate::common::session_of(project, records, lib)
    };
    let s = edited(None, 2);
    let f = found(&s, true);
    let q = s.query();
    let rep = q
        .reps()
        .get(Id::from_uuid(f[0].targets[0].id.as_uuid()))
        .expect("the box")
        .clone();
    let terminal = q
        .functions()
        .get(rep.functions[0])
        .and_then(|f| f.device)
        .expect("its terminal");
    let name = ew_derive::short_tag(&q, terminal);
    let page = q
        .pages()
        .get(rep.page)
        .map(|p| ew_derive::folio_label(p))
        .expect("its page");
    drop(q);
    assert_eq!(
        f.iter()
            .map(|f| ew_checks::render(f, "en-GB"))
            .collect::<Vec<_>>(),
        [format!(
            "{name} is drawn in one part that begins at position 2 ({page}). The first part of a valve terminal must begin at position 1."
        )]
    );
    assert_eq!(
        ew_checks::render(&f[0], "nl-NL"),
        format!(
            "{name} is getekend in één deel dat op positie 2 begint ({page}). Het eerste deel van een ventieleiland moet op positie 1 beginnen."
        )
    );
    let mut mended = edited(None, 2);
    let fix = f[0].fix.clone().expect("Continue the drawing");
    run(&mut mended, &fix.command, fix.params).expect("drawn from position 1");
    assert!(found(&mended, true).is_empty(), "{:?}", found(&mended, true));
    let f = found(&edited(Some(1), 2), true);
    assert_eq!(
        ew_checks::render(&f[0], "en-GB"),
        format!("{name} is drawn in parts that are not in the order of their positions ({page})")
    );
    let f = found(&edited(Some(3), 1), true);
    assert_eq!(
        f.iter()
            .map(|f| ew_checks::render(f, "en-GB"))
            .collect::<Vec<_>>(),
        [format!(
            "{name} has two parts on {page}. Each part needs its own fluid page."
        )]
    );
}

/// Rules 3 and 4: on 202, the second of four parts, the box draws positions 9–16 alone, numbered as before, without the
/// supply end and cut at both edges; its marks name the place of the other parts' nearest cells, "201-… →" at its left
/// edge and "→ 203-…" at its right, each a link to what stands there on that page; no part lists the others, so a
/// terminal drawn nowhere else prints no cross-reference on any part.
#[test]
fn a_middle_part_draws_its_cells_cut_and_marked() {
    let mut s = project(2308);
    let t = place_vt32(&mut s, 32);
    let p201 = fluid_page(&s);
    draw_parts(&mut s, t, &[(1, Some(p201)), (9, None), (17, None), (25, None)]).expect("drawn in parts");
    let (p202, p203) = (page_of(&s, "202"), page_of(&s, "203"));
    let q = s.query();
    let views = ew_api::output::page_valve_cells(&q, Id::from_uuid(p202));
    assert_eq!(views.len(), 1);
    let v = &views[0];
    assert_eq!(
        v.cells.iter().map(|(n, _)| *n).collect::<Vec<u32>>(),
        (9..=16).collect::<Vec<u32>>()
    );
    assert_eq!(v.frame.cuts(), (true, true));
    assert!(!v.supply, "the supply end stands on the first part alone");
    let marks: Vec<(bool, &str)> = v.marks.iter().map(|m| (m.right, m.text.as_str())).collect();
    assert_eq!(marks.len(), 2, "{marks:?}");
    assert!(
        !marks[0].0 && marks[0].1.starts_with("201-") && marks[0].1.ends_with(" →"),
        "{marks:?}"
    );
    assert!(marks[1].0 && marks[1].1.starts_with("→ 203-"), "{marks:?}");
    let page_of_rep = |r: Id<ew_schema::Representation>| q.reps().get(r).map(|r| r.page.as_uuid());
    assert_eq!(page_of_rep(v.marks[0].target), Some(p201));
    assert_eq!(page_of_rep(v.marks[1].target), Some(p203));
    let first = ew_api::output::page_valve_cells(&q, Id::from_uuid(p201));
    assert_eq!(first[0].frame.cuts(), (false, true));
    assert_eq!(first[0].marks.iter().map(|m| m.right).collect::<Vec<_>>(), [true]);
    for entry in &q.get::<ew_derive::PageOrder>(()).entries {
        for rep in ew_api::output::page_view(&q, entry).reps {
            let Some(symbol) = &rep.symbol else { continue };
            let listed = rep.slots.iter().any(|v| {
                let xref = symbol.text_slots.get(usize::from(v.slot)).map(|t| &t.kind);
                xref == Some(&ew_schema::SlotKind::Xref) && !v.text.is_empty()
            });
            assert!(!listed, "{}: {:?}", entry.folio, rep.slots);
        }
    }
}

/// The fault of the sample's page 201: a valve's tag, driven off its slot by the tubes leaving it upwards, took a place
/// on the galleries and the cell numbers, as the layout reads the box round them as a frame alone. A valve standing in
/// its cell prints its tag under the box, centred under its cell, and the page holds no text on a text.
#[test]
fn a_valve_in_its_cell_prints_its_tag_under_the_box() {
    let s = crate::common::sample();
    let page = page_of(&s, "201");
    let q = s.query();
    let views = ew_api::output::page_valve_cells(&q, Id::from_uuid(page));
    let seated: Vec<Uuid> = views
        .iter()
        .flat_map(|v| v.cells.iter())
        .filter_map(|(_, c)| match c {
            ew_scene::page::CellView::Valve {
                seated: Some(rep), ..
            } => Some(rep.as_uuid()),
            _ => None,
        })
        .collect();
    assert_eq!(seated.len(), 4, "the four valves stand in their cells");
    drop(q);
    // Each tag prints under the box's bottom edge, centred under its cell, where the window's tag anchor is too.
    let tables = s.page_tables("201").expect("201");
    let bottom = tables
        .reps
        .iter()
        .filter_map(|r| r.black_box.as_ref().filter(|b| !b.cells.is_empty()))
        .flat_map(|b| b.cells.iter().map(|c| c.rect[3]))
        .max()
        .expect("the box");
    for rep in &seated {
        let at = tables
            .reps
            .iter()
            .find(|r| r.id == *rep)
            .and_then(|r| r.tag_at)
            .expect("its tag");
        assert!(at.1 > bottom, "{rep}: {at:?} under {bottom}");
    }
    let check = s.check(&ew_api::checks::PRE_DELIVERY, ew_api::checks::CheckMode::Release);
    let on_texts: Vec<String> = (check.findings.iter())
        .filter(|f| {
            f.page == Some(Id::from_uuid(page)) && (f.rule == "EW-CORE-075" || f.rule == "EW-CORE-076")
        })
        .map(|f| ew_checks::render(f, "en-GB"))
        .collect();
    assert_eq!(on_texts, Vec::<String>::new());
}

/// The runs the page `folio` prints whose owner is `rep`, by where they start from the left.
fn words_of(s: &Session, folio: &str, rep: Uuid) -> Vec<String> {
    let q = s.query();
    let order = q.get::<ew_derive::PageOrder>(());
    let entry = order.entries.iter().find(|e| e.folio == folio).expect("the page");
    let scene = ew_api::output::page_scene(&q, entry);
    let mut runs = Vec::new();
    for (_, list) in &scene.layers {
        crate::cylinder_sensors::glyph_runs(&list.items, &[], None, &mut runs);
    }
    runs.retain(|r| r.0 == rep);
    runs.sort_by_key(|r| r.2[0].x);
    runs.into_iter().map(|r| r.1).collect()
}

/// The valves of a terminal whose tags are wider than its cells print the end of the tag alone under them, all alike,
/// the box the terminal's own; a valve drawn on another page is named so in its cell too. Nothing then lies on a text.
/// A name that is too wide by itself does, and EW-CORE-075 says so.
#[test]
fn the_tags_of_a_terminal_with_a_long_tag_stand_clear_of_each_other() {
    let mut s = crate::common::sample();
    let freeze = |s: &mut Session, tag: &str, text: &str| {
        let device = s.resolve_reference(&format!("tag:{tag}")).expect(tag).to_string();
        let value = json!({"text": text});
        let params = json!({"kind": "device", "targets": [device], "path": "tag.frozen", "value": value});
        run(s, "fields.set", params).expect("the tag set");
        Uuid::parse_str(&device).expect("an id")
    };
    let on_texts = |s: &Session| -> Vec<String> {
        (s.check(&ew_api::checks::PRE_DELIVERY, ew_api::checks::CheckMode::Release)
            .findings
            .iter())
        .filter(|f| f.rule == "EW-CORE-075")
        .map(|f| ew_checks::render(f, "en-GB"))
        .collect()
    };
    let symbols = |s: &Session| -> Vec<Uuid> {
        let q = s.query();
        let views = ew_api::output::page_valve_cells(&q, Id::from_uuid(page_of(s, "201")));
        (views.iter().flat_map(|v| &v.cells))
            .filter_map(|(_, c)| match c {
                ew_scene::page::CellView::Valve { seated, .. } => seated.map(|r| r.as_uuid()),
                _ => None,
            })
            .collect()
    };
    let printed = |s: &Session| -> Vec<bool> {
        (symbols(s).into_iter().enumerate())
            .map(|(i, rep)| words_of(s, "201", rep).contains(&format!("-Q{}", i + 1)))
            .collect()
    };
    assert_eq!(printed(&s), [false; 4], "the whole tags fit");
    freeze(&mut s, "-201K1", "VT_CLAMP_STATION_201");
    assert_eq!(printed(&s), [true; 4], "the end of each tag");
    assert_eq!(on_texts(&s), [""; 0]);
    // Two valves with names of their own that no cell holds.
    for (valve, name) in [
        ("Q1", "VALVE_OF_THE_CLAMP_AT_THE_INFEED"),
        ("Q2", "VALVE_OF_THE_EJECTOR_AT_THE_INFEED"),
    ] {
        freeze(&mut s, &format!("-VT_CLAMP_STATION_201-{valve}"), name);
    }
    let found = on_texts(&s);
    assert!(
        (found.iter()).any(|f| f.contains("VALVE_OF_THE_CLAMP") && f.contains("VALVE_OF_THE_EJECTOR")),
        "{found:?}"
    );
}

/// A valve whose own name only begins like its terminal's (-201K10_… at the terminal -201K1) prints its whole tag under
/// its cell: the end of it, "0_…", would read as another name.
#[test]
fn a_name_that_only_begins_like_the_terminal_s_is_never_cut() {
    let mut s = crate::common::sample();
    let device = s
        .resolve_reference("tag:-201K1-Q1")
        .expect("the valve")
        .to_string();
    let value = json!({"text": "201K10_CLAMP_STATION_VALVE_1"});
    let params = json!({"kind": "device", "targets": [device], "path": "tag.frozen", "value": value});
    run(&mut s, "fields.set", params).expect("the tag set");
    let printed: Vec<String> = (s.page_tables("201").expect("201").reps.iter())
        .flat_map(|r| words_of(&s, "201", r.id))
        .filter(|t| t.contains("CLAMP_STATION_VALVE_1"))
        .collect();
    assert!(
        !printed.is_empty() && printed.iter().all(|t| t == "-201K10_CLAMP_STATION_VALVE_1"),
        "{printed:?}"
    );
}

/// VT-32 with 16 positions drawn in three parts, 1–4 on 201, 5–12 on 202 and 13–16 on 203: the terminal.
fn three_parts(s: &mut Session) -> Uuid {
    let t = place_vt32(s, 16);
    let p201 = fluid_page(s);
    draw_parts(s, t, &[(1, Some(p201)), (5, None), (13, None)]).expect("drawn in parts");
    t
}

/// The parts the station view of `terminal` names: each part's folio and the cells it holds.
fn view_parts(s: &Session, terminal: Uuid) -> Vec<(String, std::ops::Range<usize>)> {
    let view = s.rack_view(terminal).expect("its view");
    view.parts.into_iter().map(|p| (p.folio, p.cells)).collect()
}

/// What a station view's change draws: each part's first position and page; else the sentence that refuses it.
fn change(
    s: &Session,
    terminal: Uuid,
    change: &ew_api::output::PartsChange,
) -> Result<Vec<(u32, Option<Uuid>)>, String> {
    match s.parts_change(terminal, change).expect("the entry applies") {
        Ok(cmd) => Ok(cmd
            .parts
            .iter()
            .map(|p| (p.first, p.page.map(|p| p.as_uuid())))
            .collect()),
        Err(words) => Err(words.english()),
    }
}

/// Rule 12: the station view names the parts, each with its folio and the cells it holds, and each position, an empty
/// one too, the place of the cell that holds it: the place the cut marks and the configuration list's Drawn at name.
#[test]
fn the_station_view_names_the_parts_and_where_each_position_is_drawn() {
    let mut s = project(2309);
    let t = three_parts(&mut s);
    assert_eq!(
        view_parts(&s, t),
        [
            ("201".to_owned(), 0..4),
            ("202".to_owned(), 4..12),
            ("203".to_owned(), 12..16)
        ]
    );
    let view = s.rack_view(t).expect("its view");
    let places: Vec<String> = view
        .cells
        .iter()
        .map(|c| c.place.clone().expect("each position is drawn"))
        .collect();
    for (cells, folio) in [(0..4, "201-"), (4..12, "202-"), (12..16, "203-")] {
        assert!(places[cells].iter().all(|p| p.starts_with(folio)), "{places:?}");
    }
    let p202 = page_of(&s, "202");
    let q = s.query();
    let marks = &ew_api::output::page_valve_cells(&q, Id::from_uuid(p202))[0].marks;
    let texts: Vec<&str> = marks.iter().map(|m| m.text.as_str()).collect();
    assert_eq!(texts, [format!("{} →", places[3]), format!("→ {}", places[12])]);
    let rows = q.get::<ew_derive::ValveTerminalRows>(());
    let drawn_at: Vec<Option<String>> = rows
        .iter()
        .filter(|r| r.terminal == Id::from_uuid(t) && r.position.is_some())
        .map(|r| ew_derive::drawn_at(&q, r))
        .collect();
    assert_eq!(
        drawn_at,
        places.into_iter().map(Some).collect::<Vec<_>>(),
        "the list's Drawn at"
    );
}

/// Rule 12's entries, each one `valve_terminal.draw_parts` laid out by the one flow of the parts, or rule 8's sentence:
/// Move to the previous part takes 5–6 onto 201, Move to the next part 11–12 onto 203; a whole part moved on leaves
/// 5–16 to 203, where they do not fit; Start a part here at 7 flows the rest over 203 and a new page; Join the drawing
/// does not fit on 201; Move part to page offers the one fluid page that does not contain a part, and the page the part leaves
/// goes with it.
#[test]
fn each_entry_of_the_station_view_draws_the_parts_or_says_why_not() {
    use ew_api::output::PartsChange;
    let mut s = project(2310);
    let t = three_parts(&mut s);
    let name = tag(&s, t);
    let (p201, p202, p203) = (page_of(&s, "201"), page_of(&s, "202"), page_of(&s, "203"));
    assert_eq!(
        change(&s, t, &PartsChange::ToBefore(4..6)),
        Ok(vec![(1, Some(p201)), (7, Some(p202)), (13, Some(p203))])
    );
    assert_eq!(
        change(&s, t, &PartsChange::ToNext(10..12)),
        Ok(vec![(1, Some(p201)), (5, Some(p202)), (11, Some(p203))])
    );
    let e = change(&s, t, &PartsChange::ToNext(4..12)).expect_err("5–16 do not fit on 203");
    assert!(
        e.contains(&format!("positions 5–16 of {name} do not fit at the")),
        "{e}"
    );
    assert_eq!(
        change(&s, t, &PartsChange::Start(6)),
        Ok(vec![
            (1, Some(p201)),
            (5, Some(p202)),
            (7, Some(p203)),
            (15, None)
        ])
    );
    let e = change(&s, t, &PartsChange::Join).expect_err("1–16 do not fit on 201");
    assert!(
        e.contains(&format!(
            "positions 1–16 of {name} do not fit at the location of the part on 201"
        )),
        "{e}"
    );
    run(&mut s, "page.create", json!({"kind": "fluid", "number": 210})).expect("page 210");
    let p210 = page_of(&s, "210");
    assert_eq!(s.part_pages(t, 12), [(p210, "210".to_owned())]);
    let moved = change(&s, t, &PartsChange::ToPage(12, Some(p210))).expect("the part moves to 210");
    assert_eq!(moved, [(1, Some(p201)), (5, Some(p202)), (13, Some(p210))]);
    draw_parts(&mut s, t, &moved).expect("moved");
    assert_eq!(view_parts(&s, t).last(), Some(&("210".to_owned(), 12..16)));
    assert!(
        !folios(&s).contains(&"203".to_owned()),
        "the page the part left goes: {:?}",
        folios(&s)
    );
}

/// Rule 11: the new pages a raised count flows onto, which the window numbers: none while the last part has room, one
/// for each further page's worth.
#[test]
fn a_raised_count_needs_the_pages_its_positions_flow_onto() {
    let mut s = project(2311);
    let t = three_parts(&mut s);
    assert_eq!(
        [16, 20, 21, 32, 8].map(|n| s.count_new_pages(t, n)),
        [0, 0, 1, 2, 0],
        "203 holds 13–16 and has room for 8"
    );
}

/// Rule 13: an empty position of a terminal drawn in parts is shown on the part that holds it, and its station view's
/// To do lists EW-FL-021 with Continue the drawing.
#[test]
fn a_split_terminals_findings_show_the_part_and_reach_its_view() {
    let mut s = project(2312);
    three_parts(&mut s);
    let p202 = page_of(&s, "202");
    let check = s.check(&ew_api::checks::PRE_DELIVERY, ew_api::checks::CheckMode::Online);
    let empty = (check.findings.iter())
        .find(|f| f.rule == "EW-FL-013" && f.discriminator == "empty:6")
        .expect("position 6 is empty");
    assert_eq!(empty.page, Some(Id::from_uuid(p202)));
    let mut s = project(2313);
    let (t, _) = filled_with_53(&mut s);
    let view = s.rack_view(t).expect("its view");
    assert!(
        view.findings
            .iter()
            .any(|f| f.rule == "EW-FL-021" && f.fix.is_some()),
        "{:?}",
        view.findings
    );
}

/// What each drawing of `terminal` prints as its cross-reference, in page order: its page's folio, the text and the
/// drawing each of its items links to.
fn printed_xrefs(s: &Session, terminal: Uuid) -> Vec<(String, String, Vec<Uuid>)> {
    let q = s.query();
    let device = Some(Id::<ew_schema::Device>::from_uuid(terminal));
    let mut out = Vec::new();
    for entry in &q.get::<ew_derive::PageOrder>(()).entries {
        if !matches!(entry.page, ew_derive::PageRef::Drawn(_)) {
            continue;
        }
        for rep in ew_api::output::page_view(&q, entry).reps {
            let of_terminal = (rep.rep.functions.first())
                .and_then(|f| q.functions().get(*f))
                .is_some_and(|f| f.device == device);
            let Some(symbol) = rep.symbol.as_ref().filter(|_| of_terminal) else {
                continue;
            };
            for v in &rep.slots {
                let kind = symbol.text_slots.get(usize::from(v.slot)).map(|t| &t.kind);
                if kind != Some(&ew_schema::SlotKind::Xref) {
                    continue;
                }
                let links = (v.item_links.iter())
                    .filter_map(|l| match l.dest {
                        ew_dl::Destination::Representation(r) => Some(r),
                        _ => None,
                    })
                    .collect();
                out.push((entry.folio.clone(), v.text.clone(), links));
            }
        }
    }
    out
}

/// Rules 2 and 4: the sample's -201K1, drawn on the PLC page 104, the bus page 105 and its assembly overview, drawn in
/// four parts: each part prints the terminal's cross-references to those, its text and its links (Go to) as the whole
/// terminal's, and names none of its parts, standing clear of every other text and symbol; the other drawings print
/// as before, 104 naming the place of the first part, which kept the box's place; drawn whole again it prints what it
/// printed before.
#[test]
fn every_part_names_the_terminals_other_drawings_and_none_of_its_parts() {
    let mut s = crate::common::sample();
    let t = s.resolve_reference("tag:-201K1").expect("-201K1");
    let overview = s.overview_params(t).expect("its overview");
    let preview = s.preview(&overview).expect("the preview");
    s.commit(preview).expect("the overview");
    let whole = printed_xrefs(&s, t);
    let (box_text, box_links) = (whole.iter())
        .find(|(folio, ..)| folio == "201")
        .map(|(_, text, links)| (text.clone(), links.clone()))
        .expect("the box on 201 lists the others");
    let overview_folio = {
        let q = s.query();
        let rep = ew_derive::overview_rep(&q, Id::from_uuid(t)).expect("its overview drawing");
        let page = q.reps().get(rep).map(|r| r.page).expect("its page");
        q.pages()
            .get(page)
            .map(|p| ew_derive::folio_label(p))
            .expect("a folio")
    };
    for folio in ["104", "105", overview_folio.as_str()] {
        assert!(box_text.contains(&format!("{folio}-")), "{folio}: {box_text}");
    }
    let p201 = page_of(&s, "201");
    draw_parts(&mut s, t, &[(1, Some(p201)), (2, None), (3, None), (4, None)]).expect("four parts");
    let drawn: Vec<String> = parts(&s, t).into_iter().map(|(f, _)| f).collect();
    assert_eq!(drawn.len(), 4);
    let split = printed_xrefs(&s, t);
    for folio in &drawn {
        let printed = (split.iter())
            .find(|(f, ..)| f == folio)
            .unwrap_or_else(|| panic!("{folio} prints the terminal's cross-references: {split:?}"));
        assert_eq!((&printed.1, &printed.2), (&box_text, &box_links), "{folio}");
        for other in drawn.iter().filter(|o| *o != folio) {
            assert!(
                !printed.1.contains(&format!("{other}-")),
                "{folio}: {}",
                printed.1
            );
        }
    }
    let unchanged = |list: &[(String, String, Vec<Uuid>)]| -> Vec<(String, String, Vec<Uuid>)> {
        list.iter()
            .filter(|(f, ..)| !drawn.contains(f))
            .cloned()
            .collect()
    };
    assert_eq!(
        unchanged(&split),
        unchanged(&whole),
        "the other drawings print as before"
    );
    let electrical = (split.iter()).find(|(f, ..)| f == "104").expect("104");
    assert!(electrical.1.starts_with("(201-"), "{electrical:?}");
    let check = s.check(&ew_api::checks::PRE_DELIVERY, ew_api::checks::CheckMode::Release);
    let pages: Vec<Uuid> = drawn.iter().map(|f| page_of(&s, f)).collect();
    let on_texts: Vec<String> = (check.findings.iter())
        .filter(|f| {
            f.page.is_some_and(|p| pages.contains(&p.as_uuid()))
                && (f.rule == "EW-CORE-075" || f.rule == "EW-CORE-076")
        })
        .map(|f| ew_checks::render(f, "en-GB"))
        .collect();
    assert_eq!(on_texts, Vec::<String>::new());
    draw_parts(&mut s, t, &[(1, Some(p201))]).expect("drawn whole");
    assert_eq!(printed_xrefs(&s, t), whole, "drawn whole again");
}

/// Rule 9 and Propose fittings… (doc 11 §2.4 rule 8): the sample's -201K1 drawn in two parts, the cut moving the valves
/// of positions 2 to 4 onto a page of their own and -201K1-Q2's tubes kept through pairs: Propose fittings… offers as
/// many open ends as before, each once and at its port, none at an interruption point, and lists the same ports. The
/// sample's tubes come without the fittings its script accepted, so that every end is open.
#[test]
fn propose_fittings_after_a_cut_offers_each_open_end_once() {
    let (project, mut records, lib) = crate::common::sample_records();
    for r in &mut records {
        if let ew_schema::Record::Connection(c) = r
            && let ew_schema::ConnectionKind::Fluid(f) = &mut c.kind
        {
            f.fitting_a = None;
            f.fitting_b = None;
        }
    }
    let mut s = crate::common::session_of(project, records, lib);
    let t = s.resolve_reference("tag:-201K1").expect("-201K1");
    let before = proposed(&s);
    assert!(!before.0.is_empty(), "{before:?}");
    let p201 = page_of(&s, "201");
    draw_parts(&mut s, t, &[(1, Some(p201)), (2, None)]).expect("the cut");
    let after = proposed(&s);
    assert_eq!(
        (after.0.len(), &after.1),
        (before.0.len(), &before.1),
        "{after:?}"
    );
}

/// The width of the frame of `terminal`'s box on page `folio` beside the width its cells there need.
fn frame_and_cells(s: &Session, terminal: Uuid, folio: &str) -> (i64, i64) {
    let q = s.query();
    let page = page_of(s, folio);
    let part = (ew_derive::terminal_parts(&q, Id::from_uuid(terminal)).into_iter())
        .find(|p| p.page.as_uuid() == page)
        .expect("a part on the page");
    let rep = q.reps().get(part.rep).expect("its box").clone();
    let (frame, held) = ew_derive::box_part_frame(&q, &rep).expect("its frame");
    let width = |outline: &[ew_units::Pt2]| {
        let xs = || outline.iter().map(|p| p.x.0);
        xs().max().unwrap_or(0) - xs().min().unwrap_or(0)
    };
    let drawn = rep.box_.as_ref().expect("a box").outline.clone();
    (width(&drawn), width(&frame.outline(held.len())))
}

/// Rule 5 and the fault of a deleted part: the sample's -201K1 drawn in two parts, the second deleted by its box or
/// with its page. The part on 201 holds all four cells again, and its frame is drawn over all four, where it ended at
/// the cut and left two cells outside it; a valve whose drawing went with the page stands in its cell there.
#[test]
fn a_deleted_part_gives_its_cells_and_its_frame_to_the_part_before() {
    for with_page in [false, true] {
        let mut s = crate::common::sample();
        let t = s.resolve_reference("tag:-201K1").expect("-201K1");
        let p201 = page_of(&s, "201");
        draw_parts(&mut s, t, &[(1, Some(p201)), (3, None)]).expect("two parts");
        let (drawn, _) = frame_and_cells(&s, t, "201");
        let (page, rep) = {
            let q = s.query();
            let part = ew_derive::terminal_parts(&q, Id::from_uuid(t))
                .into_iter()
                .find(|p| p.first_position == Some(3))
                .expect("the second part");
            (part.page, part.rep)
        };
        if with_page {
            run(&mut s, "page.delete", json!({"pages": [page.to_string()]})).expect("the page goes");
        } else {
            let target = json!({"kind": "representation", "id": rep.to_string()});
            run(&mut s, "edit.delete", json!({"targets": [target]})).expect("the box goes");
        }
        assert_eq!(parts(&s, t), [("201".to_owned(), Some(1))]);
        let (frame, cells) = frame_and_cells(&s, t, "201");
        assert_eq!(frame, cells, "with its page: {with_page}");
        assert!(frame > drawn, "the frame grew over the two cells");
        let (valve, _) = valve_at(&s, t, 4);
        if with_page {
            assert_eq!(drawn_on(&s, valve), ["201"]);
        }
    }
}

/// Rules 5 and 9 where they meet: a part goes while two tubes run to its first valve through pairs, one with a typed
/// length. Its box alone: the valves and the tubes stay as they are. With its page: the valves stand in their cells on
/// 201, each tube is its half left there, and the lost length is said once. Undone, the parts and the tubes are back.
#[test]
fn a_deleted_part_is_redrawn_and_its_tubes_say_what_they_lose() {
    for with_page in [false, true] {
        let mut c = Cut::new(2320);
        let length = json!({"lines": [c.lines[0]], "length": 400_000_000});
        run(&mut c.s, "fluid.length.set", length).expect("400 mm");
        c.cut_at(8);
        let (t, [_, p202]) = (c.terminal, c.pages);
        let whole = (tubes(&c.s), parts(&c.s, t));
        let r = if with_page {
            run(&mut c.s, "page.delete", json!({"pages": [p202.to_string()]}))
        } else {
            let part = (ew_derive::terminal_parts(&c.s.query(), Id::from_uuid(t)).into_iter())
                .find(|p| p.page.as_uuid() == p202)
                .expect("the part on 202");
            let target = json!({"kind": "representation", "id": part.rep.to_string()});
            run(&mut c.s, "edit.delete", json!({"targets": [target]}))
        };
        let said = notices(&r.expect("the part goes"));
        let off = said.iter().filter(|n| n.contains("0.4 m, is no longer valid"));
        assert_eq!(off.count(), usize::from(with_page), "{said:?}");
        let (frame, cells) = frame_and_cells(&c.s, t, "201");
        assert_eq!(frame, cells, "with its page: {with_page}");
        let on = if with_page { "201" } else { "202" };
        for p in 8..=12 {
            assert_eq!(drawn_on(&c.s, valve_at(&c.s, t, p).0), [on], "position {p}");
        }
        if with_page {
            assert_eq!(tubes(&c.s), [(None, 0, 1), (None, 0, 1)]);
        } else {
            assert_eq!(tubes(&c.s), whole.0);
        }
        c.s.undo(&ew_api::Origin::Gui).expect("undone");
        assert_eq!((tubes(&c.s), parts(&c.s, t)), whole);
    }
}

/// Rule 13 and the fault of the base, on a terminal drawn in parts: his own 5/3 valve put on position 3 of the first of
/// VT-32's four full parts through the positions table stands in its cell, which widens the part past the drawing
/// area of 201. The table refuses nothing; EW-FL-021 names the part's positions and how many fit, and Continue the
/// drawing begins the next part at the first that does not, on 202, the parts after flowing on: the finding is gone
/// and every position is drawn on a part.
#[test]
fn a_wider_valve_filled_into_a_full_part_is_found_and_its_drawing_continued() {
    let mut s = project(2314);
    let t = place_vt32(&mut s, 32);
    let p201 = fluid_page(&s);
    draw_parts(&mut s, t, &[(1, Some(p201)), (9, None), (17, None), (25, None)]).expect("four parts");
    let (v53, copies) = own_valve_53(&s, t);
    run(
        &mut s,
        "valve.set_positions",
        json!({"terminal": t.to_string(), "copies": copies,
            "rows": [{"position": 3, "holds": {"valve": {"state": "used", "part": v53.to_string()}}}]}),
    )
    .expect("the positions table puts it");
    let (valve3, _) = valve_at(&s, t, 3);
    assert_eq!(drawn_on(&s, valve3), ["201"]);
    let f = found(&s, true);
    assert_eq!(f.len(), 1, "{f:#?}");
    let name = tag(&s, t);
    let en = ew_checks::render(&f[0], "en-GB");
    let fit: usize = en
        .strip_prefix(&format!(
            "positions 1–8 of {name} extend beyond the drawing area of 201. Only "
        ))
        .and_then(|rest| rest.strip_suffix(" fit there."))
        .and_then(|n| n.parse().ok())
        .unwrap_or_else(|| panic!("{en}"));
    assert!(fit < 8, "{en}");
    let fix = f[0].fix.clone().expect("Continue the drawing");
    run(&mut s, &fix.command, fix.params).expect("continued");
    let drawn = parts(&s, t);
    let first_two: Vec<(String, Option<u32>)> = drawn.iter().take(2).cloned().collect();
    assert_eq!(
        first_two,
        [
            ("201".to_owned(), Some(1)),
            ("202".to_owned(), u32::try_from(fit + 1).ok())
        ],
        "{drawn:?}"
    );
    assert!(found(&s, true).is_empty());
    assert_eq!(drawn_on(&s, valve3), ["201"]);
    let view = s.rack_view(t).expect("its view");
    assert!(
        view.cells.iter().all(|c| c.place.is_some()),
        "every position is drawn"
    );
}

/// Where the drawing of `f` stands: the smallest x of its representations.
fn x_of(s: &Session, f: Id<ew_schema::Function>) -> i64 {
    let q = s.query();
    q.idx()
        .reps_of_function(f)
        .filter_map(|r| q.reps().get(r).map(|r| r.pos.x.0))
        .min()
        .expect("drawn")
}

/// Where the valves of positions `positions` of `terminal` stand, in order.
fn valve_xs(s: &Session, terminal: Uuid, positions: std::ops::RangeInclusive<usize>) -> Vec<i64> {
    positions.map(|p| x_of(s, valve_at(s, terminal, p).0)).collect()
}

/// The positions `positions` of `terminal` filled with the starter 5/2 valve for a terminal, in one step.
fn fill_52(s: &mut Session, terminal: Uuid, positions: std::ops::RangeInclusive<u32>) {
    let rows: Vec<(u32, Value)> = positions.map(|p| (p, valve(s))).collect();
    set_positions(s, terminal, &rows).expect("filled");
}

/// A wider valve on a full box, its box past its page's room (doc 11 §3.2): Choose part… on the valve's device and the
/// positions table end alike, as every way a valve gets wider does: neither refuses it for room, each seats it and moves
/// its neighbours to the same places, and EW-FL-021 says the same of the box after each. Before, the two ways ended
/// differently: the positions table seated it and a part chosen on the device drew it over its neighbours.
#[test]
fn a_wider_valve_without_room_ends_alike_by_choose_part_and_by_the_positions_table() {
    let mut s = project(2316);
    let (_, doc) = own_terminal(&s, "VT-32", Some((8, 32)), 8);
    let t = place_part(&mut s, &doc, Some(8), AT, None).expect("placed whole");
    fill_52(&mut s, t, 1..=8);
    let start = s.world().model;
    let before = valve_xs(&s, t, 1..=8);
    let said = |s: &Session| -> Vec<String> {
        (found(s, true).iter())
            .map(|f| ew_checks::render(f, "en-GB"))
            .collect()
    };
    assert_eq!(said(&s), Vec::<String>::new(), "the 5/2 valves fit");
    let (_, device) = valve_at(&s, t, 3);
    crate::valve_slots::choose_part(&mut s, device.as_uuid(), "EW-GEN-VLV-53").expect("not refused for room");
    let chosen = (valve_xs(&s, t, 1..=8), said(&s));
    assert_eq!(chosen.0[..2], before[..2], "positions 1 and 2 stay");
    assert!(
        chosen.0[3..].iter().zip(&before[3..]).all(|(a, b)| a > b),
        "the valves right of position 3 move right: {chosen:?} from {before:?}"
    );
    assert_eq!(chosen.1.len(), 1, "EW-FL-021 names the box: {:?}", chosen.1);
    s.undo(&Origin::Gui).expect("undo");
    assert!(s.world().model.content_eq(&start), "undone");
    let wide = library_part(&s, "EW-GEN-VLV-53");
    let copies = crate::valve_count::valve_copies(&s, t, wide);
    run(
        &mut s,
        "valve.set_positions",
        json!({"terminal": t.to_string(), "copies": copies,
            "rows": [{"position": 3, "holds": {"valve": {"state": "used", "part": wide.to_string()}}}]}),
    )
    .expect("the positions table puts it");
    assert_eq!((valve_xs(&s, t, 1..=8), said(&s)), chosen, "both ways end alike");
}

/// The meeting point of a valve chosen on its device and a terminal drawn in parts (doc 11 §3.2, *A terminal over
/// several pages*, rule 13): the starter 5/3 valve chosen through Choose part… for position 3 of the first of VT-32's
/// four full parts is seated in its cell on 201 and the valves to its right on that part move; the parts on 202 and
/// after stay. EW-FL-021 names the part's positions and how many fit, Continue the drawing begins the next part at the
/// first that does not; the check then finds nothing the start lacked, and two Undos give the start back.
#[test]
fn a_wider_valve_chosen_on_a_full_part_is_found_and_its_drawing_continued() {
    let mut s = project(2317);
    let t = place_vt32(&mut s, 32);
    let p201 = fluid_page(&s);
    draw_parts(&mut s, t, &[(1, Some(p201)), (9, None), (17, None), (25, None)]).expect("four parts");
    fill_52(&mut s, t, 1..=16);
    let start = s.world().model;
    let was = crate::valve_slots::delivery_findings(&s);
    let before = valve_xs(&s, t, 1..=16);
    let (valve3, device) = valve_at(&s, t, 3);
    crate::valve_slots::choose_part(&mut s, device.as_uuid(), "EW-GEN-VLV-53").expect("not refused for room");
    assert_eq!(drawn_on(&s, valve3), ["201"]);
    let after = valve_xs(&s, t, 1..=16);
    assert_eq!(after[..2], before[..2], "positions 1 and 2 stay");
    assert!(
        after[3..8].iter().zip(&before[3..8]).all(|(a, b)| a > b),
        "positions 4 to 8 move right: {after:?} from {before:?}"
    );
    assert_eq!(after[8..], before[8..], "the parts on 202 and after stay");
    let f = found(&s, true);
    assert_eq!(f.len(), 1, "{f:#?}");
    let name = tag(&s, t);
    let en = ew_checks::render(&f[0], "en-GB");
    let fit: usize = en
        .strip_prefix(&format!(
            "positions 1–8 of {name} extend beyond the drawing area of 201. Only "
        ))
        .and_then(|rest| rest.strip_suffix(" fit there."))
        .and_then(|n| n.parse().ok())
        .unwrap_or_else(|| panic!("{en}"));
    assert!(fit < 8, "{en}");
    let fix = f[0].fix.clone().expect("Continue the drawing");
    run(&mut s, &fix.command, fix.params).expect("continued");
    let drawn = parts(&s, t);
    assert_eq!(
        drawn.get(1),
        Some(&("202".to_owned(), u32::try_from(fit + 1).ok())),
        "{drawn:?}"
    );
    assert_eq!(drawn_on(&s, valve3), ["201"]);
    let new: Vec<String> = (crate::valve_slots::delivery_findings(&s).into_iter())
        .filter(|f| !was.contains(f))
        .collect();
    assert_eq!(new, Vec::<String>::new(), "the check finds nothing new");
    s.undo(&Origin::Gui).expect("undo Continue the drawing");
    s.undo(&Origin::Gui).expect("undo the 5/3 valve");
    let now = s.world().model;
    assert!(
        now.content_eq(&start),
        "two Undos give the start back: {:?}",
        now.content_diff(&start)
    );
}

/// A wider valve chosen through Choose part… on a part that has room (doc 11 §3.2, *A terminal over several pages*,
/// rule 5): position 2 of VT-32 drawn in three parts, 1–4 on 201, is seated in its widened cell, the valves of 3 and 4
/// on that part move, and the valves of the parts on 202 and 203 stay; EW-FL-021 finds nothing.
#[test]
fn a_wider_valve_chosen_on_a_part_with_room_moves_that_parts_neighbours_alone() {
    let mut s = project(2318);
    let t = three_parts(&mut s);
    fill_52(&mut s, t, 1..=16);
    let was = crate::valve_slots::delivery_findings(&s);
    let before = valve_xs(&s, t, 1..=16);
    let (_, device) = valve_at(&s, t, 2);
    crate::valve_slots::choose_part(&mut s, device.as_uuid(), "EW-GEN-VLV-53").expect("the 5/3 valve");
    let after = valve_xs(&s, t, 1..=16);
    assert_eq!(after[0], before[0], "position 1 stays");
    assert!(
        after[2..4].iter().zip(&before[2..4]).all(|(a, b)| a > b),
        "positions 3 and 4 move right: {after:?} from {before:?}"
    );
    assert_eq!(after[4..], before[4..], "the parts on 202 and 203 stay");
    assert!(found(&s, true).is_empty(), "the part has room");
    let new: Vec<String> = (crate::valve_slots::delivery_findings(&s).into_iter())
        .filter(|f| !was.contains(f))
        .collect();
    assert_eq!(new, Vec::<String>::new(), "the check finds nothing new");
}
