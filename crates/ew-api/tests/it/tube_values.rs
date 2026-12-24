// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a person set for a tube stays with the tube whatever is done to its lines (doc 11 §2.4 rule 9, N-FL-7): its
//! typed length, its tube, a number of his own and the fittings at its ends, over a pair of interruption points, a
//! line deleted, two tubes joined, a tee drawn into it and taken out again; what cannot stay is said. Cylinders and
//! interruption points on two pages of a new project.

use ew_api::Session;
use ew_api::output::RowValue;
use ew_derive::TubeLength;
use ew_ids::{Id, Uuid};
use ew_schema::{Function, Kind};
use serde_json::{Value, json};

use crate::common::library_part;
use crate::valve_count::{fluid_page, notices, project, run};

/// 7.9375 mm: three steps of the fluid page's connection grid.
const STEP: i64 = 7_937_500;

/// One metre.
const M: i64 = 1_000_000_000;

/// A project with the fluid pages 201 and 202, its tubes numbered per page, and the starter's tube parts and fitting.
struct Kit {
    s: Session,
    pages: [Uuid; 2],
}

/// A tube as the lists print it.
#[derive(Clone, PartialEq, Eq, Debug)]
struct Row {
    tag: String,
    ends: [String; 2],
    /// The typed length.
    typed: Option<i64>,
    /// The outer diameter of the tube set on it.
    od: Option<i64>,
    /// The ends that have a fitting.
    fitted: Vec<String>,
    lines: usize,
}

impl Kit {
    fn new(seed: u64) -> Kit {
        let mut s = project(seed);
        run(&mut s, "page.create", json!({"kind": "fluid", "number": 202})).expect("page 202");
        run(
            &mut s,
            "project.settings.set",
            json!({"member": "fluid", "value": {"line_tags": "page_counter"}}),
        )
        .expect("numbered per page");
        for part in ["EW-GEN-TUB-6", "EW-GEN-TUB-8", "EW-GEN-FIT-6"] {
            let copies = s.module_part_copies(library_part(&s, part));
            run(&mut s, "library.embed", json!({"copies": copies})).expect(part);
        }
        let pages = [fluid_page(&s), s.page_tables("202").expect("page 202").page];
        Kit { s, pages }
    }

    fn copies(&self, key: &str) -> (Uuid, Vec<Value>) {
        let symbol = self.s.starter_symbol_copy(key).expect("the symbol");
        let copies = self.s.starter_embed(key).map_or_else(Vec::new, |c| c.copies);
        (symbol, copies)
    }

    /// A cylinder of its own on page `page`, in column `x` and row `y`: its function.
    fn cylinder(&mut self, page: usize, x: i64, y: i64) -> Uuid {
        self.device(page, "ew.iso.cylinder-double-acting@qet10", x, y).1
    }

    /// The symbol `key` as a device of its own: the device and its function.
    fn device(&mut self, page: usize, key: &str, x: i64, y: i64) -> (Uuid, Uuid) {
        let (symbol, copies) = self.copies(key);
        let r = run(
            &mut self.s,
            "device.place",
            json!({"page": self.pages[page].to_string(), "symbol": symbol.to_string(), "pos": [x * STEP, y * STEP],
                "target": {"new_device": {"letter": "M"}}, "copies": copies}),
        )
        .expect("the device");
        (created(&r, Kind::Device), created(&r, Kind::Function))
    }

    /// An air supply on page `page` that gives "Compressed air" at 6 bar: its function.
    fn supply(&mut self, page: usize, x: i64, y: i64) -> Uuid {
        let f = self.device(page, "ew.iso.air-supply@qet10", x, y).1;
        let set = json!({"name": "Compressed air", "p_nom": "6"});
        let at = json!([{"function": f.to_string(), "idx": 0}]);
        run(&mut self.s, "fluid.medium.edit", json!({"set": set, "at": at})).expect("its medium");
        f
    }

    /// What Properties say that each of `lines` carries.
    fn carried<const N: usize>(&self, lines: [Uuid; N]) -> [String; N] {
        lines.map(|l| {
            let sheet = self.s.property_sheet(&[l]);
            let mut rows = sheet.sections.iter().flat_map(|s| &s.rows);
            let row = rows
                .find(|r| r.key == "connection/derived.medium")
                .expect("the row Medium");
            match &row.value {
                RowValue::One { text, .. } => text.clone(),
                RowValue::Absent => String::new(),
                other => panic!("{other:?}"),
            }
        })
    }

    /// The interruption point `name` on page `page`: the source, or a target.
    fn point(&mut self, page: usize, name: &str, source: bool, x: i64, y: i64) -> Uuid {
        self.placed(page, name, source, x, y).0
    }

    /// [`Self::point`], and what the step said.
    fn placed(&mut self, page: usize, name: &str, source: bool, x: i64, y: i64) -> (Uuid, Vec<String>) {
        let (key, direction) = if source {
            ("ew.iso.ip@qet10", "source")
        } else {
            ("ew.iso.ip-target@qet10", "target")
        };
        let (symbol, copies) = self.copies(key);
        let r = run(
            &mut self.s,
            "ip.place",
            json!({"page": self.pages[page].to_string(), "symbol": symbol.to_string(), "pos": [x * STEP, y * STEP],
                "name": name, "direction": direction, "copies": copies}),
        )
        .expect("the interruption point");
        (created(&r, Kind::Function), notices(&r))
    }

    /// A tube on page `page` between two connection points: its line and what the step said.
    fn tube(&mut self, page: usize, a: (Uuid, u16), b: (Uuid, u16)) -> (Uuid, Vec<String>) {
        let r = run(
            &mut self.s,
            "connection.draw",
            json!({"a": {"cp": {"function": a.0.to_string(), "idx": a.1}},
                "b": {"cp": {"function": b.0.to_string(), "idx": b.1}},
                "page": self.pages[page].to_string(), "kind": {"fluid": {}}}),
        )
        .expect("the tube");
        (created(&r, Kind::Connection), notices(&r))
    }

    /// `path` of the lines set as their cells and rows set it.
    fn set(&mut self, line: Uuid, path: &str, value: Value) -> Vec<String> {
        let r = run(
            &mut self.s,
            "fields.set",
            json!({"kind": "connection", "targets": [line.to_string()], "path": path, "value": value}),
        )
        .expect(path);
        notices(&r)
    }

    fn part(&self, number: &str) -> Value {
        json!({"copy": library_part(&self.s, number).to_string()})
    }

    fn delete(&mut self, line: Uuid) -> Vec<String> {
        let r = run(
            &mut self.s,
            "connection.delete",
            json!({"connections": [line.to_string()]}),
        )
        .expect("deleted");
        notices(&r)
    }

    fn symbol(&self, f: Uuid) -> Uuid {
        let q = self.s.query();
        let mut reps = q.idx().reps_of_function(Id::from_uuid(f));
        reps.next().expect("a symbol").as_uuid()
    }

    /// The symbol of function `f` deleted, as Del deletes it.
    fn erase(&mut self, f: Uuid) -> Vec<String> {
        self.erase_reps(&[self.symbol(f)])
    }

    fn erase_reps(&mut self, reps: &[Uuid]) -> Vec<String> {
        let targets: Vec<Value> = reps
            .iter()
            .map(|r| json!({"kind": "representation", "id": r.to_string()}))
            .collect();
        let r = run(&mut self.s, "edit.delete", json!({ "targets": targets })).expect("deleted");
        notices(&r)
    }

    /// The symbols of page `page` and their copy as the clipboard holds it.
    fn copied(&self, page: usize) -> (Vec<Uuid>, Value) {
        let q = self.s.query();
        let here = q
            .reps()
            .iter()
            .filter(|(_, r)| r.page.as_uuid() == self.pages[page]);
        let reps: Vec<Uuid> = here.map(|(id, _)| id.as_uuid()).collect();
        let text = self.s.copy_fragment(&reps).expect("copied").text;
        let read = ew_api::window::parse_fragment(&text).expect("the copy reads");
        (reps, read.params)
    }

    /// `fragment` pasted on page `page`, `right` columns right of where it was copied.
    fn paste(&mut self, page: usize, fragment: &Value, right: i64) -> Vec<String> {
        let at = &fragment["anchor"];
        let at = json!([at[0].as_i64().expect("x") + right * STEP, at[1]]);
        let r = run(
            &mut self.s,
            "edit.paste",
            json!({"page": self.pages[page].to_string(), "at": at, "fragment": fragment}),
        )
        .expect("pasted");
        notices(&r)
    }

    /// Two cylinders on 201 and 203 and the tube between them through a pair to 202 and one on to 203: its lines in
    /// page order, and the two cylinders' ports.
    fn over_three_pages(&mut self) -> ([Uuid; 3], [Uuid; 2], Uuid) {
        run(
            &mut self.s,
            "page.create",
            json!({"kind": "fluid", "number": 203}),
        )
        .expect("page 203");
        let third = self.s.page_tables("203").expect("page 203").page;
        let (first, middle) = (self.pages[0], self.pages[1]);
        let m1 = self.cylinder(0, 10, 10);
        let s1 = self.point(0, "AA", true, 20, 20);
        let (t1, s2) = (
            self.point(1, "AA", false, 20, 20),
            self.point(1, "BB", true, 40, 20),
        );
        let a = self.tube(0, (m1, 0), (s1, 0)).0;
        let b = self.tube(1, (t1, 0), (s2, 0)).0;
        self.pages = [first, third];
        let m2 = self.cylinder(1, 10, 10);
        let t2 = self.point(1, "BB", false, 20, 20);
        let c = self.tube(1, (t2, 0), (m2, 0)).0;
        ([a, b, c], [m1, m2], middle)
    }

    /// The tubes in the lists' order.
    fn rows(&self) -> Vec<Row> {
        let q = self.s.query();
        q.get::<ew_derive::TubeRows>(())
            .iter()
            .map(|r| Row {
                tag: r.tag.clone(),
                ends: [r.from.text.clone(), r.to.text.clone()],
                typed: match r.length {
                    TubeLength::Typed(n) => Some(n.0),
                    _ => None,
                },
                od: r.props.od.as_ref().map(|o| o.value.0),
                fitted: [&r.from, &r.to]
                    .into_iter()
                    .filter(|e| e.fitting.is_some())
                    .map(|e| e.text.clone())
                    .collect(),
                lines: r.constituents.len(),
            })
            .collect()
    }

    /// The one tube with an end `end`.
    fn row(&self, end: &str) -> Row {
        let rows = self.rows();
        let mut at = rows.iter().filter(|r| r.ends.iter().any(|e| e == end));
        let one = at
            .next()
            .unwrap_or_else(|| panic!("a tube at {end}: {rows:?}"))
            .clone();
        assert!(at.next().is_none(), "one tube at {end}: {rows:?}");
        one
    }

    /// The line kind each of `lines` holds.
    fn line_kinds<const N: usize>(&self, lines: [Uuid; N]) -> [String; N] {
        let q = self.s.query();
        lines.map(
            |l| match &q.connections().get(Id::from_uuid(l)).expect("a line").kind {
                ew_schema::ConnectionKind::Fluid(line) => {
                    ew_derive::text::line_kind(&line.line_kind).english()
                }
                other => panic!("a fluid line: {other:?}"),
            },
        )
    }

    fn label(&self, f: Uuid, idx: u16) -> String {
        ew_derive::cp_label(&self.s.query(), ew_derive::CpRef::new(Id::from_uuid(f), idx))
    }

    /// Two cylinders, one a page, and the tube between them through the pair IP: the line on 201 (at the source), the
    /// line on 202 (at the target, which the lists name the tube by) and the two cylinders' ports.
    fn through_a_pair(&mut self) -> ([Uuid; 2], [Uuid; 2]) {
        let (m1, m2) = (self.cylinder(0, 10, 10), self.cylinder(1, 10, 10));
        let (source, target) = (
            self.point(0, "IP", true, 20, 20),
            self.point(1, "IP", false, 20, 20),
        );
        let far = self.tube(0, (m1, 0), (source, 0)).0;
        let near = self.tube(1, (target, 0), (m2, 0)).0;
        ([far, near], [m1, m2])
    }
}

fn created(r: &ew_api::Receipt, kind: Kind) -> Uuid {
    r.created
        .iter()
        .find(|k| k.0 == kind)
        .map(|k| k.1.as_uuid())
        .unwrap_or_else(|| panic!("a {kind:?} made"))
}

/// A source with two targets (a supply taken to two pages) joins no lines: the line at the source and the line at each
/// target are a tube each, in every list, each with a length of its own. The second target gone, the first is one tube
/// again with what was set on it.
#[test]
fn a_source_with_two_targets_is_a_tube_at_each_point() {
    let mut k = Kit::new(2604);
    let (lines, [m1, m2]) = k.through_a_pair();
    k.set(lines[1], "tube_length", json!(5 * M));
    let second = k.point(1, "IP", false, 40, 20);
    let m3 = k.cylinder(1, 40, 10);
    let third = k.tube(1, (second, 0), (m3, 0)).0;
    let ends: Vec<String> = [m1, m2, m3].map(|f| k.label(f, 0)).to_vec();
    assert_eq!(k.rows().len(), 3, "{:?}", k.rows());
    for (line, end, metres) in [
        (lines[0], &ends[0], 1),
        (lines[1], &ends[1], 2),
        (third, &ends[2], 3),
    ] {
        k.set(line, "tube_length", json!(metres * M));
        let row = k.row(end);
        assert_eq!((row.lines, row.typed), (1, Some(metres * M)), "{row:?}");
    }
    let kinds = |s: &Session, kind: &str| {
        ew_api::output::row_export(
            &s.query(),
            &ew_api::output::RowExport::Kind(kind.to_owned()),
            None,
        )
        .expect("the list")
        .csv
    };
    let list = kinds(&k.s, "tube_list");
    for end in &ends {
        assert!(list.contains(end.as_str()), "{end}: {list}");
    }
    k.erase(second);
    let row = k.row(&ends[0]);
    assert_eq!((row.lines, row.typed), (2, Some(3 * M)), "{row:?}");
    assert_eq!(k.row(&ends[1]), row);
}

/// A tube through a pair is one tube wherever a value of it is typed: a length or a tube typed on either of its lines is
/// the whole tube's, not added to what the other line held, and emptied on one it is gone; Properties reads it on
/// both lines.
#[test]
fn a_value_typed_on_either_line_of_a_tube_is_the_tubes() {
    let mut k = Kit::new(2605);
    let (lines, [m1, _]) = k.through_a_pair();
    let end = k.label(m1, 0);
    let shown = |s: &Session, line: Uuid, key: &str| {
        let sheet = s.property_sheet(&[line]);
        let row = sheet
            .sections
            .iter()
            .flat_map(|x| &x.rows)
            .find(|r| r.key == format!("connection/{key}"))
            .unwrap_or_else(|| panic!("the row {key}"));
        match &row.value {
            ew_api::output::RowValue::One { json, .. } => Some(json.clone()),
            _ => None,
        }
    };
    for (n, line) in [(7, lines[1]), (4, lines[0]), (4, lines[1]), (9, lines[0])] {
        k.set(line, "tube_length", json!(n * M));
        assert_eq!(k.row(&end).typed, Some(n * M));
        for l in lines {
            assert_eq!(shown(&k.s, l, "tube_length"), Some(json!(n * M)), "{n} m");
        }
    }
    k.set(lines[1], "tube_length", Value::Null);
    assert_eq!(k.row(&end).typed, None);
    k.set(lines[1], "tube_length", json!(7 * M));
    assert_eq!(
        k.row(&end).typed,
        Some(7 * M),
        "nothing left of the length before"
    );
    for (part, od, line) in [
        ("EW-GEN-TUB-8", 8_000_000, lines[0]),
        ("EW-GEN-TUB-6", 6_000_000, lines[1]),
    ] {
        let value = k.part(part);
        k.set(line, "tube_part", value.clone());
        assert_eq!(k.row(&end).od, Some(od));
        for l in lines {
            assert_eq!(shown(&k.s, l, "tube_part"), Some(value.clone()), "{part}");
        }
    }
    k.set(lines[0], "tube_part", Value::Null);
    assert_eq!(k.row(&end).od, None, "the project has no default tube");
}

/// A line deleted of a tube over two pages: the line that stays keeps the tube, the number of one's own and the fitting
/// at its own end, whichever of the two held them. The typed length was the whole tube's: it is taken off, which the
/// step says, whichever half goes.
#[test]
fn half_a_tube_deleted_leaves_what_was_set_to_the_other_half() {
    for gone in [0, 1] {
        let mut k = Kit::new(2601);
        let (lines, ends) = k.through_a_pair();
        let listed = lines[1];
        k.set(listed, "tube_length", json!(7 * M));
        let (tube, fitting) = (k.part("EW-GEN-TUB-8"), k.part("EW-GEN-FIT-6"));
        k.set(listed, "tube_part", tube);
        k.set(listed, "number", json!({"frozen": "A1"}));
        k.set(lines[0], "fitting_a", fitting.clone());
        k.set(listed, "fitting_b", fitting);
        let label = k.label(ends[1 - gone], 0);
        assert_eq!(k.row(&label).lines, 2);
        let said = k.delete(lines[gone]);
        let row = k.row(&label);
        assert_eq!(
            (row.typed, row.od, row.lines, row.fitted),
            (None, Some(8_000_000), 1, vec![label]),
            "line {gone} deleted"
        );
        assert_eq!(row.tag, "A1", "line {gone} deleted");
        assert!(taken_off(&said, "A1, 7 m"), "line {gone} deleted: {said:?}");
    }
}

/// Whether the step said that the typed length of a tube (`A1, 7 m`) is taken off.
fn taken_off(said: &[String], tube: &str) -> bool {
    let words = format!("the typed length of tube {tube}, holds no longer");
    said.iter().any(|n| n.contains(&words))
}

/// A tube of three lines, one a page, with a length, a tube and a number of one's own: whichever line goes, by itself or
/// with its page, the length is taken off every part and said, each part keeps the tube, and the number stays on one.
#[test]
fn a_tube_over_three_pages_loses_nothing_unsaid() {
    for gone in [0, 1, 2, 3] {
        let mut k = Kit::new(2609);
        let (lines, ends, middle) = k.over_three_pages();
        k.set(lines[2], "tube_length", json!(7 * M));
        let tube = k.part("EW-GEN-TUB-8");
        k.set(lines[2], "tube_part", tube);
        k.set(lines[2], "number", json!({"frozen": "A1"}));
        assert_eq!(k.rows().len(), 1);
        assert_eq!(
            (k.rows()[0].lines, k.rows()[0].typed),
            (3, Some(7 * M)),
            "{:?}",
            k.rows()
        );
        let said = match lines.get(gone) {
            Some(l) => k.delete(*l),
            None => {
                let pages = json!({"pages": [middle.to_string()]});
                notices(&run(&mut k.s, "page.delete", pages).expect("202 deleted"))
            }
        };
        assert!(taken_off(&said, "A1, 7 m"), "{gone}: {said:?}");
        let rows = k.rows();
        assert_eq!(rows.len(), if gone == 1 || gone == 3 { 2 } else { 1 });
        for r in &rows {
            assert_eq!((r.typed, r.od), (None, Some(8_000_000)), "{gone}: {rows:?}");
        }
        let numbered = rows.iter().filter(|r| r.tag == "A1").count();
        assert_eq!(numbered, 1, "{gone}: {rows:?}");
        assert!(one_number(&k.s).is_empty());
        if gone == 0 || gone == 2 {
            k.row(&k.label(ends[usize::from(gone == 0)], 0));
        }
    }
}

/// A second target makes two tubes of one, as a tee does: the length typed for the whole is on neither, which the step
/// says. What is typed on one of them after is that one's: with the second target gone the whole tube has no length, and
/// the step says that too.
#[test]
fn a_second_target_takes_the_length_of_the_whole_off() {
    let mut k = Kit::new(2610);
    let (lines, ends) = k.through_a_pair();
    k.set(lines[1], "tube_length", json!(7 * M));
    let (second, said) = k.placed(1, "IP", false, 40, 20);
    let rows = k.rows();
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert!(rows.iter().all(|r| r.typed.is_none()), "{rows:?}");
    assert!(taken_off(&said, "202.1, 7 m"), "{said:?}");

    k.set(lines[1], "tube_length", json!(2 * M + M / 2));
    let target = json!({"kind": "representation", "id": k.symbol(second).to_string()});
    let r = run(&mut k.s, "edit.delete", json!({ "targets": [target] })).expect("deleted");
    let row = k.row(&k.label(ends[0], 0));
    assert_eq!(
        (row.lines, row.typed),
        (2, None),
        "one half was measured: {row:?}"
    );
    assert!(taken_off(&notices(&r), "202.1, 2.5 m"), "{:?}", notices(&r));
    // The length as the reader's language writes a decimal.
    let cat = ew_api::catalogue();
    let mut dutch = r.outcome.notices.iter().map(|n| cat.text_or_english(n, "nl-NL"));
    assert!(dutch.any(|n| n.contains("202.1, 2,5 m,")), "2,5 m in Dutch");
}

/// The half left of a tube has no length of its own: joined by its name to another tube of 3 m, the two have none.
#[test]
fn a_half_left_is_no_measure_of_the_tube_it_joins() {
    let mut k = Kit::new(2611);
    let (lines, ends) = k.through_a_pair();
    k.set(lines[1], "tube_length", json!(7 * M));
    k.delete(lines[1]);
    let old = {
        let q = k.s.query();
        let target = q.functions().iter().find(|(_, f)| {
            matches!(&f.kind, ew_schema::FunctionKind::Ip(i) if i.direction == ew_schema::IpDirection::Target)
        });
        target.map(|(id, _)| id.as_uuid())
    };
    if let Some(old) = old {
        k.erase(old);
    }
    let (m3, other) = (k.cylinder(1, 40, 10), k.point(1, "ZZ", false, 40, 20));
    let joined = k.tube(1, (other, 0), (m3, 0)).0;
    k.set(joined, "tube_length", json!(3 * M));
    let r = run(
        &mut k.s,
        "fields.set",
        json!({"kind": "function", "targets": [other.to_string()], "path": "kind.ip.name", "value": "IP"}),
    )
    .expect("the source's name");
    let row = k.row(&k.label(ends[0], 0));
    assert_eq!((row.lines, row.typed), (2, None), "{row:?}");
    assert!(
        notices(&r).iter().any(|n| n.contains(", 3 m, holds no longer")),
        "{:?}",
        notices(&r)
    );
}

/// A copy of half a tube, pasted beside it or made with its page, is a second target: no half and no copy has the whole
/// tube's length.
#[test]
fn a_copy_of_half_a_tube_has_not_the_length_of_the_whole() {
    for page_copy in [false, true] {
        let mut k = Kit::new(2612);
        let (lines, _) = k.through_a_pair();
        k.set(lines[1], "tube_length", json!(7 * M));
        let said = if page_copy {
            let spec = ew_api::PageCopySpec {
                pages: vec![k.pages[1]],
                folios: ew_api::CopyFolios::Offset(10),
                structure: Vec::new(),
                rename: Vec::new(),
            };
            let command = k.s.copy_pages(&spec).expect("composed").command;
            notices(&run(&mut k.s, &command.name, command.params).expect("copied"))
        } else {
            let (_, fragment) = k.copied(1);
            k.paste(1, &fragment, 24)
        };
        assert!(taken_off(&said, "202.1, 7 m"), "{said:?}");
        let rows = k.rows();
        assert_eq!(rows.len(), 3, "{rows:?}");
        assert!(rows.iter().all(|r| r.typed.is_none()), "{rows:?}");
    }
}

/// A half of a tube (its interruption point and its cylinder) cut and pasted back, whichever half: the tube is one again
/// with the length, the tube and the number of one's own it had, the length not added to itself.
#[test]
fn half_a_tube_cut_and_pasted_is_the_tube_it_was() {
    for page in [1, 0] {
        half_cut_and_pasted(page);
    }
}

fn half_cut_and_pasted(page: usize) {
    let mut k = Kit::new(2606);
    let (lines, ends) = k.through_a_pair();
    k.set(lines[1], "tube_length", json!(7 * M));
    let tube = k.part("EW-GEN-TUB-8");
    k.set(lines[1], "tube_part", tube);
    k.set(lines[1], "number", json!({"frozen": "A1"}));
    let label = k.label(ends[1 - page], 0);
    let read = |k: &Kit| {
        let mut row = k.row(&label);
        row.ends.sort();
        row
    };
    let was = read(&k);
    let (reps, fragment) = k.copied(page);
    k.erase_reps(&reps);
    let left = k.row(&label);
    assert_eq!((left.lines, left.typed), (1, None), "{left:?}");
    k.paste(page, &fragment, 0);
    assert_eq!(read(&k), was, "the half on page {page} cut and pasted");
}

/// Two tubes that become one through a pair have the sum of their lengths where both were typed; where one was not,
/// the tube has no typed length, for a tube cut to a part of its way would be too short, and the step says so. Of two
/// tube parts the one of the line the lists name it by stays, and the step names the other.
#[test]
fn tubes_joined_by_a_pair_add_their_typed_lengths_or_say_that_one_goes() {
    for (second, joined) in [(Some(3), Some(5 * M)), (None, None)] {
        let mut k = Kit::new(2602);
        let (m1, m2) = (k.cylinder(0, 10, 10), k.cylinder(1, 10, 10));
        let (source, target) = (k.point(0, "IP", true, 20, 20), k.point(1, "P", false, 20, 20));
        let far = k.tube(0, (m1, 0), (source, 0)).0;
        let near = k.tube(1, (target, 0), (m2, 0)).0;
        k.set(far, "tube_length", json!(2 * M));
        if let Some(n) = second {
            k.set(near, "tube_length", json!(n * M));
        }
        let (six, eight) = (k.part("EW-GEN-TUB-6"), k.part("EW-GEN-TUB-8"));
        k.set(far, "tube_part", six);
        k.set(near, "tube_part", eight);
        let r = run(
            &mut k.s,
            "fields.set",
            json!({"kind": "function", "targets": [target.to_string()], "path": "kind.ip.name", "value": "IP"}),
        )
        .expect("the target takes the source's name");
        let row = k.row(&k.label(m1, 0));
        assert_eq!((row.lines, row.typed, row.od), (2, joined, Some(8_000_000)));
        let said = notices(&r);
        let named = |part: &str| said.iter().any(|n| n.contains(part));
        assert_eq!(
            named("the typed length of tube 201.1, 2 m,"),
            joined.is_none(),
            "{said:?}"
        );
        assert!(named("on one of its lines goes"), "{said:?}");
    }
}

/// Two tubes that become one have one line kind, on each of its lines: the one a person set, a working line being what a
/// tube is without one; of two set, that of the line the lists name the tube by, and the step names the other.
#[test]
fn tubes_joined_by_a_pair_have_one_line_kind_or_say_that_one_goes() {
    for (far_kind, near_kind, kind, said) in [
        ("pilot", "working", "pilot", None),
        ("working", "pilot", "pilot", None),
        (
            "exhaust",
            "pilot",
            "pilot",
            Some("exhaust on one of its lines goes"),
        ),
    ] {
        let mut k = Kit::new(2615);
        let (m1, m2) = (k.cylinder(0, 10, 10), k.cylinder(1, 10, 10));
        let (source, target) = (k.point(0, "IP", true, 20, 20), k.point(1, "P", false, 20, 20));
        let far = k.tube(0, (m1, 0), (source, 0)).0;
        let near = k.tube(1, (target, 0), (m2, 0)).0;
        k.set(far, "line_kind", json!(far_kind));
        k.set(near, "line_kind", json!(near_kind));
        let r = run(
            &mut k.s,
            "fields.set",
            json!({"kind": "function", "targets": [target.to_string()], "path": "kind.ip.name", "value": "IP"}),
        )
        .expect("the target takes the source's name");
        assert_eq!(k.line_kinds([far, near]), [kind; 2], "{far_kind} and {near_kind}");
        let lost: Vec<String> = r
            .outcome
            .notices
            .iter()
            .filter(|n| ew_api::lost_work(n))
            .map(ew_api::Text::english)
            .collect();
        assert_eq!(lost.len(), usize::from(said.is_some()), "{lost:?}");
        if let Some(said) = said {
            assert!(lost[0].contains(said), "{lost:?}");
        }
        // One tube, whichever of its lines the kind is chosen on: a working line too.
        k.set(far, "line_kind", json!("working"));
        assert_eq!(k.line_kinds([far, near]), ["working"; 2]);
    }
}

/// A tee drawn into a tube makes two of it: neither has the length typed for the whole, which the step says, both have
/// its tube, and each fitting stays at its own end, none at the tee. The branch taken away, the two are one again
/// with the fittings of its two ends.
#[test]
fn a_tee_drawn_into_a_tube_leaves_each_end_its_fitting_and_no_part_the_whole_length() {
    let mut k = Kit::new(2603);
    let (m1, m2, m3) = (
        k.cylinder(0, 10, 10),
        k.cylinder(0, 30, 10),
        k.cylinder(0, 50, 10),
    );
    let at = |k: &Kit, f: Uuid| {
        ew_derive::cp_point(
            &k.s.query(),
            Id::<Function>::from_uuid(f),
            0,
            Id::from_uuid(k.pages[0]),
        )
        .expect("drawn")
    };
    let (a, b) = (at(&k, m1), at(&k, m2));
    let y = a.y.0 + 6 * STEP;
    let r = run(
        &mut k.s,
        "connection.draw",
        json!({"a": {"cp": {"function": m1.to_string(), "idx": 0}}, "b": {"cp": {"function": m2.to_string(), "idx": 0}},
            "page": k.pages[0].to_string(), "kind": {"fluid": {}},
            "route": [[a.x.0, a.y.0], [a.x.0, y], [b.x.0, y], [b.x.0, b.y.0]]}),
    )
    .expect("the tube");
    let line = created(&r, Kind::Connection);
    k.set(line, "tube_length", json!(4 * M));
    let (tube, fitting) = (k.part("EW-GEN-TUB-6"), k.part("EW-GEN-FIT-6"));
    k.set(line, "tube_part", tube);
    k.set(line, "fitting_a", fitting.clone());
    k.set(line, "fitting_b", fitting);
    let r = run(
        &mut k.s,
        "connection.draw",
        json!({"a": {"on_connection": {"connection": line.to_string(), "at": [a.x.0 + 5 * STEP, y]}},
            "b": {"cp": {"function": m3.to_string(), "idx": 0}}, "page": k.pages[0].to_string(),
            "kind": {"fluid": {}}}),
    )
    .expect("the branch");
    let said = notices(&r);
    assert!(
        said.iter()
            .any(|n| n.contains("the typed length of tube 201.1, 4 m,")),
        "{said:?}"
    );
    let (la, lb) = (k.label(m1, 0), k.label(m2, 0));
    for l in [&la, &lb] {
        let row = k.row(l);
        assert_eq!(
            (row.typed, row.od, &row.fitted),
            (None, Some(6_000_000), &vec![l.clone()]),
            "{row:?}"
        );
    }
    let branch = {
        let q = k.s.query();
        let at = ew_model_end(m3);
        q.connections()
            .iter()
            .find(|(_, c)| c.a == at || c.b == at)
            .map(|(id, _)| id.as_uuid())
            .expect("the branch")
    };
    k.delete(branch);
    let row = k.row(&la);
    let mut fitted = row.fitted.clone();
    fitted.sort();
    assert_eq!((row.lines, row.typed, row.od), (1, None, Some(6_000_000)));
    assert_eq!(fitted, [la, lb], "each end its own fitting");
}

/// Doc 11 §2.8 rule 21: Propose fittings… gives a tee the T whose tubes are its three, a person's own by its sizes, and
/// no union; it is the tee's part, counted once in the parts list and shown in the tee's Properties, and Undo takes it
/// off. A junction of wires has none.
#[test]
fn a_tee_takes_the_t_that_fits_its_three_tubes() {
    let mut k = Kit::new(2611);
    for part in ["EW-GEN-FIT-U-6", "EW-GEN-FIT-T-6"] {
        let copies = k.s.module_part_copies(library_part(&k.s, part));
        run(&mut k.s, "library.embed", json!({ "copies": copies })).expect(part);
    }
    let tube = k.part("EW-GEN-TUB-6");
    let fluid = json!({"line_tags": "page_counter", "default_tube": {"part": tube}});
    let settings = json!({"member": "fluid", "value": fluid});
    run(&mut k.s, "project.settings.set", settings).expect("a default tube");
    let (m1, m2, m3) = (
        k.cylinder(0, 10, 10),
        k.cylinder(0, 30, 10),
        k.cylinder(0, 50, 10),
    );
    let line = k.tube(0, (m1, 0), (m2, 0)).0;
    let (a, b) = {
        let q = k.s.query();
        let at =
            |f: Uuid| ew_derive::cp_point(&q, Id::<Function>::from_uuid(f), 0, Id::from_uuid(k.pages[0]));
        (at(m1).expect("drawn"), at(m2).expect("drawn"))
    };
    let y = a.y.0 + 6 * STEP;
    let route = json!([[a.x.0, a.y.0], [a.x.0, y], [b.x.0, y], [b.x.0, b.y.0]]);
    run(
        &mut k.s,
        "connection.route",
        json!({"connection": line.to_string(), "route": route}),
    )
    .expect("routed");
    assert_eq!(k.s.propose_fittings(&[]).tees, []);
    run(
        &mut k.s,
        "connection.draw",
        json!({"a": {"on_connection": {"connection": line.to_string(), "at": [a.x.0 + 5 * STEP, y]}},
            "b": {"cp": {"function": m3.to_string(), "idx": 0}}, "page": k.pages[0].to_string(),
            "kind": {"fluid": {}}}),
    )
    .expect("the branch");

    let proposal = k.s.propose_fittings(&[]);
    let [group] = &proposal.tees[..] else {
        panic!("one tee: {:?}", proposal.tees);
    };
    let numbers: Vec<&str> = group.offers.iter().map(|o| o.number.as_str()).collect();
    assert_eq!(
        (&group.ods[..], &numbers[..]),
        (&[6_000_000; 3][..], &["EW-GEN-FIT-T-6"][..])
    );
    let tee = group.tees[0];
    let chosen = [vec![None; proposal.groups.len()], vec![Some(0)]].concat();
    assert_eq!((proposal.ends_set(&chosen), proposal.plugs_set(&chosen)), (1, 0));
    let set = proposal.command(&chosen).expect("a command");
    k.s.execute(&set).expect("set");
    assert_eq!(k.s.propose_fittings(&[]).tees, []);
    let row = |k: &Kit, of: Uuid| {
        let sheet = k.s.property_sheet(&[of]);
        (sheet.sections.into_iter().flat_map(|s| s.rows)).find(|r| r.key == "junction/fitting")
    };
    let shown = row(&k, tee).expect("the row Fitting");
    assert!(
        matches!(&shown.value, RowValue::One { text, .. } if text.starts_with("EW-GEN-FIT-T-6")),
        "{:?}",
        shown.value
    );
    k.s.undo(&ew_api::Origin::Gui).expect("undone");
    assert_eq!(k.s.propose_fittings(&[]).tees.len(), 1);

    // A tube there without a size is named, and the tee waits for it.
    let settings = json!({"member": "fluid", "value": {"line_tags": "page_counter"}});
    run(&mut k.s, "project.settings.set", settings).expect("no default tube");
    let proposal = k.s.propose_fittings(&[]);
    assert_eq!(
        (proposal.tees.len(), proposal.unsized_tubes.is_empty()),
        (0, false)
    );
    assert_eq!(row(&k, tee).expect("the row Fitting").value, RowValue::Absent);

    let mut s = crate::common::sample();
    let wires = {
        let q = s.query();
        let of = |j: &ew_schema::Junction| {
            (j.sequence.iter()).all(|c| {
                (q.connections().get(*c))
                    .is_some_and(|c| !matches!(c.kind, ew_schema::ConnectionKind::Fluid(_)))
            })
        };
        let j = q.junctions().iter().find(|(_, j)| of(j));
        j.expect("a junction of wires").0.as_uuid()
    };
    let sheet = s.property_sheet(&[wires]);
    assert!((sheet.sections.iter().flat_map(|s| &s.rows)).all(|r| r.key != "junction/fitting"));
    let why = run(
        &mut s,
        "fields.set",
        json!({"kind": "junction", "targets": [wires.to_string()], "path": "fitting", "value": null}),
    )
    .expect_err("no tee");
    assert!(
        format!("{why:?}").contains("only a tee of tubes has a fitting"),
        "{why:?}"
    );
}

/// Doc 11 §8.4 rule 24: three tees in a row make eight tubes, two of them from tee to tee. Propose fittings… gives each
/// tee its T, and the parts summary, the order list and the parts list count every tube and every T once: the metres are
/// those of the cut list. A tube between two tees whose length is taken off is a piece without one in both.
#[test]
fn the_tubes_between_the_tees_are_in_the_order_list_as_in_the_cut_list() {
    let mut k = Kit::new(2612);
    let copies = k.s.module_part_copies(library_part(&k.s, "EW-GEN-FIT-T-6"));
    run(&mut k.s, "library.embed", json!({ "copies": copies })).expect("the T");
    let tube = k.part("EW-GEN-TUB-6");
    let fluid =
        json!({"line_tags": "page_counter", "default_tube": {"part": tube}, "cut_allowance": 15_000_000});
    let settings = json!({"member": "fluid", "value": fluid});
    run(&mut k.s, "project.settings.set", settings).expect("a default tube");
    let on = [2, 10, 18, 26, 34].map(|x| k.cylinder(0, x, 10));
    let line = k.tube(0, (on[0], 0), (on[4], 0)).0;
    let page = Id::from_uuid(k.pages[0]);
    let at = |k: &Kit, f: Uuid| {
        ew_derive::cp_point(&k.s.query(), Id::<Function>::from_uuid(f), 0, page).expect("drawn")
    };
    let (a, b) = (at(&k, on[0]), at(&k, on[4]));
    let y = a.y.0 + 6 * STEP;
    let route = json!([[a.x.0, a.y.0], [a.x.0, y], [b.x.0, y], [b.x.0, b.y.0]]);
    let params = json!({"connection": line.to_string(), "route": route});
    run(&mut k.s, "connection.route", params).expect("routed");
    for f in &on[1..4] {
        let x = at(&k, *f).x.0;
        let under = {
            let page = k.s.page_tables("201").expect("the page");
            let runs = |c: &[(i64, i64)]| {
                (c.windows(2)).any(|w| w[0].1 == y && w[1].1 == y && (w[0].0 < x) != (w[1].0 < x))
            };
            (page.connections.iter().find(|c| runs(&c.polyline)))
                .expect("the line there")
                .id
        };
        let params = json!({"a": {"on_connection": {"connection": under.to_string(), "at": [x, y]}},
            "b": {"cp": {"function": f.to_string(), "idx": 0}}, "page": k.pages[0].to_string(),
            "kind": {"fluid": {}}});
        run(&mut k.s, "connection.draw", params).expect("a branch");
    }
    k.tube(0, (on[1], 1), (on[2], 1));

    let tubes: Vec<(Uuid, bool)> = {
        let rows = k.s.query().get::<ew_derive::TubeRows>(());
        (rows.iter())
            .map(|r| (r.id.as_uuid(), r.from.device.is_none() && r.to.device.is_none()))
            .collect()
    };
    let between: Vec<Uuid> = tubes.iter().filter(|(_, tees)| *tees).map(|(t, _)| *t).collect();
    assert_eq!(
        (tubes.len(), between.len()),
        (8, 2),
        "eight tubes, two from tee to tee"
    );
    for (n, (tube, _)) in (1..).zip(&tubes) {
        k.set(*tube, "tube_length", json!(n * M));
    }
    let proposal = k.s.propose_fittings(&[]);
    let chosen = [
        vec![None; proposal.groups.len()],
        vec![Some(0); proposal.tees.len()],
    ]
    .concat();
    k.s.execute(&proposal.command(&chosen).expect("a T"))
        .expect("set");

    let lines = |k: &Kit, kind: &str, part: &str| -> Vec<String> {
        let kind = ew_api::output::RowExport::Kind(kind.to_owned());
        let csv = ew_api::output::row_export(&k.s.query(), &kind, None)
            .expect("the list")
            .csv;
        (csv.lines().filter(|l| l.contains(part)).map(str::to_owned)).collect()
    };
    let of = |k: &Kit, kind: &str, part: &str| {
        let found = lines(k, kind, part);
        let [one] = &found[..] else {
            panic!("{kind}: {found:?}")
        };
        one.clone()
    };
    // 1 to 8 m, and 15 mm at each end of the eight.
    let cut = lines(&k, "tube_cut_list", "Order length");
    assert!(cut.len() == 1 && cut[0].contains(",8,,36.24,"), "{cut:?}");
    for kind in ["parts_summary", "order_list"] {
        let row = of(&k, kind, "EW-GEN-TUB-6");
        assert!(row.contains(",36.24,m,"), "{kind}: {row}");
        assert!(of(&k, kind, "EW-GEN-FIT-T-6").contains(",3,pc,"), "{kind}");
    }
    let summary = |part| of(&k, "parts_summary", part);
    assert!(summary("EW-GEN-TUB-6").contains("8 tubes, lengths summed and 15 mm more at each end"));
    assert!(
        summary("EW-GEN-FIT-T-6").contains("3 tees"),
        "{}",
        summary("EW-GEN-FIT-T-6")
    );
    assert_eq!(lines(&k, "parts_list", "EW-GEN-TUB-6").len(), 8);
    assert_eq!(lines(&k, "parts_list", "EW-GEN-FIT-T-6").len(), 3);

    k.set(between[0], "tube_length", Value::Null);
    for kind in ["parts_summary", "order_list"] {
        let row = of(&k, kind, "EW-GEN-TUB-6");
        assert!(row.contains("and 1 piece without a length"), "{kind}: {row}");
    }
}

/// The EW-FL-022 findings of a check while drawing.
fn one_number(s: &Session) -> Vec<ew_api::checks::Finding> {
    s.check(&ew_api::checks::PRE_DELIVERY, ew_api::checks::CheckMode::Online)
        .findings
        .into_iter()
        .filter(|f| f.rule == "EW-FL-022")
        .collect()
}

/// A new tube never takes a number a tube shows as its own, whichever page that tube is on. A number typed twice is
/// found, both tubes named by their ends in both languages, and the quick fix leaves it to the first tube that has it
/// as its own and numbers the other anew; the two lines of one tube may show one number.
#[test]
fn no_two_tubes_have_one_number() {
    let mut k = Kit::new(2607);
    let at: Vec<Uuid> = (0..4).map(|i| k.cylinder(0, 10 + 12 * i, 10)).collect();
    let elsewhere = (k.cylinder(1, 10, 10), k.cylinder(1, 30, 10));
    let first = k.tube(0, (at[0], 0), (at[1], 0)).0;
    let other = k.tube(1, (elsewhere.0, 0), (elsewhere.1, 0)).0;
    let tag = |k: &Kit, f: Uuid, idx: u16| k.row(&k.label(f, idx)).tag;
    assert_eq!(tag(&k, at[0], 0), "201.1");
    k.set(first, "number", json!({"frozen": "201.1"}));
    k.set(other, "number", json!({"frozen": "201.2"}));
    let second = k.tube(0, (at[2], 0), (at[3], 0)).0;
    assert_eq!(
        tag(&k, at[2], 0),
        "201.3",
        "201.1 and 201.2 are shown by other tubes"
    );
    assert!(one_number(&k.s).is_empty());

    k.set(second, "number", json!({"frozen": "201.2"}));
    let found = one_number(&k.s);
    let [f] = found.as_slice() else {
        panic!("one finding: {found:#?}")
    };
    let en = ew_checks::render(f, "en-GB");
    let nl = ew_checks::render(f, "nl-NL");
    assert!(en.starts_with("tube number 201.2 is on 2 tubes: "), "{en}");
    assert!(nl.starts_with("slangnummer 201.2 staat op 2 slangen: "), "{nl}");
    for end in [(at[2], 0), (elsewhere.0, 0)].map(|(f, i)| k.label(f, i)) {
        assert!(en.contains(&end) && nl.contains(&end), "{end}: {en}");
    }
    let fix = f.fix.clone().expect("a quick fix");
    run(&mut k.s, &fix.command, fix.params).expect("numbered anew");
    assert!(one_number(&k.s).is_empty());
    let mut now = [tag(&k, at[2], 0), tag(&k, elsewhere.0, 0)];
    now.sort();
    assert!(
        now == ["201.2", "201.3"] || now == ["201.2", "202.1"],
        "one keeps it: {now:?}"
    );
}

/// Tubes that take no number of the project: a number typed on two of them is found, and the quick fix leaves it to one
/// and takes it off the other, which has none then.
#[test]
fn without_a_tube_numbering_the_fix_takes_the_number_off_the_others() {
    let mut k = Kit::new(2616);
    let at: Vec<Uuid> = (0..4).map(|i| k.cylinder(0, 10 + 12 * i, 10)).collect();
    for pair in at.chunks(2) {
        let line = k.tube(0, (pair[0], 0), (pair[1], 0)).0;
        k.set(line, "number", json!({"frozen": "S1"}));
    }
    let found = |k: &Kit| one_number(&k.s).pop().and_then(|f| f.fix);
    let numbered = found(&k).expect("a quick fix");
    run(
        &mut k.s,
        "project.settings.set",
        json!({"member": "fluid", "value": {"line_tags": "none"}}),
    )
    .expect("no tube numbers");
    let fix = found(&k).expect("a quick fix");
    assert_ne!(fix.label, numbered.label, "the button says what it does here");
    run(&mut k.s, &fix.command, fix.params).expect("taken off");
    assert!(one_number(&k.s).is_empty());
    let mut tags: Vec<String> = k.rows().into_iter().map(|r| r.tag).collect();
    tags.sort();
    assert_eq!(tags, ["", "S1"]);
}

/// A number typed on either line of a tube is the tube's: the lists and both pages show it, and emptied on either line it
/// is gone from both. Where the tube parts, by a second target, one tube keeps it.
#[test]
fn a_number_typed_on_either_line_is_the_tubes_and_stays_on_one() {
    for i in [0, 1] {
        let mut k = Kit::new(2613);
        let (lines, ends) = k.through_a_pair();
        let label = k.label(ends[0], 0);
        let shown = |k: &Kit| {
            let q = k.s.query();
            lines.map(|l| ew_derive::connection_number(&q, Id::from_uuid(l)))
        };
        let a1 = || Some("A1".to_owned());
        k.set(lines[i], "number", json!({"frozen": "A1"}));
        assert_eq!(k.row(&label).tag, "A1", "typed on line {i}");
        assert_eq!(shown(&k), [a1(), a1()], "typed on line {i}");
        k.set(lines[1 - i], "number", Value::Null);
        assert_eq!(k.row(&label).tag, "202.1", "emptied on the other line");
        assert!(!shown(&k).contains(&a1()));

        k.set(lines[i], "number", json!({"frozen": "A1"}));
        k.point(1, "IP", false, 40, 20);
        let rows = k.rows();
        assert_eq!(rows.iter().filter(|r| r.tag == "A1").count(), 1, "{rows:?}");
        assert!(one_number(&k.s).is_empty(), "{:?}", one_number(&k.s));
    }
}

/// A tube through a pair has one number, that of the line the lists name it by: both pages print it, Properties shows it
/// on either line, and the counter of the other line, which nothing shows, conflicts with no number typed. The pair
/// gone, that line is a tube of its own with its own number again, which no other tube took.
#[test]
fn a_tube_through_a_pair_has_one_number_on_both_pages() {
    let mut k = Kit::new(2617);
    let m3 = (k.cylinder(0, 34, 10), k.cylinder(0, 46, 10));
    let (lines, ends) = k.through_a_pair();
    let label = k.label(ends[0], 0);
    let printed = |k: &Kit, l: Uuid| ew_derive::connection_number(&k.s.query(), Id::from_uuid(l));
    let row = |k: &Kit, l: Uuid| {
        let sheet = k.s.property_sheet(&[l]);
        let mut rows = sheet.sections.iter().flat_map(|x| &x.rows);
        let number = rows
            .find(|r| r.key == "connection/derived.number")
            .expect("the row");
        number.value.clone()
    };
    let listed = k.row(&label).tag;
    assert_eq!(listed, "202.1");
    for l in lines {
        assert_eq!(printed(&k, l).as_ref(), Some(&listed));
        let ew_api::output::RowValue::One { text, .. } = row(&k, l) else {
            panic!("one number: {:?}", row(&k, l))
        };
        assert_eq!(text, listed);
    }
    let other = k.tube(0, (m3.0, 0), (m3.1, 0)).0;
    assert_eq!(
        printed(&k, other).as_deref(),
        Some("201.2"),
        "201.1 stays the line's"
    );
    k.set(other, "number", json!({"frozen": "201.1"}));
    assert!(
        one_number(&k.s).is_empty(),
        "no page and no list shows 201.1 twice"
    );
    k.set(other, "number", Value::Null);
    k.delete(lines[1]);
    assert_eq!(k.row(&label).tag, "201.1");
    assert_eq!(printed(&k, lines[0]).as_deref(), Some("201.1"));
}

/// A line with a number of its own drawn on over a pair, and the pair given a second target: one tube has the number.
#[test]
fn a_numbered_line_drawn_on_and_parted_leaves_one_number() {
    let mut k = Kit::new(2614);
    let (m1, m2) = (k.cylinder(0, 10, 10), k.cylinder(1, 10, 10));
    let source = k.point(0, "IP", true, 20, 20);
    let far = k.tube(0, (m1, 0), (source, 0)).0;
    k.set(far, "number", json!({"frozen": "A1"}));
    let target = k.point(1, "IP", false, 20, 20);
    k.tube(1, (target, 0), (m2, 0));
    assert_eq!(k.row(&k.label(m1, 0)).tag, "A1");
    k.point(1, "IP", false, 40, 20);
    let rows = k.rows();
    assert_eq!(rows.iter().filter(|r| r.tag == "A1").count(), 1, "{rows:?}");
    assert!(one_number(&k.s).is_empty(), "{:?}", one_number(&k.s));
}

/// The two lines of one tube with one number are one tube with its number.
#[test]
fn the_two_lines_of_a_tube_may_show_one_number() {
    let mut k = Kit::new(2608);
    let (lines, _) = k.through_a_pair();
    for l in lines {
        k.set(l, "number", json!({"frozen": "A1"}));
    }
    assert!(one_number(&k.s).is_empty());
}

fn ew_model_end(f: Uuid) -> ew_schema::Endpoint {
    ew_schema::Endpoint::Cp(Id::from_uuid(f), 0)
}

/// An air supply cut with its half of a tube and pasted back: its medium comes back with its port, once, and the tube
/// that takes its length and its tube again carries it on both pages.
#[test]
fn a_supply_cut_and_pasted_with_its_half_of_a_tube_feeds_the_whole_tube() {
    let mut k = Kit::new(2607);
    let (supply, cylinder) = (k.supply(0, 10, 10), k.cylinder(1, 10, 10));
    let (source, target) = (k.point(0, "IP", true, 20, 20), k.point(1, "IP", false, 20, 20));
    k.tube(0, (supply, 0), (source, 0));
    let near = k.tube(1, (target, 0), (cylinder, 0)).0;
    k.set(near, "tube_length", json!(7 * M));
    let tube = k.part("EW-GEN-TUB-8");
    k.set(near, "tube_part", tube);
    let label = k.label(cylinder, 0);
    let read = |k: &Kit| {
        let mut row = k.row(&label);
        row.ends.sort();
        row
    };
    let was = read(&k);
    assert_eq!((was.lines, was.typed, was.od), (2, Some(7 * M), Some(8_000_000)));

    let (reps, fragment) = k.copied(0);
    k.erase_reps(&reps);
    assert_eq!(k.carried([near]), [""], "nothing feeds the half left");
    k.paste(0, &fragment, 0);
    assert_eq!(read(&k), was);
    let lines: Vec<Uuid> = k.s.query().connections().ids().map(|c| c.as_uuid()).collect();
    let lines: [Uuid; 2] = lines.try_into().expect("the tube's two lines");
    assert_eq!(k.carried(lines), ["Compressed air, 6 bar"; 2]);
    let q = k.s.query();
    assert_eq!(q.table::<ew_schema::MediumDef>().iter().count(), 1);
    assert_eq!(q.table::<ew_schema::Medium>().iter().count(), 1);
}

/// A tube through a pair of interruption points behind a regulator has one pressure: Properties of its line on either
/// page, the tube the lists read and the cylinder at its end say the same, whatever the regulator is set to.
#[test]
fn a_tube_through_a_pair_has_one_pressure_on_both_pages() {
    let mut k = Kit::new(2608);
    let (supply, cylinder) = (k.supply(0, 10, 10), k.cylinder(1, 10, 10));
    let (device, regulator) = k.device(0, "ew.iso.regulator@qet10", 10, 25);
    let (source, target) = (k.point(0, "IP", true, 20, 20), k.point(1, "IP", false, 20, 20));
    k.tube(0, (supply, 0), (regulator, 0));
    let far = k.tube(0, (regulator, 1), (source, 0)).0;
    let near = k.tube(1, (target, 0), (cylinder, 0)).0;
    for (set, says) in [
        (json!("4"), "Compressed air, 6 bar \u{2192} 4 bar"),
        (json!("3"), "Compressed air, 6 bar \u{2192} 3 bar"),
        (Value::Null, "Compressed air, 6 bar"),
    ] {
        let params = json!({"kind": "device", "targets": [device.to_string()], "path": "duty.set_pressure", "value": set});
        run(&mut k.s, "fields.set", params).expect("typed");
        assert_eq!(k.carried([far, near]), [says; 2]);
        let q = k.s.query();
        let of = |l: Uuid| q.get::<ew_derive::TubePropsOf>(Id::from_uuid(l)).medium.clone();
        assert_eq!(of(far), of(near));
        let at = |f: Uuid| ew_derive::effective_at(&q, ew_model::EndpointKey::Cp(Id::from_uuid(f), 0));
        assert_eq!(at(cylinder), at(source));
        let rows = q.get::<ew_derive::TubeRows>(());
        let row = rows
            .iter()
            .find(|r| r.constituents.len() == 2)
            .expect("the tube over the pair");
        assert_eq!(row.props.medium, of(near));
    }
}
