// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A field that prints more lines than its symbol's author gave it room for (doc 11 §8.4 rule 3, doc 06a §5.3): the
//! value under a function text and a second line a person types stand clear of the symbol's own tag, on the sample's
//! page and on symbols a person drew himself; what cannot is a finding.

use ew_api::Session;
use ew_api::checks::{CheckMode, DRAFTING};
use ew_ids::{Id, Uuid};
use ew_schema::{Align, LibDocument, Record, Representation, SlotKind};
use ew_units::{Nm, Pt2, Rect};
use serde_json::json;

use crate::common::{run_cmd as run, sample, sample_records, session_of};

/// The cylinders of page 201, as the sample draws them.
const CYLINDERS: [&str; 2] = ["-201M1", "-201M2"];

fn device(s: &Session, tag: &str) -> Uuid {
    s.resolve_reference(&format!("tag:{tag}")).expect(tag)
}

fn write(s: &mut Session, tag: &str, text: &str) {
    let device = device(s, tag).to_string();
    let params = json!({"kind": "device", "targets": [device], "path": "function_text", "value": text});
    run(s, "fields.set", params);
}

/// The symbol of `tag` on page 201, and the slot of `kind` in it.
fn slot(s: &Session, tag: &str, kind: &SlotKind) -> (Id<Representation>, u16) {
    let q = s.query();
    let device = Id::from_uuid(device(s, tag));
    let page = Id::from_uuid(s.resolve_reference("folio:201").expect("201"));
    let rep = (q.idx().reps_by_page(page))
        .find(|r| {
            (q.reps().get(*r).into_iter().flat_map(|r| r.functions.iter()))
                .any(|f| q.functions().get(*f).and_then(|f| f.device) == Some(device))
        })
        .expect("drawn on 201");
    let symbol = q
        .symbols()
        .get(q.reps().get(rep).expect("a rep").symbol)
        .expect("its symbol");
    let at = (symbol.item.text_slots.iter())
        .position(|t| t.kind == *kind)
        .expect("the field");
    (rep, u16::try_from(at).expect("a slot"))
}

/// Where the page prints the text of `kind` of `tag`.
fn printed(s: &Session, tag: &str, kind: &SlotKind) -> ew_scene::page::SlotTextBox {
    let (rep, slot) = slot(s, tag, kind);
    (s.page_slot_texts("201").into_iter())
        .find(|t| t.rep == rep.as_uuid() && t.slot == slot)
        .unwrap_or_else(|| panic!("{tag} prints it"))
}

/// Whether two texts can both be read: their boxes share a line gap at most.
fn clear(a: Rect, b: Rect) -> bool {
    let shared = |a0: Nm, a1: Nm, b0: Nm, b1: Nm| a1.0.min(b1.0) - a0.0.max(b0.0);
    let (w, h) = (
        shared(a.min().x, a.max().x, b.min().x, b.max().x),
        shared(a.min().y, a.max().y, b.min().y, b.max().y),
    );
    let line = |r: Rect| r.max().y.0 - r.min().y.0;
    w <= 0 || h <= line(a).min(line(b)) / 4
}

/// The messages of EW-CORE-075 "Text on a text" that name `tag`.
fn on_a_text(s: &Session, tag: &str) -> Vec<String> {
    (s.check(&DRAFTING, CheckMode::Online).findings.iter())
        .filter(|f| f.rule == "EW-CORE-075")
        .map(|f| f.message().clone())
        .filter(|m| m.contains(tag))
        .collect()
}

/// The field and the tag of `tag` are clear of each other.
fn assert_clear(s: &Session, tag: &str, case: &str) {
    let text = printed(s, tag, &SlotKind::FunctionText).rect;
    let own = printed(s, tag, &SlotKind::Tag).rect;
    assert!(clear(text, own), "{case}, {tag}: {text:?} on its tag {own:?}");
}

/// The value line of page 201, and a second line typed, leave the tags of their symbols free.
#[test]
fn the_value_lines_of_the_sample_s_page_stand_clear_of_the_tags() {
    let mut s = sample();
    for tag in ["-201M1", "-201M2", "-201X1"] {
        assert_clear(&s, tag, "as drawn");
        assert_eq!(on_a_text(&s, tag), [""; 0], "{tag}");
    }
    for text in ["", "Clamp", "Clamp\nof the table"] {
        for tag in CYLINDERS {
            write(&mut s, tag, text);
            assert_clear(&s, tag, text);
            assert_eq!(on_a_text(&s, tag), [""; 0], "{text:?}, {tag}");
        }
    }
}

/// The same on a symbol a person drew himself, whichever side of its tag it has the field on, however it is anchored,
/// and with the places of its texts its own symbol's or a person's.
#[test]
fn the_value_line_of_a_symbol_of_one_s_own_stands_clear_of_its_tag() {
    // One line apart, the field under or over the tag.
    let (near, far) = (Nm(4_630_208), Nm(4_630_208 + 3_307_292));
    for (tag_y, text_y) in [(near, far), (far, near)] {
        for align in [Align::TopLeft, Align::MiddleLeft, Align::BottomLeft] {
            for moved in [false, true] {
                let (project, mut records, mut lib) = sample_records();
                let mut own = Vec::new();
                for doc in &mut lib {
                    let LibDocument::Symbol(c) = doc else { continue };
                    if !(c.item.meta.key.as_ref())
                        .is_some_and(|k| k.as_str().contains("cylinder-double-acting"))
                    {
                        continue;
                    }
                    own.push(c.id);
                    for t in &mut c.item.text_slots {
                        match t.kind {
                            SlotKind::Tag => (t.pos.y, t.align) = (tag_y, align.clone()),
                            SlotKind::FunctionText => (t.pos.y, t.align) = (text_y, align.clone()),
                            _ => {}
                        }
                    }
                }
                for r in &mut records {
                    if let Record::Representation(r) = r
                        && own.contains(&r.symbol)
                    {
                        // Upright, as its author drew it: turned, the page places its texts anew.
                        r.orient = ew_units::Orient2::R0;
                        r.text_slots = Default::default();
                        r.kept_texts = Default::default();
                    }
                }
                let mut s = session_of(project, records, lib);
                let case = format!("tag at {tag_y:?}, field at {text_y:?}, {align:?}, moved: {moved}");
                for tag in CYLINDERS {
                    if moved {
                        // The field set by hand where it stands in the symbol.
                        write(&mut s, tag, "");
                        let (rep, slot) = slot(&s, tag, &SlotKind::FunctionText);
                        let pos = json!([6_614_583, text_y.0]);
                        run(
                            &mut s,
                            "rep.text_set",
                            json!({"rep": rep.to_string(), "slot": slot, "pos": pos}),
                        );
                    }
                    for text in ["", "Clamp"] {
                        write(&mut s, tag, text);
                        assert_clear(&s, tag, &format!("{case}, {text:?}"));
                    }
                }
            }
        }
    }
}

/// A field dragged away lands where its box was, the lines that grew included.
#[test]
fn a_field_with_a_value_dropped_somewhere_prints_there() {
    let mut s = sample();
    let before = printed(&s, "-201M1", &SlotKind::FunctionText);
    let by = Pt2::new(Nm(0), Nm(-10_583_333));
    let at = before.drop_at + by - before.frame.origin;
    let local = before.frame.orient.inverse().apply(at);
    let (rep, slot) = slot(&s, "-201M1", &SlotKind::FunctionText);
    let pos = json!([local.x.0, local.y.0]);
    run(
        &mut s,
        "rep.text_set",
        json!({"rep": rep.to_string(), "slot": slot, "pos": pos}),
    );
    let after = printed(&s, "-201M1", &SlotKind::FunctionText).rect;
    let want = Rect::from_points(before.rect.min() + by, before.rect.max() + by);
    let off = |a: Pt2, b: Pt2| (a.x.0 - b.x.0).abs().max((a.y.0 - b.y.0).abs());
    assert!(
        off(after.min(), want.min()) < 100_000 && off(after.max(), want.max()) < 100_000,
        "{after:?} for {want:?}"
    );
}

/// A field a person set on the tag itself: the value cannot stand clear of it, and the check says so.
#[test]
fn a_value_set_on_its_tag_is_a_finding() {
    let mut s = sample();
    let (rep, field) = slot(&s, "-201M1", &SlotKind::FunctionText);
    let (_, own) = slot(&s, "-201M1", &SlotKind::Tag);
    let pos = {
        let q = s.query();
        let symbol = q
            .symbols()
            .get(q.reps().get(rep).expect("a rep").symbol)
            .expect("its symbol");
        symbol.item.text_slots[usize::from(own)].pos
    };
    for at in [field, own] {
        let pos = json!([pos.x.0, pos.y.0]);
        run(
            &mut s,
            "rep.text_set",
            json!({"rep": rep.to_string(), "slot": at, "pos": pos}),
        );
    }
    assert!(!on_a_text(&s, "-201M1").is_empty());
}
