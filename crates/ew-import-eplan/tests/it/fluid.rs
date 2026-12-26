// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fluid parts from a maker's files (doc 14 §5.2.1): the schematic macro a part without templates names, the product
//! subgroup of a tube and a fitting, a piece of two functions, a valve's actuation, threads. Every file is made up in
//! the shape a maker's EDZ has (a made-up maker, made-up numbers), never a maker's data.

use ew_import_eplan::{FluidFn, FndefMap, PartsRead, read_parts};
use ew_interop_api::{Code, ImportInput, Limits, PartDraft};
use serde_json::{Value, json};

use crate::reader::{Entry, zip_of};

/// What the starter function definitions the tests meet are to the fluid rules, as `ew-api` tells it.
fn fluid(key: &str) -> Option<FluidFn> {
    let s = |s: &[&str]| s.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
    let valve = |own: &[&str], pilots: usize, others: &[(&str, &[&str], usize)]| FluidFn::Valve {
        solenoids: s(own),
        pilots,
        variants: (others.iter())
            .map(|(k, o, p)| ((*k).to_owned(), s(o), *p))
            .collect(),
    };
    match key {
        "ew.fn.valve-5-2-sol-spring" => Some(valve(
            &["14"],
            0,
            &[
                ("ew.fn.valve-5-2-sol-sol", &["14", "12"], 0),
                ("ew.fn.valve-5-2-pilot-spring", &[], 1),
            ],
        )),
        "ew.fn.valve-5-3-cc" => Some(valve(&["14", "12"], 0, &[])),
        "ew.fn.cylinder-double-acting" => Some(FluidFn::Cylinder),
        "ew.fn.cylinder-sensor" => Some(FluidFn::Mark),
        "ew.fn.flow-control-one-way" | "ew.fn.throttle" | "ew.fn.check-valve" => Some(FluidFn::Other),
        _ => None,
    }
}

/// The points of the starter function definitions the tests meet, in their order.
fn points(key: &str) -> Vec<ew_import_eplan::PointOf> {
    let p: &[&str] = match key {
        "ew.fn.valve-5-2-sol-spring" => &["1", "2", "3", "4", "5"],
        "ew.fn.valve-5-2-pilot-spring" => &["1", "2", "3", "4", "5", "14"],
        "ew.fn.cylinder-double-acting" => &["A", "B"],
        "ew.fn.flow-control-one-way" => &["2", "1"],
        _ => &[],
    };
    p.iter().map(|s| ((*s).to_owned(), None)).collect()
}

fn table() -> FndefMap {
    FndefMap::shipped().fluid_by(fluid).points_by(points)
}

/// A part of the maker "Acme Fluid": `attrs` on the part, `variant` on its variant, `templates` inside it.
fn part(pn: &str, attrs: &str, variant: &str, templates: &str) -> String {
    format!(
        r#"<part P_ARTICLE_PARTNR="{pn}" P_ARTICLE_MANUFACTURER="Acme Fluid" {attrs}><variant P_ARTICLE_VARIANT="1" {variant}>{templates}</variant></part>"#
    )
}

/// One function element of a macro: its definition and, where given, its points.
fn func(definition: &str, points: Option<&str>) -> String {
    let mut d = definition.split('.');
    let (c, g, i) = (d.next().unwrap(), d.next().unwrap(), d.next().unwrap());
    let points = points.map_or_else(String::new, |p| format!(r#" A185="{p}""#));
    format!(r#"<O17 A1381="{c}" A1382="{g}" A1383="{i}"{points}><S40x1201 A762="0/0"/></O17>"#)
}

/// A PXF macro of `variants`: each its `MacroFuncType` and its function elements, inside a group as a maker nests them.
fn pxf(version: &str, variants: &[(&str, String)]) -> String {
    let v: String = (variants.iter())
        .map(|(t, f)| {
            format!(r#"<MacroVariant VariantId="0" MacroFuncType="{t}"><O26>{f}</O26></MacroVariant>"#)
        })
        .collect();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><EplanPxfRoot Name="m" PxfVersion="{version}">{v}</EplanPxfRoot>"#
    )
}

/// An EDZ of the part file `xml` and the macros `macros` (member name, text) under `items/macro/`.
fn edz(xml: &str, macros: &[(&str, &str)]) -> Vec<u8> {
    let names: Vec<String> = (macros.iter()).map(|(n, _)| format!("items/macro/{n}")).collect();
    let mut entries = vec![Entry::stored("items/partxml/p.part.xml", xml.as_bytes())];
    for ((_, text), name) in macros.iter().zip(&names) {
        entries.push(Entry::stored(name, text.as_bytes()));
    }
    zip_of(&entries, None)
}

fn read_with(bytes: &[u8], fndefs: &FndefMap) -> PartsRead {
    read_parts(
        &ImportInput::new("p.edz", bytes.to_vec()).unwrap(),
        fndefs,
        &Limits::default(),
    )
    .unwrap()
}

fn read(xml: &str, macros: &[(&str, &str)]) -> PartsRead {
    read_with(&edz(xml, macros), &table())
}

/// The pieces of a part: each function definition's key, whether it is the main one, and its pins' designations.
fn pieces(d: &PartDraft) -> Vec<(String, bool, Vec<String>)> {
    let pattern = d.body["cp_pattern"].as_array().cloned().unwrap_or_default();
    let name = |i: &Value| {
        pattern[i.as_u64().unwrap() as usize]["designation"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    (d.body["function_template"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter())
    .map(|f| {
        let pins = f["cps"].as_array().unwrap().iter().map(name).collect();
        (
            f["fndef"]["key"].as_str().unwrap().to_owned(),
            f["main"] == true,
            pins,
        )
    })
    .collect()
}

fn pins(names: &[&str]) -> Vec<String> {
    names.iter().map(|s| (*s).to_owned()).collect()
}

/// The kinds of the notes of EW-IMP-`code`.
fn said(r: &PartsRead, code: u16) -> Vec<&'static str> {
    (r.entries.iter())
        .filter(|e| e.code == Code::imp(code))
        .map(|e| e.say.kind)
        .collect()
}

fn codes(r: &PartsRead) -> Vec<Code> {
    r.entries.iter().map(|e| e.code).collect()
}

const MACRO_ATTR: &str = r#"P_ARTICLE_GROUPSYMBOLMACRO="$(MD_MACROS)\Acme\CY-32.ems""#;

/// Rules 2, 3, 9 and 10: a cylinder whose part file holds no template takes its piece from the macro it names, of the
/// first fluid variant only (a variant of another type before it is passed over); its pins 1 and 2 on A and B in
/// natural order, their threads from the connection designations, its sizes from its type; a graphic function says
/// nothing.
#[test]
fn a_cylinder_takes_its_piece_from_its_macro_and_its_threads_from_its_part() {
    let graphics = func("5500.98.1", None);
    let cylinder = format!("{}{graphics}", func("5500.2.1", Some("1;2")));
    let macro_text = pxf(
        "1.23",
        &[
            ("1", func("1100.1.1", Some("x1;x2"))),
            ("8", cylinder.clone()),
            ("8", cylinder.clone()),
            ("8", cylinder),
        ],
    );
    let xml = part(
        "EXA.100200",
        &format!(r#"{MACRO_ATTR} P_ARTICLE_TYPENR="CY-32-100-XA""#),
        r#"P_ARTICLE_CONNECTIONDESIGNATION="G1/8&#10;G1/8""#,
        "",
    );
    let read = read(&xml, &[("acme/cy-32.EMS", &macro_text)]);
    let [c] = read.drafts.as_slice() else {
        panic!("one part")
    };
    assert_eq!(
        pieces(c),
        [("ew.fn.cylinder-double-acting".to_owned(), true, pins(&["1", "2"]))]
    );
    assert_eq!(
        c.body["sections"]["fluid"],
        json!({
            "cylinder": {"piston": 32_000_000, "stroke": 100_000_000},
            "ports": [{"designation": "1", "thread": "G1/8"}, {"designation": "2", "thread": "G1/8"}],
        })
    );
    assert!(!codes(&read).contains(&Code::imp(202)), "{:?}", read.entries);
    let said = said(&read, 208);
    assert_eq!(said, ["eplan-macro-read"]);
    let note = read.entries.iter().find(|e| e.code == Code::imp(208)).unwrap();
    assert!(
        format!("{:?}", note.say).contains("\"CY-32.ems\""),
        "{:?}",
        note.say
    );
    // A line count that differs from the ports gives no safe order: no thread.
    let one_line = xml.replace("G1/8&#10;G1/8", "G1/8");
    let read = self::read(&one_line, &[("acme/cy-32.EMS", &macro_text)]);
    assert!(read.drafts[0].body["sections"]["fluid"].get("ports").is_none());
    // A macro without a fluid variant is read from its first, and the note says so.
    let other = pxf("1.23", &[("1", func("5500.2.1", Some("1;2")))]);
    let read = self::read(&xml, &[("acme/cy-32.EMS", &other)]);
    assert_eq!(self::said(&read, 208), ["eplan-macro-read-not-fluid"]);
    assert_eq!(pieces(&read.drafts[0])[0].2, pins(&["1", "2"]));
}

/// Rule 10 with Windows line breaks: `\r\n` between two threads is one break, so a cylinder's two lines bind to its two
/// ports, and a valve's three lines for five ports give no thread (not one on every other port).
#[test]
fn a_thread_line_ending_in_cr_lf_is_one_line() {
    let threads = |pn: &str, template: &str, lines: &str| {
        let xml = part(
            pn,
            "",
            &format!(r#"P_ARTICLE_CONNECTIONDESIGNATION="{lines}""#),
            template,
        );
        let read = read(&xml, &[]);
        (read.drafts[0].body.get("sections")).and_then(|s| s["fluid"].get("ports").cloned())
    };
    let cylinder = r#"<functiontemplate connectionDesignation="1&#10;2" functiondefinition="5500.2.1"/>"#;
    assert_eq!(
        threads("EXA.110", cylinder, "G1/8&#13;&#10;G1/4"),
        Some(json!([{"designation": "1", "thread": "G1/8"}, {"designation": "2", "thread": "G1/4"}]))
    );
    let valve = r#"<functiontemplate connectionDesignation="1&#10;2&#10;3&#10;4&#10;5" functiondefinition="5100.7.1"/>"#;
    assert_eq!(threads("EXA.120", valve, "G1/8&#13;&#10;G1/8&#13;&#10;M5"), None);
}

/// Rule 9 with a point the file leaves unnamed: a valve's ports 1, 2 and 4 stand on the points 1, 2 and 4 (port 4 not
/// on point 3), the point between named as its function definition names it; the threads, one line per port the file
/// names, go to those ports alone.
#[test]
fn a_pin_stands_on_the_point_of_its_name_past_an_unnamed_one() {
    let xml = part(
        "EXA.130",
        "",
        r#"P_ARTICLE_CONNECTIONDESIGNATION="G1/8&#10;G1/8&#10;M5""#,
        r#"<functiontemplate connectionDesignation="4&#10;1&#10;2" functiondefinition="5100.7.1"/>"#,
    );
    let read = read(&xml, &[]);
    let v = &read.drafts[0];
    assert_eq!(
        pieces(v)[0],
        (
            "ew.fn.valve-5-2-sol-spring".to_owned(),
            true,
            pins(&["1", "2", "3", "4"])
        )
    );
    assert_eq!(
        v.body["sections"]["fluid"]["ports"],
        json!([
            {"designation": "1", "thread": "G1/8"},
            {"designation": "2", "thread": "G1/8"},
            {"designation": "4", "thread": "M5"},
        ])
    );
}

/// Each coil template of a valve is a coil of its own, beside the valve as the main function: two on a monostable valve
/// make it its bistable variant, one or none on a valve without such a variant keeps the valve and says so
/// (EW-IMP-202). A user's row with an id wins over the shipped row of its group; a coil's template outside a valve part
/// is a generic pin (EW-IMP-202), as no row maps it.
#[test]
fn a_valve_takes_its_coils_and_a_users_row_wins() {
    let template = |pins: &str, definition: &str| {
        let pins = pins.replace(' ', "&#10;");
        format!(r#"<functiontemplate connectionDesignation="{pins}" functiondefinition="{definition}"/>"#)
    };
    let (coil_a, coil_b) = (template("A1 A2", "200.1.0"), template("B1 B2", "200.1.0"));
    let valve = template("1 2 3 4 5", "5100.7.3");
    let mine = template("1 2 3 4 5", "5100.7.9");
    let xml = [
        part("V1", "", "", &[&coil_a[..], &valve, &coil_b].concat()),
        part("V2", "", "", &mine),
        part("V3", "", "", &[&coil_a[..], &mine].concat()),
        part("R1", "", "", &coil_a),
    ]
    .concat();
    let fndefs = (table().with_user(
        "[[map]]\ncategory = \"5100\"\ngroup = \"7\"\nid = \"9\"\nfndef = \"ew.fn.valve-5-3-cc\"\n",
        |_| true,
    ))
    .unwrap();
    let xml = format!("<partsmanagement>{xml}</partsmanagement>");
    let read = read_with(&edz(&xml, &[]), &fndefs);
    let coil = |names: &[&str]| ("ew.fn.valve-coil".to_owned(), false, pins(names));
    let main = |key: &str| (key.to_owned(), true, pins(&["1", "2", "3", "4", "5"]));
    let generic = ("ew.fn.blackbox".to_owned(), true, pins(&["A1", "A2"]));
    let expected = [
        (
            vec![
                coil(&["A1", "A2"]),
                main("ew.fn.valve-5-2-sol-sol"),
                coil(&["B1", "B2"]),
            ],
            json!(["14", "12"]),
        ),
        (vec![main("ew.fn.valve-5-3-cc")], Value::Null),
        (
            vec![coil(&["A1", "A2"]), main("ew.fn.valve-5-3-cc")],
            json!(["14"]),
        ),
        (vec![generic], Value::Null),
    ];
    assert_eq!(read.drafts.len(), expected.len());
    for (draft, (functions, solenoids)) in read.drafts.iter().zip(expected) {
        assert_eq!(pieces(draft), functions, "{}", draft.part_number);
        let sections = draft.body.get("sections");
        let written = sections.map_or(Value::Null, |s| s["fluid"]["solenoids"].clone());
        assert_eq!(written, solenoids, "{}", draft.part_number);
    }
    let kept = said(&read, 202);
    assert_eq!(
        kept.iter()
            .filter(|kind| **kind == "eplan-valve-coils-kept")
            .count(),
        2,
        "of V2 and V3: {kept:?}"
    );
    assert!(
        kept.iter().any(|kind| *kind != "eplan-valve-coils-kept"),
        "of R1: {kept:?}"
    );
}

/// A cylinder's sizes come from its type, without a type from its part number; a type that reads nothing writes nothing.
#[test]
fn a_cylinders_sizes_come_from_its_type_else_its_number() {
    let cylinder = r#"<functiontemplate connectionDesignation="1&#10;2" functiondefinition="5500.2.1"/>"#;
    let xml = [
        part("CY-40-250-X", "", "", cylinder),
        part("C2", r#"P_ARTICLE_TYPENR="AB40-250""#, "", cylinder),
    ]
    .concat();
    let read = read(&format!("<partsmanagement>{xml}</partsmanagement>"), &[]);
    let [by_number, by_type] = read.drafts.as_slice() else {
        panic!("two parts")
    };
    assert_eq!(
        by_number.body["sections"]["fluid"]["cylinder"],
        json!({"piston": 40_000_000, "stroke": 250_000_000})
    );
    assert!(by_type.body.get("sections").is_none());
}

/// Rules 5 and 7: a solenoid valve's macro names its ports one connection at a time (6002), its coil on an electrical
/// valve definition (1100); frames, a distributor with unnamed points and an operating element without a point make
/// nothing and say nothing. A piloted valve's pilot point (5103) is a pin of the valve, and the valve becomes the
/// variant that names one pilot and no solenoid; its points bind by name (rule 9).
#[test]
fn a_valve_takes_its_ports_coil_and_pilot_from_its_macro() {
    let ports: String = (1..=5)
        .map(|n| func("6002.2.1", Some(&format!("{n};"))))
        .collect();
    let solenoid = pxf(
        "1.23",
        &[(
            "8",
            [
                func("5100.7.1", Some(";;;;")),
                ports,
                func("1100.1.1", Some("x1;x2")),
                func("1303.1.1", None),
                func("6003.1.1", None),
                func("5900.2.1", Some(";;")),
                func("5103.98.1", None),
            ]
            .concat(),
        )],
    );
    let piloted = pxf(
        "1.23",
        &[(
            "8",
            [func("5100.7.6", Some("4;5;1;2;3")), func("5103.1.1", Some("14"))].concat(),
        )],
    );
    let xml = format!(
        "<partsmanagement>{}{}</partsmanagement>",
        part(
            "EXA.200",
            r#"P_ARTICLE_GROUPSYMBOLMACRO="$(MD_MACROS)\Acme\V1.ems""#,
            "",
            ""
        ),
        part(
            "EXA.300",
            r#"P_ARTICLE_GROUPSYMBOLMACRO="$(MD_MACROS)\Acme\V2.ems""#,
            "",
            ""
        )
    );
    let read = read(&xml, &[("Acme/V1.ems", &solenoid), ("Acme/V2.ems", &piloted)]);
    let [sol, pilot] = read.drafts.as_slice() else {
        panic!("two parts")
    };
    assert_eq!(
        pieces(sol),
        [
            (
                "ew.fn.valve-5-2-sol-spring".to_owned(),
                true,
                pins(&["1", "2", "3", "4", "5"])
            ),
            ("ew.fn.valve-coil".to_owned(), false, pins(&["x1", "x2"])),
        ]
    );
    assert_eq!(sol.body["sections"]["fluid"]["solenoids"], json!(["14"]));
    assert_eq!(
        pieces(pilot),
        [(
            "ew.fn.valve-5-2-pilot-spring".to_owned(),
            true,
            pins(&["1", "2", "3", "4", "5", "14"])
        )]
    );
    assert!(pilot.body.get("sections").is_none());
    assert!(!codes(&read).contains(&Code::imp(202)), "{:?}", read.entries);
}

/// Rule 6: a throttle beside a non-return valve is the one-way flow control of the shipped row's `of`, once, its pins
/// the device connections' 1 and 2, bound by name; a user's row composes his own piece the same way; one of the two
/// alone keeps its own row.
#[test]
fn a_row_of_two_definitions_makes_one_piece() {
    let body = [
        func("5101.1.9", Some(";")),
        func("5101.1.10", Some(";")),
        func("6002.2.1", Some("1;")),
        func("6002.2.1", Some("2;")),
        func("5900.2.1", Some(";;")),
        func("6003.1.1", None),
    ]
    .concat();
    let macro_text = pxf("1.23", &[("8", body)]);
    let xml = part(
        "EXA.400",
        r#"P_ARTICLE_GROUPSYMBOLMACRO="$(MD_MACROS)\FC.ems""#,
        "",
        "",
    );
    let read = read(&xml, &[("FC.ems", &macro_text)]);
    assert_eq!(
        pieces(&read.drafts[0]),
        [("ew.fn.flow-control-one-way".to_owned(), true, pins(&["2", "1"]))]
    );
    // One of them alone is its own row.
    let alone = pxf("1.23", &[("8", func("5101.1.9", Some("1;2")))]);
    let read = self::read(&xml, &[("FC.ems", &alone)]);
    assert_eq!(
        pieces(&read.drafts[0]),
        [("ew.fn.throttle".to_owned(), true, pins(&["1", "2"]))]
    );
    // A user's row of his own maker's numbering.
    let mine = table()
        .with_user(
            "[[map]]\ncategory = \"9\"\ngroup = \"9\"\nid = \"9\"\nfndef = \"ew.fn.check-valve\"\nof = [\"9.1.1\", \"9.1.2\"]\n",
            |_| true,
        )
        .unwrap();
    let own = pxf(
        "1.23",
        &[(
            "8",
            [func("9.1.1", Some("P")), func("9.1.2", Some("P;R"))].concat(),
        )],
    );
    let read = read_with(&edz(&xml, &[("FC.ems", &own)]), &mine);
    assert_eq!(
        pieces(&read.drafts[0]),
        [("ew.fn.check-valve".to_owned(), true, pins(&["P", "R"]))]
    );
    assert!(
        table()
            .with_user(
                "[[map]]\ncategory = \"9\"\ngroup = \"9\"\nfndef = \"ew.fn.check-valve\"\nof = [\"9.1\"]\n",
                |_| true
            )
            .is_err()
    );
}

/// Rule 8: a proximity switch is the cylinder sensor's mark alone, the main piece naming no pin; its wires (device
/// connections) are pins no piece takes, each with its description.
#[test]
fn a_sensor_comes_in_as_its_mark_with_its_wires_held() {
    let wire = |name: &str, description: &str| {
        format!(
            r#"<functiontemplate connectionDesignation="{name}" connectiondescription="{description}" functiondefinition="1302.1.1"/>"#
        )
    };
    let templates = [
        r#"<functiontemplate functiondefinition="603.99.1"/>"#.to_owned(),
        wire("BK", "Out"),
        wire("BN", "L+"),
        wire("BU", "L-"),
    ]
    .concat();
    let read = read(&part("EXA.900", "", "", &templates), &[]);
    let s = &read.drafts[0].body;
    assert_eq!(
        pieces(&read.drafts[0]),
        [("ew.fn.cylinder-sensor".to_owned(), true, Vec::new())]
    );
    assert_eq!(
        s["cp_pattern"],
        json!([
            {"idx": 0, "designation": "BK", "eplan.description": "Out"},
            {"idx": 1, "designation": "BN", "eplan.description": "L+"},
            {"idx": 2, "designation": "BU", "eplan.description": "L-"},
        ])
    );
    assert!(!codes(&read).contains(&Code::imp(202)), "{:?}", read.entries);
    assert_eq!(said(&read, 210), ["eplan-sensor-mark-only"]);
    let note = read.entries.iter().find(|e| e.code == Code::imp(210)).unwrap();
    assert!(format!("{:?}", note.say).contains("BK, BN, BU"), "{:?}", note.say);
}

/// Rule 1: a tube and a fitting by their product subgroup, without piece or pin: a tube's colour from its connection's
/// designation where it is a colour code; a fitting is an accessory with a fitting's section, its macro unread.
#[test]
fn a_tube_and_a_fitting_come_in_by_their_subgroup() {
    let tube = |colour: &str| {
        part(
            "EXA.500",
            r#"P_ARTICLE_PRODUCTSUBGROUP="82""#,
            "",
            &format!(r#"<functiontemplate connectionDesignation="{colour}" functiondefinition="4.1.15"/>"#),
        )
    };
    let read = read(&tube("BU"), &[]);
    let t = &read.drafts[0].body;
    assert_eq!(t["kind"], "tube");
    assert_eq!(t["sections"]["fluid"]["tube"]["colour"], json!(["BU"]));
    assert!(t.get("cp_pattern").is_none() && t.get("function_template").is_none());
    assert!(!codes(&read).contains(&Code::imp(202)));
    let read = self::read(&tube("GNYE"), &[]);
    assert_eq!(
        read.drafts[0].body["sections"]["fluid"]["tube"]["colour"],
        json!(["GN", "YE"])
    );
    // A code in small letters is that code, as a person may type it.
    let read = self::read(&tube("bu"), &[]);
    assert_eq!(
        read.drafts[0].body["sections"]["fluid"]["tube"]["colour"],
        json!(["BU"])
    );
    // A word that is no code of the program is said; a connection's number is no colour.
    for (word, notes) in [("BL", vec!["eplan-tube-colour"]), ("7", vec![])] {
        let read = self::read(&tube(word), &[]);
        assert!(read.drafts[0].body.get("sections").is_none(), "{word}");
        assert_eq!(said(&read, 2), notes, "{word}");
    }
    let fitting = part(
        "EXA.600",
        r#"P_ARTICLE_PRODUCTSUBGROUP="126" P_ARTICLE_GROUPSYMBOLMACRO="$(MD_MACROS)\F.ems""#,
        "",
        "",
    );
    let macro_text = pxf("1.23", &[("8", func("5900.1.2", Some("1;2")))]);
    let read = self::read(&fitting, &[("F.ems", &macro_text)]);
    let f = &read.drafts[0].body;
    assert_eq!(f["kind"], "accessory");
    assert_eq!(f["sections"], json!({"fluid": {"fitting": {}}}));
    assert!(f.get("cp_pattern").is_none());
}

/// Rule 3: a macro that is not in the archive, of another PXF version, no XML, without a function, or above the member
/// limit gives no piece, and the file still comes in; a part with templates never reads its macro.
#[test]
fn a_macro_that_cannot_be_read_leaves_the_part_without_pieces() {
    let xml = part("EXA.700", MACRO_ATTR, "", "");
    let good = pxf("1.23", &[("8", func("5500.2.1", Some("1;2")))]);
    let old = pxf("1.22", &[("8", func("5500.2.1", Some("1;2")))]);
    let empty = pxf(
        "1.23",
        &[("8", func("5500.98.1", None).replace("A1381=\"5500\"", ""))],
    );
    let large = format!("{good}<!--{}-->", " ".repeat(ew_import_eplan_max_file() + 1));
    for (macros, kind) in [
        (vec![], "eplan-macro-absent"),
        (vec![("Acme/CY-32.ems", old.as_str())], "eplan-macro-unreadable"),
        (vec![("Acme/CY-32.ems", "not xml")], "eplan-macro-unreadable"),
        (vec![("Acme/CY-32.ems", empty.as_str())], "eplan-macro-unreadable"),
        (vec![("Acme/CY-32.ems", large.as_str())], "eplan-macro-unreadable"),
    ] {
        let read = read(&xml, &macros);
        assert_eq!(read.drafts.len(), 1);
        assert!(read.drafts[0].body.get("function_template").is_none());
        assert_eq!(said(&read, 209), [kind]);
        // A macro said by its part is no other member left unread.
        assert!(said(&read, 4).is_empty(), "{:?}", read.entries);
    }
    let with = part(
        "EXA.800",
        MACRO_ATTR,
        "",
        r#"<functiontemplate connectionDesignation="1&#10;2" functiondefinition="5500.1.1"/>"#,
    );
    let read = read(&with, &[("Acme/CY-32.ems", &good)]);
    assert_eq!(pieces(&read.drafts[0])[0].0, "ew.fn.cylinder-single-acting");
}

fn ew_import_eplan_max_file() -> usize {
    usize::try_from(ew_import_eplan::MAX_FILE).unwrap()
}
