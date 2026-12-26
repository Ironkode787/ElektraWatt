// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A part that grows on its rail, audited as the module above says: an added part placed by itself made wider, a
//! device pushed with its added part, a device that keeps its clip point, and a part that grows into an overlap or
//! past its rail's end.

use super::*;

/// A part a device uses as an added part, placed by itself on a rail, made three times as wide (18 to 54 mm) by
/// Update library and by Save: the items after it on its rail are pushed, and both say so and ask first. Its main
/// part keeps its size, which alone was read.
#[test]
fn an_added_part_made_wider_says_what_moves_on_its_rail() {
    let mut audits = Vec::new();
    {
        let (mut s, number) = sample_with_an_added_part_on_a_rail();
        let doc = next_version(&s, number, |d| d["mech"]["width"] = json!(54_000_000));
        let plan = s.update_from_documents(&[doc], &[]).expect("a plan");
        assert!(plan.moves && plan.asks_first(), "{:?}", plan.cabinet);
        audits.push(audit_part_change(
            &mut s,
            "Update library",
            "an added part wider, its rail's items pushed",
            &part_change!(plan, Some(plan.derived.clone())),
        ));
    }
    {
        let (mut s, number) = sample_with_an_added_part_on_a_rail();
        let mut sheet = s.part_draft(held(&s, number)).expect("the sheet");
        s.set_draft_field(&mut sheet, "mech.width", "54")
            .expect("a width");
        let plan = s.part_edit_plan(&sheet).expect("a plan");
        assert!(plan.moves && plan.asks_first(), "{:?}", plan.cabinet);
        audits.push(audit_part_change(
            &mut s,
            "Save of a part",
            "an added part wider, its rail's items pushed",
            &part_change!(plan, None),
        ));
    }
    verdict(audits);
}

/// A part placed by itself that grows longer than its rail is named as itself, never as its device, whose own breaker
/// keeps its size: Save's question says "-102F1's OWN-ADDED is 582 mm wider" and that it stands past the rail's end.
/// Before, both lines named -102F1.
#[test]
fn an_added_part_past_its_rails_end_is_named_as_itself() {
    let (s, number) = sample_with_an_added_part_on_a_rail();
    let mut sheet = s.part_draft(held(&s, number)).expect("the sheet");
    s.set_draft_field(&mut sheet, "mech.width", "600")
        .expect("a width");
    let plan = s.part_edit_plan(&sheet).expect("a plan");
    let rail: Vec<String> = plan.rail.iter().map(|t| t.english()).collect();
    let block = format!("-102F1's {number}");
    assert!(
        rail.iter()
            .any(|l| l.starts_with(&format!("{block} is 582 mm wider"))),
        "{rail:#?}"
    );
    assert!(
        (rail.iter()).any(|l| l.starts_with(&format!("{block} extends past the end of"))),
        "{rail:#?}"
    );
    assert!(!rail.iter().any(|l| l.starts_with("-102F1 is ")), "{rail:#?}");
}

/// The test rail's three strips ([`common::strips_on_a_test_rail`]) with -102F1 after them, at 170 mm (its footprint
/// 161 to 179 mm), and a part added to it (a copy of its breaker) placed by itself beside it, at 190 mm; then the
/// terminals made wider by Update library (10 mm): the strips grow and push both of -102F1's placements, and the
/// sentence of what moves names -102F1 once. It named it once for each placement.
#[test]
fn a_device_pushed_with_its_added_part_is_named_once() {
    let (mut s, rail) = common::strips_on_a_test_rail();
    let (own, doc) = own_part(&s, "EW-GEN-MCB-1", "OWN-ADDED", |_| {});
    embed(&mut s, vec![doc]);
    let f1 = device(&s, "-102F1");
    let placement = common::placement_of(&s, "-102F1");
    common::run_cmd(
        &mut s,
        "layout.move",
        json!({"placement": placement, "carrier": {"carrier": rail}, "pose": common::rail_at(1700)}),
    );
    let mut uses = serde_json::to_value(&s.query().devices().get(Id::from_uuid(f1)).expect("-102F1").parts)
        .expect("its uses");
    uses.as_array_mut()
        .expect("a list")
        .push(json!({"part": {"copy": own.to_string()}, "qty": "1", "added": 1}));
    common::run_cmd(
        &mut s,
        "fields.set",
        json!({"kind": "device", "targets": [f1.to_string()], "path": "parts", "value": uses}),
    );
    common::run_cmd(
        &mut s,
        "layout.place",
        json!({"device": f1.to_string(), "part": own.to_string(), "added": 1,
            "carrier": {"carrier": rail.as_uuid().to_string()}, "pose": common::rail_at(1900), "mode": "free"}),
    );
    let doc = next_version(&s, "EW-GEN-TRM-1", |d| d["mech"]["width"] = json!(10_000_000));
    let plan = s.update_from_documents(&[doc], &[]).expect("a plan");
    let said: Vec<String> = (plan.cabinet.iter())
        .filter(|t| t.key() == "replace-moves")
        .map(|t| t.english())
        .collect();
    let a = audit_part_change(
        &mut s,
        "Update library",
        "terminals wider, a device and its added part pushed",
        &part_change!(plan, Some(plan.derived.clone())),
    );
    assert!(
        a.moved.iter().filter(|(t, _)| t == "-102F1").count() == 2
            && said.iter().all(|t| t.matches("-102F1").count() == 1),
        "{said:?}: {:?}",
        a.moved
    );
    verdict(vec![a]);
}

/// -102F1 alone on the test rail ([`common::strips_on_a_test_rail`], at 300 mm, nothing near it), with a part of his
/// own made three times as wide by Save (18 to 54 mm), where its place on the rail is the point it is clipped on:
/// turned 180° on the rail, where it keeps that point and grows to both sides, and of a size not known before (its part
/// without a width), where it takes one around that point. Its edge towards the rail's start goes back, but it stands
/// where it stood and is not said to move.
#[test]
fn a_device_that_keeps_its_clip_point_is_not_said_to_move() {
    let turned = json!({"t": [300_000_000, 0, 0], "q": [0, 0, 0, 1_000_000_000]});
    // Each case: its pose on the rail, and whether its part has no width.
    for (case, pose, no_width) in [
        ("turned 180°", turned, false),
        ("of a size not known before", common::rail_at(3000), true),
    ] {
        let (mut s, rail) = common::strips_on_a_test_rail();
        let (own, doc) = own_part(&s, "EW-GEN-MCB-1", "OWN-MCB", |d| {
            if no_width {
                d["mech"].as_object_mut().expect("its sizes").remove("width");
            }
        });
        embed(&mut s, vec![doc]);
        let f1 = device(&s, "-102F1");
        common::run_cmd(
            &mut s,
            "fields.set",
            json!({"kind": "device", "targets": [f1.to_string()], "path": "parts",
                "value": [{"part": {"copy": own.to_string()}, "qty": "1"}]}),
        );
        let placement = common::placement_of(&s, "-102F1");
        common::run_cmd(
            &mut s,
            "layout.move",
            json!({"placement": placement, "carrier": {"carrier": rail}, "pose": pose}),
        );
        let stands = |s: &Session| {
            let q = s.query();
            let edge = rail_items_of(&q, Id::from_uuid(f1)).expect("on the rail").0.s0;
            (
                q.table::<Placement>().get(placement).expect("placed").pose.t,
                edge,
            )
        };
        let was = stands(&s);
        let mut sheet = s.part_draft(held(&s, "OWN-MCB")).expect("the sheet");
        s.set_draft_field(&mut sheet, "mech.width", "54")
            .expect("a width");
        let plan = s.part_edit_plan(&sheet).expect("a plan");
        let said: Vec<String> = plan.cabinet.iter().map(|t| t.english()).collect();
        let done = match s.execute(&plan.command) {
            Err(ew_api::CmdError::NeedsPreview { .. }) => s.preview(&plan.command).and_then(|p| s.commit(p)),
            other => other,
        };
        done.unwrap_or_else(|e| panic!("{case}: {e}"));
        let now = stands(&s);
        assert!(
            now.0 == was.0 && now.1 < was.1 && !plan.cabinet.iter().any(|t| t.key() == "replace-moves"),
            "{case}: {was:?} -> {now:?}, {said:?}"
        );
    }
}

/// The test rail's strips ([`common::strips_on_a_test_rail`]) with -102F1 after them, turned 180° on the rail and
/// clipped on at 165 mm (its 18 mm from 156 to 174 mm, clear of -X1031's end bracket, which ends at 153.6 mm), with a
/// part of his own, a copy of its breaker. Three times as wide (54 mm), it grows to both sides of that point where it
/// stands: over the bracket and over -X1031, which ends at 143.6 mm. The session, the part's number and -102F1.
fn turned_beside_a_strip() -> (Session, &'static str, Vec<Uuid>) {
    let (mut s, rail) = common::strips_on_a_test_rail();
    let (own, doc) = own_part(&s, "EW-GEN-MCB-1", "OWN-MCB", |_| {});
    embed(&mut s, vec![doc]);
    let f1 = device(&s, "-102F1");
    common::run_cmd(
        &mut s,
        "fields.set",
        json!({"kind": "device", "targets": [f1.to_string()], "path": "parts",
            "value": [{"part": {"copy": own.to_string()}, "qty": "1"}]}),
    );
    let placement = common::placement_of(&s, "-102F1");
    common::run_cmd(
        &mut s,
        "layout.move",
        json!({"placement": placement, "carrier": {"carrier": rail},
            "pose": {"t": [165_000_000, 0, 0], "q": [0, 0, 0, 1_000_000_000]}}),
    );
    (s, "OWN-MCB", vec![f1])
}

/// The test rail's -X1031 moved to the rail's end (at 432 mm: its 26 mm and its end bracket end at 468 mm of the
/// rail's 470), its terminals of the starter part given a part of his own, a copy of it. Made wider, they take the
/// strip past the rail's end, and it pushes nothing. The session, the part's number and those terminals.
fn a_strip_at_its_rails_end() -> (Session, &'static str, Vec<Uuid>) {
    let (mut s, rail) = common::strips_on_a_test_rail();
    let placement = common::placement_of(&s, "-X1031");
    common::run_cmd(
        &mut s,
        "layout.move",
        json!({"placement": placement, "carrier": {"carrier": rail}, "pose": common::rail_at(4320)}),
    );
    let (own, doc) = own_part(&s, "EW-GEN-TRM-1", "OWN-TRM", |_| {});
    embed(&mut s, vec![doc]);
    let strip = device(&s, "-X1031");
    let from = held(&s, "EW-GEN-TRM-1");
    let terminals: Vec<Uuid> = {
        let q = s.query();
        (s.part_users(from).into_iter())
            .map(|(d, _)| d)
            .filter(|d| {
                let terminal = q.devices().get(Id::from_uuid(*d));
                terminal.and_then(|x| x.aspects.terminal.as_ref().map(|t| t.strip.as_uuid())) == Some(strip)
            })
            .collect()
    };
    assert!(!terminals.is_empty(), "-X1031 has terminals of the starter part");
    let target = PartTarget::Devices {
        devices: terminals.clone(),
        mode: AssignMode::Replace { from, added: None },
    };
    let plan = s
        .replace_plan(&target, &PartPick::Held(own), false, &BTreeMap::new())
        .expect("a plan");
    s.execute(&plan.command).expect("its terminals take the part");
    (s, "OWN-TRM", terminals)
}

/// A part that grows where its device stands and leaves the layout wrong, though nothing moves: a device turned 180°
/// on its rail, which is not pushed and grows over the strip beside it (the next check reports EW-LAY-006), and a
/// strip at its rail's end whose terminals get wider (EW-LAY-010). By Save, by Update library and by Replace, the
/// preview names the overlap or the thing past the rail's end, never that nothing on the layout moves, Save and
/// Update ask first, and what is said is what the check then finds. It said "Nothing on the layout moves" and Save
/// did not ask.
#[test]
fn a_part_that_grows_into_a_fault_says_so_and_asks() {
    type Setup = fn() -> (Session, &'static str, Vec<Uuid>);
    // Each case: its set-up, the width in millimetres its part gets, and how the sentence that names the fault begins.
    let cases: [(&str, Setup, i64, &str); 2] = [
        (
            "a device turned 180° grows over the strip beside it",
            turned_beside_a_strip,
            54,
            "-102F1 overlaps -X1031.",
        ),
        (
            "a strip at its rail's end grows past it",
            a_strip_at_its_rails_end,
            20,
            "-X1031 extends past the end of ",
        ),
    ];
    let mut audits = Vec::new();
    for (case, setup, width, names) in cases {
        for way in ["Save of a part", "Update library", "Replace part"] {
            let (mut s, number, devices) = setup();
            let wider = |d: &mut Value| d["mech"]["width"] = json!(width * 1_000_000);
            // Whether Save or Update asks first, and no line says that nothing moves.
            let asks = |asks_first: bool, layout: &[ew_api::Text]| {
                asks_first && layout.iter().all(|t| t.key() != "replace-layout-same")
            };
            let (asked, mut a) = match way {
                "Save of a part" => {
                    let mut sheet = s.part_draft(held(&s, number)).expect("the sheet");
                    s.set_draft_field(&mut sheet, "mech.width", &width.to_string())
                        .expect("a width");
                    let plan = s.part_edit_plan(&sheet).expect("a plan");
                    let asked = asks(plan.moves && plan.asks_first(), &plan.cabinet);
                    (
                        asked,
                        audit_part_change(&mut s, way, case, &part_change!(plan, None)),
                    )
                }
                "Update library" => {
                    let doc = next_version(&s, number, wider);
                    let plan = s.update_from_documents(&[doc], &[]).expect("a plan");
                    let asked = asks(plan.moves && plan.asks_first(), &plan.cabinet);
                    let plan = part_change!(plan, Some(plan.derived.clone()));
                    (asked, audit_part_change(&mut s, way, case, &plan))
                }
                _ => {
                    let from = held(&s, number);
                    let (grown, doc) = own_part(&s, number, "OWN-GROWN", wider);
                    embed(&mut s, vec![doc]);
                    let target = PartTarget::Devices {
                        devices: devices.clone(),
                        mode: AssignMode::Replace { from, added: None },
                    };
                    let plan = s
                        .replace_plan(&target, &PartPick::Held(grown), false, &BTreeMap::new())
                        .expect("a plan");
                    let asked = asks(true, &plan.layout);
                    (
                        asked,
                        audit_replace(&mut s, case, &devices, from, &PartPick::Held(grown), false),
                    )
                }
            };
            a.says(
                "it asks first where it is a question, and no line says that nothing moves",
                asked,
                asked,
            );
            let named = a.faults.iter().any(|line| line.starts_with(names));
            a.says(format!("a line begins: {names}"), named, a.faults.clone());
            audits.push(a);
        }
    }
    verdict(audits);
}
