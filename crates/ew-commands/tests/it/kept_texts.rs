// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The places the program keeps for a symbol's texts (doc 06a §5.5) in the engine: which commands empty them
//! (normaliser `kept_texts`), which keep them, and the step that writes them into the edit's own transaction.
// A reader of ew-model's raw API (ADR-0001 amendment 2): the workspace clippy.toml guard does not apply here.
#![allow(clippy::disallowed_methods)]

use std::collections::BTreeSet;

use crate::common;

use common::*;
use ew_commands::commands::{PlaceBlackBox, PlaceTarget, ReshapeBox};
use ew_commands::{AnyCommand, CommandRegistry, Engine, HeldTexts, HoldTexts, Origin};
use ew_derive::{Q, XrefTextOf};
use ew_ids::Id;
use ew_model::fixture::*;
use ew_model::{Model, Op};
use ew_schema::{Bounds, BoxSpec, KeptText, LibCopy, LibDocument, Record, Representation, SymbolDef};
use ew_units::{Nm, Pt2};
use serde_json::{Value, json};

fn place(slot: u16) -> KeptText {
    KeptText {
        slot,
        rect: Bounds::new(pt(-9_000_000, 0), pt(-2_000_000, 2_500_000)).expect("a box"),
        extra: Default::default(),
    }
}

/// [`symbol_two`] with a tag and a cross-reference.
fn symbol() -> LibCopy<SymbolDef> {
    let mut copy = symbol_two();
    copy.id = ew_ids::v5::lib_copy_id(copy.library_id.as_uuid(), copy.item_id.as_uuid());
    let slot = |kind: &str| json!({"kind": kind, "pos": [-3_000_000, 0], "align": "top_right"});
    copy.item.text_slots = serde_json::from_value(json!([slot("tag"), slot("xref")])).expect("two slots");
    copy.item.extra_variants = serde_json::from_value(json!([{"kind": "contact_image"}])).expect("a variant");
    copy.sha256 = hash(&copy);
    copy
}

fn hash(copy: &LibCopy<SymbolDef>) -> ew_schema::Sha256 {
    let hash = ew_format::library_copy_hash(&LibDocument::Symbol(copy.clone()));
    ew_schema::Sha256(hash.expect("a hash"))
}

/// The mini project, the breaker -101F1 and the interruption points drawn by [`symbol`], with `kept` for the first two
/// texts of every symbol.
fn model(kept: bool) -> Model {
    let (project, mut records, mut lib) = mini_project_parts();
    for r in &mut records {
        let Record::Representation(r) = r else { continue };
        if [REP_101F1, REP_IP_101].contains(&r.id) {
            r.symbol = symbol().id;
        }
        if kept {
            r.kept_texts = ew_schema::KeyedList::from_vec(vec![place(0), place(1)]).expect("two slots");
        }
    }
    lib.push(LibDocument::Fndef(fndef_copy_for(LIBRARY_X, ITEM_X, &["1", "2"])));
    lib.push(LibDocument::Symbol(symbol()));
    Model::from_records(project, records, lib).expect("a valid project")
}

fn run(e: &mut Engine, name: &str, params: Value) -> ew_commands::Receipt {
    let any = AnyCommand {
        name: name.into(),
        params,
    };
    let cmd = CommandRegistry::builtin()
        .resolve(&any)
        .unwrap_or_else(|x| panic!("{name}: {x}"));
    let preview = e.preview(&*cmd).unwrap_or_else(|x| panic!("{name}: {x}"));
    e.commit(preview).unwrap_or_else(|x| panic!("{name}: {x}"))
}

/// The wires of -101F1 and its interruption point go: these tests are about the symbols.
fn unwire(e: &mut Engine) {
    let wires: Vec<String> = [CON_W11A, CON_W11B, CON_J5_IN].map(id_of).to_vec();
    run(e, "connection.delete", json!({"connections": wires}));
}

/// The slots `rep` has a kept place for.
fn slots(e: &Engine, rep: Id<Representation>) -> Vec<u16> {
    row(e, rep).kept_texts.iter().map(|k| k.slot).collect()
}

fn id_of<T>(id: Id<T>) -> String {
    id.as_uuid().hyphenated().to_string()
}

/// Rule 4: each way a symbol is drawn another way, or comes new to a page that was there, empties its kept places, in
/// any program; the symbols beside it keep theirs.
#[test]
fn a_symbol_drawn_another_way_loses_its_kept_places() {
    let (f1, sym2) = (id_of(REP_101F1), id_of(SYM));
    let step = json!([0, 0]);
    let edits: Vec<(&str, Value)> = vec![
        ("rep.transform", json!({"reps": [f1], "rotate": 1})),
        ("rep.transform", json!({"reps": [f1], "mirror": true})),
        ("rep.transform", json!({"reps": [f1], "variant": 1})),
        ("rep.exchange_symbol", json!({"rep": f1, "symbol": sym2})),
        (
            "fields.set",
            json!({"kind": "representation", "targets": [f1], "path": "arrangement", "value": "short"}),
        ),
        (
            "rep.move",
            json!({"reps": [f1], "delta": step, "page": id_of(PAGE_102)}),
        ),
    ];
    for (name, params) in edits {
        let mut e = engine(model(true));
        unwire(&mut e);
        assert_eq!(slots(&e, REP_101F1), [0, 1]);
        run(&mut e, name, params.clone());
        assert_eq!(slots(&e, REP_101F1), [0_u16; 0], "{name} {params}");
        assert_eq!(slots(&e, REP_102G1), [0, 1], "{name} {params}");
        e.undo(&Origin::Gui).expect("undo");
        assert_eq!(slots(&e, REP_101F1), [0, 1], "{name}: undone");
    }
}

/// Rule 4: another grid for the page, and another drawing of the symbol's copy, place the texts of every symbol they
/// reach anew; a copy that changed in its name alone does not.
#[test]
fn another_grid_or_drawing_places_the_texts_anew() {
    let mut e = engine(model(true));
    run(
        &mut e,
        "page.set_grid",
        json!({"page": id_of(PAGE_101), "grid": {"num": 4_000_000, "den": 1}}),
    );
    assert_eq!((slots(&e, REP_101F1), slots(&e, REP_102G1)), (vec![], vec![0, 1]));

    let changed = |f: &dyn Fn(&mut SymbolDef)| {
        let mut e = engine(model(true));
        let mut copy: LibCopy<SymbolDef> = (**e
            .model()
            .table::<LibCopy<SymbolDef>>()
            .get(&symbol().id)
            .expect("the copy"))
        .clone();
        f(&mut copy.item);
        copy.sha256 = hash(&copy);
        let doc = serde_json::to_value(LibDocument::Symbol(copy)).expect("the document");
        run(&mut e, "library.update", json!({"copies": [doc]}));
        slots(&e, REP_101F1)
    };
    assert_eq!(changed(&|s| s.text_slots.clear()), [0_u16; 0]);
    assert_eq!(
        changed(&|s| s.name = ew_mltext::MlText::neutral("Breaker, drawn as before")),
        [0, 1]
    );
}

/// Rules 2 and 7: a symbol moved on its page keeps its places; a text a hand moves, turns or hides loses its own alone;
/// Reset text position empties them, also where nothing else is stored, and leaves a hidden text hidden.
#[test]
fn a_hand_takes_one_place_and_the_reset_all() {
    let mut e = engine(model(true));
    let ip = id_of(REP_IP_101);
    run(
        &mut e,
        "rep.move",
        json!({"reps": [ip], "delta": [0, 0], "steps": [0, 3]}),
    );
    assert_eq!(slots(&e, REP_IP_101), [0, 1]);
    for params in [
        json!({"rep": ip, "slot": 0, "pos": [0, 5_000_000]}),
        json!({"rep": ip, "slot": 0, "angle": 90_000}),
        json!({"rep": ip, "slot": 0, "visible": false}),
    ] {
        let mut e = engine(model(true));
        run(&mut e, "rep.text_set", params.clone());
        assert_eq!(slots(&e, REP_IP_101), [1], "{params}");
        run(&mut e, "rep.texts_reset", json!({"reps": [ip]}));
        let rep = row(&e, REP_IP_101);
        assert!(rep.kept_texts.is_empty());
        assert_eq!(
            rep.text_slots.iter().any(|o| o.visible == Some(false)),
            params["visible"] == json!(false)
        );
    }
    let f1 = id_of(REP_101F1);
    let r = run(&mut e, "rep.texts_reset", json!({"reps": [f1]}));
    assert_eq!(
        slots(&e, REP_101F1),
        [0_u16; 0],
        "only kept places: still something to put back"
    );
    assert!(r.rev == e.model().rev() && slots(&e, REP_102G1) == [0, 1]);
}

/// Arrange and route places the texts of the symbols it moves anew; the same step by hand keeps them.
#[test]
fn a_plans_move_places_the_texts_anew() {
    let mut e = engine(model(true));
    unwire(&mut e);
    run(
        &mut e,
        "layout.apply",
        json!({"page": id_of(PAGE_101), "parts": [{"rep": id_of(REP_101F1), "steps": [0, 4]}]}),
    );
    assert_eq!(
        (slots(&e, REP_101F1), slots(&e, REP_IP_101)),
        (vec![], vec![0, 1])
    );
}

/// A kept place is the program's: no cross-reference prints another cell for it, as it would for a place a person set.
#[test]
fn a_kept_tag_changes_no_cross_references_cell() {
    let cells = |m: &Model| {
        let q = Q::new(m);
        (q.reps().ids())
            .map(|id| (id, q.get::<XrefTextOf>(id).text.clone()))
            .collect::<Vec<_>>()
    };
    let plain = cells(&model(false));
    assert!(
        plain.iter().any(|(_, t)| !t.is_empty()),
        "the project prints cross-references"
    );
    assert_eq!(cells(&model(true)), plain);
}

/// A hook that keeps the first text of every symbol the edit did not place anew where it has no place yet.
struct KeepAll;

thread_local! {
    /// How often [`KeepAll`] was asked in this test's thread.
    static ASKED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

impl HoldTexts for KeepAll {
    fn hold(
        &self,
        _base: &Model,
        candidate: &Model,
        ops: &[Op],
        anew: &BTreeSet<Id<Representation>>,
    ) -> HeldTexts {
        ASKED.with(|n| n.set(n.get() + 1));
        assert!(
            !ops.is_empty(),
            "nothing is asked of an edit that changes nothing"
        );
        HeldTexts {
            kept: (candidate.table::<Representation>().iter())
                .filter(|(id, r)| !anew.contains(id) && r.kept_texts.is_empty())
                .map(|(id, _)| (*id, 0, Some(place(0).rect)))
                .collect(),
            notices: vec![ew_commands::text!("notice-none")],
        }
    }
}

fn holding(model: Model) -> Engine {
    let mut e = engine(model);
    e.hold_texts(Box::new(KeepAll));
    e
}

/// Rule 8: the kept places are in the edit's own transaction. The preview's candidate is what the commit leaves, the
/// list of changes names no symbol for a kept place alone, one Undo gives the project back and Redo the edit, without
/// the hook asked again; a preview the project moved on from is judged anew.
#[test]
fn the_kept_places_are_part_of_the_edit() {
    let mut e = holding(model(false));
    let before = lines(e.model());
    let turn = ew_commands::commands::TransformReps {
        reps: vec![REP_101F1],
        rotate: 1,
        mirror: false,
        variant: None,
    };
    let wires = AnyCommand {
        name: "connection.delete".into(),
        params: json!({"connections": [id_of(CON_W11A), id_of(CON_W11B), id_of(CON_J5_IN)]}),
    };
    let preview = e
        .preview(&*CommandRegistry::builtin().resolve(&wires).expect("the command"))
        .expect("a preview");
    let named: Vec<_> = preview.diff().changes.iter().map(|c| c.key.0).collect();
    assert!(!named.contains(&ew_schema::Kind::Representation), "{named:?}");
    assert_eq!(preview.outcome().notices.len(), 1);
    let candidate = lines(preview.candidate());
    e.commit(preview).expect("the edit");
    assert_eq!(lines(e.model()), candidate);
    assert_eq!(slots(&e, REP_102G1), [0]);
    let after = lines(e.model());
    e.undo(&Origin::Gui).expect("one undo");
    assert_eq!(lines(e.model()), before);
    e.redo(&Origin::Gui).expect("redo");
    assert_eq!(lines(e.model()), after);
    // The symbol the command turns is placed anew, and a preview is judged on the project it is committed to.
    let stale = e.preview(&turn).expect("a preview");
    run(&mut e, "page.create", json!({"number": 150}));
    let asked = ASKED.with(|n| n.get());
    e.commit(stale).expect("judged anew");
    assert_eq!(ASKED.with(|n| n.get()), asked + 1);
    assert_eq!((slots(&e, REP_101F1), slots(&e, REP_102G1)), (vec![], vec![0]));
}

/// The breaker -101F1 with its device, its function and its kept places, as a fragment of this project.
fn fragment(e: &Engine, pages: bool) -> Value {
    let record = |k: &str, row: Value| {
        let mut v = json!({"$k": k});
        for (name, member) in row.as_object().expect("a record") {
            v[name] = member.clone();
        }
        v
    };
    let json_of = |r: serde_json::Result<Value>| r.expect("JSON");
    let page = record("page", json_of(serde_json::to_value(row(e, PAGE_101))));
    json!({"format": "0.1", "project": id_of(PROJECT), "grid": [7_937_500, 3], "page_kind": "multi_line",
        "anchor": [0, 0],
        "records": [
            record("device", json_of(serde_json::to_value(row(e, DEV_101F1)))),
            record("function", json_of(serde_json::to_value(row(e, FN_101F1)))),
            record("representation", json_of(serde_json::to_value(row(e, REP_101F1)))),
        ],
        "pages": if pages { vec![page] } else { vec![] }})
}

/// Rule 4: a symbol pasted on a page is new there, its texts are placed anew; on a page the edit makes (a copy of pages,
/// a move to a new page) it keeps its places, so the copy looks like its source.
#[test]
fn a_pasted_symbol_is_placed_anew_and_a_copied_page_looks_like_its_source() {
    let of_new = |name: &str, params: Value| {
        let mut e = engine(model(true));
        let r = run(&mut e, name, params);
        let new: Vec<Id<Representation>> = created(&r, ew_schema::Kind::Representation);
        assert_eq!(new.len(), 1, "{name}");
        slots(&e, new[0])
    };
    let e = engine(model(true));
    let paste = json!({"page": id_of(PAGE_102), "at": [0, 0], "fragment": fragment(&e, false)});
    assert_eq!(of_new("edit.paste", paste), [0_u16; 0]);
    let copy = json!({"fragment": fragment(&e, true), "offset": 50});
    assert_eq!(of_new("page.copy", copy), [0, 1]);
    let mut e = engine(model(true));
    unwire(&mut e);
    run(
        &mut e,
        "rep.move_to_new_page",
        json!({"reps": [id_of(REP_IP_101)]}),
    );
    assert_eq!(slots(&e, REP_IP_101), [0, 1]);
}

/// Rule 4: a drawn box another outline is given has its texts placed anew; the next edit may keep them again.
#[test]
fn a_reshaped_box_has_its_texts_placed_anew() {
    let mut e = holding(model(false));
    let mm = |n: i64| Pt2::new(Nm(n * 7_937_500), Nm(0));
    let outline = |w: i64| {
        vec![
            mm(0),
            mm(w),
            mm(w) + Pt2::new(Nm(0), mm(2).x),
            Pt2::new(Nm(0), mm(2).x),
        ]
    };
    let place = PlaceBlackBox {
        copies: Vec::new(),
        positions: None,
        page: PAGE_101,
        symbol: SYM,
        pos: Pt2::ORIGIN,
        orient: Default::default(),
        rep_type: None,
        box_: Some(BoxSpec {
            outline: outline(2),
            cps: Vec::new(),
            inner: Vec::new(),
            slots: None,
            extra: Default::default(),
        }),
        target: PlaceTarget::NewDevice {
            letter: ident("A"),
            fndef: Some(fndef_two()),
            kind: None,
        },
    };
    let new: Id<Representation> = primary(&e.execute(&place).expect("box.black"));
    assert_eq!(slots(&e, new), [0_u16; 0]);
    let nudge = json!({"reps": [id_of(REP_IP_101)], "delta": [0, 0], "steps": [0, 3]});
    run(&mut e, "rep.move", nudge);
    assert_eq!(slots(&e, new), [0]);
    let reshape = ReshapeBox {
        rep: new,
        outline: outline(3),
        cps: None,
        centre: false,
    };
    e.execute(&reshape).expect("box.reshape");
    assert_eq!(slots(&e, new), [0_u16; 0]);
}

/// Rule 8: what an external change brings is taken as it is.
#[test]
fn an_external_change_keeps_no_text() {
    let mut e = holding(model(false));
    let mut page = (*row(&e, PAGE_102)).clone();
    page.title = ew_mltext::MlText::neutral("Changed on disk");
    let change = ew_commands::commands::ApplyExternal {
        generation: 2,
        rows: vec![(
            (ew_schema::Kind::Page, PAGE_102.cast()),
            Some(ew_model::AnyRow::Page(std::sync::Arc::new(page))),
        )],
        ..Default::default()
    };
    let submit = ew_commands::Submit {
        origin: Origin::External,
    };
    e.execute_with(&change, submit).expect("the change");
    assert!(rows::<Representation>(&e).iter().all(|r| r.kept_texts.is_empty()));
}
