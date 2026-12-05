// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Devices of one rail given another part in one step (doc 07 §5.11, doc 12 §3.5): Replace in this project changes
//! every device of a part at once, so two devices of a rail with an item between them whose part does not change is
//! the plain case. The sample's -102F1 and -102Q1, the strip -X1021 between them, given a wider breaker of one's own
//! in one `fields.set`: each wider part pushes what stands after it and nothing overlaps; so with a third device;
//! with the strip locked the push stops at it and -102Q1, after it, keeps its place; a narrower part moves nothing;
//! undo takes the step back whole and redo brings it again.

use ew_api::Session;
use ew_derive::layout::{RailItem, min_gap};
use ew_ids::Id;
use ew_schema::{Device, Placement};
use serde_json::json;

use crate::common;

/// The items of -102F1's rail in rail order, each with its device's tag.
fn rail(s: &Session) -> Vec<(String, RailItem)> {
    let q = s.query();
    let f1: Id<Device> = Id::from_uuid(s.resolve_reference("tag:-102F1").expect("-102F1"));
    let c = (q.table::<Placement>().iter())
        .find_map(|(_, p)| match p.carrier {
            ew_schema::CarrierRef::Carrier(c) if p.device == f1 => Some(c),
            _ => None,
        })
        .expect("-102F1 on a rail");
    let mut items: Vec<(String, RailItem)> = (ew_derive::layout::rail_items(&q, c).into_iter())
        .filter_map(|i| {
            let p = q.table::<Placement>().get(i.placement?)?;
            Some((ew_derive::short_tag(&q, p.device), i))
        })
        .collect();
    items.sort_by_key(|(_, i)| (i.s0, i.s1, i.placement));
    items
}

/// The pairs of neighbours on the rail that stand closer than their minimum gap (an overlap).
fn overlaps(items: &[(String, RailItem)]) -> Vec<(String, String)> {
    (items.windows(2))
        .filter(|w| w[1].1.s0 < w[0].1.s1 + min_gap(&w[0].1, &w[1].1))
        .map(|w| (w[0].0.clone(), w[1].0.clone()))
        .collect()
}

/// A breaker of one's own made from the sample's 1-pole breaker, `width` nm wide: its copy ID and document.
fn breaker(s: &Session, width: i64) -> (String, serde_json::Value) {
    let (copy, mut doc) = common::own_breaker(s, "16");
    doc["mech"]["width"] = json!(width);
    let parsed = ew_schema::LibDocument::from_value(doc.clone()).expect("a part document");
    doc["sha256"] = json!(ew_schema::Sha256(ew_format::library_copy_hash(&parsed).unwrap()).to_string());
    (copy, doc)
}

/// The devices tagged `tags` given the breaker of `width` nm in one step.
fn give(s: &mut Session, tags: &[&str], width: i64) {
    let (copy, doc) = breaker(s, width);
    let targets: Vec<String> = (tags.iter())
        .map(|t| s.resolve_reference(&format!("tag:{t}")).expect(t).to_string())
        .collect();
    common::run_cmd(
        s,
        "fields.set",
        json!({"kind": "device", "targets": targets, "path": "parts",
            "value": [{"part": {"copy": copy}, "qty": "1"}], "copies": [doc]}),
    );
}

/// Where the item of `tag` starts.
fn start(items: &[(String, RailItem)], tag: &str) -> i128 {
    items
        .iter()
        .find(|(t, _)| t == tag)
        .map(|(_, i)| i.s0)
        .unwrap_or_else(|| panic!("{tag} on the rail"))
}

/// The device after -102Q1 on the rail that mounts as a breaker does.
fn third(s: &Session) -> String {
    let q = s.query();
    let mount = |tag: &str| {
        let d: Id<Device> = Id::from_uuid(s.resolve_reference(&format!("tag:{tag}")).ok()?);
        ew_derive::main_part(&q, d).and_then(|p| p.item.mech.as_ref().and_then(|m| m.mount_kind.clone()))
    };
    let items = rail(s);
    let q1 = start(&items, "-102Q1");
    (items.iter())
        .filter(|(_, i)| i.s0 > q1)
        .map(|(t, _)| t.clone())
        .find(|t| mount(t).is_some() && mount(t) == mount("-102F1"))
        .expect("a breaker after -102Q1")
}

const WIDE: i64 = 60_000_000;

#[test]
fn two_devices_with_an_item_between_given_a_wider_part_overlap_nothing() {
    let mut s = common::sample();
    let before = rail(&s);
    assert!(
        start(&before, "-102F1") < start(&before, "-X1021")
            && start(&before, "-X1021") < start(&before, "-102Q1"),
        "the strip stands between: {before:?}"
    );
    give(&mut s, &["-102F1", "-102Q1"], WIDE);
    let after = rail(&s);
    assert_eq!(overlaps(&after), Vec::<(String, String)>::new(), "{after:?}");
    assert!(
        start(&after, "-102Q1") > start(&before, "-102Q1"),
        "-102Q1 is pushed: {after:?}"
    );
    s.undo(&ew_api::Origin::Gui).expect("undo");
    assert_eq!(rail(&s), before, "undo takes the step back whole");
    s.redo(&ew_api::Origin::Gui).expect("redo");
    assert_eq!(rail(&s), after, "redo brings it again");
}

#[test]
fn three_devices_given_a_wider_part_overlap_nothing() {
    let mut s = common::sample();
    let third = third(&s);
    give(&mut s, &["-102F1", "-102Q1", &third], WIDE);
    let after = rail(&s);
    assert_eq!(overlaps(&after), Vec::<(String, String)>::new(), "{after:?}");
}

#[test]
fn a_device_after_a_locked_item_keeps_its_place() {
    let mut s = common::sample();
    let strip = (rail(&s).into_iter())
        .find(|(t, _)| t == "-X1021")
        .and_then(|(_, i)| i.placement)
        .expect("the strip's placement");
    common::run_cmd(
        &mut s,
        "layout.lock",
        json!({"placement": strip.as_uuid().to_string(), "locked": true}),
    );
    let before = rail(&s);
    give(&mut s, &["-102F1", "-102Q1"], WIDE);
    let after = rail(&s);
    assert_eq!(
        start(&after, "-X1021"),
        start(&before, "-X1021"),
        "the locked strip stays"
    );
    assert_eq!(
        start(&after, "-102Q1"),
        start(&before, "-102Q1"),
        "nothing pushes -102Q1 past the locked strip"
    );
    let said: Vec<(String, String)> = vec![("-102F1".into(), "-X1021".into())];
    assert!(
        overlaps(&after).iter().all(|o| said.contains(o)),
        "only the overlap with the locked strip, which the notice names: {after:?}"
    );
}

#[test]
fn a_narrower_part_moves_nothing_else() {
    let mut s = common::sample();
    let before = rail(&s);
    give(&mut s, &["-102F1", "-102Q1"], 9_000_000);
    let after = rail(&s);
    for (tag, item) in &before {
        assert_eq!(start(&after, tag), item.s0, "{tag} keeps its place");
    }
}
