// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The interruption points of a move to another page are chosen on the pages as they print (docs/design/
//! 06a-by-hand.md §6.1): a move to a clear place adds no fault to what either page draws, a cut wire goes on
//! crossing its cable's mark, a cable's mark follows its cores, and what no place clears is said, counted as the page's
//! own rules find it.

use std::collections::{BTreeMap, BTreeSet};

use crate::common::{self, library_part, run_cmd};
use crate::landing_fences::onto;
use crate::lists_through_terminals::{STEP, cp, function_of, place};
use ew_api::commands::{MoveReps, MoveRepsToNewPage, MoveShares, ShareTo};
use ew_api::{Origin, Receipt, Session, SessionOptions};
use ew_drafting::{Anchor, DraftPage, MarkId, Piece, WireId};
use ew_ids::{Id, Uuid};
use ew_schema::{Connection, ConnectionKind, Device, Representation};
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
    let of = |f: &String| s.page_draft(f).map(|p| ew_drafting::move_faults(&p));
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
/// along a wire, a joint that is none or of four wires, a text on a text or a symbol, a symbol on a symbol, a wire
/// through a terminal's pins.
pub(crate) fn findings(s: &Session) -> BTreeMap<String, usize> {
    const RULES: [&str; 10] = [
        "EW-TERM-006",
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
    terminals: Vec<Id<Representation>>,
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
        let (mut buttons, mut terminals, mut cores) = (Vec::new(), Vec::new(), Vec::new());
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
            terminals.push(drawn(&s, terminal));
            buttons.push(drawn(&s, button));
            for (rep, up) in [
                (terminals[terminals.len() - 1], 24),
                (buttons[buttons.len() - 1], 20),
            ] {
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
            cores.push(json!({"core": n.to_string(), "wires": [wire.to_string()]}));
        }
        run_cmd(&mut s, "cable.create", json!({"conductors": cores}));
        let page = common::made(&run_cmd(&mut s, "page.create", json!({"number": 2}))).to_string();
        Cable {
            s,
            buttons,
            terminals,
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

/// The symbols of the devices `tags` on page `folio`.
fn of_devices(s: &Session, folio: &str, tags: &[&str]) -> Vec<Id<Representation>> {
    let devices: Vec<Uuid> = (tags.iter())
        .map(|t| s.resolve_reference(&format!("tag:{t}")).expect("the device"))
        .collect();
    (s.page_tables(folio).expect("the page").reps.iter())
        .filter(|r| r.device.is_some_and(|d| devices.contains(&d)))
        .map(|r| Id::from_uuid(r.id))
        .collect()
}

/// `reps` moved to page `folio`, at the place found for them there, or without one to a new page.
fn moved(s: &mut Session, reps: &[Id<Representation>], folio: Option<&str>) -> Receipt {
    let (mut cmd, _) = onto(s, reps[0], folio.unwrap_or("105")).expect("a place");
    cmd.reps = reps.to_vec();
    if folio.is_some() {
        cmd.delta = ew_units::Pt2::ORIGIN;
        cmd.delta = s.landing(&cmd).expect("a place").delta;
        return s.execute(&cmd).expect("the move");
    }
    let new = MoveRepsToNewPage {
        reps: cmd.reps,
        title: Default::default(),
        number: None,
        items: Vec::new(),
        new_section: None,
        keep: cmd.keep,
    };
    s.execute(&new).expect("the move")
}

/// The cores drawn on some page that no mark of that page names there.
fn nameless(s: &Session) -> BTreeSet<Uuid> {
    let q = s.query();
    let core = |w: &Uuid| {
        (q.connections().get(Id::from_uuid(*w))).is_some_and(|c| matches!(c.kind, ConnectionKind::Core(_)))
    };
    (s.schematic_folios().iter())
        .flat_map(|f| {
            let named: BTreeSet<Uuid> = crossed(s, f).into_iter().map(|(_, w)| w.0).collect();
            let wires = draft(s, f).wires.into_iter().map(|w| w.id.0);
            wires
                .filter(|w| core(w) && !named.contains(w))
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The pages with a mark of the cable `cable` that prints its type.
fn marked(s: &Session, cable: Id<Device>) -> BTreeSet<String> {
    let q = s.query();
    let of = |c: Id<Connection>| match &q.connections().get(c)?.kind {
        ConnectionKind::Core(k) => Some(q.conductors().get(*k)?.cable),
        _ => None,
    };
    (q.page_items().iter())
        .filter_map(|(_, i)| Some((i.page, ew_derive::cable_mark(&q, i)?)))
        .filter(|(_, m)| !m.kind.is_empty() && m.cores.iter().all(|(c, _)| of(*c) == Some(cable)))
        .map(|(p, _)| ew_derive::folio_label(q.pages().get(p).expect("the page")))
        .collect()
}

/// Doc 08 §7.2, doc 06a §6.1 rule 9: a cable's mark follows its cores. A sensor moved with its terminals takes its
/// cable's mark along and leaves none; moved alone it leaves the cores marked on both pages; so to a page that is there
/// and to a new one. No core is left without a name, the page reached is no worse, and one Undo gives all back.
#[test]
fn a_cables_mark_follows_its_cores_to_another_page() {
    let whole = ["-104B1", "-X1041:1", "-X1041:2"];
    for hold_texts in [false, true] {
        for (tags, to) in [
            (&whole[..], Some("102")),
            (&whole[..], None),
            (&whole[..2], None),
            (&whole[..1], Some("102")),
            (&whole[..1], None),
        ] {
            let mut s = sample(hold_texts);
            let (before, found, bare) = (faults(&s), findings(&s), nameless(&s));
            let drawn = ["102", "104"].map(|f| draft(&s, f));
            let cable = Id::from_uuid(s.resolve_reference("tag:-104W1").expect("the cable"));
            assert_eq!(marked(&s, cable), BTreeSet::from(["104".into()]));
            let reps = of_devices(&s, "104", tags);
            assert_eq!(reps.len(), tags.len());
            let r = moved(&mut s, &reps, to);
            let new = to.unwrap_or("104.1").to_owned();
            assert_eq!(nameless(&s), bare, "{tags:?} to {new}");
            let stays = (tags.len() < 3).then(|| "104".to_owned());
            let on: BTreeSet<String> = stays.into_iter().chain([new.clone()]).collect();
            assert_eq!(marked(&s, cable), on, "{tags:?} to {new}");
            assert_eq!(
                faults(&s)[&new],
                before.get(&new).copied().unwrap_or(0),
                "{tags:?} to {new}"
            );
            says_its_new_faults(&s, &found, &r);
            let lost = |t: &ew_api::Text| t.key().starts_with("notice-move-mark");
            assert!(!r.outcome.notices.iter().any(lost), "{:?}", r.outcome.notices);
            s.undo(&Origin::Gui).expect("undo");
            assert_eq!(["102", "104"].map(|f| draft(&s, f)), drawn, "one Undo");
        }
    }
}

/// So does the mark of a cable of one's own, at a strip and symbols one made oneself: moved whole each core crosses a
/// mark on the page reached and prints its name there, and the page left keeps no mark.
#[test]
fn a_cable_of_ones_own_moved_whole_takes_its_mark_along() {
    for (seed, new) in [(6201, false), (6202, true)] {
        let mut c = Cable::new(seed);
        let reps = [c.buttons.clone(), c.terminals.clone()].concat();
        c.moved(&reps, new);
        assert!(draft(&c.s, &c.folio).marks.is_empty());
        let folios = c.s.schematic_folios();
        let reached = (folios.iter())
            .find(|f| !draft(&c.s, f).marks.is_empty())
            .expect("a mark");
        assert_eq!(crossed(&c.s, reached).len(), 3);
        assert_eq!(names(&draft(&c.s, reached)), 3);
        assert_eq!(nameless(&c.s), BTreeSet::new());
        assert!(faults(&c.s).values().all(|n| *n == 0));
    }
}

/// The points of a PLC card moved to a new page stand inside the frame of the page the move makes.
#[test]
fn the_points_on_a_new_page_stand_inside_its_frame() {
    let mut s = sample(true);
    for card in ["-104A1-A1", "-104A1-A2"] {
        let rep = of_devices(&s, "104", &[card])[0];
        moved(&mut s, &[rep], None);
        let page = draft(&s, "104.1");
        assert!(page.parts.len() > 1, "its points");
        for p in &page.parts {
            assert!(
                page.area.holds(p.bounds()),
                "{rep}: {:?} outside {:?}",
                p.bounds(),
                page.area
            );
        }
        assert_eq!(faults(&s)["104.1"], 0);
        s.undo(&Origin::Gui).expect("undo");
    }
}

/// The page left is judged with the texts the window holds there (rule 3): the card's neighbour's point goes where the
/// kept type of the cable's mark leaves it room.
#[test]
fn a_page_whose_texts_are_held_is_judged_with_them() {
    let mut s = sample(true);
    let before = faults(&s);
    let reps: Vec<Id<Representation>> = (["-104A1-A1", "-X1041:2"].iter())
        .map(|t| of_devices(&s, "104", &[t])[0])
        .collect();
    moved(&mut s, &reps, None);
    assert_eq!(faults(&s)["104"], before["104"]);
}

/// A page that had faults is asked to be no worse than it was (rule 5): with a text over the symbol that moves away its
/// points keep the places nearest to where the wires left, which without that text they would leave.
#[test]
fn a_page_with_faults_is_asked_to_be_no_worse() {
    let points = |text: bool| {
        let mut s = sample(true);
        let rep = of_devices(&s, "102", &["-102F1"])[0];
        if text {
            let at = s.query().reps().get(rep).expect("the breaker").pos;
            let page = s.page_tables("102").expect("the page").page.to_string();
            let kind = json!({"free_text": {"text": "WWWWWW", "at": [at.x.0, at.y.0]}});
            run_cmd(&mut s, "item.place", json!({"page": page, "kind": kind}));
        }
        let (was, before) = (faults(&s)["102"], draft(&s, "102"));
        moved(&mut s, &[rep], None);
        let now = draft(&s, "102");
        let new = now
            .parts
            .into_iter()
            .filter(|p| !before.parts.iter().any(|b| b.id == p.id));
        (was, faults(&s)["102"], new.map(|p| p.at).collect::<BTreeSet<_>>())
    };
    let ((none, clear, far), (some, kept, near)) = (points(false), points(true));
    assert_eq!((none, clear), (0, 0));
    assert!(0 < kept && kept <= some, "{kept} of {some}");
    assert_ne!(near, far);
}

/// A core that no place gives a mark is said (rule 7): the line of a wire on a coarser grid is not drawn, so no mark
/// crosses it, and Check project names the wire that has no line. In English and in Dutch, the count first.
#[test]
fn a_core_with_no_place_for_a_mark_is_said_and_named() {
    let mut s = sample(true);
    let page = s.page_tables("104").expect("the page").page.to_string();
    run_cmd(
        &mut s,
        "page.set_grid",
        json!({"page": page, "grid": {"num": 5_000_000, "den": 1}}),
    );
    let bare = nameless(&s);
    let rep = of_devices(&s, "104", &["-201B1"])[0];
    let r = moved(&mut s, &[rep], None);
    let lost: BTreeSet<Uuid> = nameless(&s).difference(&bare).copied().collect();
    let undrawn: Vec<String> = {
        let q = s.query();
        let run = s.check(&ew_api::checks::PRE_DELIVERY, ew_api::checks::CheckMode::Online);
        let of = |f: &ew_api::checks::Finding| {
            (f.rule == "EW-CORE-073").then(|| f.targets.iter().map(|t| t.id.to_string()).collect::<Vec<_>>())
        };
        let named: Vec<String> = run.findings.iter().filter_map(of).flatten().collect();
        let route = |w: &Uuid| {
            q.connections()
                .get(Id::from_uuid(*w))
                .expect("the core")
                .route
                .len()
        };
        assert!(!lost.is_empty() && lost.iter().all(|w| route(w) == 0), "{lost:?}");
        named
    };
    for w in &lost {
        assert!(undrawn.contains(&w.to_string()), "{w} in {undrawn:?}");
    }
    let said: Vec<String> = (r.outcome.notices.iter())
        .filter(|t| t.key().starts_with("notice-move-mark"))
        .flat_map(|t| [t.english(), ew_api::catalogue().text_or_english(t, "nl-NL")])
        .collect();
    // On page 104 `page.set_grid` already cleared every route before the move, and by doc 06 §3.6 a wire without a
    // route is not asked; on page 104.1 rule 4 found no place for the two new unrouted cores.
    assert_eq!(
        said,
        [
            "2 wires on page 104.1 no longer cross a mark that names them: lead them across their mark, or draw a mark across them",
            "2 draden op pagina 104.1 kruisen geen markering meer die ze noemt: leid ze over hun markering, of teken er een markering overheen",
        ]
    );
    assert_eq!(lost.len(), 3);
}

/// Rule 1: with a text over the wire between the moved button and its cable's mark, the places clear of it lie past the
/// mark or beside the wire. The point takes one from which the wire still crosses that mark.
#[test]
fn a_point_never_leaves_its_mark_for_a_clearer_place() {
    let mut c = Cable::new(6301);
    let page = draft(&c.s, &c.folio);
    let was = crossed(&c.s, &c.folio);
    let button = page
        .parts
        .iter()
        .find(|p| p.id.0 == c.buttons[0].as_uuid())
        .expect("drawn")
        .bounds();
    let mark = page.marks[0].line;
    let ticks = ew_api::routing::Ticks::of(ew_units::Grid::QET_10PX);
    let home = c.s.page_tables(&c.folio).expect("the page").page.to_string();
    // A block of text from the mark's line down to the button, wider than the places beside the wire.
    let at = [button.x0 - 160, mark.y1 + 30].map(|t| ticks.nm(t));
    let kind = json!({"free_text": {"text": "WWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWW", "at": at}});
    run_cmd(&mut c.s, "item.place", json!({"page": home, "kind": kind}));
    let reps = [c.buttons[0]];
    c.moved(&reps, false);
    assert_eq!(crossed(&c.s, &c.folio), was);
}

/// Rule 7 counts what Check project names: a text wider than the page, which stands outside its drawing area wherever it
/// is set, is none of its findings and is not said.
#[test]
fn a_text_outside_the_drawing_area_is_not_said() {
    let mut s = sample(true);
    let device = s.resolve_reference("tag:-104B1").expect("the sensor").to_string();
    let wide = json!({"en": "W".repeat(200)});
    run_cmd(
        &mut s,
        "fields.set",
        json!({"kind": "device", "targets": [device], "path": "function_text", "value": wide}),
    );
    let found = findings(&s);
    let rep = of_devices(&s, "104", &["-104B1"])[0];
    let r = moved(&mut s, &[rep], Some("102"));
    let outside = ew_drafting::measure(&draft(&s, "102")).findings.texts_outside;
    assert!(!outside.is_empty());
    says_its_new_faults(&s, &found, &r);
}

/// The count said is Check project's where a page gets a terminal that lies on a wire too, which it names once whatever
/// pins the wire runs through.
#[test]
fn a_terminal_on_a_wire_is_counted_as_check_project_names_it() {
    let mut s = sample(true);
    let found = findings(&s);
    let reps: Vec<Id<Representation>> = (["-103M1", "-X1031:V", "-X1031:U"].iter())
        .map(|t| of_devices(&s, "103", &[t])[0])
        .collect();
    let r = moved(&mut s, &reps, Some("104"));
    let run = s.check(&ew_api::checks::PRE_DELIVERY, ew_api::checks::CheckMode::Online);
    assert!(run.findings.iter().any(|f| f.rule == "EW-TERM-006"));
    assert_eq!(says_its_new_faults(&s, &found, &r).len(), 1);
}

/// Three plain wires between three terminals and three own buttons on page 1, annotated with one `marker.place`
/// ("2.5 BK BU WH"), and an empty page 2.
fn annotated_three_wires(seed: u64) -> (Cable, Uuid) {
    let mut s = common::new_project(seed);
    let page = common::first_page(&s).to_string();
    let folio = s.schematic_folios().remove(0);
    let strip = common::made(&run_cmd(
        &mut s,
        "device.create",
        json!({"letter": "X", "strip": {}}),
    ));
    let (mut buttons, mut terminals, mut wires) = (Vec::new(), Vec::new(), Vec::new());
    let mut mid_y = 0i64;
    let mut mid_x = 0i64;
    for n in 1..=3i64 {
        let across = 6 * STEP + (2 * n * STEP + 1) / 3;
        let terminal = place(
            &mut s,
            "EW-GEN-TRM-1",
            "ew.iec.terminal@qet10",
            json!({"new_terminal": {"strip": strip.to_string(), "designation": n.to_string()}}),
            across,
        );
        let button = own_button(&mut s, &page, across);
        let drawn =
            |s: &Session, d: Uuid| (*s.query().get::<ew_derive::MainRep>(Id::from_uuid(d))).expect("drawn");
        terminals.push(drawn(&s, terminal));
        buttons.push(drawn(&s, button));
        for (rep, up) in [
            (terminals[terminals.len() - 1], 24),
            (buttons[buttons.len() - 1], 20),
        ] {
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
        let (p0, p1) = (at(a, 1), at(b, 0));
        if n == 2 {
            mid_x = p0[0];
            mid_y = (p0[1] + p1[1]) / 2;
        }
        let wire = common::made(&run_cmd(
            &mut s,
            "connection.draw",
            json!({"a": cp(a, 1), "b": cp(b, 0), "page": page, "route": [p0, p1]}),
        ));
        wires.push(wire.to_string());
    }
    let marker = common::made(&run_cmd(
        &mut s,
        "marker.place",
        json!({
            "page": page,
            "connections": wires,
            "at": [mid_x, mid_y],
            "csa": "2.5",
            "colours": [["BK"], ["BU"], ["WH"]],
        }),
    ));
    let page2 = common::made(&run_cmd(&mut s, "page.create", json!({"number": 2}))).to_string();
    (
        Cable {
            s,
            buttons,
            terminals,
            folio,
            page: page2,
        },
        marker,
    )
}

/// Major A: a person's wire annotation across three wires goes along when all three wires move and chooses its place on
/// the drawn page; when only two of the three move, the annotation stays with the third and rule 7's sentence says the
/// two wires on the target page no longer cross a mark that names them. Both undo in one step.
#[test]
fn a_wire_annotation_follows_its_wires_and_says_when_some_leave() {
    // All three wires moved: annotation moves to page 2 and crosses all three wires, printing "2.5 BK BU WH".
    let (mut c, marker_id) = annotated_three_wires(6401);
    let before = ["1", "2"].map(|f| draft(&c.s, f));
    let all = [c.buttons.clone(), c.terminals.clone()].concat();
    let r = c.moved(&all, false);
    assert!(draft(&c.s, "1").marks.is_empty(), "gone from page 1");
    assert_eq!(
        crossed(&c.s, "2").len(),
        3,
        "all three wires cross the moved annotation"
    );
    let q = c.s.query();
    let item = q
        .page_items()
        .get(Id::from_uuid(marker_id))
        .expect("the annotation survived");
    assert_eq!(
        ew_derive::group_marker(&q, item).expect("group marker").text,
        "2.5 BK BU WH"
    );
    drop(q);
    assert!(
        !r.outcome
            .notices
            .iter()
            .any(|t| t.key().starts_with("notice-move-mark")),
        "{:?}",
        r.outcome.notices
    );
    assert_eq!(faults(&c.s)["2"], 0);
    c.s.undo(&Origin::Gui).expect("one Undo");
    assert_eq!(["1", "2"].map(|f| draft(&c.s, f)), before);

    // Only two of the three wires moved: annotation stays on page 1 with the third, and page 2 says 2 wires lost it.
    let (mut c, marker_id) = annotated_three_wires(6402);
    let before = ["1", "2"].map(|f| draft(&c.s, f));
    let two = vec![c.buttons[0], c.buttons[1], c.terminals[0], c.terminals[1]];
    let r = c.moved(&two, false);
    assert_eq!(
        crossed(&c.s, "1").len(),
        1,
        "one wire still crosses the annotation on 1"
    );
    let q = c.s.query();
    let item = q
        .page_items()
        .get(Id::from_uuid(marker_id))
        .expect("the annotation stays on page 1");
    let ew_schema::PageItemKind::WireMarker(m) = &item.kind else {
        panic!("a wire marker");
    };
    assert_eq!(m.connections.len(), 1);
    drop(q);
    let said: Vec<String> = r
        .outcome
        .notices
        .iter()
        .filter(|t| t.key().starts_with("notice-move-mark"))
        .flat_map(|t| [t.english(), ew_api::catalogue().text_or_english(t, "nl-NL")])
        .collect();
    assert_eq!(
        said,
        [
            "2 wires on page 2 no longer cross a mark that names them: lead them across their mark, or draw a mark across them",
            "2 draden op pagina 2 kruisen geen markering meer die ze noemt: leid ze over hun markering, of teken er een markering overheen",
        ]
    );
    c.s.undo(&Origin::Gui).expect("one Undo");
    assert_eq!(["1", "2"].map(|f| draft(&c.s, f)), before);
}

/// Row 1: moving all symbols of a wire annotation's three wires on the same page (`steps` as drag / M+arrows, and
/// `delta` as `rep.move`), with the annotation selected or not, carries the annotation by the same displacement once
/// with nothing said; dragging the annotation alone leaves it where put, off its wires too, unsaid.
#[test]
fn same_page_move_carries_wire_annotation_with_its_wires() {
    let (mut c, marker_id) = annotated_three_wires(6411);
    let mid = Id::from_uuid(marker_id);
    let at_of = |s: &Session| match &s.query().page_items().get(mid).expect("marker").kind {
        ew_schema::PageItemKind::WireMarker(m) => m.at,
        _ => panic!("wire marker"),
    };
    let all: Vec<String> = c
        .buttons
        .iter()
        .chain(&c.terminals)
        .map(|r| r.to_string())
        .collect();
    let before_at = at_of(&c.s);
    let before_draft = draft(&c.s, "1");
    // Unselected annotation, step move (drag / M + arrows).
    let r = run_cmd(&mut c.s, "rep.move", json!({"reps": all, "steps": [12, 10]}));
    assert_ne!(
        at_of(&c.s),
        before_at,
        "unselected annotation moved with its wires"
    );
    assert_eq!(crossed(&c.s, "1").len(), 3, "still crosses all three wires");
    assert!(
        !r.outcome
            .notices
            .iter()
            .any(|t| t.key().starts_with("notice-move-mark")),
        "{:?}",
        r.outcome.notices
    );
    // Selected annotation too: must move ONCE, not twice.
    let mid_at = at_of(&c.s);
    let r2 = run_cmd(
        &mut c.s,
        "rep.move",
        json!({"reps": all, "items": [marker_id.to_string()], "steps": [6, 0]}),
    );
    assert_eq!(
        crossed(&c.s, "1").len(),
        3,
        "selected annotation moved once with its wires"
    );
    assert_ne!(at_of(&c.s), mid_at);
    assert!(
        !r2.outcome
            .notices
            .iter()
            .any(|t| t.key().starts_with("notice-move-mark")),
        "{:?}",
        r2.outcome.notices
    );
    // Delta move (`rep.move` without a page).
    let r3 = run_cmd(&mut c.s, "rep.move", json!({"reps": all, "delta": [-STEP, 0]}));
    assert_eq!(crossed(&c.s, "1").len(), 3, "delta move carries annotation");
    assert!(
        !r3.outcome
            .notices
            .iter()
            .any(|t| t.key().starts_with("notice-move-mark")),
        "{:?}",
        r3.outcome.notices
    );
    c.s.undo(&Origin::Gui).expect("undo 3");
    c.s.undo(&Origin::Gui).expect("undo 2");
    c.s.undo(&Origin::Gui).expect("undo 1");
    assert_eq!(draft(&c.s, "1"), before_draft);

    // Dragging the annotation alone off its wires stays where put, unsaid.
    let r4 = run_cmd(
        &mut c.s,
        "rep.move",
        json!({"reps": [], "items": [marker_id.to_string()], "steps": [0, 30]}),
    );
    assert_eq!(crossed(&c.s, "1").len(), 0, "dragged alone off its wires");
    assert!(
        !r4.outcome
            .notices
            .iter()
            .any(|t| t.key().starts_with("notice-move-mark")),
        "dragging annotation alone says nothing: {:?}",
        r4.outcome.notices
    );
}

/// Row 2: moving the symbols of two of three annotated wires on the same page: A stays put while its line still
/// crosses all three, moves to the nearest place crossing all three when one exists, else stays (naming all three)
/// and says the lost-mark sentence in English and Dutch.
#[test]
fn same_page_partial_move_of_annotated_wires_moves_or_says_lost() {
    let (mut c, marker_id) = annotated_three_wires(6412);
    let mid = Id::from_uuid(marker_id);
    let at_of = |s: &Session| match &s.query().page_items().get(mid).expect("marker").kind {
        ew_schema::PageItemKind::WireMarker(m) => m.at,
        _ => panic!("wire marker"),
    };
    let two: Vec<String> = [c.buttons[0], c.buttons[1], c.terminals[0], c.terminals[1]]
        .iter()
        .map(|r| r.to_string())
        .collect();
    let start_at = at_of(&c.s);

    // 1. Small move where A still crosses all three: A does not move, nothing said.
    let r = run_cmd(&mut c.s, "rep.move", json!({"reps": two, "steps": [0, 2]}));
    assert_eq!(at_of(&c.s), start_at, "A does not move while crossing all three");
    assert_eq!(crossed(&c.s, "1").len(), 3);
    assert!(
        !r.outcome
            .notices
            .iter()
            .any(|t| t.key().starts_with("notice-move-mark")),
        "{:?}",
        r.outcome.notices
    );
    c.s.undo(&Origin::Gui).expect("undo");

    // 2. Move past A while wires still share an overlap: A moves to nearest overlap crossing all three, nothing said.
    let r = run_cmd(&mut c.s, "rep.move", json!({"reps": two, "steps": [0, 8]}));
    assert_ne!(at_of(&c.s), start_at, "A moved to the shared overlap");
    assert_eq!(crossed(&c.s, "1").len(), 3, "A crosses all three in the overlap");
    assert!(
        !r.outcome
            .notices
            .iter()
            .any(|t| t.key().starts_with("notice-move-mark")),
        "{:?}",
        r.outcome.notices
    );
    c.s.undo(&Origin::Gui).expect("undo");

    // 3. Move past wire 3 so no line crosses all three: A stays (naming all three) and says 2 wires lost their mark.
    let before = draft(&c.s, "1");
    let r = run_cmd(&mut c.s, "rep.move", json!({"reps": two, "steps": [0, 20]}));
    assert_eq!(at_of(&c.s), start_at, "A stays where it was");
    let listed = match &c.s.query().page_items().get(mid).expect("marker").kind {
        ew_schema::PageItemKind::WireMarker(m) => m.connections.len(),
        _ => panic!("wire marker"),
    };
    assert_eq!(listed, 3, "A still names all three wires");
    assert_eq!(crossed(&c.s, "1").len(), 1, "only the unmoved wire crosses A");
    let said: Vec<String> = r
        .outcome
        .notices
        .iter()
        .filter(|t| t.key().starts_with("notice-move-mark"))
        .flat_map(|t| [t.english(), ew_api::catalogue().text_or_english(t, "nl-NL")])
        .collect();
    assert_eq!(
        said,
        [
            "2 wires on page 1 no longer cross a mark that names them: lead them across their mark, or draw a mark across them",
            "2 draden op pagina 1 kruisen geen markering meer die ze noemt: leid ze over hun markering, of teken er een markering overheen",
        ]
    );
    c.s.undo(&Origin::Gui).expect("undo");
    assert_eq!(draft(&c.s, "1"), before);
}

/// Row 3: moving the symbols at one end of annotated wires or cable cores on the same page moves A or M to the
/// nearest place crossing all three when the shortened wires leave its old line.
#[test]
fn same_page_one_end_move_keeps_annotation_and_cable_mark_on_wires() {
    // Wire annotation: move top terminals down past A's old line.
    let (mut c, marker_id) = annotated_three_wires(6413);
    let mid = Id::from_uuid(marker_id);
    let start_at = match &c.s.query().page_items().get(mid).expect("marker").kind {
        ew_schema::PageItemKind::WireMarker(m) => m.at,
        _ => panic!("wire marker"),
    };
    let tops: Vec<String> = c.terminals.iter().map(|r| r.to_string()).collect();
    let before = draft(&c.s, "1");
    let r = run_cmd(&mut c.s, "rep.move", json!({"reps": tops, "steps": [0, 8]}));
    let new_at = match &c.s.query().page_items().get(mid).expect("marker").kind {
        ew_schema::PageItemKind::WireMarker(m) => m.at,
        _ => panic!("wire marker"),
    };
    assert_ne!(new_at, start_at, "annotation followed shortened wires");
    assert_eq!(crossed(&c.s, "1").len(), 3, "all three wires still cross A");
    assert!(
        !r.outcome
            .notices
            .iter()
            .any(|t| t.key().starts_with("notice-move-mark")),
        "{:?}",
        r.outcome.notices
    );
    c.s.undo(&Origin::Gui).expect("undo");
    assert_eq!(draft(&c.s, "1"), before);

    // Cable mark: move top terminals down past M's old line.
    let mut c = Cable::new(6414);
    let tops: Vec<String> = c.terminals.iter().map(|r| r.to_string()).collect();
    let before = draft(&c.s, "1");
    let r = run_cmd(&mut c.s, "rep.move", json!({"reps": tops, "steps": [0, 8]}));
    assert_eq!(crossed(&c.s, "1").len(), 3, "all three cores still cross M");
    assert_eq!(names(&draft(&c.s, "1")), 3, "all three core names printed");
    assert!(
        !r.outcome
            .notices
            .iter()
            .any(|t| t.key().starts_with("notice-move-mark")),
        "{:?}",
        r.outcome.notices
    );
    c.s.undo(&Origin::Gui).expect("undo");
    assert_eq!(draft(&c.s, "1"), before);
}

/// Row 4: moving all symbols of a cable's cores (or both ends of a bus line) on the same page carries the cable mark
/// with its dragged `tag_at`, once whether M is selected or not, with nothing said.
#[test]
fn same_page_move_carries_cable_mark_and_bus_mark_with_tag() {
    let mut c = Cable::new(6415);
    let mark_id =
        c.s.query()
            .page_items()
            .iter()
            .find(|(_, i)| i.kind.wire_marker().is_some())
            .map(|(id, _)| id)
            .expect("cable mark");
    // Give the cable mark a dragged tag offset.
    let offset = [5_000_000i64, -3_000_000i64];
    run_cmd(
        &mut c.s,
        "fields.set",
        json!({"kind": "page_item", "targets": [mark_id.to_string()], "path": "kind.wire_marker.tag_at", "value": offset}),
    );
    let state = |s: &Session| match &s.query().page_items().get(mark_id).expect("mark").kind {
        ew_schema::PageItemKind::WireMarker(m) => (m.at, m.tag_at),
        _ => panic!("wire marker"),
    };
    let (at0, tag0) = state(&c.s);
    let all: Vec<String> = c
        .buttons
        .iter()
        .chain(&c.terminals)
        .map(|r| r.to_string())
        .collect();
    // Unselected mark.
    let r = run_cmd(&mut c.s, "rep.move", json!({"reps": all, "steps": [12, 10]}));
    let (at1, tag1) = state(&c.s);
    assert_ne!(at1, at0, "unselected cable mark moved with its cores");
    assert_eq!(tag1, tag0, "dragged tag offset kept");
    assert_eq!(crossed(&c.s, "1").len(), 3, "all three cores cross mark");
    assert_eq!(names(&draft(&c.s, "1")), 3, "all three core names printed");
    assert!(
        !r.outcome
            .notices
            .iter()
            .any(|t| t.key().starts_with("notice-move-mark")),
        "{:?}",
        r.outcome.notices
    );
    // Selected mark too: moves once, not twice.
    let r2 = run_cmd(
        &mut c.s,
        "rep.move",
        json!({"reps": all, "items": [mark_id.to_string()], "steps": [4, 0]}),
    );
    assert_eq!(crossed(&c.s, "1").len(), 3, "selected cable mark moved once");
    assert!(
        !r2.outcome
            .notices
            .iter()
            .any(|t| t.key().starts_with("notice-move-mark")),
        "{:?}",
        r2.outcome.notices
    );

    // Bus line on page 105: moving all symbols on 105 carries the unselected bus cable mark.
    let mut s = sample(true);
    let p105 = s.page_tables("105").expect("105").page;
    let bus_line = s
        .query()
        .idx()
        .connections_by_page(Id::from_uuid(p105))
        .find(|id| {
            s.query()
                .connections()
                .get(*id)
                .is_some_and(|c| matches!(c.kind, ConnectionKind::Bus(_)))
        })
        .expect("bus line");
    run_cmd(
        &mut s,
        "bus.cable.set",
        json!({"lines": [bus_line.to_string()], "create": {"letter": "W"}}),
    );
    let bus_mark = s
        .query()
        .idx()
        .page_items_by_page(Id::from_uuid(p105))
        .find(|id| {
            s.query()
                .page_items()
                .get(*id)
                .is_some_and(|i| i.kind.wire_marker().is_some())
        })
        .expect("bus cable mark");
    let bus_at0 = match &s.query().page_items().get(bus_mark).expect("mark").kind {
        ew_schema::PageItemKind::WireMarker(m) => m.at,
        _ => panic!("wire marker"),
    };
    let reps_105: Vec<String> = s
        .page_tables("105")
        .unwrap()
        .reps
        .iter()
        .map(|r| r.id.to_string())
        .collect();
    run_cmd(&mut s, "rep.move", json!({"reps": reps_105, "steps": [0, 8]}));
    let bus_at1 = match &s.query().page_items().get(bus_mark).expect("mark").kind {
        ew_schema::PageItemKind::WireMarker(m) => m.at,
        _ => panic!("wire marker"),
    };
    assert_ne!(
        bus_at1, bus_at0,
        "unselected bus cable mark moved with its bus line"
    );
    assert_eq!(crossed(&s, "105").len(), 1, "bus line still crosses its mark");
}

/// Row 5: moving one core's symbols off its cable mark on the same page leaves M on the remaining two cores (with no
/// second mark on them) and gives the moved core a further mark of the cable, with nothing said; one Undo restores.
#[test]
fn same_page_partial_cable_move_gives_moved_core_a_further_mark() {
    let mut c = Cable::new(6416);
    let before = draft(&c.s, "1");
    let one: Vec<String> = [c.buttons[0], c.terminals[0]]
        .iter()
        .map(|r| r.to_string())
        .collect();
    let r = run_cmd(&mut c.s, "rep.move", json!({"reps": one, "steps": [0, 20]}));
    let marks_on_1: Vec<_> =
        c.s.query()
            .page_items()
            .iter()
            .filter_map(|(_, i)| i.kind.wire_marker().map(|m| m.connections.len()))
            .collect();
    assert_eq!(
        marks_on_1.len(),
        2,
        "original mark + further mark for moved core: {marks_on_1:?}"
    );
    let mut counts = marks_on_1;
    counts.sort_unstable();
    assert_eq!(
        counts,
        [1, 2],
        "2 unmoved cores in M, 1 moved core in further mark"
    );
    assert_eq!(
        crossed(&c.s, "1").len(),
        3,
        "every core crosses a mark of the cable"
    );
    assert_eq!(names(&draft(&c.s, "1")), 3, "every core prints its name");
    assert_eq!(nameless(&c.s), BTreeSet::new(), "no bare core");
    assert!(
        !r.outcome
            .notices
            .iter()
            .any(|t| t.key().starts_with("notice-move-mark")),
        "{:?}",
        r.outcome.notices
    );
    c.s.undo(&Origin::Gui).expect("one Undo");
    assert_eq!(draft(&c.s, "1"), before);
}

/// A core that a person's annotation lists beside plain wires has a mark of its cable as well: it gets one where the
/// wire becomes a core, and takes one along to another page. The annotation counted as its mark, and the page then named
/// the cable nowhere.
#[test]
fn a_core_beside_plain_wires_in_an_annotation_has_a_mark_of_its_cable() {
    let (mut c, marker_id) = annotated_three_wires(6430);
    let listed = |s: &Session| {
        let q = s.query();
        let item = q
            .page_items()
            .get(Id::from_uuid(marker_id))
            .expect("the annotation");
        let m = item.kind.wire_marker().expect("a wire marker");
        (
            ew_derive::folio_label(q.pages().get(item.page).expect("its page")),
            m.connections.clone(),
        )
    };
    let wires = listed(&c.s).1;
    let made = run_cmd(
        &mut c.s,
        "cable.create",
        json!({"conductors": [{"core": "1", "wires": [wires[1].to_string()]}]}),
    );
    let cable = Id::from_uuid(common::made(&made));
    assert_eq!(marked(&c.s, cable), BTreeSet::from(["1".into()]));
    assert_eq!(
        listed(&c.s),
        ("1".into(), wires.clone()),
        "the annotation as it was"
    );
    let before = ["1", "2"].map(|f| draft(&c.s, f));
    let all = [c.buttons.clone(), c.terminals.clone()].concat();
    let r = c.moved(&all, false);
    assert_eq!(marked(&c.s, cable), BTreeSet::from(["2".into()]));
    assert_eq!(listed(&c.s), ("2".into(), wires));
    assert_eq!(
        crossed(&c.s, "2").len(),
        4,
        "three wires in the annotation, one in the cable's mark"
    );
    let lost = |t: &ew_api::Text| t.key().starts_with("notice-move-mark");
    assert!(!r.outcome.notices.iter().any(lost), "{:?}", r.outcome.notices);
    c.s.undo(&Origin::Gui).expect("one Undo");
    assert_eq!(["1", "2"].map(|f| draft(&c.s, f)), before);
}

/// A cable's mark that a person deleted stays away when a core is nudged on its page, unsaid; on another page, where no
/// person took it away, the cores get one.
#[test]
fn a_deleted_cable_mark_stays_away_when_a_core_is_nudged() {
    let mut c = Cable::new(6431);
    let marks = |s: &Session| -> Vec<Uuid> {
        (s.query().page_items().iter())
            .filter(|(_, i)| i.kind.wire_marker().is_some())
            .map(|(id, _)| id.as_uuid())
            .collect()
    };
    let mark = marks(&c.s);
    assert_eq!(mark.len(), 1);
    run_cmd(
        &mut c.s,
        "edit.delete",
        json!({"targets": [{"kind": "page_item", "id": mark[0].to_string()}]}),
    );
    let pair = [c.buttons[0].to_string(), c.terminals[0].to_string()];
    for (reps, steps) in [(&pair[..1], [1, 0]), (&pair[..], [0, 1])] {
        let r = run_cmd(&mut c.s, "rep.move", json!({"reps": reps, "steps": steps}));
        assert_eq!(marks(&c.s), Vec::<Uuid>::new(), "{reps:?}");
        let lost = |t: &ew_api::Text| t.key().starts_with("notice-move-mark");
        assert!(!r.outcome.notices.iter().any(lost), "{:?}", r.outcome.notices);
    }
    c.moved(&[c.buttons.clone(), c.terminals.clone()].concat(), false);
    assert_eq!(
        names(&draft(&c.s, "2")),
        3,
        "every core is named on the page reached"
    );
}

/// Rule 2 (doc 06 §3.6 rows 25–27): `ew_derive::group_marker` prints sizes and colours in current crossing order
/// (left to right on a level line, bottom to top on an upright line), including:
/// 1. a mixed annotation of a cable's core beside plain wires,
/// 2. a wire crossing the mark's line twice (ordered by the crossing nearest `m.at`),
/// 3. an uncrossed wire following after crossed wires in stored list order,
/// 4. an older project's annotation whose stored `connections` runs right to left (opens and saves with its stored
///    list unchanged, prints left to right).
#[test]
fn wire_annotation_order_handles_mixed_cable_core_double_crossing_and_older_list() {
    let (mut c, marker_id) = annotated_three_wires(6421);
    let mid = Id::from_uuid(marker_id);
    let marker_conns: Vec<Id<Connection>> = match &c.s.query().page_items().get(mid).unwrap().kind {
        ew_schema::PageItemKind::WireMarker(m) => m.connections.clone(),
        _ => panic!("wire marker"),
    };
    assert_eq!(marker_conns.len(), 3);
    // marker_conns[0] is leftmost (BK), [1] middle (BU), [2] rightmost (WH).

    // 1. Make the middle wire a cable core (mixed annotation: 2 plain wires + 1 core), then place a second marker
    // listing them in reverse order [right, mid_core, left] -> prints in spatial order "2.5 BK BU WH".
    run_cmd(
        &mut c.s,
        "cable.create",
        json!({"conductors": [{"core": "1", "wires": [marker_conns[1].to_string()]}]}),
    );
    let mark_at = match &c.s.query().page_items().get(mid).unwrap().kind {
        ew_schema::PageItemKind::WireMarker(m) => m.at,
        _ => panic!("wire marker"),
    };
    let p1 = c.s.query().page_items().get(mid).unwrap().page;
    run_cmd(
        &mut c.s,
        "edit.delete",
        json!({"targets": [{"kind": "page_item", "id": marker_id.to_string()}]}),
    );
    let reversed = [marker_conns[2], marker_conns[1], marker_conns[0]];
    let rev_marker = common::made(&run_cmd(
        &mut c.s,
        "marker.place",
        json!({
            "page": p1.to_string(),
            "connections": reversed.iter().map(ToString::to_string).collect::<Vec<_>>(),
            "at": [mark_at.x.0, mark_at.y.0],
        }),
    ));
    let rev_mid = Id::from_uuid(rev_marker);
    let text = ew_derive::group_marker(&c.s.query(), c.s.query().page_items().get(rev_mid).unwrap())
        .expect("group marker")
        .text;
    assert_eq!(
        text, "2.5 BK BU WH",
        "mixed cable core + plain wires with reversed stored list still prints left-to-right"
    );

    // 4. Save and reload: stored `connections` stays in its older right-to-left order, while printing left-to-right.
    let tmp = ew_testdir::Tmp::new("marker-older-list");
    let dir = tmp.join("project.ew");
    let mut store_opts = ew_api::StoreOptions::new("ElektraWatt test");
    store_opts.state_dir = Some(tmp.join("state"));
    c.s.save_as_basic(&dir, false, false, store_opts).expect("save");
    let (reopened, _) = Session::open_read_only(&dir, "ElektraWatt test").expect("reopen");
    let q = reopened.query();
    // The annotation of all three wires, beside the core's cable mark.
    let item = q
        .page_items()
        .iter()
        .map(|(_, i)| i)
        .find(|i| i.kind.wire_marker().is_some_and(|m| m.connections.len() == 3))
        .expect("reloaded marker");
    let stored = match &item.kind {
        ew_schema::PageItemKind::WireMarker(m) => m.connections.clone(),
        _ => panic!("wire marker"),
    };
    let stored_xs: Vec<i64> = stored
        .iter()
        .map(|cid| q.connections().get(*cid).unwrap().route[0].x.0)
        .collect();
    assert!(
        stored_xs.len() == 3 && stored_xs[0] > stored_xs[1] && stored_xs[1] > stored_xs[2],
        "stored connections list kept its right-to-left order across save and reopen: {stored_xs:?}"
    );
    assert_eq!(
        ew_derive::group_marker(&q, item).expect("group marker").text,
        "2.5 BK BU WH",
        "older reversed list prints left-to-right on reopen"
    );

    // 2. Double crossing: route leftmost wire (BK) so it crosses y = mark_at.y twice: once at x0 (far left),
    // and once at x_far_right (right of rightmost wire WH), using grid-aligned bends; move mark_at.x to x_far_right
    // so the right crossing is nearest to mark_at -> BK now stands AFTER WH: "2.5 BU WH BK".
    let r0 =
        c.s.query()
            .connections()
            .get(marker_conns[0])
            .unwrap()
            .route
            .clone();
    let r2 =
        c.s.query()
            .connections()
            .get(marker_conns[2])
            .unwrap()
            .route
            .clone();
    let x0 = r0[0].x.0;
    let x2 = r2[0].x.0;
    let x_far_right = x2 + 4 * STEP;
    let y_mid = mark_at.y.0;
    let y_top = r0[0].y.0.min(r0[1].y.0);
    let y_bot = r0[0].y.0.max(r0[1].y.0);
    let y_above = y_top + STEP;
    let y_below = y_bot - STEP;
    assert!(y_above < y_mid && y_mid < y_below, "bends straddle mark_at.y");
    let snake = if r0[0].y.0 == y_top {
        vec![
            [x0, y_top],
            [x0, y_below],
            [x_far_right, y_below],
            [x_far_right, y_above],
            [x0 + STEP, y_above],
            [x0 + STEP, y_bot],
            [x0, y_bot],
        ]
    } else {
        vec![
            [x0, y_bot],
            [x0, y_above],
            [x_far_right, y_above],
            [x_far_right, y_below],
            [x0 + STEP, y_below],
            [x0 + STEP, y_top],
            [x0, y_top],
        ]
    };
    // Move mark_at to x_far_right so the crossing at x_far_right (distance 0) is nearer than x0.
    run_cmd(
        &mut c.s,
        "connection.route",
        json!({"connection": marker_conns[0].to_string(), "route": snake}),
    );
    run_cmd(
        &mut c.s,
        "fields.set",
        json!({"kind": "page_item", "targets": [rev_marker.to_string()], "path": "kind.wire_marker.at", "value": [x_far_right, y_mid]}),
    );
    let q = c.s.query();
    assert_eq!(
        ew_derive::group_marker(&q, q.page_items().get(rev_mid).unwrap())
            .expect("group marker")
            .text,
        "2.5 BU WH BK",
        "wire crossing twice stands at crossing nearest m.at"
    );
    drop(q);

    // 3. Uncrossed wire: clear the route of middle wire (BU) so it does not cross the line -> follows crossed wires.
    run_cmd(
        &mut c.s,
        "connection.route",
        json!({"connection": marker_conns[1].to_string(), "route": []}),
    );
    let q = c.s.query();
    assert_eq!(
        ew_derive::group_marker(&q, q.page_items().get(rev_mid).unwrap())
            .expect("group marker")
            .text,
        "2.5 WH BK BU",
        "uncrossed wire follows crossed wires in stored list order"
    );
}
