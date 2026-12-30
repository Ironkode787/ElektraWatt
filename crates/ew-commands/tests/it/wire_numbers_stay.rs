// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A wire's number is given once and stays (doc 08 §5.3, §5.5): the mini project opened as the session opens it
//! (`number_on_open`), then edited by commands.

use std::collections::BTreeMap;

use crate::common;

use common::*;
use ew_commands::commands::{
    Connect, CreateBond, DeleteConnections, EditJunction, EndpointParam, KindName, WiringChoice,
};
use ew_commands::{CmdError, Engine};
use ew_ids::Id;
use ew_model::Model;
use ew_model::fixture::*;
use ew_schema::{AssignedNumber, BondKind, Connection, ConnectionKind, NumberSpec};
use serde_json::json;

/// The mini project as the session opens it: every wire stores the number it printed.
fn opened() -> Model {
    ew_commands::normalise::number_on_open(mini_model()).0
}

/// Every connection's stored number.
fn numbers(e: &Engine) -> BTreeMap<Id<Connection>, NumberSpec> {
    rows::<Connection>(e)
        .into_iter()
        .map(|c| (c.id, c.number))
        .collect()
}

/// The highest counter a connection of page 102 stores.
fn highest_on_102(e: &Engine) -> u32 {
    rows::<Connection>(e)
        .into_iter()
        .filter(|c| c.page == Some(PAGE_102))
        .filter_map(|c| match c.number {
            NumberSpec::Assigned(a) => Some(a.counter),
            _ => None,
        })
        .max()
        .unwrap_or(0)
}

/// Draws a wire on page 102 between two connection points of -102F2; its ID.
fn draw(e: &mut Engine, a: u16, b: u16) -> Id<Connection> {
    let r = e
        .execute(&Connect {
            a: EndpointParam::Cp {
                function: FN_102F2,
                idx: a,
            },
            b: EndpointParam::Cp {
                function: FN_102F2,
                idx: b,
            },
            page: Some(PAGE_102),
            route: vec![],
            kind: ConnectionKind::Wire,
            computed: false,
            dot: false,
            copies: Vec::new(),
        })
        .expect("connection.draw");
    typed(r.outcome.primary.expect("the wire"))
}

fn counter(e: &Engine, wire: Id<Connection>) -> u32 {
    match &row(e, wire).number {
        NumberSpec::Assigned(a) => a.counter,
        other => panic!("no counter: {other:?}"),
    }
}

fn delete(e: &mut Engine, wire: Id<Connection>) {
    e.execute(&DeleteConnections {
        connections: vec![wire],
    })
    .expect("connection.delete");
}

/// A new wire takes one above the highest counter of its page, and every other wire keeps its number; undo takes the
/// new wire and its number back.
#[test]
fn a_new_wire_takes_the_next_free_number_and_no_other_number_changes() {
    let mut e = engine(opened());
    let before = numbers(&e);
    let lines_before = lines(e.model());
    let top = highest_on_102(&e);
    let w = draw(&mut e, 4, 5);
    assert_eq!(counter(&e, w), top + 1);
    let mut after = numbers(&e);
    after.remove(&w);
    assert_eq!(after, before, "no other wire changed its number");
    e.undo(&ew_commands::Origin::Gui).expect("undo");
    assert_eq!(lines(e.model()), lines_before);
}

/// A bond's wire is in the numbering whatever its ends meet (doc 08 §3.7, §5.3): W, drawn last on page 102 between two
/// pins that have nothing else and made the wire of a bond, keeps the page's highest number, and the next wire drawn
/// takes the one above it, not W's.
#[test]
fn a_bond_s_wire_keeps_its_number_from_the_next_wire() {
    let mut e = engine(opened());
    let w = draw(&mut e, 4, 5);
    let top = counter(&e, w);
    e.execute(&CreateBond {
        a: EndpointParam::Cp {
            function: FN_102F2,
            idx: 4,
        },
        b: EndpointParam::Cp {
            function: FN_102F2,
            idx: 5,
        },
        kind: BondKind::Equipotential,
        via: w,
    })
    .expect("the bond");
    let next = draw(&mut e, 10, 11);
    assert_eq!(counter(&e, w), top, "the bond's wire keeps its number");
    assert_eq!(counter(&e, next), top + 1, "the next wire takes the one above it");
}

/// A deleted wire's number is not given again while a higher one is in use (a gap is never filled); the page's
/// highest, once deleted, is free again.
#[test]
fn a_gap_is_never_filled() {
    let mut e = engine(opened());
    let top = highest_on_102(&e);
    let a = draw(&mut e, 4, 5);
    let b = draw(&mut e, 10, 11);
    assert_eq!((counter(&e, a), counter(&e, b)), (top + 1, top + 2));
    delete(&mut e, a);
    let c = draw(&mut e, 10, 12);
    assert_eq!(counter(&e, c), top + 3, "the gap at {} stays", top + 1);
    assert_eq!(counter(&e, b), top + 2, "the wire that stayed keeps its number");
    delete(&mut e, c);
    let d = draw(&mut e, 4, 5);
    assert_eq!(counter(&e, d), top + 3, "one above the highest in use");
}

/// A number typed over a wire's (doc 08 §5.5): nothing gives the next free one; a number in the page's form with a
/// free counter is that counter; another text is the wire's own; a number another wire holds is refused with the
/// next free one named.
#[test]
fn a_typed_number_is_a_counter_a_number_of_its_own_or_refused() {
    let mut e = engine(opened());
    let a = draw(&mut e, 4, 5);
    let b = draw(&mut e, 10, 11);
    let set = |e: &mut Engine, value| e.execute(&set_fields(KindName::Connection, a.cast(), "number", value));
    set(&mut e, json!({"frozen": "102.40"})).expect("a free counter in the page's form");
    assert_eq!(row(&e, a).number, NumberSpec::Assigned(AssignedNumber::new(40)));
    set(&mut e, json!({"frozen": "6A03"})).expect("its own");
    assert_eq!(row(&e, a).number, NumberSpec::Frozen("6A03".parse().unwrap()));
    set(&mut e, serde_json::Value::Null).expect("empty");
    let next = counter(&e, b) + 1;
    assert_eq!(row(&e, a).number, NumberSpec::Assigned(AssignedNumber::new(next)));
    let held = format!("102.{}", counter(&e, b));
    match set(&mut e, json!({ "frozen": held })) {
        Err(CmdError::Rejected { text, .. }) => assert_eq!(
            text.english(),
            format!(
                "{held} is the number of another wire. Enter 102.{}, the next free number on the page, or leave the field empty.",
                next
            )
        ),
        other => panic!("expected a refusal, got {other:?}"),
    }
}

/// The counters of the wires numbered on page 102, sorted, and the numbers of their own there.
fn page_102(e: &Engine) -> (Vec<u32>, Vec<String>) {
    let model = e.model().clone();
    let q = ew_derive::Q::new(&model);
    let (mut counters, mut own) = (Vec::new(), Vec::new());
    for w in ew_derive::drawing_order(&q) {
        if w.numbered_page() != Some(PAGE_102) {
            continue;
        }
        match w.number {
            NumberSpec::Assigned(a) => counters.push(a.counter),
            NumberSpec::Frozen(t) => own.push(t.to_string()),
            _ => {}
        }
    }
    counters.sort_unstable();
    (counters, own)
}

/// Runs `numbering.renumber_wires` as the window does a bulk command: preview, then commit.
fn renumber(e: &mut Engine, scope: ew_commands::commands::WireScope, include_frozen: bool) {
    let preview = e
        .preview(&ew_commands::commands::RenumberWires {
            scope,
            include_frozen,
        })
        .expect("the preview");
    e.commit(preview).expect("numbering.renumber_wires");
}

/// Renumber wires (doc 08 §5.4): on a page the wires take 1, 2, 3 … in drawing order and every gap closes; a number
/// of one's own stays unless it is asked for, and then becomes the program's; a second run changes nothing; a
/// selection keeps clear of the counters the other wires hold.
#[test]
fn renumber_wires_closes_the_gaps_and_leaves_a_number_of_ones_own() {
    use ew_commands::commands::WireScope;
    let mut e = engine(opened());
    let a = draw(&mut e, 4, 5);
    let b = draw(&mut e, 10, 11);
    let c = draw(&mut e, 10, 12);
    delete(&mut e, a);
    e.execute(&set_fields(
        KindName::Connection,
        c.cast(),
        "number",
        json!({"frozen": "6A03"}),
    ))
    .expect("its own");
    // Only `b`: the lowest counter no other wire of the page holds, the gap `a` left.
    let gap = counter(&e, b) - 1;
    renumber(&mut e, WireScope::Selection(vec![b]), false);
    assert_eq!(counter(&e, b), gap);
    // The page: 1 … n without a gap, the number of its own as it was.
    renumber(&mut e, WireScope::Pages(vec![PAGE_102]), false);
    let (counters, own) = page_102(&e);
    assert_eq!(counters, (1..=counters.len() as u32).collect::<Vec<_>>());
    assert_eq!(own, ["6A03"]);
    let lines_once = lines(e.model());
    renumber(&mut e, WireScope::Pages(vec![PAGE_102]), false);
    assert_eq!(lines(e.model()), lines_once, "a second run changes nothing");
    // Asked for, the number of its own is numbered with the others.
    renumber(&mut e, WireScope::Project, true);
    let (all, own) = page_102(&e);
    assert!(own.is_empty());
    assert_eq!(all, (1..=counters.len() as u32 + 1).collect::<Vec<_>>());
}

/// Releases an open revision with label `label` on `e` through the real `revision.*` commands.
fn release_rev(e: &mut Engine, label: &str) -> Id<ew_schema::Revision> {
    use ew_commands::commands::{
        ApproveRevision, ApprovedPack, CreateRevision, NewRevisionState, ReleaseRevision, ReleasedArchive,
        SetRevisionAuthor,
    };
    use ew_commands::{Origin, Submit};
    use ew_mltext::MlText;
    use ew_schema::{Date, PartyRole, Revision, Sha256};

    // Ensure the project has an author and checker party.
    let q = ew_derive::Q::new(e.model());
    let mut parties = serde_json::to_value(&q.project().parties).expect("parties");
    let project_id = q.project().id;
    drop(q);
    let list = parties.as_array_mut().expect("array");
    if !list.iter().any(|p| p["role"] == "author") {
        list.push(json!({"role": "author", "name": "Test author"}));
    }
    if !list.iter().any(|p| p["role"] == "checker") {
        list.push(json!({"role": "checker", "name": "Test checker"}));
    }
    e.execute(&set_fields(
        KindName::Project,
        project_id.cast(),
        "parties",
        parties,
    ))
    .expect("parties");

    let rev_id: Id<Revision> = if let Some(open) = rows::<Revision>(e)
        .into_iter()
        .find(|r| r.state == ew_schema::RevisionState::Open)
    {
        open.id
    } else {
        typed(
            e.execute(&CreateRevision {
                label: ident(label),
                state: NewRevisionState::Open,
                date: Some(Date::new(2026, 11, 20).unwrap()),
                author: Some(PartyRole::Author),
                checker: None,
                description: MlText::default(),
                page_notes: Vec::new(),
            })
            .expect("revision.create")
            .outcome
            .primary
            .expect("rev id"),
        )
    };
    e.execute(&SetRevisionAuthor {
        revision: rev_id,
        role: PartyRole::Author,
    })
    .expect("author");
    e.execute(&ApproveRevision {
        revision: rev_id,
        checker: PartyRole::Checker,
        date: Date::new(2026, 11, 20).unwrap(),
        content_digest: Sha256([1; 32]),
        scheme: ident("pre-delivery"),
        packs: vec![ApprovedPack {
            id: ident("EW-CORE"),
            version: ident("0.0.0"),
            sha256: Sha256([7; 32]),
        }],
        waivers_ack: Vec::new(),
    })
    .expect("approve");
    e.execute_with(
        &ReleaseRevision {
            revision: rev_id,
            released_on: Date::new(2026, 11, 20).unwrap(),
            generation: 1,
            content_digest: Sha256([1; 32]),
            derivation_profile: ident("2027.1"),
            rule_packs: vec![ApprovedPack {
                id: ident("EW-CORE"),
                version: ident("0.0.0"),
                sha256: Sha256([7; 32]),
            }],
            page_digests: BTreeMap::new(),
            page_digest_recipe: Some(2),
            changed_pages: Vec::new(),
            archive: ReleasedArchive {
                name: format!("{label}.ewarchive"),
                sha256: Sha256([2; 32]),
            },
            git_tag: None,
        },
        Submit::from(Origin::Gui),
    )
    .expect("release");
    rev_id
}

/// Table of cases C1–C15 (doc 08 §5.3): released wire numbers return when drawn again between the same two
/// connection points (for a device with a person's own part and one without a part) and are never given to another
/// wire; covers C1–C15 and D6 (empty Wire number field, Move to page, hand-typed number, Renumber wires).
#[test]
fn released_wire_numbers_return_and_are_never_reused_for_another_wire() {
    use ew_commands::commands::{EditPartCopy, WireScope, WithdrawRevision};
    use ew_mltext::MlText;
    use ew_schema::{LibDocument, Part};

    // Draw a wire between any two CPs on a given page.
    let draw_on = |e: &mut Engine,
                   fa: Id<ew_schema::Function>,
                   a: u16,
                   fb: Id<ew_schema::Function>,
                   b: u16,
                   page: Id<ew_schema::Page>,
                   kind: ConnectionKind|
     -> Id<Connection> {
        let r = e
            .execute(&Connect {
                a: EndpointParam::Cp { function: fa, idx: a },
                b: EndpointParam::Cp { function: fb, idx: b },
                page: Some(page),
                route: vec![],
                kind,
                computed: false,
                dot: false,
                copies: Vec::new(),
            })
            .expect("connection.draw");
        typed(r.outcome.primary.expect("the wire"))
    };

    struct ReleasedState {
        before_release: Model,
        released: Model,
        top: u32,
        w_a: Id<Connection>,
        w_b: Id<Connection>,
        w_frozen: Id<Connection>,
        own_part: Option<Id<Part>>,
    }

    // Base released state: page 102 holds w_a (top+1, pins 4–5 = "13"–"14"), w_b (top+2, pins 0–3 = "24VDC"–"GND",
    // highest on page), and w_frozen ("6A03", pins 7–8 = "Out2"–"Out3"). Tested both without a part on DEV_102F2
    // and with a person's own part (template-origin on FN_102F2 so C9 genuinely moves pin "13" via part.edit_copy).
    let make_released = |with_own_part: bool| -> ReleasedState {
        let base_model = if with_own_part {
            let (p, mut recs, mut lib) = mini_project_parts();
            let fndef_id = ew_ids::v5::lib_copy_id(LIBRARY_X, ITEM_Y);
            let mut own_fn = fndef_copy_for(
                LIBRARY_X,
                ITEM_Y,
                &[
                    "24VDC", "24VDC", "GND", "GND", "13", "14", "Out1", "Out2", "Out3", "Out4",
                ],
            );
            let fn_hash = ew_format::library_copy_hash(&LibDocument::Fndef(own_fn.clone())).expect("fn hash");
            own_fn.sha256 = ew_schema::Sha256(fn_hash);
            lib.push(LibDocument::Fndef(own_fn));

            let own_id: Id<Part> = id(0x9500);
            let mut own_part = part(own_id, "OWN-MICO");
            let names = [
                "24VDC", "24VDC", "GND", "GND", "13", "14", "Out1", "Out2", "Out3", "Out4",
            ];
            let cps: Vec<serde_json::Value> = names
                .iter()
                .enumerate()
                .map(|(i, name)| json!({"idx": i, "designation": name}))
                .collect();
            own_part.item.cp_pattern = serde_json::from_value(json!(cps)).expect("cp_pattern");
            own_part.item.function_template = vec![ew_schema::TemplateFn {
                fndef: lib_ref_to(LIBRARY_X, ITEM_Y),
                main: true,
                cps: (0u16..10).collect(),
                symbol: None,
                extra: Default::default(),
            }];
            own_part.library_id = Id::from_uuid(p.id.as_uuid());
            own_part.item_id = Id::from_uuid(ew_ids::Uuid::from_u128(0x9501));
            let hash = ew_format::library_copy_hash(&LibDocument::Part(own_part.clone())).expect("hash");
            own_part.sha256 = ew_schema::Sha256(hash);
            lib.push(LibDocument::Part(own_part));
            for r in &mut recs {
                match r {
                    ew_schema::Record::Device(d) if d.id == DEV_102F2 => {
                        d.parts = vec![ew_schema::PartUse {
                            part: ew_schema::PartRef::new(own_id),
                            qty: dec3("1"),
                            added: None,
                            extra: Default::default(),
                        }];
                    }
                    ew_schema::Record::Function(f) if f.id == FN_102F2 => {
                        f.def = fndef_id;
                    }
                    _ => {}
                }
            }
            ew_commands::normalise::number_on_open(Model::from_records(p, recs, lib).expect("valid")).0
        } else {
            opened()
        };
        let mut e = engine(base_model);
        let top = highest_on_102(&e);
        let w_a = draw(&mut e, 4, 5);
        let w_b = draw(&mut e, 0, 3);
        let w_frozen = draw(&mut e, 7, 8);
        e.execute(&set_fields(
            KindName::Connection,
            w_frozen.cast(),
            "number",
            json!({"frozen": "6A03"}),
        ))
        .expect("freeze 6A03");
        assert_eq!((counter(&e, w_a), counter(&e, w_b)), (top + 1, top + 2));
        let before_release = e.model().clone();
        release_rev(&mut e, "V1.0");
        ReleasedState {
            before_release,
            released: e.model().clone(),
            top,
            w_a,
            w_b,
            w_frozen,
            own_part: with_own_part.then_some(id(0x9500)),
        }
    };

    for with_own_part in [false, true] {
        let label = if with_own_part { "own part" } else { "no part" };
        let ReleasedState {
            before_release,
            released,
            top,
            w_a,
            w_b,
            w_frozen,
            own_part,
        } = make_released(with_own_part);

        // C1: Deleted, drawn again between the same two -> gets top + 1 back (with a fresh UUID).
        {
            let mut e = engine_seeded(released.clone(), 0x5601);
            delete(&mut e, w_a);
            let again = draw(&mut e, 4, 5);
            assert_ne!(again, w_a);
            assert_eq!(counter(&e, again), top + 1, "{label} C1");
        }

        // C2: Highest wire (top + 2, pins 0–3 = "24VDC"–"GND") deleted, another wire drawn elsewhere -> gets top + 3
        // (never top + 2). Also checks duplicate pin-name index tiebreak: pin 1 is also named "24VDC", so drawing
        // (1, 3) does NOT falsely claim (0, 3)'s released number top + 2.
        {
            let mut e = engine_seeded(released.clone(), 0x5602);
            delete(&mut e, w_b);
            let dup_other = draw(&mut e, 1, 3);
            assert_eq!(counter(&e, dup_other), top + 3, "{label} C2 + dup-pin tiebreak");
            // D6: emptying Wire number field also uses next_counter (never reuses top + 2).
            e.execute(&set_fields(
                KindName::Connection,
                dup_other.cast(),
                "number",
                serde_json::Value::Null,
            ))
            .expect("clear number");
            assert_eq!(counter(&e, dup_other), top + 3, "{label} D6 empty field");
            // D6: a person may still type the released counter by hand.
            e.execute(&set_fields(
                KindName::Connection,
                dup_other.cast(),
                "number",
                json!({"frozen": format!("102.{}", top + 2)}),
            ))
            .expect("type released counter");
            assert_eq!(counter(&e, dup_other), top + 2, "{label} D6 hand-typed");
            // D6: Renumber wires may still give it.
            renumber(&mut e, WireScope::Pages(vec![PAGE_102]), false);
            assert!(counter(&e, dup_other) <= top + 2, "{label} D6 renumber");
        }

        // C3: Two wires drawn between those two points -> a parallel wire between the same two CPs closes a ring
        // (EW-POT-012) so only one physical wire exists between (4, 5): it gets top + 1, the ring connection forms
        // no physical wire, and no second wire ever receives top + 1.
        {
            let mut e = engine_seeded(released.clone(), 0x5603);
            delete(&mut e, w_a);
            let first = draw(&mut e, 4, 5);
            assert_eq!(counter(&e, first), top + 1, "{label} C3 first");
            let second = draw(&mut e, 4, 5);
            let q = ew_derive::Q::new(e.model());
            let wn = q.get::<ew_derive::WireNumbers>(());
            let numbered: Vec<_> = [first, second]
                .into_iter()
                .filter_map(|id| wn.number(id).map(|n| (id, n.counter)))
                .collect();
            assert_eq!(
                numbered.len(),
                1,
                "{label} C3 one physical wire survives EW-POT-012"
            );
            assert_eq!(
                numbered[0].1,
                Some(top + 1),
                "{label} C3 surviving wire holds top + 1"
            );
            // A subsequent non-ring wire drawn elsewhere takes next_counter (top + 3).
            let third = draw(&mut e, 1, 9);
            assert_eq!(counter(&e, third), top + 3, "{label} C3 next wire gets top + 3");
        }

        // C4: The wire is still there, its end on another pin -> it keeps top + 1; a new wire on the old pins
        // gets top + 3 (also when the live released wire was renumbered away from top + 1, proving the
        // "released wire is gone" condition independently of "nobody holds the number").
        {
            let mut moved_model = released.clone();
            let orig = ew_derive::Q::new(&moved_model)
                .connections()
                .get(w_a)
                .expect("w_a")
                .as_ref()
                .clone();
            let mut moved_row = orig.clone();
            moved_row.b = cp(FN_102F2, 9);
            moved_model = moved_model
                .apply_history(
                    &[ew_model::Op::update(
                        ew_model::AnyRow::of(orig),
                        ew_model::AnyRow::of(moved_row),
                    )],
                    moved_model.rev().next(),
                )
                .expect("move w_a end");
            let mut e = engine_seeded(moved_model, 0x5604);
            assert_eq!(counter(&e, w_a), top + 1, "{label} C4 kept");
            let new_w = draw(&mut e, 4, 5);
            assert_eq!(counter(&e, new_w), top + 3, "{label} C4 new");
            // Even if w_a takes another number so top + 1 is unheld, w_a is still live so a new wire on (4, 5)
            // still cannot reclaim top + 1.
            delete(&mut e, new_w);
            e.execute(&set_fields(
                KindName::Connection,
                w_a.cast(),
                "number",
                json!({"frozen": "9A99"}),
            ))
            .expect("renumber w_a");
            let new_w2 = draw(&mut e, 4, 5);
            assert_eq!(
                counter(&e, new_w2),
                top + 3,
                "{label} C4 live wire blocks reclaim"
            );
        }

        // C5: top + 1 was typed on another wire meanwhile -> redrawn wire gets next free.
        {
            let mut e = engine_seeded(released.clone(), 0x5605);
            delete(&mut e, w_a);
            let holder = draw(&mut e, 1, 9);
            e.execute(&set_fields(
                KindName::Connection,
                holder.cast(),
                "number",
                json!({"frozen": format!("102.{}", top + 1)}),
            ))
            .expect("type top + 1 on another wire");
            let again = draw(&mut e, 4, 5);
            assert_eq!(counter(&e, again), top + 3, "{label} C5");
        }

        // C6: Deleted and drawn to another pin -> new number (top + 3).
        {
            let mut e = engine_seeded(released.clone(), 0x5606);
            delete(&mut e, w_a);
            let moved = draw(&mut e, 4, 9);
            assert_eq!(counter(&e, moved), top + 3, "{label} C6");
        }

        // C7: Drawn again so that it starts on another page (PAGE_101) -> next free of PAGE_101.
        {
            let mut e = engine_seeded(released.clone(), 0x5607);
            let top_101 = ew_derive::counters_on_page(&ew_derive::Q::new(e.model()), PAGE_101)
                .values()
                .copied()
                .max()
                .unwrap_or(0);
            delete(&mut e, w_a);
            let on_101 = draw_on(&mut e, FN_102F2, 4, FN_102F2, 5, PAGE_101, ConnectionKind::Wire);
            assert_eq!(counter(&e, on_101), top_101 + 1, "{label} C7");
            // D6: Move to page carrying a counter reserved by the last release on PAGE_102 takes next_counter,
            // never stealing the deleted released counter.
            delete(&mut e, w_b);
            e.execute(&DeleteConnections {
                connections: vec![CON_W11A, CON_W11B],
            })
            .expect("delete W11");
            let other_101 = draw_on(&mut e, FN_101F1, 2, FN_101F1, 3, PAGE_101, ConnectionKind::Wire);
            e.execute(&set_fields(
                KindName::Connection,
                other_101.cast(),
                "number",
                json!({"frozen": format!("101.{}", top + 2)}),
            ))
            .expect("give 101.<top+2>");
            e.execute(&ew_commands::commands::MoveReps {
                reps: vec![REP_101F1],
                delta: pt0(),
                page: Some(PAGE_102),
                steps: None,
                items: Vec::new(),
                routes: Vec::new(),
                connect: Vec::new(),
                into: None,
                keep: None,
            })
            .expect("move to page 102");
            assert_eq!(counter(&e, other_101), top + 3, "{label} D6 move to page");
        }

        // C8: Its number was typed ("6A03") -> "6A03" comes back!
        {
            let mut e = engine_seeded(released.clone(), 0x5608);
            delete(&mut e, w_frozen);
            let again = draw(&mut e, 7, 8);
            assert_eq!(
                row(&e, again).number,
                NumberSpec::Frozen(ident("6A03")),
                "{label} C8"
            );
        }

        // C9: Its pins changed places in Parts in between -> top + 1 comes back by pin names.
        if let Some(part_id) = own_part {
            let mut e = engine_seeded(released.clone(), 0x5609);
            delete(&mut e, w_a);
            let copy = ew_derive::Q::new(e.model())
                .parts()
                .get(part_id)
                .expect("own part")
                .as_ref()
                .clone();
            let mut item = serde_json::to_value(&copy.item).unwrap();
            let cps = item["cp_pattern"].as_array_mut().unwrap();
            // Swap pin names of idx 4 ("13") and idx 9 ("Out4") so "13" now stands at idx 9.
            cps[4]["designation"] = json!("Out4");
            cps[9]["designation"] = json!("13");
            let preview = e
                .preview(&EditPartCopy {
                    copy: part_id,
                    part: item,
                    copies: Vec::new(),
                    redraw: Vec::new(),
                })
                .expect("preview edit part");
            e.commit(preview).expect("commit edit part");
            // Verify "13" truly moved to idx 9 on FN_102F2 before redrawing.
            let q = ew_derive::Q::new(e.model());
            let pin9 = q
                .get::<ew_derive::FunctionCps>(FN_102F2)
                .iter()
                .find(|c| c.idx == 9)
                .map(|c| c.designation.clone());
            assert_eq!(pin9.as_deref(), Some("13"), "{label} C9 pin moved to idx 9");
            let again = draw(&mut e, 9, 5);
            assert_eq!(counter(&e, again), top + 1, "{label} C9");
        }

        // C10: No release yet -> deleting the highest wire frees it again (also covered by a_gap_is_never_filled).
        {
            let mut e = engine(opened());
            let t0 = highest_on_102(&e);
            let w = draw(&mut e, 4, 5);
            assert_eq!(counter(&e, w), t0 + 1);
            delete(&mut e, w);
            let w2 = draw(&mut e, 10, 11);
            assert_eq!(counter(&e, w2), t0 + 1, "{label} C10");
        }

        // C11: Released by 0.5.5 or older (ReleaseRecord.wires is None) -> behaves as today (new number),
        // until the next release writes wires.
        {
            let mut stripped = ew_derive::last_released_revision(&ew_derive::Q::new(&released))
                .expect("V1.0")
                .as_ref()
                .clone();
            stripped.release.as_mut().expect("release").wires = None;
            let old = before_release
                .clone()
                .apply_history(
                    &[ew_model::Op::insert(ew_model::AnyRow::of(stripped))],
                    before_release.rev().next(),
                )
                .expect("insert 0.5.5 release");
            let mut e = engine_seeded(old, 0x5611);
            delete(&mut e, w_a);
            let again = draw(&mut e, 4, 5);
            assert_eq!(counter(&e, again), top + 3, "{label} C11");
        }

        // C12: The last release (V2.0) is withdrawn -> V1.0 before it counts!
        {
            let mut e = engine_seeded(released.clone(), 0x5612);
            // Delete w_a before V2.0, release V2.0 (so V2.0 does NOT hold w_a), then withdraw V2.0.
            delete(&mut e, w_a);
            let v2 = release_rev(&mut e, "V2.0");
            e.execute(&WithdrawRevision {
                revision: v2,
                reason: MlText::neutral("superseded"),
            })
            .expect("withdraw V2.0");
            let again = draw(&mut e, 4, 5);
            assert_eq!(counter(&e, again), top + 1, "{label} C12");
        }

        // C13: Drawn again as a cable's core -> no number.
        {
            let mut e = engine_seeded(released.clone(), 0x5613);
            delete(&mut e, w_a);
            let core = draw_on(
                &mut e,
                FN_102F2,
                4,
                FN_102F2,
                5,
                PAGE_102,
                ConnectionKind::Core(COND_B),
            );
            assert_eq!(row(&e, core).number, NumberSpec::Unassigned, "{label} C13");
        }

        // C14: a wire over a page link, deleted on both pages and drawn again, either stretch first, has its number
        // back.
        for from_end_first in [true, false] {
            let mut e = engine_seeded(released.clone(), 0x5614);
            let held = |e: &Engine, stretches: [Id<Connection>; 2]| {
                stretches.into_iter().find_map(|c| match &row(e, c).number {
                    NumberSpec::Assigned(a) => Some(a.counter),
                    _ => None,
                })
            };
            let was = held(&e, [CON_W11A, CON_W11B]).expect("the number of W11");
            e.execute(&DeleteConnections {
                connections: vec![CON_W11A, CON_W11B],
            })
            .expect("delete W11");
            let mut stretches = [
                (FN_101F1, 1, FN_IP_101, 0, PAGE_101),
                (FN_IP_102, 0, FN_102G1, 0, PAGE_102),
            ];
            if !from_end_first {
                stretches.reverse();
            }
            let new = stretches
                .map(|(fa, a, fb, b, page)| draw_on(&mut e, fa, a, fb, b, page, ConnectionKind::Wire));
            assert_eq!(held(&e, new), Some(was), "{label} C14 {from_end_first}");
        }

        // C15: a released wire keeps the number typed on it since, chained through a third point and back.
        {
            let orig = row(&engine(released.clone()), w_a).as_ref().clone();
            let mut routed = orig.clone();
            routed.route = vec![pt(0, 0), pt(4 * G, 0)];
            let update = ew_model::Op::update(ew_model::AnyRow::of(orig), ew_model::AnyRow::of(routed));
            let routed = released
                .clone()
                .apply_history(&[update], released.rev().next())
                .expect("route w_a");
            let mut e = engine_seeded(routed, 0x5615);
            let typed_number = json!({"frozen": format!("102.{}", top + 7)});
            e.execute(&set_fields(
                KindName::Connection,
                w_a.cast(),
                "number",
                typed_number,
            ))
            .expect("type a number");
            let r = e
                .execute(&Connect {
                    a: EndpointParam::OnConnection {
                        connection: w_a,
                        at: pt(2 * G, 0),
                    },
                    b: cp_param(FN_102F2, 9),
                    page: Some(PAGE_102),
                    route: vec![],
                    kind: ConnectionKind::Wire,
                    computed: false,
                    dot: false,
                    copies: Vec::new(),
                })
                .expect("the branch");
            let branch: Id<Connection> = typed(r.outcome.primary.expect("the branch"));
            let junction = rows::<ew_schema::Junction>(&e)
                .into_iter()
                .find(|j| j.sequence.contains(&branch))
                .expect("the junction");
            let mut sequence = junction.sequence.clone();
            sequence.retain(|c| *c != branch);
            sequence.insert(1, branch);
            e.execute(&EditJunction {
                junction: junction.id,
                style: None,
                wiring: Some(WiringChoice::Chain),
                sequence: Some(sequence),
            })
            .expect("chain through the third point");
            delete(&mut e, branch);
            let ends = [cp(FN_102F2, 4), cp(FN_102F2, 5)];
            let whole = rows::<Connection>(&e)
                .into_iter()
                .find(|c| ends.contains(&c.a) && ends.contains(&c.b))
                .expect("the wire whole again");
            assert_eq!(counter(&e, whole.id), top + 7, "{label} C15");
        }
    }
}
