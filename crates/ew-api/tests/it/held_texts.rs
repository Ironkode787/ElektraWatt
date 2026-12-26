// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! An edit in the window leaves the texts of the symbols it does not touch where they stand (docs/design/
//! 06a-texts-window.md §5.5): a session that holds texts (`SessionOptions::hold_texts`) over the sample project, whole
//! edits with their normalisers, read as the canvas and the checks read the page.

use std::collections::{BTreeMap, BTreeSet};

use crate::common;

use ew_api::drafting::{LabelId, Rect, settle_labels};
use ew_api::routing::RouteScope;
use ew_api::{AnyCommand, NewProjectKind, Origin, ProjectTemplate, Receipt, Session, SessionOptions};
use ew_ids::{Id, Uuid};
use serde_json::{Value, json};

/// The sample, its texts held as the window holds them where `hold_texts`.
fn sample(hold_texts: bool) -> Session {
    Session::new(
        common::sample().world().model,
        SessionOptions {
            hold_texts,
            ..SessionOptions::default()
        },
    )
}

fn cmd(name: &str, params: Value) -> AnyCommand {
    AnyCommand {
        name: name.into(),
        params,
    }
}

/// The folios of the drawn pages that hold a symbol.
fn folios(s: &Session) -> Vec<String> {
    (s.schematic_folios().into_iter())
        .filter(|f| s.page_draft(f).is_some_and(|d| !d.parts.is_empty()))
        .collect()
}

/// Every symbol's text of page `folio` where it stands: its box and whether it is its symbol's own place.
fn texts(s: &Session, folio: &str) -> BTreeMap<LabelId, (Rect, bool)> {
    let draft = s.page_draft(folio).expect("a drawn page");
    (settle_labels(&draft).into_iter())
        // (Past the slots: a strip's designation, which follows its strip.)
        .filter(|t| draft.parts.iter().any(|p| p.id.0 == t.id.owner) && u16::try_from(t.id.n).is_ok())
        .map(|t| (t.id, (t.rect, t.rank == 0)))
        .collect()
}

/// How many kept places the project holds.
fn kept(s: &Session) -> usize {
    s.query().reps().iter().map(|(_, r)| r.kept_texts.len()).sum()
}

/// The symbols on `folio` that draw the device of `rep` or stand at the other end of one of its wires, `rep` too: the
/// edit of `rep` is theirs as well.
fn around(s: &Session, folio: &str, rep: Uuid) -> BTreeSet<Uuid> {
    let q = s.query();
    let tables = s.page_tables(folio).expect("a drawn page");
    let device = |r: Uuid| tables.reps.iter().find(|x| x.id == r).and_then(|x| x.device);
    let mut own: BTreeSet<Uuid> = (tables.reps.iter())
        .filter(|r| r.id == rep || (r.device.is_some() && r.device == device(rep)))
        .map(|r| r.id)
        .collect();
    let functions = |r: Uuid| {
        q.reps()
            .get(Id::from_uuid(r))
            .map(|r| r.functions.clone())
            .unwrap_or_default()
    };
    let mine: BTreeSet<_> = own.iter().flat_map(|r| functions(*r)).collect();
    let mut reached = mine.clone();
    for (_, c) in q.connections().iter() {
        if let (ew_schema::Endpoint::Cp(a, _), ew_schema::Endpoint::Cp(b, _)) = (&c.a, &c.b)
            && (mine.contains(a) || mine.contains(b))
        {
            reached.extend([*a, *b]);
        }
    }
    own.extend(
        (tables.reps.iter())
            .map(|r| r.id)
            .filter(|r| functions(*r).iter().any(|f| reached.contains(f))),
    );
    own
}

/// The texts of the symbols beside `own` that `after` prints elsewhere than `before`, but for those that went back to
/// their symbol's own place (rule 6).
fn moved(
    before: &BTreeMap<LabelId, (Rect, bool)>,
    after: &BTreeMap<LabelId, (Rect, bool)>,
    own: &BTreeSet<Uuid>,
) -> Vec<LabelId> {
    (before.iter())
        .filter(|(id, _)| !own.contains(&id.owner))
        .filter(|(id, (was, _))| after.get(id).is_some_and(|(now, home)| now != was && !home))
        .map(|(id, _)| *id)
        .collect()
}

/// Where each symbol of page `folio` stands.
fn places(s: &Session, folio: &str) -> BTreeMap<Uuid, (i32, i32)> {
    let draft = s.page_draft(folio).expect("a drawn page");
    draft.parts.iter().map(|p| (p.id.0, (p.at.x, p.at.y))).collect()
}

/// The symbols of page `folio` that no longer stand where they stood `at`.
fn went(at: &BTreeMap<Uuid, (i32, i32)>, s: &Session, folio: &str) -> Vec<Uuid> {
    let now = places(s, folio);
    at.iter()
        .filter(|(id, p)| now.get(id) != Some(p))
        .map(|(id, _)| *id)
        .collect()
}

fn stepped_aside(r: &Receipt) -> bool {
    r.outcome
        .notices
        .iter()
        .any(|n| n.key().starts_with("texts-stepped-aside"))
}

/// Rule 2 over the sample: every fifth symbol of each page moved a step or two, or deleted. No text of a symbol the
/// edit did not touch moves, unless the person is told; an edit after it moves none either; one Undo gives back the
/// page as it printed, with nothing kept.
#[test]
fn an_edit_moves_no_text_of_a_symbol_it_does_not_touch() {
    let mut s = sample(true);
    let mut nth = 0;
    for folio in folios(&s) {
        let (before, at) = (texts(&s, &folio), places(&s, &folio));
        let page = s.page_tables(&folio).expect("a drawn page");
        // The lower left corner of the drawing area, where no page of the sample draws a thing.
        let [[left, _], [_, low]] = s.page_area_nm(&folio).expect("a drawn page");
        for rep in page.reps.iter().map(|r| r.id) {
            nth += 1;
            if nth % 5 != 0 {
                continue;
            }
            let around = around(&s, &folio, rep);
            for (name, params) in edits(rep) {
                let Ok(r) = s.execute(&cmd(name, params.clone())) else {
                    continue;
                };
                let after = texts(&s, &folio);
                // (A cylinder takes its sensors' marks along.)
                let mut own = around.clone();
                own.extend(went(&at, &s, &folio));
                if !stepped_aside(&r) {
                    assert_eq!(moved(&before, &after, &own), [], "folio {folio}: {name} {params}");
                }
                let corner = json!({"page": page.page.to_string(),
                    "kind": {"free_text": {"text": "x", "at": [left + 1_000_000, low - 1_000_000]}}});
                s.execute(&cmd("item.place", corner)).expect("a free text");
                let later = texts(&s, &folio);
                assert_eq!(
                    moved(&after, &later, &BTreeSet::new()),
                    [],
                    "folio {folio}: after {name}"
                );
                s.undo(&Origin::Gui).expect("undo the text");
                s.undo(&Origin::Gui).expect("undo the edit");
                assert_eq!(texts(&s, &folio), before, "folio {folio}: undone");
                assert_eq!(kept(&s), 0);
            }
        }
    }
}

/// Rule 8: a session that holds no texts (`ew`, a script) keeps none, and there the same edits put texts elsewhere.
#[test]
fn a_program_that_writes_a_page_keeps_no_text() {
    let mut s = sample(false);
    let mut elsewhere = 0;
    let folio = "101";
    let before = texts(&s, folio);
    for rep in s
        .page_tables(folio)
        .expect("a drawn page")
        .reps
        .iter()
        .map(|r| r.id)
    {
        let own = around(&s, folio, rep);
        for (name, params) in edits(rep) {
            if s.execute(&cmd(name, params)).is_ok() {
                elsewhere += moved(&before, &texts(&s, folio), &own).len();
                assert_eq!(kept(&s), 0);
                s.undo(&Origin::Gui).expect("undo");
            }
        }
    }
    assert!(elsewhere > 0);
}

/// Moves of the symbol `rep` by a step or two, and its deletion.
fn edits(rep: Uuid) -> [(&'static str, Value); 3] {
    let rep = rep.to_string();
    [
        ("rep.move", json!({"reps": [rep], "steps": [0, -2]})),
        ("rep.move", json!({"reps": [rep], "steps": [1, 0]})),
        (
            "edit.delete",
            json!({"targets": [{"kind": "representation", "id": rep}]}),
        ),
    ]
}

/// The interruption point `name` on page `folio`.
fn point(s: &Session, folio: &str, name: &str) -> Uuid {
    let tables = s.page_tables(folio).expect("a drawn page");
    (tables.reps.iter())
        .find(|r| r.ip.as_ref().is_some_and(|ip| ip.name == name))
        .expect("the interruption point")
        .id
}

/// Rules 5 and 9: a text something is set on steps aside with its block, and the person is told of a symbol the edit did
/// not touch, by the name the checks give it; of the edit's own symbols nothing is said. What the program keeps for it is
/// no line of the edit's changes, and the preview shows the page the commit leaves.
#[test]
fn a_text_that_steps_aside_is_said() {
    let mut s = sample(true);
    let (moving, beside) = (point(&s, "101", "24V"), point(&s, "101", "0V"));
    let up = cmd(
        "rep.move",
        json!({"reps": [moving.to_string()], "steps": [0, -2]}),
    );
    let preview = s.preview(&up).expect("a preview");
    let named: Vec<Uuid> = (preview.diff().changes.iter())
        .map(|c| c.key.1.as_uuid())
        .collect();
    assert!(named.contains(&moving) && !named.contains(&beside));
    let shown = preview.candidate().clone();
    let r = s.commit(preview).expect("the move");
    let said: Vec<String> = r.outcome.notices.iter().map(ew_api::Text::english).collect();
    assert_eq!(
        said,
        ["Moved the texts of interruption point 0V to another place: something now stands where they stood."]
    );
    let of = |m: &ew_model::Model| {
        ew_derive::Q::new(m)
            .reps()
            .get(Id::from_uuid(beside))
            .map(|r| r.kept_texts.clone())
    };
    assert!(of(&shown).is_some_and(|k| !k.is_empty()));
    assert_eq!(of(&shown), of(&s.world().model));
    // The other way round the point moved is the edit's own.
    s.undo(&Origin::Gui).expect("undo");
    let down = cmd("rep.move", json!({"reps": [beside.to_string()], "steps": [0, 2]}));
    let r = s.execute(&down).expect("the move");
    assert_eq!(
        r.outcome
            .notices
            .iter()
            .map(ew_api::Text::english)
            .collect::<Vec<_>>(),
        [""; 0]
    );
}

/// Rule 9: a wire drawn between two lamps over the tag of one of them is about them: the tag steps aside and nothing is
/// said. Over the tag of a third lamp, that one is named.
#[test]
fn nothing_is_said_of_the_symbols_at_a_wires_ends() {
    let options = SessionOptions {
        hold_texts: true,
        ..SessionOptions::default()
    };
    let mut s = Session::new_project(ProjectTemplate::Builtin, NewProjectKind::Schematic, options)
        .expect("a new project");
    let page = s.page_tables("1").expect("page 1").page.to_string();
    let key = "ew.iec.lamp@qet10";
    if let Some(embed) = s.starter_embed(key) {
        common::run_cmd(&mut s, "library.embed", json!(embed));
    }
    let lamp = s.starter_symbol_copy(key).expect("the lamp").to_string();
    let grid = s.page_grid("1").expect("the page's grid");
    let at = |[x, y]: [i64; 2]| {
        json!([
            (x * grid.num_nm + grid.den / 2) / grid.den,
            (y * grid.num_nm + grid.den / 2) / grid.den
        ])
    };
    // A lamp stands at its upper pin; the lower one is three steps under it.
    let mut lamps = Vec::new();
    for pos in [[40, 20], [40, 40], [60, 20]] {
        let known: BTreeSet<_> = s.query().reps().ids().collect();
        common::run_cmd(
            &mut s,
            "device.place",
            json!({"page": page, "symbol": lamp, "pos": at(pos), "target": {"new_device": {"letter": "E"}}}),
        );
        let q = s.query();
        let rep = q.reps().ids().find(|r| !known.contains(r)).expect("a lamp");
        lamps.push((
            rep.as_uuid(),
            q.reps().get(rep).expect("the lamp").functions[0].to_string(),
        ));
    }
    for (over, said) in [(0, false), (2, true)] {
        let before = texts(&s, "1");
        let (tag, (was, _)) = (before.iter())
            .find(|(id, _)| id.owner == lamps[over].0)
            .expect("its tag");
        let x = i64::from(was.centre().x) / 16;
        let route = [
            [40, 23],
            [40, 26],
            [x, 26],
            [x, 10],
            [30, 10],
            [30, 34],
            [40, 34],
            [40, 40],
        ];
        let draw = json!({"page": page, "route": route.map(at),
            "a": {"cp": {"function": lamps[0].1, "idx": 1}}, "b": {"cp": {"function": lamps[1].1, "idx": 0}}});
        let r = s.execute(&cmd("connection.draw", draw)).expect("the wire");
        assert_ne!(texts(&s, "1")[tag].0, *was, "it steps aside");
        assert_eq!(stepped_aside(&r), said);
        s.undo(&Origin::Gui).expect("undo");
    }
}

/// Rules 2 and 3 past the page the edit is on: an interruption point of page 102 gets the name 0V back, so page 101
/// prints one cell more at its own, up to the texts of the point that stands left of it now. Those stay, and the longer
/// text keeps its edge at its symbol.
#[test]
fn a_page_that_prints_another_cross_reference_is_changed_too() {
    let mut s = sample(true);
    let (moving, beside) = (point(&s, "101", "24V"), point(&s, "101", "0V"));
    let elsewhere = Id::from_uuid(point(&s, "102", "0V"));
    let function = s.query().reps().get(elsewhere).expect("the point").functions[0];
    let name = |n: &str| {
        let target = function.as_uuid().to_string();
        cmd(
            "fields.set",
            json!({"kind": "function", "targets": [target], "path": "kind.ip.name", "value": n}),
        )
    };
    s.execute(&name("9V")).expect("another name");
    let left = json!({"reps": [moving.to_string()], "steps": [-4, -4]});
    s.execute(&cmd("rep.move", left)).expect("the move");
    let before = texts(&s, "101");
    s.execute(&name("0V")).expect("its name back");
    let after = texts(&s, "101");
    let changed: Vec<_> = before.iter().filter(|(id, t)| after.get(id) != Some(t)).collect();
    let [(id, (was, _))] = changed[..] else {
        panic!("one text changes: {changed:?}")
    };
    let now = after[id].0;
    assert_eq!(id.owner, beside);
    assert!(now.x0 < was.x0, "a cell more");
    assert_eq!((now.x1, now.y0, now.y1), (was.x1, was.y0, was.y1));
}

/// Rules 2 and 3 over the sample: the text style of the pins' names gets another size in the project. No text
/// of another size moves, and a smaller name stays at its place; where none is held, texts go elsewhere. (A larger name
/// that comes on something steps aside.)
#[test]
fn another_text_size_moves_no_text_of_another_size() {
    for size in [2_600_000, 1_400_000] {
        let [held, loose] = [true, false].map(|hold| {
            let mut s = sample(hold);
            let folios = folios(&s);
            let before: Vec<_> = folios.iter().map(|f| texts(&s, f)).collect();
            let value = json!({"member": "text_styles", "value": {"cp.small": {"size": size}}});
            let preview = s.preview(&cmd("project.settings.set", value)).expect("a preview");
            s.commit(preview).expect("the size");
            let mut went = Vec::new();
            for (folio, before) in folios.iter().zip(before) {
                let after = texts(&s, folio);
                for (id, (was, _)) in before {
                    let now = after[&id].0;
                    let (w, h) = ((now.w() - was.w()).abs(), (now.h() - was.h()).abs());
                    let (a, b) = (was.centre(), now.centre());
                    let larger = now.h() > was.h();
                    if !larger && ((a.x - b.x).abs() > w || (a.y - b.y).abs() > h) {
                        went.push((folio.clone(), id, was, now));
                    }
                }
            }
            went
        });
        assert!(!loose.is_empty(), "{size}");
        assert_eq!(held, [], "{size}");
    }
}

/// Rule 10: a plan is judged by the page that is drawn once it is stored, its texts held as that edit holds them.
#[test]
fn a_plan_is_judged_with_the_texts_as_its_edit_holds_them() {
    let mut s = sample(true);
    let mut plans = 0;
    for folio in ["101", "103", "104"] {
        for (i, rep) in s
            .page_tables(folio)
            .expect("a drawn page")
            .reps
            .iter()
            .map(|r| r.id)
            .enumerate()
        {
            let params = json!({"reps": [rep.to_string()], "steps": [1, -2]});
            if i % 4 != 0 || s.execute(&cmd("rep.move", params)).is_err() {
                continue;
            }
            for arrange in [true, false] {
                let plan = if arrange {
                    s.arrange_plan(folio, &RouteScope::Page, &[])
                } else {
                    s.route_plan(folio, &RouteScope::Page)
                }
                .expect("a drawn page");
                let Some(params) = plan.params else { continue };
                s.execute(&params).expect("layout.apply");
                let drawn = ew_api::drafting::measure(&s.page_draft(folio).expect("a drawn page"));
                // (A mark whose twin the move takes to another cell can print another cross-reference.)
                for l in &drawn.labels {
                    let planned = plan.plan.after.labels.iter().find(|p| p.id == l.id);
                    assert_eq!(
                        planned.map(|p| p.rect),
                        Some(l.rect),
                        "folio {folio}, arrange {arrange}"
                    );
                }
                plans += 1;
                s.undo(&Origin::Gui).expect("undo the plan");
            }
            s.undo(&Origin::Gui).expect("undo the move");
        }
    }
    assert!(plans > 0);
}

/// Rule 7: Put the text back on every symbol of a page is that page placed anew, whatever the edits before it kept.
#[test]
fn putting_every_text_back_places_the_page_anew() {
    let [held, loose] = [true, false].map(|hold| {
        let mut s = sample(hold);
        let up = json!({"reps": [point(&s, "101", "24V").to_string()], "steps": [-4, -4]});
        s.execute(&cmd("rep.move", up)).expect("the move");
        s
    });
    let mut s = held;
    assert!(kept(&s) > 0);
    assert!(
        texts(&s, "101") != texts(&loose, "101"),
        "the edit moved a text where none is held"
    );
    let reps: Vec<String> = (s.page_tables("101").expect("a drawn page").reps.iter())
        .map(|r| r.id.to_string())
        .collect();
    s.execute(&cmd("rep.texts_reset", json!({ "reps": reps })))
        .expect("the texts back");
    assert_eq!(kept(&s), 0);
    assert!(texts(&s, "101") == texts(&loose, "101"));
}

/// A symbol that comes from another page is a newcomer (rules 2 and 4): where Move to page finds it a clear place no text
/// of the page moves for it, nothing is said and its own texts lie on nothing; on a page without one, a text that steps
/// aside for it is said.
#[test]
fn a_symbol_from_another_page_moves_no_text_there() {
    let mut s = sample(true);
    let faults = |s: &Session, folio: &str| s.layout_report(Some(folio)).expect("the page")[0].faults;
    let mut landed = 0;
    for (from, to) in [("102", "104"), ("104", "102"), ("103", "102")] {
        let (before, was) = (texts(&s, to), faults(&s, to));
        let page = s.page_tables(from).expect("a drawn page");
        for rep in (page.reps.iter()).filter(|r| r.device.is_some()).map(|r| r.id) {
            let placed = crate::landing_fences::onto(&mut s, Id::from_uuid(rep), to);
            let Some((cmd, landing)) = placed else { continue };
            // A symbol whose wires cannot be kept is refused in words.
            let Ok(r) = s.execute(&cmd) else { continue };
            let gone = moved(&before, &texts(&s, to), &BTreeSet::new());
            if landing.clear {
                landed += 1;
                assert_eq!(gone, Vec::new(), "{from} to {to}, {rep}");
                assert!(
                    !stepped_aside(&r),
                    "{from} to {to}, {rep}: {:?}",
                    r.outcome.notices
                );
                assert_eq!(faults(&s, to), was, "{from} to {to}, {rep}");
            } else {
                assert!(gone.is_empty() || stepped_aside(&r), "{from} to {to}, {rep}");
            }
            s.undo(&Origin::Gui).expect("undo");
        }
    }
    assert!(landed > 5, "{landed}");
}

/// Two pins set on one point are said at once, whatever command set them there, and by the check in the same words with
/// what to do; an edit that finds them there says nothing. Only the wire that joins the two makes a mark on a pin right.
#[test]
fn an_edit_that_sets_a_pin_on_another_parts_pin_says_so() {
    let options = SessionOptions {
        hold_texts: true,
        ids: Some(ew_testids::seeded_ids(69)),
        ..SessionOptions::default()
    };
    let kind = NewProjectKind::Schematic;
    let mut s = Session::new_project(ProjectTemplate::Builtin, kind, options).expect("a new project");
    let page = s.page_tables("1").expect("page 1").page.to_string();
    let coil = "ew.iec.coil@qet10";
    let embed = s.starter_embed(coil).expect("the coil");
    s.execute(&cmd("library.embed", json!(embed))).expect("embedded");
    let coil = s.starter_symbol_copy(coil).expect("the coil").to_string();
    let point = |c: i64, r: i64| [(c * 7_937_500 + 1) / 3, (r * 7_937_500 + 1) / 3];
    // Two coils on one line, a coil's A2 four steps below its A1.
    for row in [30, 40] {
        let new = json!({"new_device": {"letter": "K"}});
        s.execute(&cmd(
            "device.place",
            json!({"page": page, "symbol": coil, "pos": point(66, row), "target": new}),
        ))
        .expect("placed");
    }
    let said = |s: &mut Session, name: &str, params: Value| -> Vec<[String; 2]> {
        let r = s
            .execute(&cmd(name, params))
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        let words = |t: &ew_api::Text, l: &str| {
            let lang = l.parse().expect("a language");
            ew_api::catalogue().text_for(t, Some(&lang))
        };
        (r.outcome.notices.iter())
            .filter(|n| n.key().starts_with("pins-on-one-point"))
            .map(|n| ["en-GB", "nl-NL"].map(|l| words(n, l)))
            .collect()
    };
    let (upper, lower) = {
        let t = s.page_tables("1").expect("page 1");
        let at = |r: i64| {
            t.reps
                .iter()
                .find(|x| x.pos.1 == point(66, r)[1])
                .expect("a coil")
                .id
        };
        (at(30), at(40))
    };
    let up = |reps: &[Uuid], n: i64| json!({"reps": reps.iter().map(ToString::to_string).collect::<Vec<_>>(), "steps": [0, n]});
    let want = |a: &str, b: &str| {
        vec![[
            format!("{a} stands on {b}, and the page shows no wire between them."),
            format!("{a} staat op {b}, en de pagina toont geen draad ertussen."),
        ]]
    };
    let met = said(&mut s, "rep.move", up(&[lower], -6));
    let either = [want("-1K1:A2", "-1K2:A1"), want("-1K2:A1", "-1K1:A2")];
    assert!(either.contains(&met), "{met:?}");
    let found: Vec<String> = s
        .check(&ew_api::checks::DRAFTING, ew_api::checks::CheckMode::Online)
        .findings
        .iter()
        .filter(|f| f.rule == "EW-CORE-077")
        .map(|f| f.message().clone())
        .collect();
    let told = " Move one of them three grid steps off and draw the wire.";
    assert_eq!(found, [format!("{}{told}", met[0][0])]);
    assert_eq!(
        said(&mut s, "rep.move", up(&[upper, lower], 2)),
        Vec::<[String; 2]>::new()
    );
    assert_eq!(
        said(&mut s, "rep.move", up(&[lower], 1)),
        Vec::<[String; 2]>::new()
    );

    // Pasted, with its A1 on the A2 of the lower coil.
    let copied = s.copy_fragment(&[upper]).expect("copied").text;
    let fragment = ew_api::window::parse_fragment(&copied)
        .expect("the copy reads")
        .params;
    let paste = |at: [i64; 2]| json!({"page": page, "at": at, "fragment": fragment});
    // The paste holds the copy at a point of its own: how many grid steps from the point given its A1 lands.
    assert_eq!(
        said(&mut s, "edit.paste", paste(point(86, 41))),
        Vec::<[String; 2]>::new()
    );
    let (right, down) = {
        let t = s.page_tables("1").expect("page 1");
        let new = t
            .reps
            .iter()
            .find(|r| ![upper, lower].contains(&r.id))
            .expect("pasted")
            .id;
        let pins = t.cps.iter().filter(|c| c.rep == new);
        let a1 = pins.map(|c| c.at).min_by_key(|p| p.1).expect("a pin");
        let steps = |nm: i64| (nm * 3 + 7_937_500 / 2) / 7_937_500;
        (steps(a1.0) - 86, steps(a1.1) - 41)
    };
    s.undo(&Origin::Gui).expect("undone");
    // The lower coil's A2 is on row 41 now.
    let met = said(&mut s, "edit.paste", paste(point(66 - right, 41 - down)));
    let either = [want("-1K2:A2", "-1K3:A1"), want("-1K3:A1", "-1K2:A2")];
    assert!(either.contains(&met), "{met:?}");
}
