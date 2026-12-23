// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The place the program keeps for a symbol's text (`Representation.kept_texts`, doc 06a §5.5): the labels layer
//! prints the text there, at the very tick it was kept at, on the native grid, on the QElectroTech grid and for a
//! symbol off the grid, and wherever the symbol is moved to.

use std::sync::Arc;

use ew_dl::Layer;
use ew_ids::{Id, Uuid};
use ew_scene::page::{LayerList, PageView, RepView, SlotValue, page_display_list};
use ew_scene::ticks::Ticks;
use ew_schema::{KeptText, KeyedList, LibCopy, LibDocument, SymbolDef};
use ew_text::{builtin, bundled};
use ew_units::{Grid, Nm, Pt2};
use serde_json::json;

use crate::common::blank_page;

const PAGE: u128 = 0x100;

fn uuid(n: u128) -> String {
    Uuid::from_u128(n).hyphenated().to_string()
}

/// A symbol of the test's own: a tag left of a body two steps wide, a rating under it.
fn symbol(grid: Grid, step: i64) -> (Id<SymbolDef>, Arc<SymbolDef>) {
    let slot = |kind: &str, y: i64| json!({"kind": kind, "pos": [-step * 3 / 2, y], "align": "top_right"});
    let text = json!({
        "$k": "symbol", "id": uuid(0x500), "library_id": uuid(0x501), "item_id": uuid(0x502), "version": "0.1.0",
        "sha256": format!("sha256:{}", "0".repeat(64)), "meta": {"key": "test.coil", "licence": "CC0-1.0"},
        "name": {"en": "Test coil"}, "fndef": {"library": uuid(0x501), "item": uuid(0x503), "version_req": "^0.1"},
        "grid": grid,
        "graphics": [{"rect": {"rect": [[-step, 0], [step, 2 * step]], "stroke": {"pen": {"width": 250_000}}}}],
        "cps": [
            {"idx": 0, "fn_cp": 0, "pos": [0, 0], "dir": "up"},
            {"idx": 1, "fn_cp": 1, "pos": [0, 2 * step], "dir": "down"},
        ],
        "text_slots": [slot("tag", 0), slot("function_text", step)],
    });
    match LibDocument::from_json(&text.to_string()).expect("the symbol") {
        LibDocument::Symbol(LibCopy { id, item, .. }) => (id, Arc::new(item)),
        _ => panic!("not a symbol"),
    }
}

fn page(grid: Grid, pos: Pt2, kept: Vec<KeptText>) -> PageView {
    let step = grid.at(1).expect("a step").0;
    let (id, def) = symbol(grid, step);
    let mut rep: ew_schema::Representation = serde_json::from_value(json!({
        "id": uuid(1), "functions": [uuid(2)], "page": uuid(PAGE),
        "symbol": id.as_uuid().hyphenated().to_string(), "pos": [pos.x.0, pos.y.0],
    }))
    .expect("the representation");
    rep.kept_texts = KeyedList::from_vec(kept).expect("one place a slot");
    let value = |slot: u16, text: &str| SlotValue {
        fit: Default::default(),
        slot,
        text: text.into(),
        link: None,
        item_links: Vec::new(),
        before_name: false,
    };
    PageView {
        grid,
        reps: vec![RepView {
            rep: Arc::new(rep),
            terminal: false,
            slots: vec![value(0, "-K12"), value(1, "Clamp")],
            symbol: Some(def),
            terminals: Vec::new(),
            pins: Vec::new(),
        }],
        ..blank_page(PAGE)
    }
}

fn labels(v: &PageView) -> LayerList {
    page_display_list(v, Layer::Labels, bundled(), builtin())
}

#[test]
fn a_kept_text_prints_at_the_tick_it_was_kept_at() {
    let native = Grid::MM4;
    let qet = Grid::new(7_937_500, 3).expect("the QElectroTech grid");
    for grid in [native, qet] {
        let ticks = Ticks::of(grid);
        let on = |x: i64, y: i64| Pt2::new(grid.at(x).expect("x"), grid.at(y).expect("y"));
        let off = Pt2::new(Nm(on(20, 20).x.0 + 777_777), Nm(on(20, 20).y.0 + 1_234_567));
        for pos in [on(20, 20), off] {
            let free = labels(&page(grid, pos, Vec::new()));
            assert!(
                free.slot_texts.iter().all(|t| !t.kept),
                "nothing stored, nothing kept"
            );
            let draft = free.draft.expect("the page as the layout reads it");
            // Both texts five ticks left and seven down of where they stand.
            let origin = draft.parts[0].at;
            let to = |r: ew_drafting::Rect| r.moved(ew_drafting::Pt::new(-5 - origin.x, 7 - origin.y));
            let boxes: Vec<_> = (ew_drafting::settle_labels(&draft).iter())
                .map(|s| (s.id, to(s.rect)))
                .collect();
            let kept: Vec<KeptText> = boxes
                .iter()
                .map(|(id, r)| KeptText {
                    slot: u16::try_from(id.n).expect("a slot"),
                    rect: ticks.keep(*r, pos).expect("in reach").into(),
                    extra: Default::default(),
                })
                .collect();
            // As it is, and with the symbol moved along the grid.
            for step in [(0, 0), (7, -3), (31, 12)] {
                let d = on(step.0, step.1);
                let there = Pt2::new(Nm(pos.x.0 + d.x.0), Nm(pos.y.0 + d.y.0));
                let list = labels(&page(grid, there, kept.clone()));
                let draft = list.draft.expect("the page");
                let read: Vec<_> = draft
                    .labels
                    .iter()
                    .map(|l| (l.id, l.kept.expect("kept")))
                    .collect();
                assert_eq!(read, boxes, "{grid:?} {there:?}");
                let at = draft.parts[0].at;
                for (text, (_, r)) in list.slot_texts.iter().zip(&boxes) {
                    assert!(text.kept);
                    // The print moves by whole ticks, so the text's box lies in the tick box.
                    assert_eq!(ticks.outward(text.rect), r.moved(at), "{grid:?} {there:?}");
                }
            }
        }
    }
}

/// A box stored out of reach, or whose sums overflow, keeps nothing: the program places the text.
#[test]
fn a_kept_box_beyond_the_layout_is_no_place() {
    let far = |v: i64| ew_schema::Bounds::new(Pt2::new(Nm(v), Nm(v)), Pt2::new(Nm(v), Nm(v))).expect("a box");
    for v in [i64::MIN, i64::MAX, 4_000_000_000_000_000] {
        let kept = vec![KeptText {
            slot: 0,
            rect: far(v),
            extra: Default::default(),
        }];
        let pos = Pt2::new(Nm(80_000_000), Nm(80_000_000));
        let there = labels(&page(Grid::MM4, pos, kept));
        let alone = labels(&page(Grid::MM4, pos, Vec::new()));
        assert_eq!(there.list.items, alone.list.items);
    }
}
