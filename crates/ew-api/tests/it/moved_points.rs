// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The interruption points of a move to another page are chosen on the pages as they print (docs/design/
//! 06a-texts-window.md §6.1): a move to a clear place adds no fault to what either page draws, a cut wire goes on
//! crossing its cable's mark, and what no place clears is said, counted as the page's own rules find it.

use std::collections::{BTreeMap, BTreeSet};

use crate::common::{self, library_part, run_cmd};
use crate::landing_fences::onto;
use crate::lists_through_terminals::{STEP, cp, function_of, place};
use ew_api::commands::{MoveReps, MoveShares, ShareTo};
use ew_api::{Origin, Receipt, Session, SessionOptions};
use ew_drafting::{Anchor, DraftPage, MarkId, Piece, WireId};
use ew_ids::{Id, Uuid};
use ew_schema::Representation;
use serde_json::{Value, json};

fn sample(hold_texts: bool) -> Session {
    Session::new(
        common::sample().world().model,
        SessionOptions {
            hold_texts,
            ..SessionOptions::default()
        },
    )
}

fn draft(s: &Session, folio: &str) -> DraftPage {
    s.page_draft(folio).expect("a drawn page")
}

/// Every drawn page's faults, as doc 06a §6.1 rule 3 counts them.
pub(crate) fn faults(s: &Session) -> BTreeMap<String, usize> {
    let of = |f: &String| {
        s.page_draft(f)
            .map(|p| ew_drafting::measure(&p).faults_with_texts())
    };
    (s.schematic_folios().into_iter())
        .filter_map(|f| Some((f.clone(), of(&f)?)))
        .collect()
}

/// The wires that cross each mark of page `folio`.
fn crossed(s: &Session, folio: &str) -> BTreeSet<(MarkId, WireId)> {
    let page = draft(s, folio);
    (page.marks.iter())
        .filter_map(|m| Some((m.id, ew_drafting::marks::anchors(&page, m)?)))
        .flat_map(|(m, a)| a.crossings.into_keys().map(move |w| (m, w)))
        .collect()
}

/// What Check project finds on each page by the rules of what a page draws: a wire through a point, a symbol, a text or
/// along a wire, a joint that is none or of four wires, a text on a text or a symbol, a symbol on a symbol.
pub(crate) fn findings(s: &Session) -> BTreeMap<String, usize> {
    const RULES: [&str; 9] = [
        "EW-CORE-067",
        "EW-CORE-068",
        "EW-CORE-069",
        "EW-CORE-070",
        "EW-CORE-072",
        "EW-CORE-074",
        "EW-CORE-075",
        "EW-CORE-076",
        "EW-CORE-077",
    ];
    let q = s.query();
    let mut by_page = BTreeMap::new();
    let run = s.check(&ew_api::checks::PRE_DELIVERY, ew_api::checks::CheckMode::Online);
    for f in run.findings.iter().filter(|f| RULES.contains(&f.rule)) {
        let page = q.pages().get(f.page.expect("on a page")).expect("the page");
        *by_page.entry(ew_derive::folio_label(page)).or_default() += 1;
    }
    by_page
}

/// The command's lines say the findings that each page has more than it had `before`, and no other: what they say.
pub(crate) fn says_its_new_faults(
    s: &Session,
    before: &BTreeMap<String, usize>,
    r: &Receipt,
) -> Vec<ew_api::Text> {
    let more: Vec<String> = (findings(s).into_iter())
        .filter_map(
            |(folio, now)| match now.saturating_sub(before.get(&folio).copied().unwrap_or(0)) {
                0 => None,
                1 => Some(format!(
                    "page {folio} gets 1 new fault in what it draws; Check project names it"
                )),
                n => Some(format!(
                    "page {folio} gets {n} new faults in what it draws; Check project names them"
                )),
            },
        )
        .collect();
    let said: Vec<ew_api::Text> = (r.outcome.notices.iter())
        .filter(|t| t.key().starts_with("notice-move-new-fault"))
        .cloned()
        .collect();
    let mut english: Vec<String> = said.iter().map(ew_api::Text::english).collect();
    english.sort();
    assert_eq!(english, more);
    said
}

/// The symbols of devices on page `folio`.
fn symbols(s: &Session, folio: &str) -> Vec<Id<Representation>> {
    (s.page_tables(folio).expect("the page").reps.iter())
        .filter(|r| r.device.is_some())
        .map(|r| Id::from_uuid(r.id))
        .collect()
}

/// Every symbol of 104 moved to 102 in turn: where it finds a clear place, neither page has a fault more than before and
/// no wire is taken off a mark it crossed; one Undo gives both pages back as they printed.
fn every_symbol_of_104_moves_clean(hold_texts: bool) {
    let mut s = sample(hold_texts);
    let (before, found) = (faults(&s), findings(&s));
    let pages = ["102", "104"];
    let (drawn, marked) = (pages.map(|f| draft(&s, f)), crossed(&s, "104"));
    let (mut clear, mut said) = (0, Vec::new());
    for rep in symbols(&s, "104") {
        let Some((cmd, landing)) = onto(&mut s, rep, "102") else {
            continue;
        };
        let Ok(r) = s.execute(&cmd) else {
            continue;
        };
        said.extend(says_its_new_faults(&s, &found, &r));
        if landing.clear {
            clear += 1;
            for f in pages {
                assert!(
                    faults(&s)[f] <= before[f],
                    "{rep} on {f}: {:?}",
                    ew_drafting::measure(&draft(&s, f)).findings
                );
            }
        }
        let (now, page) = (crossed(&s, "104"), draft(&s, "104"));
        for (m, w) in marked.difference(&now) {
            assert!(
                !page.wires.iter().any(|x| x.id == *w) || !page.marks.iter().any(|x| x.id == *m),
                "{rep}: {w:?} left its mark {m:?}"
            );
        }
        s.undo(&Origin::Gui).expect("undo");
        assert_eq!(pages.map(|f| draft(&s, f)), drawn, "{rep}: one Undo");
    }
    assert!(clear > 0);
    // A symbol too large for the room on 102 is moved, and what it lies on is said, in Dutch too.
    let last = said.last().expect("a move without a clear place");
    let dutch = ew_api::catalogue().text_or_english(last, "nl-NL");
    assert!(
        dutch.starts_with("pagina 102 krijgt ") && dutch.contains("Project controleren noemt"),
        "{dutch}"
    );
}

#[test]
fn a_move_to_a_clear_place_adds_no_fault_to_either_page() {
    every_symbol_of_104_moves_clean(false);
}

#[test]
fn a_move_in_the_window_adds_no_fault_to_either_page() {
    every_symbol_of_104_moves_clean(true);
}

/// The preview's pages are the pages Apply makes, in a session that holds its texts and in one that does not.
#[test]
fn the_preview_draws_the_pages_the_move_makes() {
    for hold_texts in [false, true] {
        let mut s = sample(hold_texts);
        let rep = symbols(&s, "104")[0];
        let (cmd, _) = onto(&mut s, rep, "102").expect("a place");
        let preview = s.preview(&cmd).expect("a preview");
        let shown = Session::new(preview.candidate().clone(), SessionOptions::default());
        let shown = ["102", "104"].map(|f| draft(&shown, f));
        s.commit(preview).expect("applied");
        // (The IDs of the records made are the preview's own.)
        assert_eq!(["102", "104"].map(|f| draft(&s, f)), shown);
    }
}

/// Several moves in one command (a PLC card's shares) are judged together: each page they leave and reach has no fault
/// more than before.
#[test]
fn shares_moved_in_one_command_add_no_fault() {
    let mut s = sample(true);
    let (before, found) = (faults(&s), findings(&s));
    let mut shares = Vec::new();
    let mut keep = None;
    for (device, folio) in [("-X1021:1", "104"), ("-X1041:2", "102")] {
        let d = s
            .resolve_reference(&format!("tag:{device}"))
            .expect("the terminal");
        let rep = (*s.query().get::<ew_derive::MainRep>(Id::from_uuid(d))).expect("drawn");
        let (cmd, _) = onto(&mut s, rep, folio).expect("a place");
        shares.push(ShareTo {
            reps: cmd.reps,
            page: cmd.page,
            delta: cmd.delta,
            number: None,
            title: Default::default(),
        });
        keep = cmd.keep;
    }
    let cmd = MoveShares {
        shares,
        keep,
        retitle: Vec::new(),
        left_title: Default::default(),
    };
    let r = s.execute(&cmd).expect("the move");
    assert_eq!(faults(&s), before);
    assert!(says_its_new_faults(&s, &found, &r).is_empty());
}

/// A push button on `page`, drawn by a symbol a person made: the starter's in a library of one's own, in a box of its
/// own; its device.
fn own_button(s: &mut Session, page: &str, across: i64) -> Uuid {
    let key = "ew.iec.pushbutton-no@qet10";
    let part = library_part(s, "EW-GEN-PB-1");
    let starter = s.starter_symbol_copy(key).expect("a starter symbol").to_string();
    let embed = s.starter_embed_part(part, key).expect("the closure resolves");
    let mut copies = embed.expect("documents to bring").copies;
    let doc = (copies.iter_mut().find(|c| c["id"] == json!(starter))).expect("the symbol");
    let library = Uuid::from_u128(0x5e47_0000_0000_4000_8000_0000_0000_0d01);
    let item = Uuid::from_u128(0x5e47_0000_0000_4000_8000_0000_0000_0d02);
    let own: Id<ew_schema::SymbolDef> = ew_ids::v5::lib_copy_id(library, item);
    doc["id"] = json!(own.to_string());
    doc["library_id"] = json!(library.to_string());
    doc["item_id"] = json!(item.to_string());
    let side = |from: [i64; 2], to: [i64; 2]| json!({"line": {"from": from, "to": to, "stroke": {"pen": {"width": 264_583}}}});
    let (x0, x1, y0, y1) = (-3_968_750, 1_058_333, 1_322_917, 6_614_583);
    let graphics = doc["graphics"].as_array_mut().expect("the graphics");
    graphics.extend([
        side([x0, y0], [x1, y0]),
        side([x1, y0], [x1, y1]),
        side([x1, y1], [x0, y1]),
        side([x0, y1], [x0, y0]),
    ]);
    let parsed = ew_schema::LibDocument::from_value(doc.clone()).expect("a symbol document");
    let hash = ew_format::library_copy_hash(&parsed).expect("a known kind");
    doc["sha256"] = json!(ew_schema::Sha256(hash).to_string());
    if s.query().symbols().get(own).is_some() {
        copies.clear();
    }
    let target = json!({"from_part": {"letter": "S", "template": 0, "part": part.to_string()}});
    let r = run_cmd(
        s,
        "device.place",
        json!({"page": page, "symbol": own.to_string(), "pos": [across, 30 * STEP], "target": target,
            "copies": copies}),
    );
    let made = r.created.iter().find(|k| k.0 == ew_schema::Kind::Device);
    made.expect("the button").1.as_uuid()
}

/// A strip's terminals on the first page of a project of one's own, each wired down to a push button, the wires cores
/// of one cable; the buttons' symbols and an empty second page.
struct Cable {
    s: Session,
    buttons: Vec<Id<Representation>>,
    /// The first page's folio.
    folio: String,
    page: String,
}

impl Cable {
    fn new(seed: u64) -> Cable {
        let mut s = common::new_project(seed);
        let page = common::first_page(&s).to_string();
        let folio = s.schematic_folios().remove(0);
        let strip = common::made(&run_cmd(
            &mut s,
            "device.create",
            json!({"letter": "X", "strip": {}}),
        ));
        let (mut buttons, mut cores) = (Vec::new(), Vec::new());
        for n in 1..=3i64 {
            // Two steps of the grid apart, a third of STEP each, to the nearest nanometre.
            let across = 6 * STEP + (2 * n * STEP + 1) / 3;
            let terminal = place(
                &mut s,
                "EW-GEN-TRM-1",
                "ew.iec.terminal@qet10",
                json!({"new_terminal": {"strip": strip.to_string(), "designation": n.to_string()}}),
                across,
            );
            let button = own_button(&mut s, &page, across);
            let drawn = |s: &Session, d: Uuid| {
                (*s.query().get::<ew_derive::MainRep>(Id::from_uuid(d))).expect("drawn")
            };
            // [`place`] sets both on one line below the page: the terminals go high on it, the buttons under them.
            let rep = drawn(&s, button);
            for (rep, up) in [(drawn(&s, terminal), 24), (rep, 20)] {
                run_cmd(
                    &mut s,
                    "rep.move",
                    json!({"reps": [rep.to_string()], "delta": [0, -up * STEP]}),
                );
            }
            let (a, b) = (function_of(&s, terminal), function_of(&s, button));
            let tables = s.page_tables(&folio).expect("the page");
            let at = |f: Uuid, idx: u16| {
                let c = tables.cps.iter().find(|c| c.function == f && c.idx == idx);
                let (x, y) = c.expect("a pin").at;
                [x, y]
            };
            let route = [at(a, 1), at(b, 0)];
            let wire = common::made(&run_cmd(
                &mut s,
                "connection.draw",
                json!({"a": cp(a, 1), "b": cp(b, 0), "page": page, "route": route}),
            ));
            buttons.push(rep);
            cores.push(json!({"core": n.to_string(), "wires": [wire.to_string()]}));
        }
        run_cmd(&mut s, "cable.create", json!({"conductors": cores}));
        let page = common::made(&run_cmd(&mut s, "page.create", json!({"number": 2}))).to_string();
        Cable {
            s,
            buttons,
            folio,
            page,
        }
    }

    /// The move of `reps` to the second page, or with `new` to a page of its own.
    fn moved(&mut self, reps: &[Id<Representation>], new: bool) -> Receipt {
        let s = &mut self.s;
        let form = |key: &str| s.starter_symbol_copy(key).expect("a starter symbol").to_string();
        let keys = ["ew.gen.ip@qet10", "ew.gen.ip-target@qet10"];
        let mut copies: Vec<Value> = Vec::new();
        for c in keys
            .iter()
            .filter_map(|k| s.starter_embed(k))
            .flat_map(|e| e.copies)
        {
            if !copies.contains(&c) {
                copies.push(c);
            }
        }
        let keep = json!({"source": form(keys[0]), "target": form(keys[1]), "copies": copies});
        let reps: Vec<String> = reps.iter().map(ToString::to_string).collect();
        if new {
            return run_cmd(s, "rep.move_to_new_page", json!({"reps": reps, "keep": keep}));
        }
        let params = json!({"reps": reps, "delta": [0, 0], "page": self.page, "keep": keep});
        let mut cmd: MoveReps = serde_json::from_value(params).expect("the parameters");
        cmd.delta = s.landing(&cmd).expect("a place").delta;
        s.execute(&cmd).expect("the move")
    }
}

/// How many core names page `page` prints at the wires its marks cross.
fn names(page: &DraftPage) -> usize {
    let at_a_wire = |p: &&Piece| matches!(p.anchor, Anchor::Crossing(_)) && p.text.is_some();
    (page.marks.iter())
        .filter_map(|m| Some((m.follow.as_ref()?, ew_drafting::marks::anchors(page, m)?)))
        .map(|(f, a)| {
            (f.pieces.iter().filter(at_a_wire))
                .filter(|p| matches!(p.anchor, Anchor::Crossing(w) if a.crossings.contains_key(&w)))
                .count()
        })
        .sum()
}

/// A core cut on the far side of its cable's mark still crosses it and prints its name there, its point's arrow off
/// the mark: to a page that is there and to a new one, one symbol and several.
#[test]
fn a_cut_core_keeps_its_cables_mark() {
    for (seed, new, n) in [
        (6101, false, 1),
        (6102, false, 3),
        (6103, true, 1),
        (6104, true, 2),
    ] {
        let mut c = Cable::new(seed);
        let folio = c.folio.clone();
        let (before, found) = (faults(&c.s), findings(&c.s));
        let was = crossed(&c.s, &folio);
        assert_eq!(was.len(), 3, "each core crosses the mark");
        let reps = c.buttons[..n].to_vec();
        let r = c.moved(&reps, new);
        let page = draft(&c.s, &folio);
        assert_eq!(crossed(&c.s, &folio).len(), 3, "{n} moved, new page {new}");
        assert_eq!(page.marks.len(), 1);
        assert_eq!(names(&page), 3, "each core's name at the mark");
        let mark = page.marks[0].line;
        for p in &page.parts {
            let b = p.bounds();
            assert!(
                b.x1 <= mark.x0 || mark.x1 <= b.x0 || b.y1 <= mark.y0 || mark.y1 <= b.y0,
                "{b:?} on the mark {mark:?}"
            );
        }
        assert_eq!(
            faults(&c.s).values().sum::<usize>(),
            before.values().sum::<usize>()
        );
        assert!(says_its_new_faults(&c.s, &found, &r).is_empty());
    }
}
