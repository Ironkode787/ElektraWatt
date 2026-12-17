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
fn draw_parts(s: &mut Session, terminal: Uuid, parts: &[(u32, Option<Uuid>)]) -> Result<ew_api::Receipt, String> {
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
            let folio = q.pages().get(p.page).map(|p| ew_derive::folio_label(p)).unwrap_or_default();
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
    let r = draw_parts(&mut s, t, &[(1, Some(p201)), (9, None), (17, None), (25, None)])
        .expect("drawn in parts");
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
    for line in ["positions 1–8 on 201", "positions 9–16 on a new page 202", "positions 25–32 on a new page 204"] {
        assert!(said.iter().any(|n| n == line), "{line}: {said:?}");
    }
    let title = |s: &Session, folio: &str| {
        let q = s.query();
        let page = q.pages().iter().find(|(_, p)| ew_derive::folio_label(p) == folio).map(|(_, p)| p.title.clone());
        page.expect("the page")
    };
    assert_eq!(title(&s, "203"), title(&s, "201"), "titled as the page before");
    s.undo(&Origin::Gui).expect("undo");
    assert_eq!(parts(&s, t), [("201".to_owned(), Some(1))]);
    assert_eq!(folios(&s), ["1", "201"], "one undo takes the pages back");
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
    for bad in [vec![(2, Some(p201))], vec![(1, Some(p201)), (1, None)], vec![(1, Some(p201)), (40, None)]] {
        let e = draw_parts(&mut s, t, &bad).expect_err("not rising");
        assert!(
            e.contains(&format!(
                "the parts of {name} begin at position 1, each after the one before, within its 16 positions"
            )),
            "{e}"
        );
    }
    run(&mut s, "page.create", json!({"kind": "multi_line", "number": 105})).expect("page 105");
    let p105 = page_of(&s, "105");
    let e = draw_parts(&mut s, t, &[(1, Some(p201)), (9, Some(p105))]).expect_err("not fluid");
    assert!(e.contains("page 105 is no fluid page"), "{e}");
    let e = draw_parts(&mut s, t, &[(1, Some(p201)), (9, Some(p201))]).expect_err("one page");
    assert!(e.contains(&format!("two parts of {name} would stand on 201")), "{e}");
    let e = draw_parts(&mut s, t, &[(1, Some(p201)), (16, None)]).expect_err("1 to 15 do not fit");
    assert!(
        e.contains(&format!("positions 1–15 of {name} do not fit on 201 where the part stands: 8 do")),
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

/// Rule 9 and the fault of a cut: position 8's valve moved to 202 by a cut moved by one stands in its cell there, its
/// two tubes to the cylinder on 201 kept through pairs of interruption points; each tube is still one, its typed
/// length summed unchanged and each fitting counted once, the new line numbered on 202 and the line said; moved back,
/// each pair goes and the line ends at the valve's port again.
#[test]
fn a_cut_moved_by_one_keeps_the_valves_tubes_through_pairs() {
    let mut s = project(2303);
    run(&mut s, "project.settings.set", json!({"member": "fluid", "value": {"line_tags": "page_counter"}}))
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
    // A cylinder on 201 with two tubes from position 8's valve, typed lengths and a fitting at each end of one.
    let key = "ew.iso.cylinder-double-acting@qet10";
    let copies = s.starter_embed(key).map_or_else(Vec::new, |c| c.copies);
    let symbol = s.starter_symbol_copy(key).expect("the cylinder");
    let r = run(
        &mut s,
        "device.place",
        json!({"page": p201.to_string(), "symbol": symbol.to_string(), "pos": [24 * STEP, 30 * STEP],
            "target": {"new_device": {"letter": "M"}}, "copies": copies}),
    )
    .expect("the cylinder");
    let cylinder = r
        .created
        .iter()
        .find(|k| k.0 == ew_schema::Kind::Function)
        .map(|k| k.1)
        .expect("its function");
    let mut lines = Vec::new();
    for (port, end) in [("2", 0u16), ("4", 1u16)] {
        let idx = cp(&s, valve8, port);
        let r = run(
            &mut s,
            "connection.draw",
            json!({"a": {"cp": {"function": valve8.to_string(), "idx": idx}},
                "b": {"cp": {"function": cylinder.to_string(), "idx": end}}, "page": p201.to_string(),
                "kind": {"fluid": {}}}),
        )
        .expect("a tube");
        lines.push(r.outcome.primary.expect("the line").1.to_string());
    }
    run(&mut s, "fluid.length.set", json!({"lines": [lines[0]], "length": 400_000_000})).expect("400 mm");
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

    let r = draw_parts(&mut s, t, &[(1, Some(p201)), (8, Some(p202))]).expect("the cut moved by one");
    assert_eq!(drawn_on(&s, valve8), ["202"]);
    assert_eq!(
        tubes(&s),
        [(None, 0, 2), (Some(400_000_000), 2, 2)],
        "each tube one through its pair, its length and fittings once"
    );
    let said = notices(&r);
    let name = tag(&s, device8.as_uuid());
    assert!(said.contains(&format!("position 8: {name} moves to 202")), "{said:?}");
    let kept: Vec<&String> = said.iter().filter(|n| n.contains("continues through the pair")).collect();
    assert_eq!(kept.len(), 2, "{said:?}");
    assert!(kept.iter().all(|n| n.contains("is listed as 202.")), "{kept:?}");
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
    assert_eq!(tubes(&s), [(None, 0, 1), (Some(400_000_000), 2, 1)], "each tube one line again");
    assert_eq!(
        notices(&r).iter().filter(|n| n.contains("is drawn whole on 201 again")).count(),
        2,
        "{:?}",
        notices(&r)
    );
}

/// Rule 11: a count raised past the last part's room flows on onto the new page given, the parts before keeping
/// their beginnings; lowered again, the part that then holds no position goes with its page.
#[test]
fn a_raised_count_flows_onto_a_new_page_and_a_lowered_one_takes_it_back() {
    let mut s = project(2304);
    let (_, doc) = own_terminal(&s, "VT-32", Some((8, 32)), 8);
    let t = place_part(&mut s, &doc, Some(8), AT, None).expect("placed whole");
    assert_eq!(parts(&s, t), [("201".to_owned(), None)]);
    let e = run(&mut s, "valve_terminal.set_count", json!({"terminal": t.to_string(), "count": 12}))
        .expect_err("a script without new pages");
    assert!(e.contains("do not fit on 201 where its box stands"), "{e}");
    let r = run(
        &mut s,
        "valve_terminal.set_count",
        json!({"terminal": t.to_string(), "count": 12, "new_pages": [{}]}),
    )
    .expect("raised onto a new page");
    assert_eq!(parts(&s, t), [("201".to_owned(), Some(1)), ("202".to_owned(), Some(9))]);
    assert!(notices(&r).iter().any(|n| n == "positions 9–12 on a new page 202"), "{:?}", notices(&r));
    let r = run(&mut s, "valve_terminal.set_count", json!({"terminal": t.to_string(), "count": 8}))
        .expect("lowered");
    assert_eq!(parts(&s, t), [("201".to_owned(), None)]);
    assert_eq!(folios(&s), ["1", "201"], "the emptied page goes");
    assert!(
        notices(&r).iter().any(|n| n == "page 202 holds nothing after the move and goes with it"),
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
