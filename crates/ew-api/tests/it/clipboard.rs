// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The clipboard below the shell on the sample project (acceptance checks CB1 to CB3 and the session half of
//! CB4 to CB6): the fragment `Session::copy_fragment` writes (byte-equal, against a committed file, the closure rules),
//! `parse_fragment`'s refusals of hostile text, and `edit.paste` (every rejection at its pointer, the child device, the
//! library copies, the structure rebinding, the exact grid-step translation, one undo step). The LINKS oracle of CB3 is
//! the unit test `mandatory_and_optional_follow_the_oracle_for_every_link` of `ew-commands`. The cases of an unknown
//! page-item variant build their session over the sample's records, so that such a record can be added.

use crate::common;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use ew_api::window::{CopyError, FragmentError, parse_fragment};
use ew_api::{
    AnyCommand, CmdError, NewProjectKind, Origin, ProjectTemplate, Receipt, Session, SessionOptions,
};
use ew_ids::{Id, Uuid};
use ew_schema::{Connection, Device, Kind, Page, PageItem, PageItemKind, Slot, StructureBox, TagScheme};
use ew_testids::seeded_ids;
use ew_units::{Grid, Nm};
use serde_json::{Value, json};

/// The representation of the terminal -X1011:L1 on folio 101.
fn terminal_l1(s: &Session) -> ew_api::output::TableRep {
    s.page_tables("101")
        .unwrap()
        .reps
        .iter()
        .find(|r| r.device.is_some_and(|d| s.tag_list(&[d]) == "-X1011:L1\n"))
        .expect("-X1011:L1 on 101")
        .clone()
}

/// The wire on folio 101 at CP index 0 (clamp a, the cabinet side) of the terminal `tag` (`-X1011:L1`): the one to the
/// main switch -101Q1.
fn wire_to_switch(s: &Session, tag: &str) -> Id<Connection> {
    let tables = s.page_tables("101").unwrap();
    let terminal = s.resolve_reference(tag).expect(tag);
    let function = tables
        .reps
        .iter()
        .find(|r| r.device == Some(terminal))
        .expect("the terminal on 101")
        .functions[0];
    let at = |e: &ew_api::output::TableEnd| matches!(e, ew_api::output::TableEnd::Cp { function: f, idx: 0 } if *f == function);
    let c = tables
        .connections
        .iter()
        .find(|c| at(&c.a) || at(&c.b))
        .expect("the terminal's wire to the switch");
    Id::from_uuid(c.id)
}

/// A new project as the wizard makes it (one empty multi-line page `1` on the QET grid).
fn wizard(seed: u64) -> Session {
    Session::new_project(
        ProjectTemplate::Builtin,
        NewProjectKind::Schematic,
        SessionOptions {
            ids: Some(seeded_ids(seed)),
            ..SessionOptions::default()
        },
    )
    .expect("a new project")
}

/// The representations on `folio` of the devices printed as `tags`, in page order.
fn reps_of(s: &Session, folio: &str, tags: &[&str]) -> Vec<Uuid> {
    let devices: Vec<Uuid> = tags
        .iter()
        .map(|t| s.resolve_reference(&format!("tag:{t}")).expect(t))
        .collect();
    let out: Vec<Uuid> = s
        .page_tables(folio)
        .expect("a drawn page")
        .reps
        .iter()
        .filter(|r| r.device.is_some_and(|d| devices.contains(&d)))
        .map(|r| r.id)
        .collect();
    assert!(!out.is_empty(), "{tags:?} on {folio}");
    out
}

/// The page ID of `folio`.
fn page_of(s: &Session, folio: &str) -> Uuid {
    s.page_tables(folio).expect("a drawn page").page
}

/// The fragment parameter of `ids` (copied, then read back like clipboard text).
fn fragment(s: &Session, ids: &[Uuid]) -> Value {
    parse_fragment(&s.copy_fragment(ids).expect("copied").text)
        .expect("the copy reads")
        .params
}

/// The QET grid of the sample's and the wizard's pages.
const QET: Grid = Grid::QET_10PX;

/// The anchor of `fragment` moved by `steps` grid steps.
fn at_steps(fragment: &Value, steps: (i64, i64)) -> [i64; 2] {
    let step = |v: &Value, k: i64| {
        let x = Nm(v.as_i64().unwrap());
        QET.at(QET.snap(x) + k).unwrap().0
    };
    [
        step(&fragment["anchor"][0], steps.0),
        step(&fragment["anchor"][1], steps.1),
    ]
}

fn paste_cmd(page: Uuid, at: [i64; 2], fragment: &Value) -> AnyCommand {
    AnyCommand {
        name: "edit.paste".into(),
        params: json!({"page": page.to_string(), "at": at, "fragment": fragment}),
    }
}

/// `edit.paste` through preview and commit.
fn paste(s: &mut Session, folio: &str, at: [i64; 2], fragment: &Value) -> Result<Receipt, CmdError> {
    let cmd = paste_cmd(page_of(s, folio), at, fragment);
    let preview = s.preview(&cmd)?;
    s.commit(preview)
}

/// The pointer of a parameter refusal.
fn pointer(e: CmdError) -> String {
    match e {
        CmdError::InvalidParams { path, .. } => path,
        other => panic!("expected a parameter refusal, got {other}"),
    }
}

/// The created keys of `kind`.
fn created(r: &Receipt, kind: Kind) -> Vec<Uuid> {
    r.created
        .iter()
        .filter(|k| k.0 == kind)
        .map(|k| k.1.as_uuid())
        .collect()
}

fn device(s: &Session, id: Uuid) -> Device {
    (**s.query().devices().get(Id::from_uuid(id)).expect("the device")).clone()
}

/// Runs a command and returns its receipt.
fn run(s: &mut Session, name: &str, params: Value) -> Receipt {
    s.execute(&AnyCommand {
        name: name.into(),
        params,
    })
    .unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn page_item(s: &Session, id: Uuid) -> PageItem {
    (**s.query()
        .page_items()
        .get(Id::from_uuid(id))
        .expect("the page item"))
    .clone()
}

/// A session over the sample's records with a page item `unknown` of a variant this version does not know (a macro
/// box) on folio 101, and folio 101's page.
fn with_unknown_item(unknown: Uuid) -> (Session, Id<Page>) {
    let (project, mut records, lib) = common::sample_records();
    let page = records
        .iter()
        .find_map(|r| match r {
            ew_schema::Record::Page(p) if p.folio.number == 101 => Some(p.id),
            _ => None,
        })
        .expect("folio 101");
    let item: PageItem = serde_json::from_value(json!({
        "id": unknown.to_string(),
        "page": page.to_string(),
        "kind": {"macro_box": {"name": "later"}}
    }))
    .expect("the unknown page item reads");
    records.push(ew_schema::Record::PageItem(item));
    (common::session_of(project, records, lib), page)
}

fn structure_box(s: &Session, id: Uuid) -> StructureBox {
    (**s.query()
        .structure_boxes()
        .get(Id::from_uuid(id))
        .expect("the structure box"))
    .clone()
}

// ---------------------------------------------------------------------------------------------------------------------
// CB1: the fragment

/// CB1: the fragment of -102F1's representation on 102 is byte-equal on two runs and equals the committed file; it
/// holds the device, its function, the representation and the part, symbol, FnDef and manufacturer copies, in that
/// order (the breaker names no structure node of its own: it inherits the page's), and no import lineage.
#[test]
fn the_fragment_of_102f1_is_byte_equal_and_matches_the_expected_file() {
    let s = common::sample();
    let reps = reps_of(&s, "102", &["-102F1"]);
    let a = s.copy_fragment(&reps).unwrap();
    let b = common::sample().copy_fragment(&reps).unwrap();
    assert_eq!(a.text, b.text, "two runs give equal bytes");
    // The part, its manufacturer, the symbol and the FnDef.
    assert_eq!((a.records, a.copies, a.dropped_connections), (3, 4, 0));
    assert!(a.skipped.is_empty());
    assert!(
        a.text
            .starts_with("#ew-fragment v1\n{\"$fragment\":{\"format\":\"0.1\",\"project\":")
    );
    assert!(a.text.ends_with('\n'));
    assert!(!a.text.contains("source_ref"), "a copy drops the import lineage");
    let kinds: Vec<String> = a
        .text
        .lines()
        .skip(2)
        .map(|l| {
            let v: Value = serde_json::from_str(l).unwrap();
            v.get("$k")
                .and_then(Value::as_str)
                .map(str::to_owned)
                .or_else(|| v.as_object().and_then(|o| o.keys().next().cloned()))
                .unwrap()
        })
        .collect();
    assert_eq!(
        kinds,
        [
            "device",
            "function",
            "representation",
            "$lib",
            "$lib",
            "$lib",
            "$lib"
        ]
    );
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/expected/fragment_102F1.txt");
    // The IDs numbered in order of first appearance: the file holds no generated ID.
    let numbered = common::ids_numbered(&a.text);
    ew_testdir::compare_or_bless(&path, &numbered);
}

/// CB1: a terminal brings its strip device (with only the copied terminal), not the strip's other terminals:
/// -X1011:L1 on folio 101.
#[test]
fn a_terminal_brings_its_strip() {
    let s = common::sample();
    let rep = terminal_l1(&s);
    let terminal = rep.device.unwrap();
    let frag = fragment(&s, &[rep.id]);
    let devices: Vec<&Value> = frag["records"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["$k"] == "device")
        .collect();
    let strip = device(&s, terminal).aspects.terminal.unwrap().strip;
    assert_eq!(devices.len(), 2, "the terminal and its strip");
    assert!(
        devices
            .iter()
            .any(|d| d["id"] == strip.to_string() && d.get("strip").is_some())
    );
    assert!(devices.iter().any(|d| d["id"] == terminal.to_string()));
}

/// CB1: copying the push buttons -102S2 and -102S1 brings the junction where their wires meet and those two
/// connections; the junction's third wire, to the contactor's contact, stays out of the connections and of its
/// sequence. A selected wire with one end outside is dropped and counted.
#[test]
fn internal_connections_and_junctions_come_along_and_an_outside_wire_is_dropped() {
    let s = common::sample();
    let mut ids = reps_of(&s, "102", &["-102S2", "-102S1"]);
    let tables = s.page_tables("102").unwrap();
    let s1 = s.resolve_reference("tag:-102S1").unwrap();
    let s1_fn = tables
        .reps
        .iter()
        .find(|r| r.device == Some(s1))
        .unwrap()
        .functions[0];
    // -102S1:14 runs to the junction of the contactor's coil and contact, neither of which is copied.
    let outside = tables
        .connections
        .iter()
        .find(|c| matches!(c.a, ew_api::output::TableEnd::Cp { function, idx: 1 } if function == s1_fn))
        .expect("-102S1:14's wire")
        .id;
    ids.push(outside);
    let c = s.copy_fragment(&ids).unwrap();
    assert_eq!(c.dropped_connections, 1);
    let frag = parse_fragment(&c.text).unwrap().params;
    let count = |k: &str| {
        frag["records"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["$k"] == k)
            .count()
    };
    assert_eq!(count("junction"), 1, "the junction between them");
    assert_eq!(count("connection"), 2, "its two wires between them");
    let junction = frag["records"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["$k"] == "junction")
        .unwrap();
    assert_eq!(junction["sequence"].as_array().unwrap().len(), 2);
    assert!(!c.text.contains(&outside.to_string()));
}

/// CB1: what is not copied: nothing, a device alone, generated content, two pages.
#[test]
fn the_copy_refusals() {
    let s = common::sample();
    assert_eq!(s.copy_fragment(&[]), Err(CopyError::Empty));
    let dev = s.resolve_reference("tag:-102F1").unwrap();
    assert_eq!(s.copy_fragment(&[dev]), Err(CopyError::Empty));
    assert_eq!(s.copy_fragment(&[Uuid::from_u128(7)]), Err(CopyError::Generated));
    let mut two = reps_of(&s, "102", &["-102F1"]);
    two.extend(reps_of(&s, "101", &["-101F1"]));
    assert_eq!(s.copy_fragment(&two), Err(CopyError::NotOnePage));
}

/// FR-UI-040's tag list: -101Q1, -101G1 and -101F1 in natural order, one per line.
#[test]
fn the_tag_list_is_natural_order_one_per_line() {
    let s = common::sample();
    let ids = reps_of(&s, "101", &["-101Q1", "-101G1", "-101F1"]);
    assert_eq!(s.tag_list(&ids), "-101F1\n-101G1\n-101Q1\n");
    assert_eq!(s.tag_list(&[]), "");
}

// ---------------------------------------------------------------------------------------------------------------------
// CB2: parsing

fn valid_text() -> String {
    let s = common::sample();
    s.copy_fragment(&reps_of(&s, "102", &["-102F1"])).unwrap().text
}

/// The text with line `n` (1-based) replaced.
fn with_line(text: &str, n: usize, line: &str) -> String {
    text.lines()
        .enumerate()
        .map(|(i, l)| if i + 1 == n { line.to_owned() } else { l.to_owned() })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n"
}

/// The text with `line` added after the header.
fn plus_line(text: &str, line: &str) -> String {
    let mut lines: Vec<&str> = text.lines().collect();
    lines.insert(2, line);
    lines.join("\n") + "\n"
}

fn header_with(text: &str, f: impl Fn(&mut Value)) -> String {
    let mut h: Value = serde_json::from_str(text.lines().nth(1).unwrap()).unwrap();
    f(&mut h["$fragment"]);
    with_line(text, 2, &h.to_string())
}

/// A fragment's refusal by key keeps its English, so the CLI and a script read what they read.
#[test]
fn a_fragment_refusal_keeps_its_english_through_its_key() {
    let text = valid_text();
    let deep = plus_line(&text, &format!("{}{}", "[".repeat(65), "]".repeat(65)));
    let errors: Vec<FragmentError> = [
        "hello".to_owned(),
        text.replacen("v1", "v2", 1),
        deep,
        plus_line(&text, "{\"$k\":\"revision\"}"),
        plus_line(&text, "{\"$x\":1}"),
        plus_line(&text, "[1]"),
    ]
    .iter()
    .map(|t| parse_fragment(t).unwrap_err())
    .collect();
    for e in &errors {
        assert_eq!(e.text().english(), e.to_string());
    }
}

/// CB2: every refusal on hostile input.
#[test]
fn every_refusal_of_the_parser() {
    let text = valid_text();
    assert_eq!(parse_fragment(&text).unwrap().records, 3);
    let record = text.lines().nth(2).unwrap().to_owned();
    let invalid = |r: Result<_, FragmentError>| matches!(r, Err(FragmentError::Invalid { .. }));
    // Not a fragment, a later fragment version.
    assert_eq!(parse_fragment("hello"), Err(FragmentError::NotAFragment));
    assert_eq!(parse_fragment(""), Err(FragmentError::NotAFragment));
    assert_eq!(
        parse_fragment(&text.replacen("v1", "v2", 1)),
        Err(FragmentError::Newer { version: "v2".into() })
    );
    // Oversized: the whole text, one line, the records, the nesting.
    let big = format!("{text}{}", " ".repeat(4 << 20));
    assert!(matches!(parse_fragment(&big), Err(FragmentError::TooLarge(_))));
    let long = plus_line(
        &text,
        &format!("{{\"$k\":\"device\",\"x\":\"{}\"}}", "a".repeat(1 << 20)),
    );
    assert!(matches!(parse_fragment(&long), Err(FragmentError::TooLarge(_))));
    let deep = plus_line(&text, &format!("{}{}", "[".repeat(65), "]".repeat(65)));
    assert!(matches!(parse_fragment(&deep), Err(FragmentError::TooLarge(_))));
    // Repeated member names, unknown `$` lines, foreign kinds, malformed records, a line that is no JSON.
    let repeated = plus_line(&text, &record.replacen("\"tag\":", "\"tag\":{},\"tag\":", 1));
    assert!(invalid(parse_fragment(&repeated)));
    assert!(invalid(parse_fragment(&plus_line(&text, r#"{"$macro":{}}"#))));
    assert!(invalid(parse_fragment(&plus_line(
        &text,
        r#"{"$node":{"id":"0190a000-0000-7000-8000-000000000009","aspect":"location","path":["X"],"aliases":[],"extra":1}}"#
    ))));
    let foreign = r#"{"$k":"bond","id":"0190a000-0000-7000-8000-000000000001","a":{"junction":"0190a000-0000-7000-8000-000000000002"},"b":{"junction":"0190a000-0000-7000-8000-000000000003"}}"#;
    assert!(invalid(parse_fragment(&plus_line(&text, foreign))));
    assert!(invalid(parse_fragment(&plus_line(
        &text,
        r#"{"$k":"page_item","id":"0190a000-0000-7000-8000-000000000001"}"#
    ))));
    assert!(invalid(parse_fragment(&plus_line(
        &text,
        &record.replacen("\"letter\":\"F\"", "\"letter\":7", 1)
    ))));
    assert!(invalid(parse_fragment(&plus_line(&text, "{not json"))));
    assert!(invalid(parse_fragment(&plus_line(&text, r#"{"no":"kind"}"#))));
    // The same record twice.
    assert!(invalid(parse_fragment(&plus_line(&text, &record))));
    // A newer and an older format; a record of another `$v`.
    let newer = header_with(&text, |h| h["format"] = json!("0.2"));
    assert_eq!(
        parse_fragment(&newer),
        Err(FragmentError::Newer {
            version: "0.2".into()
        })
    );
    let older = header_with(&text, |h| h["format"] = json!("0.0"));
    assert!(invalid(parse_fragment(&older)));
    let v2 = with_line(
        &text,
        3,
        &record.replacen("{\"$k\":\"device\",", "{\"$k\":\"device\",\"$v\":2,", 1),
    );
    assert!(matches!(parse_fragment(&v2), Err(FragmentError::Newer { .. })));
    // A header without a known member, or with a malformed one.
    assert!(invalid(parse_fragment(&header_with(&text, |h| {
        h.as_object_mut().unwrap().remove("grid");
    }))));
    assert!(invalid(parse_fragment(
        &header_with(&text, |h| h["project"] = json!("nope"))
    )));
    // No header at all.
    assert!(invalid(parse_fragment("#ew-fragment v1\n")));
}

/// CB2: an unknown `$fragment` member is ignored (a later minor addition such as macros), CRLF line ends
/// read, and a byte-order mark is skipped.
#[test]
fn an_unknown_header_member_is_ignored_and_crlf_reads() {
    let text = valid_text();
    let more = header_with(&text, |h| h["macro"] = json!({"name": "later"}));
    let a = parse_fragment(&more).unwrap();
    let b = parse_fragment(&text).unwrap();
    assert_eq!(a.params, b.params);
    assert_eq!(
        parse_fragment(&format!("\u{feff}{text}")).unwrap().params,
        b.params
    );
    assert_eq!(
        parse_fragment(&text.replace('\n', "\r\n")).unwrap().params,
        b.params
    );
    assert_eq!(b.grid, (7_937_500, 3));
    assert_eq!(b.ghost.len(), 1);
}

/// SplitMix64, the fuzzer's generator.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: usize) -> usize {
        usize::try_from(self.next() % n.max(1) as u64).unwrap_or(0)
    }
}

/// CB2: random text and random mutations of a valid fragment never panic `parse_fragment`.
#[test]
fn random_text_never_panics_the_parser() {
    let text = valid_text();
    let mut rng = Rng(0x5EED);
    let alphabet: Vec<char> = "{}[]\":,$kv0123456789abcdef-\\ \n\r#ewfragment".chars().collect();
    for _ in 0..3000 {
        let mut chars: Vec<char> = text.chars().collect();
        for _ in 0..1 + rng.below(8) {
            let i = rng.below(chars.len());
            match rng.below(3) {
                0 => chars[i] = alphabet[rng.below(alphabet.len())],
                1 => {
                    chars.remove(i);
                }
                _ => chars.insert(i, alphabet[rng.below(alphabet.len())]),
            }
        }
        let mutated: String = chars.into_iter().collect();
        let _ = parse_fragment(&mutated);
        let random: String = (0..rng.below(200))
            .map(|_| alphabet[rng.below(alphabet.len())])
            .collect();
        let _ = parse_fragment(&format!("#ew-fragment v1\n{random}"));
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// CB3: edit.paste

/// Copy and paste between pages of different grids: the sample's breaker and the power
/// supply it feeds, drawn on the QET grid, pasted on a page of the 4 mm grid are fitted to it: each symbol's first pin
/// on a grid point of the page, the wires between them kept and left to the router (unrouted). A page's grid changed
/// under its items (`page.set_grid`) fits them the same way, and undo takes it back.
#[test]
fn a_paste_onto_a_page_of_another_grid_is_fitted_to_it() {
    let mut s = common::sample();
    let frag = fragment(&s, &reps_of(&s, "101", &["-101F1", "-101G1"]));
    let mm4 = Grid::new(4_000_000, 1).unwrap();
    run(
        &mut s,
        "page.create",
        json!({"number": 150, "title": "Fit", "grid": {"num": 4_000_000, "den": 1}}),
    );
    let page = page_of(&s, "150");
    run(
        &mut s,
        "edit.paste",
        json!({"page": page.to_string(), "at": [40_000_000, 40_000_000], "fragment": frag}),
    );
    let on = |g: Grid, p: (i64, i64)| {
        g.snap_point(Nm(p.0)) == Some(Nm(p.0)) && g.snap_point(Nm(p.1)) == Some(Nm(p.1))
    };
    let check = |s: &Session, folio: &str, g: Grid| {
        let t = s.page_tables(folio).unwrap();
        assert!(t.reps.len() >= 2, "the pasted symbols");
        // Each symbol has its first pin on a grid point (its others where its own spacing puts them).
        for rep in &t.reps {
            let pins: Vec<(i64, i64)> = t.cps.iter().filter(|c| c.rep == rep.id).map(|c| c.at).collect();
            assert!(pins.iter().any(|p| on(g, *p)), "{}: pins at {pins:?}", rep.id);
        }
        assert!(!t.connections.is_empty(), "the wires between them");
        assert!(
            t.connections.iter().all(|c| !c.stored_route),
            "left to the router"
        );
    };
    check(&s, "150", mm4);
    // Page 102's grid changed to 4 mm: its items fitted to it, its wires to be drawn anew; undo takes it back.
    let before = s.page_tables("102").unwrap();
    let page102 = page_of(&s, "102");
    run(
        &mut s,
        "page.set_grid",
        json!({"page": page102.to_string(), "grid": {"num": 4_000_000, "den": 1}}),
    );
    check(&s, "102", mm4);
    s.undo(&Origin::Gui).expect("undo");
    let after = s.page_tables("102").unwrap();
    assert_eq!(
        after.reps.iter().map(|r| r.pos).collect::<Vec<_>>(),
        before.reps.iter().map(|r| r.pos).collect::<Vec<_>>()
    );
    assert_eq!(after.grid, before.grid);
}

/// CB3: every rejection at its pointer.
#[test]
fn every_rejection_at_its_pointer() {
    let mut s = common::sample();
    let frag = fragment(&s, &reps_of(&s, "102", &["-102F1"]));
    let at = at_steps(&frag, (2, 2));
    let page = page_of(&s, "102");
    let mut run = |page: Uuid, at: [i64; 2], f: &Value| s.preview(&paste_cmd(page, at, f)).map(|_| ());
    assert_eq!(pointer(run(Uuid::from_u128(9), at, &frag).unwrap_err()), "/page");
    // A fragment of another grid is fitted; its anchor is a point of its own grid.
    let mut grid = frag.clone();
    grid["grid"] = json!([4_000_000, 1]);
    grid["anchor"] = json!([1, 1]);
    assert_eq!(pointer(run(page, at, &grid).unwrap_err()), "/fragment/anchor");
    assert_eq!(pointer(run(page, [at[0] + 1, at[1]], &frag).unwrap_err()), "/at");
    let mut format = frag.clone();
    format["format"] = json!("0.2");
    assert_eq!(pointer(run(page, at, &format).unwrap_err()), "/fragment/format");
    // A record of a kind that is not pasted.
    let mut foreign = frag.clone();
    foreign["records"]
        .as_array_mut()
        .unwrap()
        .push(json!({"$k": "section", "id": Uuid::from_u128(3).to_string(),
        "number": 9, "folio_range": [1, 2], "title": "x"}));
    match run(page, at, &foreign).unwrap_err() {
        CmdError::InvalidParams { path, text, .. } => {
            assert_eq!(path, "/fragment/records/3");
            assert_eq!(
                text.english(),
                "a record of kind section is not pasted (only devices, functions, representations, connections, \
                 junctions, channels, potential definitions, medium definitions, media, device links, page items and structure boxes)"
            );
        }
        other => panic!("expected InvalidParams, got {other:?}"),
    }
    // A mandatory reference that resolves to nothing: the representation's function is not in the fragment.
    // The refusal names both by their tags and says what to select (FT-2554: it named the format's members).
    let mut orphan = frag.clone();
    orphan["records"].as_array_mut().unwrap().remove(1);
    match run(page, at, &orphan).unwrap_err() {
        CmdError::InvalidParams { path, text, .. } => {
            assert_eq!(path, "/fragment/records/1", "the representation, now second");
            assert_eq!(
                text.english(),
                "the symbol of -102F1 needs -102F1, which is not in the copy: select -102F1 with it and copy again"
            );
        }
        other => panic!("expected InvalidParams, got {other:?}"),
    }
    // Another version of a held copy; a copy library.embed refuses; the same copy twice.
    let mut other = frag.clone();
    other["copies"][0]["sha256"] = json!(format!("sha256:{}", "0".repeat(64)));
    assert_eq!(pointer(run(page, at, &other).unwrap_err()), "/fragment/copies/0");
    let mut twice = frag.clone();
    let first = twice["copies"][0].clone();
    twice["copies"].as_array_mut().unwrap().push(first);
    assert_eq!(pointer(run(page, at, &twice).unwrap_err()), "/fragment/copies/4");
    // More than 10,000 records.
    let mut many = frag.clone();
    many["records"] = json!(vec![Value::Null; 10_001]);
    assert_eq!(pointer(run(page, at, &many).unwrap_err()), "/fragment/records");
    // A page whose type takes no symbols: the sample's title page.
    let title = s
        .query()
        .pages()
        .iter()
        .find(|(_, p)| p.kind == ew_schema::PageType::TitlePage)
        .map(|(id, _)| id.as_uuid())
        .expect("the sample has a title page");
    assert_eq!(
        pointer(s.preview(&paste_cmd(title, at, &frag)).unwrap_err()),
        "/page"
    );
    // A strip to go on with: a device that is no strip, one the project does not hold, a strip the copy does not hold.
    let strip = device(&s, terminal_l1(&s).device.unwrap())
        .aspects
        .terminal
        .unwrap()
        .strip;
    let device_102f1 = frag["records"][0]["id"].clone();
    for (row, at_pointer) in [
        (json!({"strip": strip, "to": device_102f1}), "/strips/0/to"),
        (json!({"strip": strip, "to": Uuid::from_u128(9)}), "/strips/0/to"),
        (json!({"strip": strip, "to": strip}), "/strips/0/strip"),
        (json!({"strip": device_102f1, "to": strip}), "/strips/0/strip"),
    ] {
        let params = json!({"page": page, "at": at, "fragment": frag, "strips": [row]});
        let refused = s.preview(&AnyCommand::named::<ew_commands::commands::PasteFragment>(params));
        assert_eq!(pointer(refused.unwrap_err()), at_pointer);
    }
}

/// The printed tag of device `id` as the page shows it.
fn short_tag(s: &Session, id: Uuid) -> String {
    ew_derive::short_tag(&s.query(), Id::from_uuid(id))
}

/// CB3: a child device whose parent is not copied loses its parent, position and child scheme, with a notice.
#[test]
fn a_child_whose_parent_is_not_copied() {
    let mut s = common::sample();
    let child = s.resolve_reference("tag:-201K1-Q2").unwrap();
    assert_eq!(device(&s, child).tag.scheme, TagScheme::Child);
    let (folio, rep) = s
        .page_labels()
        .into_iter()
        .find_map(|f| {
            let t = s.page_tables(&f)?;
            let r = t.reps.iter().find(|r| r.device == Some(child))?.id;
            Some((f, r))
        })
        .expect("-201K1-Q2 is drawn");
    let frag = fragment(&s, &[rep]);
    let receipt = paste(&mut s, &folio, at_steps(&frag, (0, 4)), &frag).unwrap();
    let new = created(&receipt, Kind::Device);
    assert_eq!(new.len(), 1);
    let d = device(&s, new[0]);
    assert_eq!((d.parent, d.position), (None, None));
    assert_eq!(d.tag.scheme, TagScheme::Default);
    assert!(d.tag.counter.is_some(), "numbered by the target's scheme");
    assert!(
        receipt
            .outcome
            .notices
            .iter()
            .any(|n| n.english() == format!("{} is unbound: -201K1 was not copied", short_tag(&s, new[0]))),
        "{:?}",
        receipt.outcome.notices
    );
}

/// A child device pasted with its parent keeps its counter under the new parent, as `macro.insert` keeps it,
/// so the pasted valve prints a whole tag, not "Q?".
#[test]
fn a_child_pasted_with_its_parent_keeps_its_counter() {
    let mut s = common::sample();
    let child = s.resolve_reference("tag:-201K1-Q2").unwrap();
    let parent = device(&s, child).parent.expect("a parent").as_uuid();
    let (folio, reps) = s
        .page_labels()
        .into_iter()
        .find_map(|f| {
            let t = s.page_tables(&f)?;
            let of = |d: Uuid| t.reps.iter().find(|r| r.device == Some(d)).map(|r| r.id);
            Some((f, vec![of(parent)?, of(child)?]))
        })
        .expect("-201K1 and -201K1-Q2 are drawn on one page");
    let counter = device(&s, child).tag.counter;
    let frag = fragment(&s, &reps);
    let receipt = paste(&mut s, &folio, at_steps(&frag, (0, 8)), &frag).unwrap();
    let new = created(&receipt, Kind::Device);
    let pasted_child = new
        .iter()
        .copied()
        .find(|d| device(&s, *d).tag.scheme == TagScheme::Child)
        .expect("the pasted child");
    let d = device(&s, pasted_child);
    assert!(
        d.parent.is_some_and(|p| new.contains(&p.as_uuid())),
        "under the pasted parent"
    );
    assert_eq!(d.tag.counter, counter, "the counter kept");
    let q = s.query();
    let tag = q.get::<ew_derive::DeviceTag>(Id::from_uuid(pasted_child));
    let full = tag
        .as_ref()
        .as_ref()
        .map(|t| t.full.to_string())
        .unwrap_or_default();
    assert!(!full.is_empty() && !full.contains('?'), "{full}");
}

/// CB3: a fragment whose records carry an import lineage (one written elsewhere) pastes; the pasted records have none.
#[test]
fn an_import_lineage_is_dropped_not_refused() {
    let mut s = common::sample();
    let mut frag = fragment(&s, &reps_of(&s, "102", &["-102F1"]));
    for r in frag["records"].as_array_mut().unwrap() {
        r["source_ref"] = json!({"lineage": Uuid::from_u128(77).to_string(), "key": "elsewhere"});
    }
    let receipt = paste(&mut s, "102", at_steps(&frag, (0, 6)), &frag).unwrap();
    let d = device(&s, created(&receipt, Kind::Device)[0]);
    assert_eq!(d.source_ref, None);
}

/// A clipboard of an older build whose device lists one added-part number twice (FT-2540) is pasted with its uses told
/// apart as a project saved before is read: the later use takes the lowest free number, nothing is refused.
#[test]
fn a_number_given_twice_by_an_older_clipboard_is_told_apart() {
    let mut s = common::sample();
    let mut frag = fragment(&s, &reps_of(&s, "102", &["-102F1"]));
    for r in frag["records"].as_array_mut().unwrap() {
        if r["$k"] == "device" {
            let own = r["parts"][0].clone();
            let block = |n: u16| {
                let mut u = own.clone();
                u["added"] = json!(n);
                u
            };
            r["parts"] = json!([own, block(1), block(1)]);
        }
    }
    let receipt = paste(&mut s, "102", at_steps(&frag, (16, 0)), &frag).expect("pasted, not refused");
    let d = device(&s, created(&receipt, Kind::Device)[0]);
    let numbers: Vec<Option<u16>> = d.parts.iter().map(|u| u.added).collect();
    assert_eq!(numbers, [None, Some(1), Some(2)]);
    assert!(d.parts.iter().all(|u| u.part.copy == d.parts[0].part.copy));
}

/// CB3 and CB4: the held library copies are reused in the same project: -102F1 pasted on 102 is -102F2 with part
/// EW-GEN-MCB-1, no connection, and no copy is inserted.
#[test]
fn held_copies_are_reused_and_cb4_the_paste_of_102f1_is_102f2() {
    let mut s = common::sample();
    let frag = fragment(&s, &reps_of(&s, "102", &["-102F1"]));
    let parts = s.query().parts().len();
    // Sixteen grid steps right: beside the original, on no wire (a pin on a routed wire would be split into the copy by
    // normaliser 7).
    let receipt = paste(&mut s, "102", at_steps(&frag, (16, 0)), &frag).unwrap();
    assert_eq!(s.query().parts().len(), parts, "the part copy is reused");
    assert!(created(&receipt, Kind::Part).is_empty());
    assert!(created(&receipt, Kind::Connection).is_empty());
    let new = created(&receipt, Kind::Device);
    assert_eq!(s.tag_list(&new), "-102F2\n");
    let d = device(&s, new[0]);
    let part = s.query().parts().get(d.parts[0].part.copy).unwrap().clone();
    assert_eq!(part.item.part_number.as_str(), "EW-GEN-MCB-1");
    // Structure by path: the nodes are this project's own.
    assert_eq!(
        d.structure,
        device(&s, s.resolve_reference("tag:-102F1").unwrap()).structure
    );
}

/// The part an end set by hand names comes along: the wire from -X1011:L1 to -101Q1 pasted into another project names
/// a part that project then holds.
#[test]
fn the_part_of_an_end_set_by_hand_is_pasted_with_its_wire() {
    let mut g = common::sample();
    let wire = wire_to_switch(&g, "tag:-X1011:L1");
    let ferrule = {
        let q = g.query();
        q.parts()
            .iter()
            .find(|(_, c)| c.item.part_number.as_str() == "EW-GEN-FER-1.5")
            .map(|(id, _)| id.to_string())
            .expect("the stock's ferrule")
    };
    run(
        &mut g,
        "fields.set",
        json!({"kind": "connection", "targets": [wire.to_string()], "path": "overrides.end_a",
               "value": {"treatment": "ferrule", "part": {"copy": ferrule}}}),
    );
    let mut ids = reps_of(&g, "101", &["-X1011:L1", "-101Q1"]);
    ids.push(wire.as_uuid());
    let frag = fragment(&g, &ids);
    let carried = frag["copies"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|c| c["id"] == json!(ferrule));
    assert!(carried, "the ferrule travels with the fragment");
    let mut w = wizard(13);
    let receipt = paste(&mut w, "1", at_steps(&frag, (0, 0)), &frag).unwrap();
    let q = w.query();
    let ends: Vec<_> = created(&receipt, Kind::Connection)
        .into_iter()
        .filter_map(|c| q.connections().get(Id::from_uuid(c)))
        .filter_map(|c| c.overrides.end_a.as_ref()?.part.clone())
        .collect();
    assert_eq!(ends.len(), 1, "{ends:?}");
    let part = q.parts().get(ends[0].copy).expect("a part the project holds");
    assert_eq!(part.item.part_number.as_str(), "EW-GEN-FER-1.5");
}

/// CB3: in another project the copies are embedded in the paste's transaction, once, and one undo removes them with
/// the records; a copy the target holds in another version is refused.
#[test]
fn copies_are_embedded_once_and_undone_with_the_records() {
    let g = common::sample();
    let frag = fragment(&g, &reps_of(&g, "104", &["-104E1", "-104E2", "-104B1"]));
    let mut w = wizard(11);
    let before = (
        w.query().parts().len(),
        w.query().symbols().len(),
        w.query().devices().len(),
    );
    let receipt = paste(&mut w, "1", at_steps(&frag, (0, 0)), &frag).unwrap();
    let devices = created(&receipt, Kind::Device);
    assert_eq!(devices.len(), 3);
    let parts = created(&receipt, Kind::Part);
    let distinct: BTreeSet<Uuid> = parts.iter().copied().collect();
    assert_eq!(parts.len(), distinct.len(), "each copy embedded once");
    assert!(!parts.is_empty());
    for d in &devices {
        let dev = device(&w, *d);
        assert_eq!(dev.tag.frozen, None, "no frozen tag");
        assert!(dev.tag.counter.is_some(), "numbered by the project's scheme");
    }
    // A second paste reuses what the first embedded.
    let again = paste(&mut w, "1", at_steps(&frag, (0, 30)), &frag).unwrap();
    assert!(created(&again, Kind::Part).is_empty());
    w.undo(&Origin::Gui).unwrap();
    w.undo(&Origin::Gui).unwrap();
    let after = (
        w.query().parts().len(),
        w.query().symbols().len(),
        w.query().devices().len(),
    );
    assert_eq!(
        after, before,
        "one undo step each removes the records and the embedded copies"
    );
    // Another version of a copy the project holds.
    paste(&mut w, "1", at_steps(&frag, (0, 0)), &frag).unwrap();
    let mut other = frag.clone();
    let part = other["copies"]
        .as_array()
        .unwrap()
        .iter()
        .position(|c| c["$k"] == "part")
        .unwrap();
    other["copies"][part]["sha256"] = json!(format!("sha256:{}", "0".repeat(64)));
    let err = w.execute(&paste_cmd(page_of(&w, "1"), at_steps(&frag, (0, 30)), &other));
    assert_eq!(pointer(err.unwrap_err()), format!("/fragment/copies/{part}"));
}

/// CB3: structure nodes rebind by aspect and path, else by an alias of the leaf code; an unmatched node clears the slot
/// with a notice; no node is created.
#[test]
fn structure_rebinds_by_path_and_alias_or_clears() {
    // The position switch -104B1 stands in the field: its location is the sample's node FLD.
    let g = common::sample();
    let frag = fragment(&g, &reps_of(&g, "104", &["-104B1"]));
    let mut w = wizard(12);
    let nodes = w.query().structure_nodes().len();
    let receipt = paste(&mut w, "1", at_steps(&frag, (0, 0)), &frag).unwrap();
    assert_eq!(w.query().structure_nodes().len(), nodes, "no node is created");
    let copy = created(&receipt, Kind::Device)[0];
    let d = device(&w, copy);
    assert_eq!(d.structure.location, None, "unmatched: the slot is cleared");
    let copy_tag = short_tag(&w, copy);
    assert!(
        receipt.outcome.notices.iter().any(|n| n.english()
            == format!("{copy_tag} takes its page's structure: structure +FLD is not in this project")),
        "{:?}",
        receipt.outcome.notices
    );
    let node = w
        .execute(&AnyCommand {
            name: "structure.create_node".into(),
            params: json!({"aspect": "location", "code": "FIELD", "aliases": ["FLD"]}),
        })
        .unwrap()
        .outcome
        .primary
        .unwrap()
        .1
        .as_uuid();
    let receipt = paste(&mut w, "1", at_steps(&frag, (0, 8)), &frag).unwrap();
    let d = device(&w, created(&receipt, Kind::Device)[0]);
    assert_eq!(
        serde_json::to_value(&d.structure).unwrap(),
        json!({"location": node.to_string()}),
        "the location by alias"
    );
}

/// CB3: the translation in grid steps is exact on the QET grid (`7_937_500/3` nm): -X1011:L3, -101F1 and -101G1 sit at
/// y grid indices 18, 38 and 46 (0, 2 and 1 mod 3); each pasted representation is at its index plus the steps on both
/// axes.
#[test]
fn the_step_translation_is_exact_on_the_qet_grid() {
    let mut s = common::sample();
    let reps = reps_of(&s, "101", &["-X1011:L3", "-101F1", "-101G1"]);
    let tables = s.page_tables("101").unwrap();
    let before: Vec<(i64, i64)> = reps
        .iter()
        .map(|r| tables.reps.iter().find(|t| t.id == *r).unwrap().pos)
        .collect();
    let mods: BTreeSet<i64> = before.iter().map(|p| QET.snap(Nm(p.1)).rem_euclid(3)).collect();
    assert_eq!(mods.len(), 3, "three residues mod 3");
    let frag = fragment(&s, &reps);
    let steps = (1, 7);
    let receipt = paste(&mut s, "101", at_steps(&frag, steps), &frag).unwrap();
    let after = s.page_tables("101").unwrap();
    let mut got: Vec<(i64, i64)> = created(&receipt, Kind::Representation)
        .iter()
        .map(|r| after.reps.iter().find(|t| t.id == *r).unwrap().pos)
        .collect();
    let mut want: Vec<(i64, i64)> = before
        .iter()
        .map(|p| {
            (
                QET.at(QET.snap(Nm(p.0)) + steps.0).unwrap().0,
                QET.at(QET.snap(Nm(p.1)) + steps.1).unwrap().0,
            )
        })
        .collect();
    got.sort_unstable();
    want.sort_unstable();
    assert_eq!(got, want);
}

/// Effect 6: the copies are numbered in the fragment's position order, whatever IDs the session mints: two sessions
/// with other ID seeds give the same tags at the same places, and of the lamps -104E1 and -104E2 the left one is
/// numbered first.
#[test]
fn the_numbering_follows_the_fragment_order_not_the_minted_ids() {
    let g = common::sample();
    let frag = fragment(&g, &reps_of(&g, "104", &["-104E1", "-104E2", "-104B1"]));
    let placed = |seed: u64| {
        let mut w = wizard(seed);
        let receipt = paste(&mut w, "1", at_steps(&frag, (0, 0)), &frag).unwrap();
        let tables = w.page_tables("1").unwrap();
        let mut out: Vec<((i64, i64), String)> = created(&receipt, Kind::Representation)
            .iter()
            .map(|r| {
                let t = tables.reps.iter().find(|t| t.id == *r).unwrap();
                (t.pos, w.tag_list(&[t.device.unwrap()]))
            })
            .collect();
        out.sort();
        out
    };
    let a = placed(31);
    assert_eq!(a, placed(32));
    assert_eq!(a, placed(33));
    let e: Vec<&String> = a
        .iter()
        .filter(|(_, t)| t.contains('E'))
        .map(|(_, t)| t)
        .collect();
    assert_eq!(e.len(), 2);
    assert!(e[0].trim_end().ends_with("E1"), "{a:?}");
    assert!(e[1].trim_end().ends_with("E2"), "{a:?}");
}

/// A fragment of five breakers built from -102F1's device, function and representation, at the QET grid
/// indexes below, listed in this (fragment) order; the cells are those of the wizard page's frame.
const FIVE_BREAKERS: [(i64, i64); 5] = [(41, 14), (17, 46), (17, 14), (29, 30), (19, 14)];

/// The fragment of [`FIVE_BREAKERS`]: -102F1's fragment with its records repeated under fresh fragment-local IDs and
/// moved to each grid index (the potential definition left out, its name would repeat).
fn five_breakers(g: &Session) -> Value {
    let mut frag = fragment(g, &reps_of(g, "102", &["-102F1"]));
    let records = frag["records"].as_array().unwrap().clone();
    let of = |k: &str| records.iter().find(|r| r["$k"] == k).unwrap().clone();
    let (dev, fun, rep) = (of("device"), of("function"), of("representation"));
    let mut out = Vec::new();
    for (i, (kx, ky)) in FIVE_BREAKERS.iter().enumerate() {
        let local = |n: u128| {
            Uuid::from_u128(0x0190_a000_0000_7000_8000_0000_0000_0000 + (i as u128) * 16 + n).to_string()
        };
        let mut d = dev.clone();
        d["id"] = json!(local(1));
        let mut f = fun.clone();
        f["id"] = json!(local(2));
        f["device"] = json!(local(1));
        let mut r = rep.clone();
        r["id"] = json!(local(3));
        r["functions"] = json!([local(2)]);
        r["pos"] = json!([QET.at(*kx).unwrap().0, QET.at(*ky).unwrap().0]);
        // Upright, as the cells of [`FIVE_BREAKERS`] are counted (the sample draws its breaker turned).
        r.as_object_mut().unwrap().remove("orient");
        out.extend([d, f, r]);
    }
    frag["records"] = json!(out);
    frag["anchor"] = json!([QET.at(10).unwrap().0, QET.at(10).unwrap().0]);
    frag
}

/// The counters `edit.paste` gives the five breakers on the wizard page of a session with ID seed `seed`, by grid
/// index, and the grid indexes in the order of the minted device IDs.
type Pasted = (BTreeMap<(i64, i64), u32>, Vec<(i64, i64)>);

/// An ID source whose clock stands still, as a fast machine's within one transaction: the UUIDv7s it mints order by
/// their random bits alone, so the order of the IDs one transaction mints is not the minting order and changes with
/// the seed (`SeededSource` advances its clock per ID, which keeps them in minting order).
struct FrozenClock(u64);

impl ew_ids::IdSource for FrozenClock {
    fn now(&mut self) -> ew_ids::UnixTime {
        ew_ids::UnixTime {
            millis: 1_767_225_600_000,
            sub_ms_nanos: 0,
        }
    }

    fn fill(&mut self, buf: &mut [u8]) -> Result<(), ew_ids::EntropyError> {
        for b in buf {
            // splitmix64
            self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            *b = (z ^ (z >> 31)) as u8;
        }
        Ok(())
    }
}

fn five_breakers_pasted(frag: &Value, seed: u64) -> Pasted {
    let mut w = Session::new_project(
        ProjectTemplate::Builtin,
        NewProjectKind::Schematic,
        SessionOptions {
            ids: Some(Box::new(FrozenClock(seed))),
            ..SessionOptions::default()
        },
    )
    .expect("a new project");
    let receipt = paste(&mut w, "1", at_steps(frag, (0, 0)), frag).unwrap();
    let q = w.query();
    let mut by_id = BTreeMap::new();
    let mut out = BTreeMap::new();
    for r in created(&receipt, Kind::Representation) {
        let rep = q.reps().get(Id::from_uuid(r)).unwrap();
        let k = (QET.snap(rep.pos.x), QET.snap(rep.pos.y));
        let f = q.functions().get(rep.functions[0]).unwrap();
        let d = f.device.unwrap();
        out.insert(k, q.devices().get(d).unwrap().tag.counter.expect("numbered"));
        by_id.insert(d, k);
    }
    (out, by_id.into_values().collect())
}

/// Whether grid indexes listed in ID order are in cell order (column, then row, then x): the cells of
/// [`FIVE_BREAKERS`] on the QET frame, column `(kx - 2) / 6`, row `(ky - 2) / 8`.
fn in_cell_order(by_id: &[(i64, i64)]) -> bool {
    let key = |(kx, ky): (i64, i64)| ((kx - 2) / 6, (ky - 2) / 8, kx, ky);
    by_id.windows(2).all(|w| key(w[0]) < key(w[1]))
}

/// FR-NUM-028: one transaction that creates several numbered devices numbers them in the order of their
/// anchor cells (column, then row; in one cell by position), not in the order of the IDs it mints nor in fragment
/// order: (17, 14) and (19, 14) share column 2 row B and come first, left before right, then (17, 46) in column 2 row
/// F, then (29, 30) in column 4, then (41, 14) in column 6.
#[test]
fn new_devices_are_numbered_in_cell_order_not_id_order() {
    let g = common::sample();
    let frag = five_breakers(&g);
    let want: BTreeMap<(i64, i64), u32> = [
        ((17, 14), 1),
        ((19, 14), 2),
        ((17, 46), 3),
        ((29, 30), 4),
        ((41, 14), 5),
    ]
    .into();
    let mut out_of_order = 0;
    for seed in 41..49 {
        let (got, by_id) = five_breakers_pasted(&frag, seed);
        assert_eq!(got, want, "seed {seed}");
        out_of_order += usize::from(!in_cell_order(&by_id));
    }
    assert!(out_of_order > 0, "some seed mints the IDs out of cell order");
}

/// A replay of the paste (the same command in a session that mints other IDs, as `ew apply` replays a command
/// log) gives every breaker the number it had in the first session, and its IDs the order of the fragment's own IDs,
/// as the first session's, whatever order the session mints them in.
#[test]
fn a_replay_numbers_the_new_devices_alike() {
    let g = common::sample();
    let frag = five_breakers(&g);
    let (first, first_order) = five_breakers_pasted(&frag, 7);
    for seed in 41..49 {
        let (replayed, order) = five_breakers_pasted(&frag, seed);
        assert_eq!(replayed, first, "seed {seed}");
        assert_eq!(
            order, first_order,
            "seed {seed}: the IDs keep the fragment's order"
        );
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Page items and structure boxes in the fragment

/// A free text alone copies (no representation is needed) and pastes by the same grid steps.
#[test]
fn cb_items_a_free_text_alone_copies_and_pastes_by_grid_steps() {
    let mut s = common::sample();
    let page: Id<Page> = Id::from_uuid(page_of(&s, "101"));
    let at = [QET.at(20).unwrap().0, QET.at(12).unwrap().0];
    let placed = run(
        &mut s,
        "item.place",
        json!({"page": page.to_string(), "kind": {"free_text": {"text": "40x60", "at": at}}}),
    );
    let item = placed.outcome.primary.expect("the item").1.as_uuid();
    let copied = s.copy_fragment(&[item]).expect("a free text alone copies");
    assert_eq!(copied.records, 1, "one page item record");
    assert!(copied.skipped.is_empty(), "{:?}", copied.skipped);
    let frag = parse_fragment(&copied.text).expect("the copy reads").params;
    let receipt = paste(&mut s, "102", at_steps(&frag, (2, 0)), &frag).expect("pasted");
    let new = created(&receipt, Kind::PageItem);
    assert_eq!(new.len(), 1);
    let item = page_item(&s, new[0]);
    assert_eq!(item.page, Id::from_uuid(page_of(&s, "102")));
    let PageItemKind::FreeText(t) = &item.kind else {
        panic!("a free text")
    };
    assert_eq!(t.text.as_neutral(), Some("40x60"));
    assert_eq!(
        (t.at.x.0, t.at.y.0),
        (QET.at(22).unwrap().0, QET.at(12).unwrap().0),
        "the paste moves it by exactly two grid steps to the right"
    );
}

/// A marker keeps the copied connections only (one wire joins -X1011:L1 and -101Q1:1; the other ends at -X1011:L2,
/// which is not copied), and a marker without either wire is left out of the fragment and counted.
#[test]
fn cb_items_a_marker_keeps_the_copied_wires_only() {
    let mut s = common::sample();
    let page: Id<Page> = Id::from_uuid(page_of(&s, "101"));
    let w4 = wire_to_switch(&s, "-X1011:L1");
    let w5 = wire_to_switch(&s, "-X1011:L2");
    let marker = run(
        &mut s,
        "marker.place",
        json!({"page": page.to_string(), "connections": [w4.to_string(), w5.to_string()],
            "at": [QET.at(30).unwrap().0, QET.at(20).unwrap().0]}),
    );
    let marker_id = marker.outcome.primary.expect("the marker").1.as_uuid();
    let mut selected = reps_of(&s, "101", &["-101Q1"]);
    selected.push(terminal_l1(&s).id);
    selected.push(marker_id);
    let frag = fragment(&s, &selected);
    let copied_marker = frag["records"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["$k"] == "page_item")
        .expect("the copied marker");
    assert_eq!(
        copied_marker["kind"]["wire_marker"]["connections"],
        json!([w4.to_string()]),
        "the wire to -X1011:L1 only"
    );
    let receipt = paste(&mut s, "101", at_steps(&frag, (0, 4)), &frag).expect("pasted");
    let new_connections = created(&receipt, Kind::Connection);
    assert_eq!(new_connections.len(), 1, "the copy of that wire only");
    let new_marker = created(&receipt, Kind::PageItem);
    assert_eq!(new_marker.len(), 1);
    let PageItemKind::WireMarker(m) = &page_item(&s, new_marker[0]).kind else {
        panic!("a marker")
    };
    assert_eq!(
        m.connections.iter().map(|c| c.as_uuid()).collect::<Vec<_>>(),
        new_connections,
        "the pasted marker lists the pasted copy"
    );
    // Without either wire the marker keeps no connection: it is not copied and counted.
    let alone = s
        .copy_fragment(&[marker_id])
        .expect("a selected page item is not Empty");
    assert_eq!(alone.records, 0);
    assert_eq!(alone.skipped, vec![("wire_marker".to_owned(), 1)]);
    assert!(!alone.text.contains(&marker_id.to_string()));
}

/// A page item of an unknown variant is counted by a copy and left out by a paste, with a notice.
#[test]
fn cb_items_an_unknown_page_item_is_skipped_on_copy_and_on_paste() {
    let unknown = Uuid::from_u128(0x0192_f3a0_0000_7000_8000_0000_0000_a001);
    let (mut s, page) = with_unknown_item(unknown);
    let copied = s
        .copy_fragment(&[unknown])
        .expect("a selected page item is not Empty");
    assert_eq!(copied.records, 0);
    assert_eq!(copied.skipped, vec![("page_item".to_owned(), 1)]);
    // The paste half, from a fragment text written by hand that holds the same variant.
    let header = json!({"$fragment": {
        "format": "0.1",
        "project": s.query().project().id.as_uuid().hyphenated().to_string(),
        "grid": [QET.num(), QET.den()],
        "page_kind": "multi_line",
        "anchor": [QET.at(20).unwrap().0, QET.at(20).unwrap().0],
        "ghost": []
    }});
    let record = json!({"$k": "page_item", "id": unknown.to_string(), "page": page.to_string(),
        "kind": {"macro_box": {"name": "later"}}});
    let text = format!("#ew-fragment v1\n{header}\n{record}\n");
    let frag = parse_fragment(&text)
        .expect("the hand-made fragment reads")
        .params;
    let before = s.query().page_items().len();
    let receipt = paste(&mut s, "102", at_steps(&frag, (0, 0)), &frag).expect("the paste succeeds");
    assert_eq!(s.query().page_items().len(), before, "the unknown item is absent");
    assert!(
        created(&receipt, Kind::PageItem).is_empty(),
        "the unknown item is not inserted"
    );
    assert!(
        receipt
            .outcome
            .notices
            .iter()
            .any(|n| n.english() == "an item on page 102 of a kind this version does not know was left out"),
        "{:?}",
        receipt.outcome.notices
    );
}

/// A structure box keeps its `external` in its own project only; its location rebinds as a device's slots
/// do and clears with the node notice otherwise.
#[test]
fn cb_items_a_structure_box_keeps_its_external_in_its_own_project_only() {
    // The sample's upstream cabinet: the location node UP and the external reference of its supply.
    let mut s = common::sample();
    let page: Id<Page> = Id::from_uuid(page_of(&s, "101"));
    let (location, external) = {
        let q = s.query();
        let location = q
            .structure_nodes()
            .iter()
            .find(|(_, n)| n.code.as_str() == "UP")
            .map(|(id, _)| id.as_uuid())
            .expect("the UP location node");
        let external = q
            .external_refs()
            .iter()
            .next()
            .map(|(id, _)| id.as_uuid())
            .expect("the sample's external reference");
        (location, external)
    };
    let outline = [
        [QET.at(10).unwrap().0, QET.at(10).unwrap().0],
        [QET.at(20).unwrap().0, QET.at(10).unwrap().0],
        [QET.at(20).unwrap().0, QET.at(15).unwrap().0],
        [QET.at(10).unwrap().0, QET.at(15).unwrap().0],
    ];
    let placed = run(
        &mut s,
        "box.structure",
        json!({
            "page": page.to_string(),
            "outline": outline,
            "style": "dotted",
            "caption": "External Connection",
            "assigns": {"location": location.to_string()},
            "external": external.to_string(),
        }),
    );
    let box_id = placed.outcome.primary.expect("the box").1.as_uuid();
    let copied = s.copy_fragment(&[box_id]).expect("a structure box alone copies");
    assert_eq!(copied.records, 1, "one structure box record");
    let frag = parse_fragment(&copied.text).expect("the copy reads").params;
    let receipt = paste(&mut s, "101", at_steps(&frag, (2, 0)), &frag).expect("pasted");
    let pasted = structure_box(&s, created(&receipt, Kind::StructureBox)[0]);
    assert_eq!(pasted.external, Some(Id::from_uuid(external)));
    assert_eq!(pasted.assigns.location, Some(Slot::Node(Id::from_uuid(location))));
    // Into a wizard project: no such external reference and no such location node.
    let mut w = wizard(41);
    let receipt = paste(&mut w, "1", at_steps(&frag, (0, 0)), &frag).expect("pasted into the wizard");
    let pasted = structure_box(&w, created(&receipt, Kind::StructureBox)[0]);
    assert_eq!(pasted.external, None);
    assert_eq!(pasted.assigns.location, None);
    assert!(
        receipt.outcome.notices.iter().any(|n| n.english()
            == "a structure box takes its page's structure: structure +UP is not in this project"),
        "{:?}",
        receipt.outcome.notices
    );
    assert!(
        receipt
            .outcome
            .notices
            .iter()
            .any(|n| n.english() == "a structure box is unbound: an external reference was not copied"),
        "{:?}",
        receipt.outcome.notices
    );
    // With the node in the target the location rebinds; the external still stays cleared.
    let node = run(
        &mut w,
        "structure.create_node",
        json!({"aspect": "location", "code": "UP"}),
    )
    .outcome
    .primary
    .expect("the node")
    .1
    .as_uuid();
    let receipt = paste(&mut w, "1", at_steps(&frag, (0, 4)), &frag).expect("pasted again");
    let pasted = structure_box(&w, created(&receipt, Kind::StructureBox)[0]);
    assert_eq!(pasted.external, None);
    assert_eq!(pasted.assigns.location, Some(Slot::Node(Id::from_uuid(node))));
}

/// Copy preserves its lossy bytes and notices while reporting whether Cut can transfer every selected item.
#[test]
fn copy_fragment_reports_incomplete_page_items() {
    let unknown = Uuid::from_u128(0x0192_f3a0_0000_7000_8000_0000_0000_a002);
    let (mut s, page) = with_unknown_item(unknown);
    let w4 = wire_to_switch(&s, "-X1011:L1");
    let w5 = wire_to_switch(&s, "-X1011:L2");
    let marker = run(
        &mut s,
        "marker.place",
        json!({"page":page.to_string(),
        "connections":[w4.to_string(),w5.to_string()], "at":[0,0]}),
    )
    .outcome
    .primary
    .unwrap()
    .1
    .as_uuid();
    let text = run(
        &mut s,
        "item.place",
        json!({"page":page.to_string(),
        "kind":{"free_text":{"text":"copy text","at":[0,0]}}}),
    )
    .outcome
    .primary
    .unwrap()
    .1
    .as_uuid();
    let graphic = run(
        &mut s,
        "item.place",
        json!({"page":page.to_string(),
        "kind":{"graphic":{"shape":{"line":{"a":[0,0],"b":[1000,1000]}}}}}),
    )
    .outcome
    .primary
    .unwrap()
    .1
    .as_uuid();
    let box_id = run(
        &mut s,
        "box.structure",
        json!({"page":page.to_string(),
        "outline":[[0,0],[1000,0],[1000,1000],[0,1000]],"style":"dotted","assigns":{}}),
    )
    .outcome
    .primary
    .unwrap()
    .1
    .as_uuid();
    let empty = s.copy_fragment(&[unknown]).unwrap();
    assert_eq!(empty.incomplete_page_items, 1);
    assert_eq!(empty.skipped, vec![("page_item".to_owned(), 1)]);
    assert_eq!(empty.records, 0);
    let omitted = s.copy_fragment(&[marker]).unwrap();
    assert_eq!(omitted.incomplete_page_items, 1, "an empty marker counts once");
    assert_eq!(omitted.skipped, vec![("wire_marker".to_owned(), 1)]);
    assert_eq!(omitted.records, 0);
    // With no record lines, each retains the exact same fragment bytes as an empty known-item selection's header.
    assert_eq!(omitted.text, empty.text);
    let mut partial = reps_of(&s, "101", &["-101Q1"]);
    partial.extend([terminal_l1(&s).id, marker]);
    let copied = s.copy_fragment(&partial).unwrap();
    assert_eq!(copied.incomplete_page_items, 1);
    assert!(copied.skipped.is_empty());
    let records = parse_fragment(&copied.text).unwrap().params["records"].clone();
    assert_eq!(
        records
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["$k"] == "page_item")
            .unwrap()["kind"]["wire_marker"]["connections"],
        json!([w4.to_string()])
    );
    // Omitted items do not change Copy's bytes or record/library counts.
    partial.push(unknown);
    let mixed = s.copy_fragment(&partial).unwrap();
    assert_eq!(mixed.incomplete_page_items, 2);
    assert_eq!(mixed.text, copied.text);
    assert_eq!((mixed.records, mixed.copies), (copied.records, copied.copies));
    assert_eq!(mixed.skipped, empty.skipped);
    let mut complete: Vec<_> = s.page_tables("101").unwrap().reps.iter().map(|r| r.id).collect();
    complete.extend([marker, text, graphic, box_id]);
    let copied = s.copy_fragment(&complete).unwrap();
    assert_eq!(copied.incomplete_page_items, 0);
    for selected in [text, graphic, box_id] {
        assert_eq!(s.copy_fragment(&[selected]).unwrap().incomplete_page_items, 0);
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// An older fragment through the migration chain

/// `value` with its top-level member `from` named `to`.
fn renamed(mut value: Value, from: &str, to: &str) -> Value {
    if let Some(members) = value.as_object_mut()
        && let Some(v) = members.remove(from)
    {
        members.insert(to.to_owned(), v);
    }
    value
}

fn device_v0(value: Value) -> Result<Value, ew_format::MigrationError> {
    Ok(renamed(value, "device_tag", "tag"))
}

fn fndef_v0(value: Value) -> Result<Value, ew_format::MigrationError> {
    Ok(renamed(value, "revision", "version"))
}

fn unchanged(value: Value) -> Result<Value, ew_format::MigrationError> {
    Ok(value)
}

/// The test chain of the fragment: the device's and the FnDef's kind steps from `$v` 0, the format step from "0.0".
static FRAGMENT_CHAIN: ew_format::Migrations = ew_format::Migrations {
    kinds: &[
        ew_format::KindStep {
            kind: Kind::Device,
            from: 0,
            format: "0.1",
            step: device_v0,
        },
        ew_format::KindStep {
            kind: Kind::Fndef,
            from: 0,
            format: "0.1",
            step: fndef_v0,
        },
    ],
    formats: &[ew_format::FormatStep {
        from: "0.0",
        to: "0.1",
        manifest: unchanged,
        record: unchanged,
    }],
};

/// The fragment's device record and its FnDef copy at `$v` 0 under their members' old names.
fn at_v0(text: &str) -> String {
    let lines: Vec<String> = text
        .lines()
        .enumerate()
        .map(|(i, line)| {
            if i < 2 {
                return line.to_owned();
            }
            let mut value: Value = serde_json::from_str(line).unwrap();
            if value["$k"] == "device" {
                value = renamed(value, "tag", "device_tag");
                value["$v"] = json!(0);
            } else if value["$lib"]["$k"] == "fndef" {
                let mut doc = renamed(value["$lib"].take(), "version", "revision");
                doc["$v"] = json!(0);
                value["$lib"] = doc;
            }
            value.to_string()
        })
        .collect();
    lines.join("\n") + "\n"
}

/// The fragment half: a fragment of the test format "0.0", its device and FnDef copy at `$v` 0, reads
/// through the test chain to the current fragment's parameters and pastes; the shipped chain, which reaches no older
/// format, refuses it with the text it always had, as it refuses an older record of the current format.
#[test]
fn an_older_fragment_pastes_through_the_test_chain() {
    use ew_api::window::parse_fragment_with;
    let older_text =
        "copied from an older ElektraWatt format; open and save that project with this version first";
    let text = valid_text();
    let current = parse_fragment(&text).unwrap();
    let older = at_v0(&header_with(&text, |h| h["format"] = json!("0.0")));
    assert_eq!(
        parse_fragment(&older).map_err(|e| e.to_string()),
        Err(format!("fragment line 2: {older_text}"))
    );
    let migrated = parse_fragment_with(&older, &FRAGMENT_CHAIN).unwrap();
    assert_eq!(migrated.params, current.params);
    assert_eq!(migrated.params["format"], json!(ew_api::FORMAT));
    assert_eq!(migrated.records, current.records);
    // An older `$v` in a fragment of this format.
    let older_v = at_v0(&text);
    assert_eq!(
        parse_fragment(&older_v).map_err(|e| e.to_string()),
        Err(format!("fragment line 3: {older_text}"))
    );
    assert_eq!(
        parse_fragment_with(&older_v, &FRAGMENT_CHAIN).unwrap().params,
        current.params
    );
    // It pastes.
    let mut s = common::sample();
    let frag = migrated.params;
    let receipt = paste(&mut s, "102", at_steps(&frag, (0, 6)), &frag).unwrap();
    assert_eq!(created(&receipt, Kind::Device).len(), 1);
}

fn part_v0(value: Value) -> Result<Value, ew_format::MigrationError> {
    Ok(renamed(value, "catalogue_number", "part_number"))
}

/// A test chain whose step changes a library copy's item: the part's kind step from `$v` 0 renames an item member.
static ITEM_CHAIN: ew_format::Migrations = ew_format::Migrations {
    kinds: &[ew_format::KindStep {
        kind: Kind::Part,
        from: 0,
        format: "0.1",
        step: part_v0,
    }],
    formats: &[],
};

/// A fragment's part copy at `$v` 0, its item under an old member name and its `sha256` that of
/// the old item, reads through a chain whose step changes the item. Its hash follows the migrated item, as the
/// loader's does: the copy equals the project's, reads without EW-CORE-014's mismatch, and the paste reuses the held
/// copy (one copy).
#[test]
fn a_migrated_copy_takes_its_migrated_items_hash_and_pastes_as_the_held_copy() {
    use ew_api::window::parse_fragment_with;
    use ew_format::{library_copy_hash, sha256};
    const ENVELOPE: [&str; 6] = ["$v", "id", "library_id", "item_id", "version", "sha256"];
    let text = valid_text();
    let current = parse_fragment(&text).unwrap();
    let older: String = text
        .lines()
        .map(|line| {
            let mut value: Value = serde_json::from_str(line).unwrap_or(Value::Null);
            if value["$lib"]["$k"] != "part" {
                return line.to_owned();
            }
            let mut doc = renamed(value["$lib"].take(), "part_number", "catalogue_number");
            doc["$v"] = json!(0);
            let item: serde_json::Map<String, Value> = doc
                .as_object()
                .unwrap()
                .iter()
                .filter(|(k, _)| !ENVELOPE.contains(&k.as_str()))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            let old = sha256(serde_json::to_string(&item).unwrap().as_bytes());
            doc["sha256"] = json!(ew_schema::Sha256(old).to_string());
            value["$lib"] = doc;
            value.to_string()
        })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    assert_ne!(older, text, "the case: the fragment holds a part copy");
    let migrated = parse_fragment_with(&older, &ITEM_CHAIN).unwrap();
    assert_eq!(migrated.params, current.params);
    for copy in migrated.params["copies"].as_array().unwrap() {
        let doc = ew_schema::LibDocument::from_value(copy.clone()).unwrap();
        let claimed = copy["sha256"].as_str().unwrap();
        let hash = ew_schema::Sha256(library_copy_hash(&doc).unwrap()).to_string();
        assert_eq!(claimed, hash, "{}", copy["$k"]);
    }
    let mut s = common::sample();
    let frag = migrated.params;
    let parts = s.query().parts().len();
    let receipt = paste(&mut s, "102", at_steps(&frag, (12, 0)), &frag).unwrap();
    assert!(created(&receipt, Kind::Part).is_empty());
    assert_eq!(s.query().parts().len(), parts, "the held part copy is reused");
}

/// A fragment copied by an earlier version, its part copies with a list of contacts beside their pieces and the hash of
/// that item, reads as one of this version: the held copies are pasted, no copy with a list is embedded (doc 07 §2.5).
#[test]
fn a_fragment_of_an_earlier_version_reads_without_its_lists_of_contacts() {
    let text = valid_text();
    let older: String = (text.lines())
        .map(|line| {
            let mut value: Value = serde_json::from_str(line).unwrap_or(Value::Null);
            if value["$lib"]["$k"] != "part" {
                return format!("{line}\n");
            }
            value["$lib"]["contacts"] = json!([{"kind": "no", "cps": ["13", "14"]}]);
            let doc = ew_schema::LibDocument::from_value(value["$lib"].clone()).expect("a part");
            let hash = ew_format::library_copy_hash(&doc).expect("a hash");
            value["$lib"]["sha256"] = json!(ew_schema::Sha256(hash).to_string());
            format!("{value}\n")
        })
        .collect();
    assert!(
        older.contains("contacts"),
        "the case: the fragment holds a part copy"
    );
    assert_eq!(
        parse_fragment(&older).expect("the older fragment").params,
        parse_fragment(&text).expect("the fragment").params
    );
}

/// -102F1's function drawn twice on one page, its first representation (the smaller ID) below right and the later one
/// above left and first in the fragment: pasted, the copy's main representation is the copy of the first, as the
/// original's is, not the one that comes first by place.
#[test]
fn a_paste_keeps_the_main_representation_of_a_device_drawn_twice() {
    let g = common::sample();
    let mut frag = fragment(&g, &reps_of(&g, "102", &["-102F1"]));
    let records = frag["records"].as_array().unwrap().clone();
    let of = |k: &str| records.iter().find(|r| r["$k"] == k).unwrap().clone();
    let (dev, fun, rep) = (of("device"), of("function"), of("representation"));
    let local = |n: u128| Uuid::from_u128(0x0190_a000_0000_7000_8000_0000_0000_0000 + n).to_string();
    let mut d = dev;
    d["id"] = json!(local(1));
    let mut f = fun;
    f["id"] = json!(local(2));
    f["device"] = json!(local(1));
    let placed = |id: u128, (kx, ky): (i64, i64)| {
        let mut r = rep.clone();
        r["id"] = json!(local(id));
        r["functions"] = json!([local(2)]);
        r["pos"] = json!([QET.at(kx).unwrap().0, QET.at(ky).unwrap().0]);
        r.as_object_mut().unwrap().remove("orient");
        r
    };
    let (first, later) = ((29, 30), (17, 14));
    frag["records"] = json!([d, f, placed(4, later), placed(3, first)]);
    frag["anchor"] = json!([QET.at(10).unwrap().0, QET.at(10).unwrap().0]);
    let mut w = wizard(41);
    let receipt = paste(&mut w, "1", at_steps(&frag, (0, 0)), &frag).expect("the paste");
    let device: Id<Device> = Id::from_uuid(created(&receipt, Kind::Device)[0]);
    let tables = w.page_tables("1").unwrap();
    let pos = |r: Uuid| tables.reps.iter().find(|t| t.id == r).map(|t| t.pos).unwrap();
    let main = (*w.query().get::<ew_derive::MainRep>(device)).expect("a main representation");
    let reps = created(&receipt, Kind::Representation);
    assert_eq!(reps.len(), 2);
    let below_right = reps.iter().copied().max_by_key(|r| pos(*r)).unwrap();
    assert_eq!(
        main.as_uuid(),
        below_right,
        "the copy of the first representation is the main one"
    );
}

/// The sentences a paste says of what it carried and left (the channels it left unbound, the station it made) name the
/// copy by the tag its page shows once numbered and what the copy was bound to by the tag it has where it lives: in the
/// copy's own project, in another project (by the words the fragment carries, as the ID names nothing there) and on a
/// second paste of the same clipboard, whose copy has a tag of its own; in English and in Dutch, and never with a tag
/// of the original as the subject (it said "channel 2 of -201K1 from -201K1-Q2" while the copy was another device).
#[test]
fn a_pastes_sentences_name_the_copy_by_its_own_tag_in_every_setting() {
    let g = common::sample();
    let frag = fragment(&g, &reps_of(&g, "201", &["-201K1"]));
    let cat = ew_api::catalogue();
    let check = |s: &Session, receipt: &Receipt, setting: &str| -> String {
        let [copy] = created(receipt, Kind::Device)[..] else {
            panic!("{setting}: one device: {:?}", receipt.created);
        };
        let tag = short_tag(s, copy);
        assert_ne!(tag, "-201K1", "{setting}");
        let said = |lang: &str| -> Vec<String> {
            receipt
                .outcome
                .notices
                .iter()
                .map(|n| cat.text_or_english(n, lang))
                .collect()
        };
        let (en, nl) = (said("en-GB"), said("nl-NL"));
        assert!(
            en.iter()
                .any(|t| t.contains(&format!("channel 2 of {tag} (bound to -201K1-Q2)"))),
            "{setting}: {en:#?}"
        );
        assert!(
            nl.iter()
                .any(|t| t.contains(&format!("kanaal 2 van {tag} (gekoppeld aan -201K1-Q2)"))),
            "{setting}: {nl:#?}"
        );
        assert!(
            en.iter().any(|t| t.contains(&format!("station {tag}"))),
            "{setting}: the station by the copy's tag: {en:#?}"
        );
        assert!(
            nl.iter().any(|t| t.contains(&format!("station {tag}"))),
            "{setting}: {nl:#?}"
        );
        for t in en.iter().chain(&nl) {
            assert!(
                !t.contains("of -201K1 ") && !t.contains("van -201K1 ") && !t.contains("station -201K1"),
                "{setting}: no tag of the original as the subject: {t}"
            );
        }
        tag
    };
    let mut s = common::sample();
    let receipt = paste(&mut s, "201", at_steps(&frag, (0, 4)), &frag).expect("the paste");
    let first = check(&s, &receipt, "the same project");
    let receipt = paste(&mut s, "201", at_steps(&frag, (0, 8)), &frag).expect("the second paste");
    let second = check(&s, &receipt, "a second paste");
    assert_ne!(first, second, "each copy its own tag");
    // Another project, on a page of the kind the valve terminal's page is (its pneumatic symbol is drawn there), under
    // another number, so that the copy's tag is not its original's.
    let mut w = wizard(51);
    run(
        &mut w,
        "page.create",
        json!({"number": 301, "title": "Valves", "kind": frag["page_kind"]}),
    );
    let receipt =
        paste(&mut w, "301", at_steps(&frag, (0, 0)), &frag).expect("the paste into another project");
    check(&w, &receipt, "another project");
}

/// The words a clipboard carries for what a copy was bound to (its `$name` lines) are only words: one written decomposed
/// reads composed, one that looks like a record or a placeholder reads as written and makes nothing, and a clipboard of
/// an older build, which has no such lines, still pastes and names the copy alone where it does not know what the copy
/// was bound to ("channel 2 of -301K1" in the list, "-301Q1 is not bound" for one thing), in English and in Dutch.
#[test]
fn a_clipboards_carried_names_are_words_and_an_older_clipboard_without_them_pastes() {
    let g = common::sample();
    let frag = fragment(&g, &reps_of(&g, "201", &["-201K1"]));
    let cat = ew_api::catalogue();
    // What the paste into another project said in English and in Dutch, and its devices' tags.
    let in_both = |frag: &Value| -> (Vec<String>, Vec<String>, Vec<String>) {
        let mut w = wizard(51);
        run(
            &mut w,
            "page.create",
            json!({"number": 301, "title": "Valves", "kind": frag["page_kind"]}),
        );
        let receipt = paste(&mut w, "301", at_steps(frag, (0, 0)), frag).expect("the paste");
        let said = |lang: &str| -> Vec<String> {
            let notices = receipt.outcome.notices.iter();
            notices.map(|n| cat.text_or_english(n, lang)).collect()
        };
        let tags = created(&receipt, Kind::Device);
        let tags = tags.into_iter().map(|d| short_tag(&w, d)).collect();
        (said("en-GB"), said("nl-NL"), tags)
    };
    let into_another = |frag: &Value| -> (Vec<String>, usize) {
        let (en, _, devices) = in_both(frag);
        (en, devices.len())
    };
    let q2 = frag["names"]
        .as_array()
        .and_then(|names| names.iter().position(|n| n["name"] == "-201K1-Q2"))
        .expect("the clipboard names -201K1-Q2");
    let mut odd = frag.clone();
    odd["names"][q2]["name"] = json!("{\"$k\":\"device\"} { $p0 } -Ku\u{308}hl");
    let (said, devices) = into_another(&odd);
    assert!(
        said.iter()
            .any(|t| t.contains("(bound to {\"$k\":\"device\"} { $p0 } -K\u{fc}hl)")),
        "{said:#?}"
    );
    assert_eq!(devices, 1, "the name made no record");
    let older = |mut frag: Value| {
        frag.as_object_mut().expect("params").remove("names");
        frag
    };
    // Several things in the list, each named alone where its end has no words: no "(bound to …)" after it.
    let (en, nl, tags) = in_both(&older(frag));
    let [terminal] = tags.as_slice() else {
        panic!("one device: {tags:?}");
    };
    let named_alone = |said: &[String], copy: &str| {
        said.iter()
            .any(|t| t.contains(copy) && !t.contains(&format!("{copy} (")))
    };
    assert!(named_alone(&en, &format!("channel 2 of {terminal}")), "{en:#?}");
    assert!(named_alone(&nl, &format!("kanaal 2 van {terminal}")), "{nl:#?}");
    // One thing alone: its sentence says nothing of what it was bound to.
    let (en, nl, tags) = in_both(&older(fragment(&g, &reps_of(&g, "201", &["-201K1-Q2"]))));
    let [valve] = tags.as_slice() else {
        panic!("one device: {tags:?}");
    };
    assert!(en.contains(&format!("{valve} is not bound")), "{en:#?}");
    assert!(nl.contains(&format!("{valve} is niet gekoppeld")), "{nl:#?}");
    for t in en.iter().chain(&nl) {
        assert!(
            !t.contains("what it was bound to") && !t.contains("waaraan het gekoppeld was"),
            "{t}"
        );
    }
}
