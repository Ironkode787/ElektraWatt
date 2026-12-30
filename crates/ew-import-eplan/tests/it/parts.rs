// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The EDZ and parts XML reader (`read_parts`, doc 14 §5.2, §5.3): what a part is made of, the findings, the limits.
//! The files are synthetic (CC0): a part of the shape of doc 14, never a vendor's data.

use ew_import_eplan::{FndefMap, read_parts};
use ew_interop_api::{Code, ImportError, ImportInput, Limits, PartDraft};

use crate::reader::{Entry, seven, zip_of};

/// A power supply of the shape of the golden part 2904602: three input pins and four output pins in one function.
const PSU: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<part P_ARTICLE_PARTNR="2904602" P_ARTICLE_MANUFACTURER="Phoenix Contact" P_ARTICLE_ORDERNR="2904602"
      P_ARTICLE_TYPENR="QUINT4-PS/1AC/24DC/10/PT"
      P_ARTICLE_DESCR1="de_DE@Stromversorgung;en_US@Power supply;"
      P_ARTICLE_DESCR2="de_DE@1-phasig;en_US@single phase;" P_ARTICLE_PICTUREFILE="2904602.png"
      P_ARTICLE_WIDTH="70" P_ARTICLE_HEIGHT="130" P_ARTICLE_DEPTH="125.5">
  <variant P_ARTICLE_VARIANT="1">
    <functiontemplate connectionDesignation="L&#10;N&#10;PE&#10;+&#10;+&#10;−&#10;−"
                      connectiondescription="Phase&#10;Neutral&#10;Earth&#10;Output&#10;Output&#10;Return&#10;Return"
                      functiondefcategory="2" functiondefgroup="1" functiondefid="1"/>
    <drillingPosition x="1" y="2" diameter="4"/>
  </variant>
  <freeproperty name="colour" value="grey"/>
  <accessorylist><accessory P_ARTICLE_PARTNR="2904603" P_ARTICLE_MANUFACTURER="Phoenix Contact" quantity="2"/></accessorylist>
</part>"#;

fn input(name: &str, bytes: &[u8]) -> ImportInput {
    ImportInput::new(name, bytes.to_vec()).unwrap()
}

fn read(name: &str, bytes: &[u8]) -> Result<ew_import_eplan::PartsRead, ImportError> {
    read_parts(&input(name, bytes), &FndefMap::shipped(), &Limits::default())
}

fn designations(d: &PartDraft) -> Vec<String> {
    d.body["cp_pattern"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["designation"].as_str().unwrap().to_owned())
        .collect()
}

fn codes(r: &ew_import_eplan::PartsRead) -> Vec<Code> {
    r.entries.iter().map(|e| e.code).collect()
}

/// FR-IMP-025: an EDZ of the 2904602 shape yields the pins L, N, PE, +, +, −, − and German and English descriptions;
/// the ZIP container reads the same, and says it is a ZIP (EW-IMP-203).
#[test]
fn an_edz_in_7z_and_in_zip_gives_the_part_with_its_pins_and_descriptions() {
    let seven = read(
        "2904602.edz",
        &seven(&[("2904602.part.xml", PSU.as_bytes())], false),
    )
    .unwrap();
    let zip = read(
        "2904602.edz",
        &zip_of(&[Entry::stored("data/2904602.part.xml", PSU.as_bytes())], None),
    )
    .unwrap();
    assert_eq!((seven.format, zip.format), ("edz-7z", "edz-zip"));
    for read in [&seven, &zip] {
        let [part] = read.drafts.as_slice() else {
            panic!("one part")
        };
        assert_eq!(part.part_number, "2904602");
        assert_eq!(part.manufacturer, "Phoenix Contact");
        assert_eq!(designations(part), ["L", "N", "PE", "+", "+", "−", "−"]);
        assert_eq!(
            part.body["description"],
            serde_json::json!({"de-DE": "Stromversorgung, 1-phasig", "en-US": "Power supply, single phase"})
        );
        // Two pins of one designation stay two CPs.
        let idx: Vec<u64> = part.body["cp_pattern"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["idx"].as_u64().unwrap())
            .collect();
        assert_eq!(idx, [0, 1, 2, 3, 4, 5, 6]);
        assert_eq!(part.body["function_template"][0]["main"], true);
        assert_eq!(
            part.body["function_template"][0]["fndef"]["key"],
            "ew.fn.psu-ac-dc"
        );
    }
    assert!(!codes(&seven).contains(&Code::imp(203)));
    assert!(codes(&zip).contains(&Code::imp(203)));
}

/// FR-IMP-026: the part says where it came from: the file, its SHA-256, the vendor terms.
#[test]
fn a_part_carries_its_provenance_and_the_foreign_terms() {
    let read = read(
        "psu.edz",
        &zip_of(&[Entry::stored("a.part.xml", PSU.as_bytes())], None),
    )
    .unwrap();
    let part = &read.drafts[0];
    assert!(part.sources.iter().any(|s| s.contains("psu.edz")));
    assert!(
        part.sources
            .iter()
            .any(|s| s.starts_with("sha256:") && s.len() == 7 + 64)
    );
    assert_eq!(part.meta["foreign_terms"], true);
    assert_eq!(part.meta["licence"], "LicenseRef-vendor-terms");
}

/// What the part model has no member for is said, not lost silently: the picture, the drilling positions, the other
/// variants; the accessories and free properties are kept.
#[test]
fn extras_are_kept_or_reported() {
    let read = read("psu.xml", PSU.as_bytes()).unwrap();
    let part = &read.drafts[0];
    assert_eq!(read.format, "part-xml");
    assert_eq!(part.body["eplan.accessories"][0]["part_number"], "2904603");
    assert_eq!(part.body["free_props"][0]["key"], "colour");
    let said: Vec<&str> = read.entries.iter().map(|e| e.say.kind).collect();
    assert!(said.contains(&"eplan-part-drilling"), "{said:?}");
    assert!(said.contains(&"eplan-part-picture"), "{said:?}");
}

/// EW-IMP-202: a template whose function definition the table does not map gives generic pins; the user's own row maps it.
#[test]
fn an_unmapped_function_definition_gives_generic_pins_until_the_user_maps_it() {
    let xml = PSU.replace("functiondefcategory=\"2\"", "functiondefcategory=\"99\"");
    let generic = read("a.xml", xml.as_bytes()).unwrap();
    assert!(codes(&generic).contains(&Code::imp(202)));
    assert_eq!(
        generic.drafts[0].body["function_template"][0]["fndef"]["key"],
        "ew.fn.blackbox"
    );
    let mine = FndefMap::shipped()
        .with_user(
            "[[map]]\ncategory = \"99\"\ngroup = \"1\"\nid = \"1\"\nfndef = \"ew.fn.psu-ac-dc\"\n",
            |_| true,
        )
        .unwrap();
    let mapped = read_parts(&input("a.xml", xml.as_bytes()), &mine, &Limits::default()).unwrap();
    assert!(!codes(&mapped).contains(&Code::imp(202)));
    assert_eq!(
        mapped.drafts[0].body["function_template"][0]["fndef"]["key"],
        "ew.fn.psu-ac-dc"
    );
    assert!(
        FndefMap::shipped()
            .with_user("[[map]]\ncategory = \"1\"", |_| true)
            .is_err()
    );
}

/// EW-IMP-202 (doc 14 §5.2.1 rule 5.1): the channels of a PLC part (EPLAN's category 300) are not read: one line says
/// that it is a box without them, once for the part instead of once a definition; a row of the user's own still wins.
#[test]
fn a_plc_part_says_once_that_it_comes_without_channels() {
    let mine = FndefMap::shipped()
        .with_user(
            "[[map]]\ncategory = \"300\"\ngroup = \"1\"\nid = \"1\"\nfndef = \"ew.fn.coil\"\n",
            |_| true,
        )
        .unwrap();
    let rows: &[(&FndefMap, &[&str], &[&str])] = &[
        (
            &FndefMap::shipped(),
            &["300.1.1", "300.1.3", "300.2.4", "300.4.2"],
            &["eplan-plc-part-box"],
        ),
        (
            &FndefMap::shipped(),
            &["300.1.1", "99.1.1"],
            &["eplan-fndef-not-mapped", "eplan-plc-part-box"],
        ),
        (&mine, &["300.1.1"], &[]),
    ];
    for (map, definitions, lines) in rows {
        let templates: String = (definitions.iter().enumerate())
            .map(|(i, d)| {
                format!(r#"<functiontemplate connectionDesignation="{i}" functiondefinition="{d}"/>"#)
            })
            .collect();
        let xml = format!(
            r#"<part P_ARTICLE_PARTNR="ACM-PLC-16" P_ARTICLE_MANUFACTURER="Acme">{templates}</part>"#
        );
        let read = read_parts(&input("a.xml", xml.as_bytes()), map, &Limits::default()).unwrap();
        let said: Vec<&str> = (read.entries.iter())
            .filter(|e| e.code == Code::imp(202))
            .map(|e| e.say.kind)
            .collect();
        assert_eq!(&said, lines, "{definitions:?}");
        let pins = read.drafts[0].body["cp_pattern"].as_array().unwrap();
        assert_eq!(pins.len(), definitions.len(), "{definitions:?}");
    }
}

/// Each refusal of the user's rows is a kind of its own at its line and column, walked over every kind.
#[test]
fn the_users_rows_are_refused_by_kind_at_their_place() {
    use ew_import_eplan::{FndefMapError, FndefMapWhy};
    let refused = |toml: &str| {
        FndefMap::shipped()
            .with_user(toml, |k| k != "ew.fn.nothing")
            .unwrap_err()
    };
    let row =
        |fndef: &str| format!("[[map]]\ncategory = \"1\"\ngroup = \"1\"\nid = \"1\"\nfndef = \"{fndef}\"\n");
    let kinds = [
        ("# mine\nnot a table [".to_owned(), FndefMapWhy::NotToml, 2),
        (
            "[[map]]\ncategory = 1\ngroup = \"1\"\nid = \"1\"\nfndef = \"x\"\n".to_owned(),
            FndefMapWhy::NotRows,
            2,
        ),
        (
            format!("{}\n{}", row("ew.fn.coil"), row(" ")),
            FndefMapWhy::RowIncomplete,
            7,
        ),
        (
            row("ew.fn.nothing"),
            FndefMapWhy::UnknownFndef("ew.fn.nothing".into()),
            1,
        ),
    ];
    for (toml, why, line) in kinds {
        let FndefMapError {
            line: at, why: got, ..
        } = refused(&toml);
        assert_eq!((got, at), (why, line), "{toml}");
    }
}

/// Rule 2 of doc 14 §5.2.3: a file's function is a piece; it joins the piece of its definition only while that has a
/// point free for each of its pins, as a file that names one point per function needs.
#[test]
fn each_function_of_a_file_is_a_piece_and_joins_only_free_points() {
    fn points(key: &str) -> Vec<ew_import_eplan::PointOf> {
        let of: &[&str] = match key {
            "ew.fn.coil" => &["A1", "A2"],
            "ew.fn.contact-no" => &["13", "14"],
            _ => &[],
        };
        of.iter().map(|s| ((*s).to_owned(), None)).collect()
    }
    let map = FndefMap::shipped().points_by(points);
    let pieces = |templates: &[(&str, &str)]| -> Vec<(String, Vec<String>)> {
        let t: String = (templates.iter())
            .map(|(pins, def)| {
                format!(r#"<functiontemplate connectionDesignation="{pins}" functiondefinition="{def}"/>"#)
            })
            .collect();
        let xml = format!(r#"<part P_ARTICLE_PARTNR="R1" P_ARTICLE_MANUFACTURER="Acme">{t}</part>"#);
        let edz = zip_of(&[Entry::stored("a.part.xml", xml.as_bytes())], None);
        let read = read_parts(&input("a.edz", &edz), &map, &Limits::default()).unwrap();
        let body = &read.drafts[0].body;
        let names = designations(&read.drafts[0]);
        (body["function_template"].as_array().unwrap().iter())
            .map(|f| {
                let pins = f["cps"].as_array().into_iter().flatten();
                let named = pins.map(|i| {
                    let at = (body["cp_pattern"].as_array().unwrap().iter()).position(|c| c["idx"] == *i);
                    names[at.unwrap()].clone()
                });
                (f["fndef"]["key"].as_str().unwrap().to_owned(), named.collect())
            })
            .collect()
    };
    let piece = |key: &str, pins: &[&str]| {
        (
            key.to_owned(),
            pins.iter().map(|p| (*p).to_owned()).collect::<Vec<_>>(),
        )
    };
    assert_eq!(
        pieces(&[
            ("A1&#10;A2", "4.1.1"),
            ("13&#10;14", "4.2.1"),
            ("23&#10;24", "4.2.1")
        ]),
        [
            piece("ew.fn.coil", &["A1", "A2"]),
            piece("ew.fn.contact-no", &["13", "14"]),
            piece("ew.fn.contact-no", &["23", "24"]),
        ]
    );
    assert_eq!(
        pieces(&[("13", "4.2.1"), ("14", "4.2.1"), ("23", "4.2.1"), ("24", "4.2.1")]),
        [
            piece("ew.fn.contact-no", &["13", "14"]),
            piece("ew.fn.contact-no", &["23", "24"]),
        ]
    );
}

/// Doc 14 §5.2.1 rule 9: a box of a part whose pins stand on two or more terminal blocks names each pin by its block,
/// `X10:1`, and keeps each at the index its number alone gave it, so that an update leaves every wire on its terminal;
/// made-up parts.
#[test]
fn a_box_of_several_terminal_blocks_names_each_pin_by_its_block() {
    // A function: its definition, its pins and their `terminalNr`, one per pin.
    type Function = (&'static str, &'static str, &'static str);
    /// A definition no row maps (a box), a device connection, a coil of the table.
    const BOX: &str = "99.1.1";
    const DEVICE: &str = "1302.1.1";
    const COIL: &str = "4.1.1";
    // The functions, and the pins' names in the order of their indices.
    let rows: &[(&[Function], &[&str])] = &[
        // Numbers repeat over two blocks: the index is the number's, the block only in the name.
        (
            &[(BOX, "1,2", "X10,X10"), (BOX, "1,2", "X11,X11")],
            &["X10:1", "X11:1", "X10:2", "X11:2"],
        ),
        // Two blocks without a repeat: one form for every such part.
        (
            &[(BOX, "1,2", "X10,X10"), (BOX, "3,4", "X11,X11")],
            &["X10:1", "X10:2", "X11:3", "X11:4"],
        ),
        // One block, and none: the number alone.
        (&[(BOX, "1,2", "X10,X10")], &["1", "2"]),
        (&[(BOX, "1,2", "")], &["1", "2"]),
        // A leading minus goes, the rest stays; a lettered pin takes its block as a numbered one does.
        (
            &[(BOX, "1,P1/PN", "-X1/P1,-X1"), (BOX, "2", "X10")],
            &["X1/P1:1", "X10:2", "X1:P1/PN"],
        ),
        // Digits alone are a terminal's number, and the pin's own name says nothing: no block.
        (&[(BOX, "1,2,PE", "7,8,PE")], &["1", "2", "PE"]),
        // A pin without a block among pins of two stays as it is.
        (&[(BOX, "1,2,3", "X10,X11,")], &["X10:1", "X11:2", "3"]),
        // Device connections beside a box: each name once a block; those of a second block go last.
        (
            &[
                (BOX, "1,2", "X10,X10"),
                (DEVICE, "1", "X11"),
                (DEVICE, "2", "X11"),
                (DEVICE, "1", "X10"),
            ],
            &["X10:1", "X10:2", "X11:1", "X11:2"],
        ),
        // One block: a device connection of a number the box has is that pin.
        (&[(BOX, "1,2", "X10,X10"), (DEVICE, "1", "X10")], &["1", "2"]),
        // Device connections alone.
        (
            &[(DEVICE, "1", "X10"), (DEVICE, "1", "X11"), (DEVICE, "2", "X10")],
            &["X10:1", "X11:1", "X10:2"],
        ),
        // A function of the table is left alone: its pins find their points by name.
        (&[(COIL, "A1,A2", "X10,X11")], &["A1", "A2"]),
    ];
    for (functions, names) in rows {
        let templates: String = (functions.iter())
            .map(|(definition, pins, blocks)| {
                format!(
                    r#"<functiontemplate connectionDesignation="{}" terminalNr="{}" functiondefinition="{definition}"/>"#,
                    pins.replace(',', "&#10;"),
                    blocks.replace(',', "&#10;"),
                )
            })
            .collect();
        let xml = format!(
            r#"<part P_ARTICLE_PARTNR="ACM-PLC-16" P_ARTICLE_MANUFACTURER="Acme">{templates}</part>"#
        );
        let body = &read("a.xml", xml.as_bytes()).unwrap().drafts[0].body;
        let pins: Vec<(u64, &str)> = (body["cp_pattern"].as_array().unwrap().iter())
            .map(|c| (c["idx"].as_u64().unwrap(), c["designation"].as_str().unwrap()))
            .collect();
        let expected: Vec<(u64, &str)> = (0..).zip(names.iter().copied()).collect();
        assert_eq!(pins, expected, "{functions:?}");
        // The one piece has every pin.
        let mut of_piece: Vec<u64> = (body["function_template"][0]["cps"].as_array().unwrap().iter())
            .map(|i| i.as_u64().unwrap())
            .collect();
        of_piece.sort_unstable();
        assert_eq!(
            of_piece,
            (0..names.len() as u64).collect::<Vec<_>>(),
            "{functions:?}"
        );
    }
}

/// The pins of a terminal are sorted naturally within their function definition ("10" after "3"); a lettered
/// group keeps the template's order.
#[test]
fn numbered_pins_sort_naturally_and_lettered_pins_keep_their_order() {
    let xml = r#"<part P_ARTICLE_PARTNR="T10" P_ARTICLE_MANUFACTURER="Acme">
        <functiontemplate connectionDesignation="1&#10;2&#10;10&#10;3" functiondefinition="1.1.1"/></part>"#;
    let read = read("t.xml", xml.as_bytes()).unwrap();
    let part = &read.drafts[0];
    assert_eq!(designations(part), ["1", "2", "3", "10"]);
    assert_eq!(part.body["kind"], "terminal");
}

/// `;;` inside a text is a `;`; a field without a language, or with EPLAN's tag for none, is neutral; a language that is
/// none is reported.
#[test]
fn multilingual_fields_are_split_at_single_semicolons() {
    let xml = r#"<part P_ARTICLE_PARTNR="D1" P_ARTICLE_MANUFACTURER="Acme"
        P_ARTICLE_DESCR1="de_DE@Relais 5;;6 V;en_US@Relay 5;;6 V;xx_@@;"><functiontemplate connectionDesignation="1"/></part>"#;
    let part = &read("d.xml", xml.as_bytes()).unwrap().drafts[0];
    assert_eq!(
        part.body["description"],
        serde_json::json!({"de-DE": "Relais 5;6 V", "en-US": "Relay 5;6 V"})
    );
    for field in ["Relay", "??_??@Relay;"] {
        let plain = format!(
            r#"<part P_ARTICLE_PARTNR="D2" P_ARTICLE_MANUFACTURER="Acme" P_ARTICLE_DESCR1="{field}"/>"#
        );
        assert_eq!(
            read("d.xml", plain.as_bytes()).unwrap().drafts[0].body["description"],
            "Relay"
        );
    }
    // A plain description may hold an `@`; it is no language and no finding.
    let at =
        r#"<part P_ARTICLE_PARTNR="D3" P_ARTICLE_MANUFACTURER="Acme" P_ARTICLE_DESCR1="Relay 24 V@50 Hz"/>"#;
    let read_at = read("d.xml", at.as_bytes()).unwrap();
    assert_eq!(read_at.drafts[0].body["description"], "Relay 24 V@50 Hz");
    assert!(read_at.entries.is_empty(), "{:?}", read_at.entries);
    // A plain first line goes with each language of the second.
    let mixed = r#"<part P_ARTICLE_PARTNR="D4" P_ARTICLE_MANUFACTURER="Acme" P_ARTICLE_DESCR1="Relay"
        P_ARTICLE_DESCR2="de_DE@1-polig;en_US@single pole;"/>"#;
    assert_eq!(
        read("d.xml", mixed.as_bytes()).unwrap().drafts[0].body["description"],
        serde_json::json!({"de-DE": "Relay, 1-polig", "en-US": "Relay, single pole"})
    );
}

/// A part inside a part has no meaning in a part file: the file is refused in words, no part is lost quietly.
#[test]
fn a_part_inside_a_part_refuses_the_file() {
    let nested = br#"<partsmanagement><part P_ARTICLE_PARTNR="A" P_ARTICLE_MANUFACTURER="Acme">
        <part P_ARTICLE_PARTNR="B" P_ARTICLE_MANUFACTURER="Acme"/></part></partsmanagement>"#;
    let e = read("n.xml", nested).unwrap_err();
    assert_eq!(e.say().kind, "refused-eplan-nested-part", "{}", e.say());
}

/// A free property's name the file writes with its accent as a character of its own is the composed name (NFC): given
/// both ways it is one property, its last value kept and said so, under the composed name.
#[test]
fn a_free_property_named_decomposed_is_the_composed_one() {
    let xml = "<part P_ARTICLE_PARTNR=\"F1\" P_ARTICLE_MANUFACTURER=\"Acme\"><freeproperty name=\"Ku\u{308}hlung\" \
               value=\"air\"/>\n<freeproperty name=\"K\u{fc}hlung\" value=\"water\"/></part>";
    let read = read("f.xml", xml.as_bytes()).unwrap();
    let props = read.drafts[0].body["free_props"]
        .as_array()
        .expect("free properties");
    assert_eq!(props.len(), 1, "{props:?}");
    assert_eq!(props[0]["key"], "K\u{fc}hlung");
    assert_eq!(props[0]["value"], "water");
    assert!(
        read.entries
            .iter()
            .any(|e| e.say.kind == "eplan-part-free-property-twice")
    );
}

/// A part that gives sizes of 0 where it has none, and no function template, as a maker's valve file does: a size of
/// 0 is no size, so the part asks for its size as one without any does. A size with more decimals than a nanometre
/// has, as a file writes a converted one, is rounded to the nanometre.
#[test]
fn a_size_is_rounded_to_the_nanometre_and_a_size_of_0_is_none() {
    let rows = [
        (
            r#"P_ARTICLE_WIDTH="0" P_ARTICLE_HEIGHT="0,0" P_ARTICLE_DEPTH="12""#,
            serde_json::json!({"depth": 12_000_000}),
        ),
        (
            r#"P_ARTICLE_WIDTH="45,00000049999999" P_ARTICLE_HEIGHT="61.100250962442" P_ARTICLE_DEPTH="0.0000005""#,
            serde_json::json!({"width": 45_000_000, "height": 61_100_251, "depth": 1}),
        ),
        (
            r#"P_ARTICLE_WIDTH="170141183460469231731687303715884.9" P_ARTICLE_DEPTH="12""#,
            serde_json::json!({"depth": 12_000_000}),
        ),
    ];
    for (sizes, mech) in rows {
        let xml = format!(
            r#"<partsmanagement><part P_ARTICLE_PARTNR="V9" P_ARTICLE_MANUFACTURER="Acme" {sizes}/></partsmanagement>"#
        );
        let read = read("parts.xml", xml.as_bytes()).unwrap();
        assert_eq!(read.drafts[0].body["mech"], mech, "{sizes}");
    }
}

/// FR-IMP-028: a parts XML of 50 parts with variants, accessories and free properties; its `length-unit` scales the
/// sizes to nanometres (EW-IMP-205 when it is not mm) and an unknown unit refuses the file.
#[test]
fn a_parts_xml_of_fifty_parts_is_read_with_its_variants_and_its_unit() {
    let mut xml = String::from("<?xml version=\"1.0\"?>\n<partsmanagement length-unit=\"cm\">\n");
    for n in 0..50 {
        xml.push_str(&format!(
            "<part P_ARTICLE_PARTNR=\"P{n:03}\" P_ARTICLE_MANUFACTURER=\"Acme\" P_ARTICLE_WIDTH=\"7,5\">\n\
             <variant P_ARTICLE_VARIANT=\"A\"><functiontemplate connectionDesignation=\"1&#10;2\"/></variant>\n\
             <variant P_ARTICLE_VARIANT=\"B\"><functiontemplate connectionDesignation=\"1&#10;2&#10;3\"/></variant>\n\
             <freeproperty name=\"series\" value=\"S{n}\"/>\n\
             <accessorylist><accessory P_ARTICLE_PARTNR=\"A{n}\" P_ARTICLE_MANUFACTURER=\"Acme\" quantity=\"1\"/></accessorylist>\n\
             </part>\n"
        ));
    }
    xml.push_str("</partsmanagement>");
    let read = read("parts.xml", xml.as_bytes()).unwrap();
    assert_eq!(read.format, "parts-xml");
    assert_eq!(read.drafts.len(), 50);
    let first = &read.drafts[0];
    assert_eq!(first.body["mech"]["width"], 75_000_000);
    assert_eq!(
        first.body["eplan.variants"][0]["pins"],
        serde_json::json!(["1", "2", "3"])
    );
    assert_eq!(first.body["eplan.accessories"].as_array().unwrap().len(), 1);
    assert!(codes(&read).contains(&Code::imp(205)));
    let odd = xml.replace("length-unit=\"cm\"", "length-unit=\"furlong\"");
    assert!(matches!(
        read_parts(
            &input("p.xml", odd.as_bytes()),
            &FndefMap::shipped(),
            &Limits::default()
        ),
        Err(ImportError::Unsupported { .. })
    ));
}

/// EW-IMP-204: a 3D model beyond the member limit that nobody reads does not refuse the EDZ; it is said ignored.
#[test]
fn a_large_model_in_an_edz_is_counted_not_read() {
    let model = vec![7u8; 5 * 1024 * 1024];
    let edz = zip_of(
        &[
            Entry::stored("a.part.xml", PSU.as_bytes()),
            Entry::stored("a.e3d", &model),
            Entry::stored("a.png", b"png"),
        ],
        None,
    );
    let read = read("a.edz", &edz).unwrap();
    assert_eq!(read.drafts.len(), 1);
    assert!(codes(&read).contains(&Code::imp(204)));
}

/// A hostile file is refused in words and never panics: a DOCTYPE, a depth over the limit, too many attributes, an
/// archive without part data, a file of another kind.
#[test]
fn hostile_files_are_refused() {
    let doctype = format!("<!DOCTYPE part [<!ENTITY a \"b\">]>{PSU}");
    assert!(matches!(
        read("a.xml", doctype.as_bytes()),
        Err(ImportError::Malformed { .. })
    ));
    let deep = format!("{}{}", "<a>".repeat(300), "</a>".repeat(300));
    let deep = format!("<partsmanagement>{deep}</partsmanagement>");
    assert!(matches!(
        read("a.xml", deep.as_bytes()),
        Err(ImportError::LimitExceeded { .. })
    ));
    let many: String = (0..100).map(|i| format!(" a{i}=\"x\"")).collect();
    let tight = Limits {
        max_xml_attributes_per_element: 50,
        ..Limits::default()
    };
    assert!(matches!(
        read_parts(
            &input("a.xml", format!("<part{many}/>").as_bytes()),
            &FndefMap::shipped(),
            &tight
        ),
        Err(ImportError::LimitExceeded { .. })
    ));
    let none = zip_of(&[Entry::stored("readme.txt", b"hello")], None);
    assert!(matches!(read("a.edz", &none), Err(ImportError::Malformed { .. })));
    let nested = zip_of(&[Entry::stored("../a.part.xml", PSU.as_bytes())], None);
    let kind = |name: &str, bytes: &[u8]| read(name, bytes).unwrap_err().say().kind;
    assert_eq!(
        [
            kind("a.xml", b"<project version=\"0.100\"/>"),
            kind("a.edz", b"PK\x03\x04 not a zip"),
            kind("a.edz", &nested),
        ],
        [
            "refused-eplan-file-no-part",
            "refused-eplan-archive-damaged",
            "refused-eplan-archive-entry-name"
        ]
    );
}

/// A part with thousands of pins is cut to what a part may hold and the cut is said (doc 14 §11: 256 MB), however many
/// such parts the file has.
#[test]
fn a_hostile_pin_list_is_cut_and_said() {
    let pins = (0..10_000)
        .map(|n| n.to_string())
        .collect::<Vec<_>>()
        .join("&#10;");
    let mut xml = String::from("<partsmanagement>");
    for n in 0..100 {
        xml.push_str(&format!(
            "<part P_ARTICLE_PARTNR=\"P{n}\" P_ARTICLE_MANUFACTURER=\"Acme\"><functiontemplate connectionDesignation=\"{pins}\"/></part>"
        ));
    }
    xml.push_str("</partsmanagement>");
    let read = read("p.xml", xml.as_bytes()).unwrap();
    assert_eq!(read.drafts.len(), 100);
    let total: usize = read
        .drafts
        .iter()
        .map(|d| {
            d.body
                .get("cp_pattern")
                .map_or(0, |c| c.as_array().unwrap().len())
        })
        .sum();
    assert!(total <= 262_144, "{total}");
    assert!(read.drafts.iter().all(|d| {
        d.body
            .get("cp_pattern")
            .is_none_or(|c| c.as_array().unwrap().len() <= 4_096)
    }));
    assert!(codes(&read).contains(&Code::LIMIT));
}

/// A part with no part number or no manufacturer still becomes a draft; the placer rejects it in words.
#[test]
fn a_part_without_number_or_manufacturer_is_left_to_the_placer() {
    let read = read(
        "a.xml",
        br#"<partsmanagement><part P_ARTICLE_MANUFACTURER="Acme"/><part P_ARTICLE_PARTNR="X"/></partsmanagement>"#,
    )
    .unwrap();
    assert_eq!(read.drafts.len(), 2);
    assert_eq!(read.drafts[0].part_number, "");
    assert_eq!(read.drafts[1].manufacturer, "");
}

/// The synthetic EDZ the other crates' tests read (`ew-api`, `ew`): one part in a 7-Zip and in a ZIP container,
/// made here from [`PSU`] (`EW_BLESS=1` writes them).
#[test]
fn the_synthetic_edz_fixtures_are_current() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    for (name, bytes) in [
        (
            "synthetic-psu-7z.edz",
            seven(&[("2904602.part.xml", PSU.as_bytes())], false),
        ),
        (
            "synthetic-psu-zip.edz",
            zip_of(&[Entry::stored("2904602.part.xml", PSU.as_bytes())], None),
        ),
    ] {
        let path = dir.join(name);
        if ew_testdir::bless() {
            std::fs::write(&path, &bytes).unwrap();
        }
        // The committed archive holds this part; its bytes are the compressor's business, not the test's.
        let held = std::fs::read(&path).unwrap_or_else(|e| panic!("{name}: {e} (EW_BLESS=1 writes it)"));
        let drafts = |bytes: &[u8]| {
            let drafts = read(name, bytes).unwrap().drafts;
            drafts
                .into_iter()
                .map(|d| (d.part_number, d.manufacturer, d.body))
                .collect::<Vec<_>>()
        };
        assert!(
            drafts(&held) == drafts(&bytes),
            "{name} holds another part than PSU (EW_BLESS=1 writes it)"
        );
    }
}

/// A maker's record beside the parts: EPLAN's short code of the maker and its name.
fn maker_record(code: &str, name: &str) -> String {
    format!(
        r#"<address class="12" P_PART_ADDRESS_SHORTNAME="{code}" P_PART_ADDRESS_LONGNAME="{name}" P_PART_ADDRESS_NAME1="{name} Works Ltd"/>"#
    )
}

/// A draft's maker, its number and what the file wrote of the two.
type Named = (String, String, Option<(String, String)>);

/// A part has its maker's name where the file has the record of the short code its parts name, and its number without
/// that code; what the file wrote is kept beside, for a part held under it. Without the record the code is the maker,
/// and a number whose order number begins alike stays whole.
#[test]
fn a_part_has_its_maker_s_name_and_its_number_without_the_code() {
    let part = |number: &str, order: &str| {
        format!(
            r#"<part P_ARTICLE_PARTNR="{number}" P_ARTICLE_MANUFACTURER="ACM" P_ARTICLE_ORDERNR="{order}"/>"#
        )
    };
    let said = |r: &ew_import_eplan::PartsRead| -> Vec<Named> {
        let of = |d: &PartDraft| (d.manufacturer.clone(), d.part_number.clone(), d.known_as.clone());
        r.drafts.iter().map(of).collect()
    };
    let row = |maker: &str, number: &str, known: Option<(&str, &str)>| {
        let known = known.map(|(m, n)| (m.to_owned(), n.to_owned()));
        (maker.to_owned(), number.to_owned(), known)
    };
    let record = format!(
        "<partsmanagement>{}</partsmanagement>",
        maker_record("acm", "Acme")
    );
    let member = part("ACM.10.01", "10.01");
    let files = [
        ("items/ACM.10.01.part.xml", member.as_bytes()),
        ("items/ACM.manufacturer.xml", record.as_bytes()),
    ];
    let named = read("a.edz", &seven(&files, false)).unwrap();
    assert_eq!(said(&named), [row("Acme", "10.01", Some(("ACM", "ACM.10.01")))]);
    assert!(
        !codes(&named).contains(&Code::DROPPED_BY_DESIGN),
        "the maker's record is read"
    );
    // A record that does not read costs the name, not the part.
    let files = [files[0], ("items/ACM.manufacturer.xml", b"<address".as_slice())];
    let code_only = read("a.edz", &seven(&files, false)).unwrap();
    assert_eq!(
        said(&code_only),
        [row("ACM", "10.01", Some(("ACM", "ACM.10.01")))]
    );
    assert!(codes(&code_only).contains(&Code::DROPPED_BY_DESIGN));
    // A parts XML names its makers after its parts; the code before a number may be another than the maker's.
    let list = [
        part("ACM.77", ""),
        part("AC.P-1.5", "P-1.5"),
        part("ACM.88", "ACM.88"),
        part("3.5-X", "4711"),
    ]
    .concat();
    let xml = format!(
        "<partsmanagement>{list}{}</partsmanagement>",
        maker_record("ACM", "Acme")
    );
    assert_eq!(
        said(&read("a.xml", xml.as_bytes()).unwrap()),
        [
            row("Acme", "77", Some(("ACM", "ACM.77"))),
            row("Acme", "P-1.5", Some(("ACM", "AC.P-1.5"))),
            row("Acme", "ACM.88", Some(("ACM", "ACM.88"))),
            row("Acme", "3.5-X", Some(("ACM", "3.5-X"))),
        ]
    );
}
