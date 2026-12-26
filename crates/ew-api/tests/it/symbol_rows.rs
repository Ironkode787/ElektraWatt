// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The texts of symbols that stand together (docs/design/06a-texts-window.md §5.6), as a page prints them: what a row of
//! one device's symbols says once, what a contact leaves to its device's main symbol, and lines that close up. Each rule
//! is tried with a starter symbol and with one drawn as a person draws it in the symbol editor.

use crate::common;

use ew_api::output::page_layer;
use ew_api::symbols::{self, SymbolDraft};
use ew_api::{NewProjectKind, Origin, ProjectTemplate, Session, SessionOptions};
use ew_derive::PageRef;
use ew_dl::{Item, ItemKind, Layer};
use ew_ids::{Id, Uuid};
use ew_schema::Representation;
use ew_units::{Grid, Pt2};
use serde_json::{Value, json};

/// `quarters` quarter steps of the grid of a new project's pages, in nm.
fn at(quarters: i64) -> i64 {
    Grid::QET_10PX.nm_of_tick(quarters, 4).expect("in range").0
}

/// A new project's page and what the tests draw on it.
struct Sheet {
    s: Session,
    page: Uuid,
}

/// A printed text: its words, the left end and the top of its box, in nm.
#[derive(Debug)]
struct Printed {
    text: String,
    left: i64,
    top: i64,
}

impl Sheet {
    fn new(seed: u64) -> Sheet {
        let s = common::new_project(seed);
        let page = common::first_page(&s);
        Sheet { s, page }
    }

    fn run(&mut self, name: &str, params: Value) -> ew_api::Receipt {
        common::run_cmd(&mut self.s, name, params)
    }

    /// Adds a page after the ones there and draws on it from now on.
    fn next_page(&mut self) {
        let r = self.run(
            "page.create",
            json!({"kind": "multi_line", "after": self.page.to_string()}),
        );
        self.page = common::made(&r);
    }

    /// Draws the starter symbol `key` at `(x, y)` steps for `target`: its representation.
    fn draw(&mut self, key: &str, at: (i64, i64), target: &Value) -> Uuid {
        let copies = self.s.starter_embed(key).map_or_else(Vec::new, |c| c.copies);
        let symbol = self
            .s
            .starter_symbol_copy(key)
            .expect("a starter symbol")
            .to_string();
        self.draw_copy(&symbol, at, target, copies)
    }

    /// Draws the symbol copy `symbol`, with `copies` embedded.
    fn draw_copy(&mut self, symbol: &str, (x, y): (i64, i64), target: &Value, copies: Vec<Value>) -> Uuid {
        let r = self.run(
            "device.place",
            json!({
                "page": self.page.to_string(), "symbol": symbol, "pos": [at(4 * x), at(4 * y)],
                "target": target, "copies": copies,
            }),
        );
        common::made(&r)
    }

    /// The device `rep` draws.
    fn device(&self, rep: Uuid) -> Uuid {
        let q = self.s.query();
        let rep = q
            .reps()
            .get(Id::<Representation>::from_uuid(rep))
            .expect("the symbol");
        let f = q.functions().get(rep.functions[0]).expect("its function");
        f.device.expect("its device").as_uuid()
    }

    /// Sets the device field `path` of the device of `rep`.
    fn set(&mut self, rep: Uuid, path: &str, value: impl Into<Value>) {
        let device = self.device(rep);
        self.run(
            "fields.set",
            json!({"kind": "device", "targets": [device.to_string()], "path": path, "value": value.into()}),
        );
    }

    /// The symbol's slot of `kind`.
    fn slot(&self, rep: Uuid, kind: &str) -> usize {
        let q = self.s.query();
        let rep = q
            .reps()
            .get(Id::<Representation>::from_uuid(rep))
            .expect("the symbol");
        let symbol = &q.symbols().get(rep.symbol).expect("its symbol copy").item;
        (symbol.text_slots.iter())
            .position(|s| serde_json::to_value(&s.kind).expect("a kind") == json!(kind))
            .unwrap_or_else(|| panic!("no {kind} slot"))
    }

    /// The texts the page prints for `rep`, from the top.
    fn texts(&self, rep: Uuid) -> Vec<Printed> {
        let q = self.s.query();
        let page = q.reps().get(Id::<Representation>::from_uuid(rep)).map(|r| r.page);
        let Some(page) = page else { return Vec::new() };
        let layer = page_layer(&q, PageRef::Drawn(page), Layer::Labels);
        let mut out: Vec<Printed> = (layer.list.items.iter())
            .filter(|i| i.entity.is_some_and(|e| e.0 == rep))
            .filter_map(|i| {
                let runs = runs(i);
                Some(Printed {
                    text: runs.iter().map(|(text, _)| text.as_str()).collect(),
                    left: runs.iter().flat_map(|(_, q)| q).map(|p| p.x.0).min()?,
                    top: runs.iter().flat_map(|(_, q)| q).map(|p| p.y.0).min()?,
                })
            })
            .collect();
        out.sort_by_key(|t| (t.top, t.left));
        out
    }

    fn undo(&mut self) {
        self.s.undo(&Origin::Gui).expect("undone");
    }

    /// How many of `reps` print `words`.
    fn count(&self, reps: &[Uuid], words: &str) -> usize {
        (reps.iter())
            .filter(|r| self.texts(**r).iter().any(|t| t.text == words))
            .count()
    }

    fn tag(&self, rep: Uuid) -> String {
        self.s.device_tag(self.device(rep)).expect("a tag")
    }
}

/// The glyph runs of a printed item, a group's too: the words and the box of each.
fn runs(item: &Item) -> Vec<(String, [Pt2; 4])> {
    match &item.kind {
        ItemKind::Glyphs(run) => vec![(run.text.clone(), run.layout_quad())],
        ItemKind::Group(g) => g.items.iter().flat_map(runs).collect(),
        _ => Vec::new(),
    }
}

fn new_device(letter: &str) -> Value {
    json!({"new_device": {"letter": letter}})
}

fn joined(device: Uuid) -> Value {
    json!({"join_device": {"device": device.to_string()}})
}

/// A symbol a person draws in the symbol editor: two connection points, up and down, and `slots`; its function a contact
/// where `contact`.
fn own_symbol(s: &mut Session, key: &str, contact: bool, slots: &Value) -> String {
    let mut d =
        serde_json::to_value(SymbolDraft::new(key, "Own symbol").expect("a draft")).expect("its text");
    d["symbol"]["graphics"] =
        json!([{"rect": {"rect": [[at(-2), 0], [at(4), at(12)]], "stroke": {"pen": "p026"}}}]);
    d["symbol"]["grid"] = json!(Grid::QET_10PX);
    d["symbol"]["cps"] = json!([
        {"idx": 1, "fn_cp": 1, "pos": [0, 0], "dir": "up"},
        {"idx": 2, "fn_cp": 2, "pos": [0, at(12)], "dir": "down"},
    ]);
    d["function"]["cps"] = json!([{"idx": 1, "designation": "7"}, {"idx": 2, "designation": "8"}]);
    if contact {
        d["function"]["contact_kind"] = json!("no");
    }
    d["symbol"]["text_slots"] = slots.clone();
    let draft = SymbolDraft::parse(&serde_json::to_vec(&d).expect("json")).expect("a draft");
    assert_eq!(draft.validate(), vec![], "{key}");
    let docs = draft
        .documents(symbols::DRAFT_LIBRARY, &mut ew_ids::SystemSource)
        .expect("its documents");
    let id = docs
        .iter()
        .find_map(|d| match d {
            symbols::schema::LibDocument::Symbol(s) => Some(s.id.to_string()),
            _ => None,
        })
        .expect("the symbol");
    common::run_cmd(s, "library.embed", json!({"copies": docs}));
    id
}

/// The slots of an own symbol: left of its body the tag, and from the middle down the other kinds, a line apart; its
/// pins' numbers right of them.
fn own_slots(kinds: &[&str]) -> Value {
    let mut out =
        vec![json!({"kind": "tag", "pos": [at(-3), at(3)], "align": "bottom_right", "visible": true})];
    for (i, kind) in (0i64..).zip(kinds) {
        out.push(json!({
            "kind": kind, "pos": [at(-3), at(4 + 6 * i)], "align": "top_right", "visible": true,
        }));
    }
    for (idx, y) in [(1, 0), (2, 12)] {
        out.push(json!({
            "kind": {"cp_designation": idx}, "pos": [at(1), at(y)], "align": "middle_left", "visible": true,
        }));
    }
    json!(out)
}

/// A coil with a function text and, on the next page, three poles of it three steps apart, drawn with a starter contact or an own one.
fn coil_and_poles(seed: u64, own: bool) -> (Sheet, Uuid, [Uuid; 3]) {
    let mut sheet = Sheet::new(seed);
    let coil = sheet.draw("ew.iec.coil", (20, 40), &new_device("K"));
    sheet.set(coil, "function_text", "Conveyor drive");
    let target = joined(sheet.device(coil));
    sheet.next_page();
    let symbol = own.then(|| {
        own_symbol(
            &mut sheet.s,
            "example.pole",
            true,
            &own_slots(&["xref", "function_text"]),
        )
    });
    let mut pole = |at: (i64, i64)| match &symbol {
        Some(id) => sheet.draw_copy(id, at, &target, Vec::new()),
        None => sheet.draw("ew.iec.contact-no", at, &target),
    };
    let poles = [pole((20, 15)), pole((23, 15)), pole((26, 15))];
    (sheet, coil, poles)
}

/// The reference a pole prints to its coil.
fn reference(sheet: &Sheet, pole: Uuid) -> String {
    let tag = sheet.tag(pole);
    (sheet.texts(pole).into_iter())
        .map(|t| t.text)
        .find(|t| *t != tag && t.contains('-'))
        .unwrap_or_else(|| panic!("no reference among {:?}", sheet.texts(pole)))
}

/// Rules 1 and 2: three poles in a row print one tag and one reference, the first's, and the coil lists the row once
/// (rule 3). Each thing that breaks the row brings the third pole's own back, and undone it is quiet again: further away
/// than four steps, off the line, mirrored, and another device's symbol between.
#[test]
fn a_row_of_poles_prints_its_name_and_its_reference_once() {
    for own in [false, true] {
        let (mut sheet, coil, poles) = coil_and_poles(41, own);
        let (tag, refers) = (sheet.tag(poles[0]), reference(&sheet, poles[0]));
        let said = |sheet: &Sheet| (sheet.count(&poles, &tag), sheet.count(&poles, &refers));
        assert_eq!(said(&sheet), (1, 1), "own {own}");
        let numbers = |sheet: &Sheet| poles.map(|p| sheet.texts(p).len());
        assert!(
            numbers(&sheet)[1] >= 2,
            "a pole keeps its own numbers: {:?}",
            sheet.texts(poles[1])
        );
        let listed = (sheet.texts(coil).into_iter())
            .find(|t| t.text.starts_with('∞'))
            .expect("the coil's list");
        assert_eq!(
            listed.text.split(',').count(),
            1,
            "one place, not three: {}",
            listed.text
        );

        let third = poles[2].to_string();
        for (what, name, params) in [
            (
                "five steps on",
                "rep.move",
                json!({"reps": [third], "steps": [2, 0]}),
            ),
            (
                "off the line",
                "rep.move",
                json!({"reps": [third], "steps": [0, 1]}),
            ),
            (
                "mirrored",
                "rep.transform",
                json!({"reps": [third], "mirror": true}),
            ),
        ] {
            sheet.run(name, params);
            assert_eq!(said(&sheet), (2, 2), "own {own}, {what}");
            sheet.undo();
            assert_eq!(said(&sheet), (1, 1), "own {own}, {what} undone");
        }
        // (Its connection points stand between those of the second and the third pole.)
        sheet.run("rep.move", json!({"reps": [third], "steps": [1, 0]}));
        assert_eq!(said(&sheet), (1, 1), "own {own}, four steps are a row");
        sheet.draw("ew.iec.lamp", (25, 15), &new_device("E"));
        assert_eq!(said(&sheet), (2, 2), "own {own}, a lamp between");
    }
}

/// Rule 1 for lying symbols: poles turned a quarter are a row where they stand one under the other, the topmost first;
/// side by side they lie on the line of their own wires and each says its name.
#[test]
fn lying_poles_are_a_row_one_under_the_other() {
    let names = |step: (i64, i64)| {
        let (mut sheet, coil, _) = coil_and_poles(49, false);
        let target = joined(sheet.device(coil));
        sheet.next_page();
        let poles = [0, 1, 2].map(|k| {
            let at = (20 + k * step.0, 15 + k * step.1);
            let pole = sheet.draw("ew.iec.contact-no", at, &target);
            sheet.run("rep.transform", json!({"reps": [pole.to_string()], "rotate": 1}));
            pole
        });
        let tag = sheet.tag(poles[0]);
        poles.map(|p| sheet.count(&[p], &tag))
    };
    assert_eq!(names((0, 3)), [1, 0, 0], "one under the other");
    assert_eq!(names((3, 0)), [1, 1, 1], "side by side");
}

/// A pole placed on the left becomes the row's first and carries the name.
#[test]
fn the_first_of_a_row_is_its_leftmost_symbol() {
    let (mut sheet, coil, poles) = coil_and_poles(42, false);
    let target = joined(sheet.device(coil));
    let tag = sheet.tag(coil);
    assert_eq!(sheet.count(&poles[..1], &tag), 1);
    let left = sheet.draw("ew.iec.contact-no", (17, 15), &target);
    assert_eq!((sheet.count(&[left], &tag), sheet.count(&poles, &tag)), (1, 0));
}

/// Rules 2 and 7: a hidden slot leaves its words to the next symbol that shows them, and a text a person set prints and
/// is the row's only one: moved, or shown again.
#[test]
fn a_rows_set_text_is_the_one_that_prints() {
    let (mut sheet, _, poles) = coil_and_poles(43, false);
    let tag = sheet.tag(poles[0]);
    let slot = sheet.slot(poles[0], "tag");
    let says = |sheet: &Sheet| poles.map(|p| sheet.count(&[p], &tag));
    assert_eq!(says(&sheet), [1, 0, 0]);
    let set = |sheet: &mut Sheet, rep: Uuid, what: Value| {
        let mut params = json!({"rep": rep.to_string(), "slot": slot});
        for (k, v) in what.as_object().expect("members") {
            params[k] = v.clone();
        }
        sheet.run("rep.text_set", params);
    };
    set(&mut sheet, poles[0], json!({"visible": false}));
    assert_eq!(says(&sheet), [0, 1, 0], "the next one says it");
    sheet.undo();
    set(&mut sheet, poles[2], json!({"visible": true}));
    assert_eq!(says(&sheet), [0, 0, 1], "shown by a person");
    sheet.undo();
    set(&mut sheet, poles[1], json!({"pos": [at(-12), at(4)]}));
    assert_eq!(says(&sheet), [0, 1, 0], "moved by a person");
    // As an import places them: each text at its own place, each prints.
    for pole in [poles[0], poles[2]] {
        set(&mut sheet, pole, json!({"pos": [at(-12), at(4)]}));
    }
    assert_eq!(says(&sheet), [1, 1, 1], "every text has a place of its own");
}

/// Rule 4: a contact says what its device is for only while the coil that says it is not drawn; a solenoid beside a
/// main symbol keeps its text.
#[test]
fn a_contact_leaves_the_function_text_to_its_coil() {
    for own in [false, true] {
        let (mut sheet, coil, poles) = coil_and_poles(44, own);
        let words = "Conveyor drive";
        assert_eq!(
            (sheet.count(&[coil], words), sheet.count(&poles, words)),
            (1, 0),
            "own {own}"
        );
        // Its function text hidden at the coil, it is not at the contacts either.
        let slot = sheet.slot(coil, "function_text");
        sheet.run(
            "rep.text_set",
            json!({"rep": coil.to_string(), "slot": slot, "visible": false}),
        );
        assert_eq!(
            (sheet.count(&[coil], words), sheet.count(&poles, words)),
            (0, 0),
            "own {own}"
        );
        sheet.undo();
        // Taken off the page, the coil leaves its device to the contacts: the row says it once.
        sheet.run(
            "edit.delete",
            json!({"targets": [{"kind": "representation", "id": coil.to_string()}]}),
        );
        assert_eq!(sheet.count(&poles, words), 1, "own {own}: the coil is not drawn");
        // A person's own word at a contact prints beside the coil's.
        sheet.undo();
        let slot = sheet.slot(poles[1], "function_text");
        sheet.run(
            "rep.text_set",
            json!({"rep": poles[1].to_string(), "slot": slot, "visible": true}),
        );
        assert_eq!(
            (sheet.count(&[coil], words), sheet.count(&poles, words)),
            (1, 1),
            "own {own}"
        );
    }
    let mut sheet = Sheet::new(45);
    let coil = sheet.draw("ew.iec.coil", (20, 40), &new_device("K"));
    sheet.set(coil, "function_text", "Conveyor drive");
    let target = joined(sheet.device(coil));
    let lamp = sheet.draw("ew.iec.lamp", (20, 15), &target);
    assert_eq!(
        sheet.count(&[coil, lamp], "Conveyor drive"),
        2,
        "a lamp is no contact"
    );
}

/// Rule 5: a lamp without address and data has its function text on the first line under its tag; data given later comes
/// above it, and a hidden line gives its place away.
#[test]
fn the_lines_of_a_symbol_close_up() {
    for own in [false, true] {
        let mut sheet = Sheet::new(46);
        let lamp = if own {
            let id = own_symbol(
                &mut sheet.s,
                "example.lamp",
                false,
                &own_slots(&["plc_address", "tech_data", "function_text"]),
            );
            sheet.draw_copy(&id, (20, 15), &new_device("P"), Vec::new())
        } else {
            sheet.draw("ew.iec.lamp", (20, 15), &new_device("P"))
        };
        sheet.set(lamp, "function_text", "Running");
        let top = |sheet: &Sheet, words: &str| {
            (sheet.texts(lamp).iter())
                .find(|t| t.text == words)
                .map(|t| t.top)
        };
        let first = top(&sheet, "Running").expect("the function text");
        let under = first - top(&sheet, &sheet.tag(lamp)).expect("the tag");
        assert!(
            under < at(10),
            "own {own}: right under the tag, not {under} nm under it"
        );
        sheet.set(lamp, "tech_data", json!([{"key": "curve", "value": "C"}]));
        assert_eq!(top(&sheet, "C"), Some(first), "own {own}: the author's order");
        assert!(
            top(&sheet, "Running").expect("the function text") > first,
            "own {own}"
        );
        let slot = sheet.slot(lamp, "tech_data");
        sheet.run(
            "rep.text_set",
            json!({"rep": lamp.to_string(), "slot": slot, "visible": false}),
        );
        assert_eq!(
            top(&sheet, "Running"),
            Some(first),
            "own {own}: a hidden line leaves no gap"
        );
        sheet.undo();
        // A person set one of its lines: the others stand as the symbol's author drew them.
        let slot = sheet.slot(lamp, "function_text");
        sheet.run(
            "rep.text_set",
            json!({"rep": lamp.to_string(), "slot": slot, "pos": [at(-20), at(40)]}),
        );
        assert!(
            top(&sheet, "C").expect("the data") > first,
            "own {own}: an open column"
        );
    }
}

/// Rule 5 beside a line the program keeps (§5.5): a column closes with a kept line that stands on its closed place, and
/// stands as its author drew it where the kept line stands elsewhere, so no line closes up past the kept one.
#[test]
fn a_column_closes_only_with_its_kept_lines() {
    use ew_derive::SlotLine;
    let mut sheet = Sheet::new(47);
    let slots = own_slots(&["plc_address", "tech_data", "function_text"]);
    let id = own_symbol(&mut sheet.s, "example.lamp", false, &slots);
    let lamp = sheet.draw_copy(&id, (20, 15), &new_device("P"), Vec::new());
    let q = sheet.s.query();
    let rep = q
        .reps()
        .get(Id::<Representation>::from_uuid(lamp))
        .expect("the lamp");
    let symbol = &q.symbols().get(rep.symbol).expect("its symbol").item;
    // The address without words; the function text kept in a box from the line `kept` down.
    let data = |kept: i64| {
        let top = symbol.text_slots[2].pos.y.0 + at(6 * kept);
        let corner =
            |x: i64, y: i64| ew_units::Rect::from_point(Pt2::new(ew_units::Nm(at(x)), ew_units::Nm(y)));
        let kept = corner(-40, top).union(corner(-3, top + at(5)));
        let high = |_: &_| ew_derive::line_height(ew_units::Nm(at(4)), &ew_schema::Typeface::Standard);
        ew_derive::slot_places(symbol, ew_units::Orient2::R0, high, |i| match i {
            1 => SlotLine::Quiet,
            3 => SlotLine::Kept(kept),
            _ => SlotLine::Prints,
        })[2]
            .0
    };
    assert_eq!(
        data(0),
        symbol.text_slots[1].pos,
        "kept on the second line: closed"
    );
    assert_eq!(data(1), symbol.text_slots[2].pos, "kept on the third: as drawn");
}

/// §5.6.1: the lines of a symbol of his own, drawn half a step, a step or a step and a quarter apart, level or reading
/// upward: each stands where he drew it, or where the one before it ends, and the check names none.
#[test]
fn lines_drawn_close_print_line_under_line() {
    for (n, (apart, upward)) in (0..).zip([
        (2, false),
        (2, true),
        (4, false),
        (4, true),
        (5, false),
        (5, true),
    ]) {
        let what = format!("{apart} quarters of a step apart, upward {upward}");
        let mut sheet = Sheet::new(9411 + n);
        let slot = |kind: &str, n: i64| {
            if upward {
                let pos = [at(6 + apart * n), at(6)];
                json!({"kind": kind, "pos": pos, "rot": 90_000, "align": "top_left", "visible": true})
            } else {
                json!({"kind": kind, "pos": [at(-3), at(apart * n)], "align": "top_right", "visible": true})
            }
        };
        let slots = json!([slot("tag", 0), slot("tech_data", 1), slot("function_text", 2)]);
        let id = own_symbol(&mut sheet.s, "example.close", false, &slots);
        let lamp = sheet.draw_copy(&id, (20, 15), &new_device("P"), Vec::new());
        sheet.set(lamp, "tech_data", json!([{"key": "curve", "value": "24 V"}]));
        sheet.set(lamp, "function_text", "Running");
        let mut boxes: Vec<(u16, ew_units::Rect)> = (sheet.s.page_slot_texts("1").iter())
            .filter(|t| t.rep == lamp)
            .map(|t| (t.slot, t.rect))
            .collect();
        boxes.sort_by_key(|b| b.0);
        assert_eq!(boxes.len(), 3, "{what}");
        // Down the text: down the page, or to the right.
        let first = if upward { at(4 * 20 + 6) } else { at(4 * 15) };
        let mut ends = first;
        for (n, (_, r)) in (0..).zip(boxes) {
            let (begin, end) = if upward {
                (r.min().x.0, r.max().x.0)
            } else {
                (r.min().y.0, r.max().y.0)
            };
            let off = begin - ends.max(first + at(apart * n));
            // (But for what a box is rounded up by to a sixteenth of a step.)
            assert!((-2..=at(1) / 2).contains(&off), "{what}: line {n} {off} nm off");
            ends = end;
        }
        let found = sheet.s.layout_report(Some("1")).expect("the page");
        assert!(found[0].texts_on_texts.is_empty(), "{what}");
    }
}

/// Three lamps in a row, ten steps apart, each with its function text: drawn with a starter lamp or an own one.
fn lamps(seed: u64, own: bool, texts: [&str; 3]) -> (Sheet, [Uuid; 3]) {
    let mut sheet = Sheet::new(seed);
    let symbol = own.then(|| {
        own_symbol(
            &mut sheet.s,
            "example.lamp",
            false,
            &own_slots(&["function_text", "tech_data"]),
        )
    });
    let reps = [20, 30, 40].map(|x| match &symbol {
        Some(id) => sheet.draw_copy(id, (x, 15), &new_device("P"), Vec::new()),
        None => sheet.draw("ew.iec.lamp", (x, 15), &new_device("P")),
    });
    for (rep, text) in reps.into_iter().zip(texts) {
        sheet.set(rep, "function_text", text);
    }
    (sheet, reps)
}

/// The lines a symbol's function text prints, joined by a stroke, and the top of the first.
fn lines(sheet: &Sheet, rep: Uuid, words: &str) -> (String, i64) {
    let found: Vec<Printed> = (sheet.texts(rep).into_iter())
        .filter(|t| words.contains(t.text.as_str()))
        .collect();
    let text: Vec<&str> = found.iter().map(|t| t.text.as_str()).collect();
    (text.join(" / "), found.first().expect("the text").top)
}

/// Rule 6: three lamps whose texts are wider than their pitch stand at one height, each text broken into as few and as
/// even lines as its room allows and clear of the next lamp. The first, with free paper beside it, breaks like the
/// others.
#[test]
fn a_function_text_is_as_wide_as_its_row_allows() {
    let words = [
        "Running (green lamp)",
        "Motor fault (red lamp)",
        "Oil level in tank too low",
    ];
    for own in [false, true] {
        let (mut sheet, reps) = lamps(47, own, words);
        let printed = [0, 1, 2].map(|i| lines(&sheet, reps[i], words[i]));
        assert_eq!(
            printed.each_ref().map(|p| p.0.as_str()),
            [
                "Running / (green lamp)",
                "Motor fault / (red lamp)",
                "Oil level in / tank too low"
            ],
            "own {own}"
        );
        assert!(
            printed.iter().all(|p| p.1 == printed[0].1),
            "own {own}: one height, {printed:?}"
        );
        let found = sheet.s.layout_report(Some("1")).expect("the page");
        assert_eq!(
            (
                found[0].labels_moved,
                found[0].texts_on_texts.len() + found[0].texts_on_symbols.len()
            ),
            (0, 0),
            "own {own}: every text at its own place, on nothing"
        );
        if own {
            // The line under a broken text moves on, and keeps the author's order.
            sheet.set(reps[0], "tech_data", json!([{"key": "curve", "value": "C"}]));
            let data = (sheet.texts(reps[0]).into_iter())
                .find(|t| t.text == "C")
                .expect("the data");
            let last = (sheet.texts(reps[0]).into_iter())
                .find(|t| t.text == "(green lamp)")
                .expect("its last line");
            assert!(data.top > last.top, "{data:?} under {last:?}");
        }
        // A person's own place keeps the line as it was typed.
        let slot = sheet.slot(reps[0], "function_text");
        sheet.run(
            "rep.text_set",
            json!({"rep": reps[0].to_string(), "slot": slot, "pos": [at(-20), at(40)]}),
        );
        assert_eq!(lines(&sheet, reps[0], words[0]).0, words[0], "own {own}");
    }
}

/// A word wider than the room is not broken, nor is a text that would need more than three lines: it stays on its line
/// and the page finds its place. A lamp that stands alone, or further than twelve steps away, keeps its line.
#[test]
fn a_text_that_does_not_fit_stays_as_it_is() {
    let words = [
        "Transportbandaandrijving links",
        "one two three four five six seven eight nine ten",
        "Motor fault (red lamp)",
    ];
    let (mut sheet, reps) = lamps(48, false, words);
    for (rep, words) in reps.into_iter().zip(words).take(2) {
        assert_eq!(lines(&sheet, rep, words).0, words);
    }
    assert_eq!(lines(&sheet, reps[2], words[2]).0, "Motor fault / (red lamp)");
    sheet.run(
        "rep.move",
        json!({"reps": [reps[2].to_string()], "steps": [12, 0]}),
    );
    assert_eq!(
        lines(&sheet, reps[2], words[2]).0,
        words[2],
        "twenty-two steps on"
    );
}

/// A CAD program lists each pole of a row with its tag: the DXF writes it for every pole, invisible where the page does
/// not print it.
#[test]
fn a_dxf_gives_every_pole_of_a_row_its_tag() {
    for (seed, own) in [(9401, false), (9402, true)] {
        let (sheet, _, poles) = coil_and_poles(seed, own);
        let set = (sheet.s)
            .export_dxf(
                &ew_api::output::ExportOptions::default(),
                &ew_api::output::DxfLayers::default(),
                false,
            )
            .expect("the DXF set");
        let tags = |hidden: u8| {
            let written = format!("AcDbAttribute\n  2\nTAG\n 70\n{hidden}\n");
            set.files[1].text.replace("\r\n", "\n").matches(&written).count()
        };
        assert_eq!((tags(0), tags(1)), (1, 2), "own symbol: {own}");
        assert_eq!(
            sheet.count(&poles, &sheet.tag(poles[0])),
            1,
            "the page prints it once"
        );
    }
}

/// Rule 2 beside §5.5: the place the program keeps for a pole's tag stays kept while the row prints the tag at another
/// pole, and the tag stands there again once the pole is the row's first again.
#[test]
fn a_quiet_text_comes_back_to_its_kept_place() {
    let options = SessionOptions {
        ids: Some(ew_testids::seeded_ids(48)),
        hold_texts: true,
        ..SessionOptions::default()
    };
    let s = Session::new_project(ProjectTemplate::Builtin, NewProjectKind::Schematic, options)
        .expect("a project");
    let page = common::first_page(&s);
    let mut sheet = Sheet { s, page };
    let pole = sheet.draw("ew.iec.contact-no@qet10", (30, 15), &new_device("K"));
    let device = joined(sheet.device(pole));
    let tag = sheet.tag(pole);
    let place = |sheet: &Sheet| {
        (sheet.texts(pole).into_iter())
            .find(|t| t.text == tag)
            .map(|t| (t.left, t.top))
    };
    let drawn = place(&sheet).expect("the tag");
    let text = json!({"free_text": {"text": "beside", "at": [drawn.0, drawn.1]}});
    let page = sheet.page.to_string();
    sheet.run("item.place", json!({"page": page, "kind": text}));
    let kept = place(&sheet).expect("the tag");
    assert_ne!(kept, drawn, "it stepped aside");
    let stored = |sheet: &Sheet| {
        let q = sheet.s.query();
        q.reps()
            .get(Id::<Representation>::from_uuid(pole))
            .map(|r| r.kept_texts.clone())
    };
    let before = stored(&sheet);
    assert!(
        before.as_ref().is_some_and(|k| !k.is_empty()),
        "the program keeps its place"
    );
    let first = sheet.draw("ew.iec.contact-no@qet10", (27, 15), &device);
    assert_eq!(stored(&sheet), before);
    assert_eq!(
        (place(&sheet), sheet.count(&[first], &tag)),
        (None, 1),
        "the row's first says it"
    );
    sheet.run(
        "edit.delete",
        json!({"targets": [{"kind": "representation", "id": first.to_string()}]}),
    );
    assert_eq!(place(&sheet), Some(kept));
}
