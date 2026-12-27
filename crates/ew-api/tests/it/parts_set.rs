// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The set an import brings into Parts (doc 07 §5.9): a maker's table of his own parts mapped to the declared fields,
//! read against My parts (picture v9), then saved.

use crate::common;

use ew_api::catalog::{ColumnMap, ImportInput, RowRefusal};
use ew_api::parts_set::{SetRefusal, SetStatus};
use ew_api::{Session, SessionOptions};

/// A new project whose person has a user folder under `root`.
fn project(root: &std::path::Path) -> Session {
    Session::new_project(
        ew_api::ProjectTemplate::Builtin,
        ew_api::NewProjectKind::Schematic,
        SessionOptions {
            libraries: Some(common::tiers(root)),
            ..SessionOptions::default()
        },
    )
    .expect("a new project")
}

/// A maker's table as picture v9 has it: fourteen rows of his own parts, one of them without a part number and one
/// that My parts holds as it is.
const TABLE: &str = "Maker;Article;Kind;Text EN;Text NL;W;H;D;Mount;In;Cores;Price
Example;ENC-8-10-3;enclosure;Wall enclosure 800 x 1000 x 300 mm;Wandkast 800 x 1000 x 300 mm;800;1000;300;;;;412.00
Example;MP-8-10;mounting plate;Mounting plate 760 x 960 mm;Montageplaat 760 x 960 mm;760;960;;;;;88.00
Example;ENC-12-10-3-2D;enclosure;Wall enclosure 1200 x 1000 x 300 mm, two doors;Wandkast 1200 x 1000 x 300 mm, twee deuren;1200;1000;300;;;;690.00
Example;CON-18-24;device;Contactor 18 A, coil 24 V DC;;;;;;;;31.00
Example;CON-09-24;device;Contactor 9 A, coil 24 V DC;Magneetschakelaar 9 A, spoel 24 V DC;45;85;80;ts35x7_5;9 A;;24.00
Example;FT-4;terminal;Feed-through terminal 4 mm2, screw;Doorgangsklem 4 mm2, schroef;6.2;60;45;ts35x7_5;;;1.10
Example;DL-2.5;terminal;Two-level terminal 2.5 mm2, push-in;Etageklem 2,5 mm2, push-in;5.2;65;50;ts35x7_5;;;2.40
Example;EP-DL;accessory;End plate for DL 2.5;Eindplaat voor DL 2,5;;;;;;;0.30
Example;;rail;Rail 35 x 15 mm, 2 m;Rail 35 x 15 mm, 2 m;;;;;;;9.00
Example;WD-60x80;duct;Wiring duct 60 x 80 mm;Bedradingsgoot 60 x 80 mm;60;80;;;;;7.00
Example;CY-7x1.5;cable;Control cable, 7 cores 1.5 mm2, numbered;Stuurkabel, 7 aders 1,5 mm2, genummerd;;;;;;7;3.20
Example;H07-1.5-BU;wire;Wire 1.5 mm2, blue;Draad 1,5 mm2, blauw;;;;;;;0.40
Example;FER-1.5-BK;ferrule;Ferrule 1.5 mm2, insulated, black;Adereindhuls 1,5 mm2, geisoleerd, zwart;;;;;;;0.02
Example;CG-M25;gland;Cable gland M25;Kabelwartel M25;;;;;;;1.80
";

/// A parts list whose row of column names was sorted down among the parts: the rows above it are not read, and the set
/// says how many.
#[test]
fn a_table_says_how_many_rows_above_its_column_names_it_did_not_read() {
    let tmp = ew_testdir::Tmp::new("parts-set-above");
    let s = project(&tmp.0);
    let mut rows: Vec<&str> = TABLE.lines().collect();
    rows.swap(0, 3);
    let table = rows.join("\n");
    let input = ImportInput::new("sorted.csv", table.into_bytes()).expect("an input");
    let set = s.table_set(&input, &map()).expect("the set");
    assert_eq!(
        set.above_said("en-GB").as_deref(),
        Some("3 rows above the column names were not read.")
    );
    let whole = ImportInput::new("whole.csv", TABLE.as_bytes().to_vec()).expect("an input");
    assert_eq!(
        s.table_set(&whole, &map()).expect("the set").above_said("en-GB"),
        None
    );
}

/// The map of picture v9: every column but the price to its field, the sizes by the word their kinds share.
fn map() -> ColumnMap {
    ColumnMap::new(
        None,
        [
            ("manufacturer", "Maker"),
            ("part_number", "Article"),
            ("kind", "Kind"),
            ("description.en", "Text EN"),
            ("description.nl", "Text NL"),
            ("width", "W"),
            ("height", "H"),
            ("depth", "D"),
            ("mech.mount_kind", "Mount"),
            ("tech_data.rated_current", "In"),
            ("cable.cores", "Cores"),
        ],
    )
    .expect("the map")
}

/// My parts holds the maker's contactor CON-18-24 as he made it on its sheet.
fn contactor_of_my_parts(s: &mut Session) {
    let mut sheet = s.new_part_draft().expect("a new part");
    for (f, v) in [
        ("manufacturer", "Example"),
        ("part_number", "CON-18-24"),
        ("description", "Contactor 18 A, coil 24 V DC"),
    ] {
        s.set_draft_field(&mut sheet, f, v).expect(f);
    }
    s.new_part_in_my_parts(&sheet).expect("saved into My parts");
}

#[test]
fn a_maker_s_table_brings_new_parts_one_the_same_and_one_refused_with_its_reason() {
    let tmp = ew_testdir::Tmp::new("parts-set-v9");
    let mut s = project(&tmp.0);
    contactor_of_my_parts(&mut s);
    let input = ImportInput::new("example-parts.csv", TABLE.as_bytes().to_vec()).expect("an input");
    let set = s.table_set(&input, &map()).expect("the set");
    let (new, changed, same, refused) = set.counts();
    assert_eq!((new, changed, same, refused), (12, 0, 1, 1), "{:#?}", set.rows);
    // A table made for several kinds has cells that are empty by nature: they are no cells, and nothing is said of them.
    assert!(set.rows.iter().all(|r| r.left_out.is_empty()), "{:#?}", set.rows);
    let row = |number: &str| set.rows.iter().find(|r| r.number == number).expect(number);
    assert_eq!(row("CON-18-24").status, SetStatus::Same);
    let no_number = set
        .rows
        .iter()
        .find(|r| matches!(r.status, SetStatus::Refused(_)))
        .expect("the refused row");
    assert_eq!(no_number.line, 10);
    assert_eq!(
        no_number.status,
        SetStatus::Refused(SetRefusal::Read(RowRefusal::NoPartNumber))
    );
    // The cabinet's row has its outer size; the contactor its size in the cabinet, how it mounts and its current.
    let cabinet = row("ENC-8-10-3").part.clone().expect("a part");
    let enclosure = cabinet.sections.enclosure.expect("the cabinet's section");
    let mm = |n: i64| Some(ew_units::Nm(n * 1_000_000));
    assert_eq!(
        (enclosure.width, enclosure.height, enclosure.depth),
        (mm(800), mm(1000), mm(300))
    );
    assert_eq!(
        row("MP-8-10")
            .part
            .clone()
            .expect("a part")
            .sections
            .mounting_plate
            .expect("a plate")
            .width,
        mm(760)
    );
    let contactor = row("CON-09-24").part.clone().expect("a part");
    let mech = contactor.mech.clone().expect("its size");
    assert_eq!((mech.width, mech.height, mech.depth), (mm(45), mm(85), mm(80)));
    assert!(
        contactor
            .tech_data
            .iter()
            .any(|t| t.key.as_str() == "rated_current")
    );
    assert_eq!(
        serde_json::to_value(&contactor.description).unwrap()["nl"],
        "Magneetschakelaar 9 A, spoel 24 V DC"
    );
    // The cable's row has seven numbered cores, as its Cores form makes them.
    let cable = row("CY-7x1.5").part.clone().expect("a part");
    let cores: Vec<&str> = cable
        .sections
        .cable_cores
        .iter()
        .map(|c| c.core.as_str())
        .collect();
    assert_eq!(cores, ["1", "2", "3", "4", "5", "6", "7"]);
    // Saved: the twelve new parts are in My parts, the one the same is not written again.
    assert_eq!(s.save_set(&set).expect("saved"), (12, 0));
    let again = s.table_set(&input, &map()).expect("the set read again");
    assert_eq!(again.counts(), (0, 0, 13, 1), "{:#?}", again.rows);
}

/// A value a row cannot give its field is refused at the row in the sheet's own words, its column named.
#[test]
fn a_row_whose_length_does_not_read_is_refused_at_its_column() {
    let tmp = ew_testdir::Tmp::new("parts-set-unread");
    let s = project(&tmp.0);
    let table = "Maker;Article;Kind;W\nExample;FT-6;terminal;six\n";
    let input = ImportInput::new("t.csv", table.as_bytes().to_vec()).expect("an input");
    let map = ColumnMap::new(
        None,
        [
            ("manufacturer", "Maker"),
            ("part_number", "Article"),
            ("kind", "Kind"),
            ("width", "W"),
        ],
    )
    .expect("the map");
    let set = s.table_set(&input, &map).expect("the set");
    match &set.rows[0].status {
        SetStatus::Refused(SetRefusal::Field { column, why }) => {
            let ew_api::PartDraftError::Field(message) = why.as_ref() else {
                panic!("{why:?}")
            };
            assert_eq!(column.as_deref(), Some("W"));
            assert_eq!(message.text.key(), "error-part-length");
        }
        other => panic!("{other:?}"),
    }
}

/// A row the sheet refuses carries the sheet's refusal itself, which says why in either language without naming the
/// column again: a technical value without a unit the format knows, a number beyond the format's, a part number with a
/// tab, a supplier's “24 VDC” (review pass 3).
#[test]
fn a_refused_row_says_why_in_either_language_and_names_no_column() {
    let tmp = ew_testdir::Tmp::new("parts-set-words");
    let s = project(&tmp.0);
    let table = "Maker;Article;Kind;In\nExample;Q-2;device;10 Qx\nExample;Q-3;device;99999999999999999999 A\n\
                 Example;\"Q\t4\";device;10 A\nExample;Q-5;device;24 VDC\n";
    let input = ImportInput::new("t.csv", table.as_bytes().to_vec()).expect("an input");
    let map = ColumnMap::new(
        None,
        [
            ("manufacturer", "Maker"),
            ("part_number", "Article"),
            ("kind", "Kind"),
            ("tech_data.in", "In"),
        ],
    )
    .expect("the map");
    let set = s.table_set(&input, &map).expect("the set");
    let words: Vec<(String, String, String)> = set
        .rows
        .iter()
        .map(|r| match &r.status {
            SetStatus::Refused(SetRefusal::Field { column, why }) => {
                let ew_api::PartDraftError::Field(m) = why.as_ref() else {
                    panic!("{why:?}")
                };
                let said = |lang| ew_api::catalogue().text_or_english(&m.text, lang);
                (column.clone().unwrap_or_default(), said("en-GB"), said("nl-NL"))
            }
            other => panic!("{other:?}"),
        })
        .collect();
    // The units the format knows follow, as symbols.
    let (column, en, nl) = &words[0];
    assert_eq!(column, "In");
    assert!(en.starts_with("“10 Qx” has no unit. Units: "), "{en}");
    assert!(nl.starts_with("“10 Qx” heeft geen eenheid. Eenheden: "), "{nl}");
    assert_eq!(
        words[1..],
        [
            (
                "In".to_owned(),
                "“99999999999999999999 A” is out of range".to_owned(),
                "“99999999999999999999 A” ligt buiten het bereik".to_owned(),
            ),
            (
                "Article".to_owned(),
                "identifier contains a control character".to_owned(),
                "de identificatie bevat een stuurteken".to_owned(),
            ),
            (
                "In".to_owned(),
                "“24 VDC”: type only the number and the unit, such as 24 V. DC or AC is set in the definition of the potential."
                    .to_owned(),
                "“24 VDC”: typ alleen het getal en de eenheid, zoals 24 V. DC of AC wordt ingesteld in de definitie van de potentiaal."
                    .to_owned(),
            ),
        ]
    );
}

/// A refusal quotes the cell as it was typed, its unit and letters with it: a mass in grams typed in kilograms, a
/// colour in small letters (review pass 4).
#[test]
fn a_refused_cell_is_quoted_as_typed() {
    let tmp = ew_testdir::Tmp::new("parts-set-typed");
    let s = project(&tmp.0);
    let table = "Maker;Article;Kind;Mass\nExample;Q-2;device;1,5,5 kg\nExample;Q-3;device;1,5,5 g\n";
    let input = ImportInput::new("t.csv", table.as_bytes().to_vec()).expect("an input");
    let map = ColumnMap::new(
        None,
        [
            ("manufacturer", "Maker"),
            ("part_number", "Article"),
            ("kind", "Kind"),
            ("mech.mass", "Mass"),
        ],
    )
    .expect("the map");
    let set = s.table_set(&input, &map).expect("the set");
    let words: Vec<String> = set
        .rows
        .iter()
        .map(|r| match &r.status {
            SetStatus::Refused(SetRefusal::Field { why, .. }) => {
                let ew_api::PartDraftError::Field(m) = why.as_ref() else {
                    panic!("{why:?}")
                };
                ew_api::catalogue().text_or_english(&m.text, "en-GB")
            }
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(
        words,
        [
            "“1,5,5 kg” is not a whole number",
            "“1,5,5 g” is not a whole number"
        ]
    );
}

/// A new row whose Like column names a part of My parts starts as that part: its pins and its size come with it, its
/// own columns over them.
#[test]
fn a_new_row_like_a_part_of_my_parts_takes_what_its_columns_do_not_give() {
    let tmp = ew_testdir::Tmp::new("parts-set-like");
    let mut s = project(&tmp.0);
    let mut sheet = s.new_part_draft().expect("a new part");
    for (f, v) in [
        ("manufacturer", "Example"),
        ("part_number", "FT-2.5"),
        ("kind", "terminal"),
        ("mech.width", "5.2"),
        ("mech.height", "60"),
    ] {
        s.set_draft_field(&mut sheet, f, v).expect(f);
    }
    s.new_part_in_my_parts(&sheet).expect("saved into My parts");
    let table = "Maker;Article;Like;W\nExample;FT-4;FT-2.5;6.2\nExample;FT-2.5;FT-4;5.2\n";
    let input = ImportInput::new("family.csv", table.as_bytes().to_vec()).expect("an input");
    let map = ColumnMap::new(
        None,
        [
            ("manufacturer", "Maker"),
            ("part_number", "Article"),
            ("like", "Like"),
            ("width", "W"),
        ],
    )
    .expect("the map");
    let set = s.table_set(&input, &map).expect("the set");
    assert_eq!(set.rows[0].status, SetStatus::New, "{:?}", set.rows[0]);
    let part = set.rows[0].part.clone().expect("a part");
    assert_eq!(part.kind, ew_schema::PartKind::Terminal);
    let mech = part.mech.expect("its size");
    let mm = |n: i64| Some(ew_units::Nm(n));
    assert_eq!((mech.width, mech.height), (mm(6_200_000), mm(60_000_000)));
    assert_eq!(part.part_number.as_str(), "FT-4");
    // A Like on a row of a part My parts holds is not used, and the row says so.
    assert!(set.rows[1].like_unused, "{:?}", set.rows[1]);
    assert!(!set.rows[0].like_unused);
}

/// A new cable whose row gives no cores has none; a count with a cross-section gives that many cores of it, in mm², AWG
/// or kcmil, read as the part editor and Properties read one.
#[test]
fn a_cable_row_without_cores_has_none_and_a_count_gives_its_cores() {
    let tmp = ew_testdir::Tmp::new("parts-set-cores");
    let s = project(&tmp.0);
    let table = "Maker;Article;Kind;Cores;Size
Example;CY-5;cable;;
Example;CY-12;cable;12;0.75
Example;CY-3A;cable;3;AWG20
Example;CY-4K;cable;4;250 kcmil
";
    let input = ImportInput::new("cables.csv", table.as_bytes().to_vec()).expect("an input");
    let map = ColumnMap::new(
        None,
        [
            ("manufacturer", "Maker"),
            ("part_number", "Article"),
            ("kind", "Kind"),
            ("cable.cores", "Cores"),
            ("cable.csa", "Size"),
        ],
    )
    .expect("the map");
    let set = s.table_set(&input, &map).expect("the set");
    let part = |i: usize| set.rows[i].part.clone().expect("a part");
    assert!(
        part(0).sections.cable_cores.is_empty(),
        "{:?}",
        part(0).sections.cable_cores
    );
    let twelve = part(1).sections.cable_cores;
    assert_eq!(twelve.len(), 12);
    assert!(
        twelve
            .iter()
            .all(|c| c.csa == Some(ew_schema::Csa::Mm2("0.75".parse().unwrap())))
    );
    for (i, count, csa) in [
        (2, 3, ew_schema::Csa::Awg(20)),
        (3, 4, ew_schema::Csa::Kcmil("250".parse().unwrap())),
    ] {
        let cores = part(i).sections.cable_cores;
        assert_eq!(cores.len(), count, "{:?}", set.rows[i]);
        assert!(cores.iter().all(|c| c.csa.as_ref() == Some(&csa)), "{cores:?}");
    }
}

/// A cable's row like another cable keeps the cores of that one where its count is theirs, and their cross-section where
/// it is not, until a column gives one; where neither gives a size the refusal names the column that would.
#[test]
fn a_cable_row_like_another_keeps_what_its_columns_do_not_give() {
    let tmp = ew_testdir::Tmp::new("parts-set-like-cable");
    let s = project(&tmp.0);
    let table = "Maker;Article;Kind;Works like;Cores;Core mm
Example;CB-1;cable;EW-GEN-CBL-29;3;
Example;CB-2;cable;EW-GEN-CBL-17;7;
Example;CB-3;cable;EW-GEN-CBL-27;5;
Example;CB-4;cable;EW-GEN-CBL-17;7;4
";
    let input = ImportInput::new("cables.csv", table.as_bytes().to_vec()).expect("an input");
    let set = |size: bool| {
        let mut pairs = vec![
            ("manufacturer", "Maker"),
            ("part_number", "Article"),
            ("kind", "Kind"),
            ("like", "Works like"),
            ("cable.cores", "Cores"),
        ];
        pairs.extend(size.then_some(("cable.csa", "Core mm")));
        s.table_set(&input, &ColumnMap::new(None, pairs).expect("the map"))
            .expect("the set")
    };
    let read = set(false);
    let cores = |set: &ew_api::parts_set::PartsSet, i: usize| -> Vec<(String, String)> {
        let part = set.rows[i]
            .part
            .clone()
            .unwrap_or_else(|| panic!("{:?}", set.rows[i]));
        (part.sections.cable_cores.iter())
            .map(|c| {
                let size = c
                    .csa
                    .as_ref()
                    .and_then(ew_derive::csa_with_unit)
                    .unwrap_or_default();
                (c.core.as_str().to_owned(), size)
            })
            .collect()
    };
    let names: Vec<String> = cores(&read, 0).into_iter().map(|(c, _)| c).collect();
    assert_eq!(names, ["L+", "CQ", "L-"], "its three cores as they are");
    let seven = cores(&read, 1);
    assert_eq!(seven.len(), 7);
    assert!(seven.iter().all(|(_, size)| size == "2.5 mm²"), "{seven:?}");
    assert!(
        cores(&set(true), 3).iter().all(|(_, size)| size == "4 mm²"),
        "its own column wins"
    );
    let refused = |set: &ew_api::parts_set::PartsSet| match &set.rows[2].status {
        SetStatus::Refused(SetRefusal::Field { column, why }) => match why.as_ref() {
            ew_api::PartDraftError::Field(m) => (column.clone(), m.text.english()),
            other => panic!("{other:?}"),
        },
        other => panic!("{other:?}"),
    };
    let (column, why) = refused(&read);
    assert_eq!(column.as_deref(), Some("Cores"));
    assert!(why.contains("the column for Cable ▸ Cross-section"), "{why}");
    assert_eq!(refused(&set(true)).0.as_deref(), Some("Core mm"));
}

/// A cross-section that reads two ways (`1,500` is 1.5 or 1500) is refused in those words where nothing asks which is
/// meant (doc 16 §6.3): a parts table's cell, the part editor's cross-section and the Cable form's type; Properties
/// asks.
#[test]
fn a_cross_section_that_reads_two_ways_is_said_to_where_nothing_asks() {
    use ew_api::PartDraftError;
    let tmp = ew_testdir::Tmp::new("parts-set-two-ways");
    let s = project(&tmp.0);
    let typed = ["1,500", "12,345", "1,000 kcmil"];
    let mut table = String::from("Maker;Article;Kind;Cores;Size\n");
    for (i, size) in typed.iter().enumerate() {
        table.push_str(&format!("Example;CY-{i};cable;3;{size}\n"));
    }
    let input = ImportInput::new("cables.csv", table.into_bytes()).expect("an input");
    let map = ColumnMap::new(
        None,
        [
            ("manufacturer", "Maker"),
            ("part_number", "Article"),
            ("kind", "Kind"),
            ("cable.cores", "Cores"),
            ("cable.csa", "Size"),
        ],
    )
    .expect("the map");
    let set = s.table_set(&input, &map).expect("the set");
    for (row, size) in set.rows.iter().zip(typed) {
        let SetStatus::Refused(SetRefusal::Field { why, .. }) = &row.status else {
            panic!("{size} is refused: {row:?}");
        };
        let PartDraftError::Field(m) = why.as_ref() else {
            panic!("{size}: {why:?}");
        };
        assert_eq!(
            m.text.key(),
            "refusal-input-two-readings",
            "{size}: {}",
            m.text.english()
        );
        let mut sheet = s.new_part_draft().expect("a new part");
        s.set_draft_field(&mut sheet, "kind", "cable").expect("a cable");
        match s.set_draft_field(&mut sheet, "cable.csa", size) {
            Err(PartDraftError::Field(m)) => assert_eq!(m.text.key(), "refusal-input-ambiguous", "{size}"),
            other => panic!("{size} in the part editor: {other:?}"),
        }
        let refused = (s.cable_apply(None, None, &format!("3X{size}"), &[], None, None)).expect_err(size);
        // The Cable form's type is typed in the window: its words name both readings.
        assert_eq!(refused.key, "refusal-input-two-readings", "{size}");
        assert!(matches!(
            s.parse_field_input("connection", "overrides.csa", size),
            Err(ew_api::output::InputError::Ambiguous { .. })
        ));
    }
    // Every number of a row is asked before its unit is read, whichever mark stands in it: a length, and a technical
    // value with a declared unit and without one.
    let cells = [
        ("Width", "1,500", "1500 or 1.5"),
        ("Width", "1.500", "1500 or 1.5"),
        ("In", "1,500 A", "1500 A or 1.5 A"),
        ("In", "1.500 kA", "1500 kA or 1.5 kA"),
        ("Voltage", "1,500 V", "1500 V or 1.5 V"),
        // A prefix before the unit, which the one reading of the two cannot hold.
        ("In", "1,500 mA", "1500 mA or 1.5 mA"),
        ("In", "1.500 mA", "1500 mA or 1.5 mA"),
    ];
    let mut table = String::from("Maker;Article;Kind;Width;In;Voltage\n");
    for (i, (column, text, _)) in cells.iter().enumerate() {
        let filled = ["Width", "In", "Voltage"].map(|c| if c == *column { *text } else { "" });
        table.push_str(&format!("Example;N-{i};device;{}\n", filled.join(";")));
    }
    let input = ImportInput::new("numbers.csv", table.into_bytes()).expect("an input");
    let map = ColumnMap::new(
        None,
        [
            ("manufacturer", "Maker"),
            ("part_number", "Article"),
            ("kind", "Kind"),
            ("width", "Width"),
            ("tech_data.rated_current", "In"),
            ("tech_data.rated_voltage", "Voltage"),
        ],
    )
    .expect("the map");
    let set = s.table_set(&input, &map).expect("the set");
    for (row, (column, text, both)) in set.rows.iter().zip(cells) {
        let SetStatus::Refused(SetRefusal::Field { column: said, why }) = &row.status else {
            panic!("{text} is refused: {row:?}");
        };
        assert_eq!(said.as_deref(), Some(column), "{text}");
        let PartDraftError::Field(m) = why.as_ref() else {
            panic!("{text}: {why:?}");
        };
        assert_eq!(
            m.text.english(),
            format!("\u{201c}{text}\u{201d} can mean {both}. Type the one you mean.")
        );
    }
    // Every number of a cell that holds several is asked, and the one that reads two ways is quoted.
    let table = "Maker;Article;Like;Further\nExample;T-1;EW-GEN-FIT-T-6;6 1.500\nExample;T-2;EW-GEN-FIT-T-6;1,500 6\n";
    let input = ImportInput::new("fittings.csv", table.as_bytes().to_vec()).expect("an input");
    let map = ColumnMap::new(
        None,
        [
            ("manufacturer", "Maker"),
            ("part_number", "Article"),
            ("like", "Like"),
            ("sections.fluid.fitting.further_tubes", "Further"),
        ],
    )
    .expect("the map");
    let set = s.table_set(&input, &map).expect("the set");
    for (row, quoted) in set.rows.iter().zip(["1.500", "1,500 6"]) {
        let SetStatus::Refused(SetRefusal::Field { why, .. }) = &row.status else {
            panic!("{quoted} is refused: {row:?}");
        };
        let PartDraftError::Field(m) = why.as_ref() else {
            panic!("{quoted}: {why:?}");
        };
        assert_eq!(
            m.text.key(),
            "refusal-input-two-readings",
            "{quoted}: {}",
            m.text.english()
        );
        let english = m.text.english();
        assert!(
            english.starts_with(&format!("\u{201c}{quoted}\u{201d}")),
            "{english}"
        );
    }
}

/// A table of any parts he can read, read back unchanged, is the same for every row and writes nothing: a starter part,
/// a part only in this project and one of his own. Changed, the two that are not his are refused with the way in, his
/// own is changed with what changes, and it keeps what the table does not carry (its pins).
#[test]
fn a_table_of_parts_he_can_read_is_the_same_and_a_change_to_one_not_his_is_refused() {
    use ew_api::PartPick;
    use ew_api::parts::{Lives, PartScope};
    let tmp = ew_testdir::Tmp::new("parts-set-readable");
    let mut s = project(&tmp.0);
    let made = |s: &mut Session, number: &str, to_library: bool| {
        let mut sheet = s.new_part_draft().expect("a new part");
        sheet.to_library = to_library;
        for (f, v) in [
            ("manufacturer", "Example"),
            ("part_number", number),
            ("kind", "terminal"),
        ] {
            s.set_draft_field(&mut sheet, f, v).expect(f);
        }
        let cmd = s.new_part_command(&sheet).expect("its command").command;
        let preview = s.preview(&cmd).expect("previewed");
        s.commit(preview).expect("committed");
    };
    made(&mut s, "FT-4", true);
    made(&mut s, "DL-2.5", false);
    let copy = |s: &Session, n: &str| {
        s.query()
            .parts()
            .iter()
            .find(|(_, c)| c.item.part_number.as_str() == n)
            .map(|(id, _)| id.as_uuid())
            .expect(n)
    };
    let starter = s
        .parts_find(
            "EW-GEN-TRM-1",
            PartScope::All,
            None,
            ew_api::parts::Lacking::Off,
            None,
            50,
        )
        .into_iter()
        .find(|f| f.offer.part_number == "EW-GEN-TRM-1")
        .expect("the starter terminal");
    let PartPick::Library { library, item } = starter.offer.pick else {
        panic!("a library's part")
    };
    let sheets = vec![
        s.library_part_draft(library, item).expect("the starter's sheet"),
        s.part_draft(copy(&s, "DL-2.5")).expect("the project's own"),
        s.part_draft(copy(&s, "FT-4")).expect("his own"),
    ];
    let pins_before = sheets[2].pins.len();
    let columns = ew_api::parts_many::table_columns(&sheets);
    let table = |change: bool| {
        let mut text = columns
            .iter()
            .map(|(m, _)| m.as_str())
            .collect::<Vec<_>>()
            .join(";")
            + "\n";
        for i in 0..sheets.len() {
            let cells: Vec<String> = columns
                .iter()
                .map(|(m, t)| {
                    if change && m == "type_designation" {
                        "changed".to_owned()
                    } else {
                        t[i].clone()
                    }
                })
                .collect();
            text += &(cells.join(";") + "\n");
        }
        ImportInput::new("parts.csv", text.into_bytes()).expect("an input")
    };
    let map = ColumnMap::new(None, columns.iter().map(|(m, _)| (m.as_str(), m.as_str()))).expect("the map");
    let same = s.table_set(&table(false), &map).expect("the set");
    assert_eq!(same.counts(), (0, 0, 3, 0), "{:#?}", same.rows);
    assert_eq!(s.save_set(&same).expect("saved"), (0, 0));
    let changed = s.table_set(&table(true), &map).expect("the set");
    let status = |n: &str| {
        changed
            .rows
            .iter()
            .find(|r| r.number == n)
            .expect(n)
            .status
            .clone()
    };
    assert!(
        matches!(
            status("EW-GEN-TRM-1"),
            SetStatus::Refused(SetRefusal::NotHis {
                lives: Lives::NotMine { starter: true, .. },
                ..
            })
        ),
        "{:?}",
        status("EW-GEN-TRM-1")
    );
    assert!(
        matches!(
            status("DL-2.5"),
            SetStatus::Refused(SetRefusal::NotHis {
                lives: Lives::OnlyHere,
                ..
            })
        ),
        "{:?}",
        status("DL-2.5")
    );
    let own = changed.rows.iter().find(|r| r.number == "FT-4").expect("FT-4");
    assert_eq!(own.status, SetStatus::Changed);
    assert!(
        own.changes.iter().any(|c| c.member == "type_designation"),
        "{:?}",
        own.changes
    );
    assert_eq!(s.save_set(&changed).expect("saved"), (0, 1));
    let now = s.part_draft(copy(&s, "FT-4")).expect("his own");
    assert_eq!(now.pins.len(), pins_before);
}

/// Save writes the set shown or nothing: a row read as the same, then changed in My parts meanwhile, is judged anew and
/// the Save refused; his edit stands.
#[test]
fn save_refuses_a_set_my_parts_changed_under() {
    let tmp = ew_testdir::Tmp::new("parts-set-stale");
    let mut s = project(&tmp.0);
    let input = ImportInput::new("example-parts.csv", TABLE.as_bytes().to_vec()).expect("an input");
    let first = s.table_set(&input, &map()).expect("the set");
    s.save_set(&first).expect("saved");
    // Read again: FT-4 is the same; then its width is changed in My parts before the Save.
    let set = s.table_set(&input, &map()).expect("the set");
    let row = |set: &ew_api::parts_set::PartsSet| {
        set.rows
            .iter()
            .find(|r| r.number == "FT-4")
            .expect("FT-4")
            .status
            .clone()
    };
    assert_eq!(row(&set), SetStatus::Same);
    let (lib, item) = match s
        .parts_find(
            "FT-4",
            ew_api::parts::PartScope::Mine,
            None,
            ew_api::parts::Lacking::Off,
            None,
            5,
        )
        .into_iter()
        .find(|f| f.offer.part_number == "FT-4")
        .expect("in My parts")
        .offer
        .pick
    {
        ew_api::PartPick::Library { library, item } => (library, item),
        other => panic!("{other:?}"),
    };
    let mut sheet = s.library_part_draft(lib, item).expect("its sheet");
    s.set_draft_field(&mut sheet, "mech.width", "7").expect("width");
    let save = s.own_parts_save(&[&sheet]).expect("planned");
    s.write_own_save(&save).expect("saved");
    match s.save_set(&set) {
        Err(ew_api::parts_set::SetSaveError::Changed(fresh)) => assert_eq!(row(&fresh), SetStatus::Changed),
        other => panic!("{other:?}"),
    }
    let now = s.library_part_draft(lib, item).expect("its sheet");
    assert_eq!(now.text("mech.width"), "7");
}

/// A number in a technical value's own unit that is too large for any value is out of range, not "no value in A": as
/// typed, and with a multiplier that takes it beyond (review pass 4).
#[test]
fn a_technical_value_too_large_for_its_unit_is_out_of_range() {
    let tmp = ew_testdir::Tmp::new("parts-set-tech-range");
    let s = project(&tmp.0);
    let table = "Maker;Article;Kind;Rated
Example;Q-2;device;99999999999999999999 A
                 Example;Q-3;device;10000000000000 kA
Example;Q-4;device;16 V
";
    let input = ImportInput::new("t.csv", table.as_bytes().to_vec()).expect("an input");
    let map = ColumnMap::new(
        None,
        [
            ("manufacturer", "Maker"),
            ("part_number", "Article"),
            ("kind", "Kind"),
            ("tech_data.rated_current", "Rated"),
        ],
    )
    .expect("the map");
    let set = s.table_set(&input, &map).expect("the set");
    let words: Vec<(String, String)> = set
        .rows
        .iter()
        .map(|r| match &r.status {
            SetStatus::Refused(SetRefusal::Field { why, .. }) => {
                let ew_api::PartDraftError::Field(m) = why.as_ref() else {
                    panic!("{why:?}")
                };
                let said = |lang| ew_api::catalogue().text_or_english(&m.text, lang);
                (said("en-GB"), said("nl-NL"))
            }
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(
        words[..2],
        [
            (
                "“99999999999999999999 A” is out of range".to_owned(),
                "“99999999999999999999 A” ligt buiten het bereik".to_owned()
            ),
            (
                "“10000000000000 kA” is out of range".to_owned(),
                "“10000000000000 kA” ligt buiten het bereik".to_owned()
            ),
        ]
    );
    assert!(
        words[2].0.starts_with("“16 V” is not a value in A"),
        "{:?}",
        words[2]
    );
}

/// The column a finding of an import names.
fn column_of(say: &ew_api::import::Say) -> String {
    match say.arg("column") {
        Some(ew_schema::RunArg::Text(t)) => t.clone(),
        other => panic!("{say}: {other:?}"),
    }
}

/// A filled cell on a field the row's kind has not comes in with the row, and the row says it was left out: its column
/// as the file names it, its value as typed and why, for every kind of part the import makes (a table made for several
/// kinds has such cells empty by nature, and an empty cell is no cell). The kinds are walked, and for each the columns
/// it lacks: the fields of the declaration that name their kinds, the sizes several kinds share where the kind has none
/// and a cable's cores on a part that is no cable.
#[test]
fn a_filled_cell_on_a_field_its_kind_lacks_is_said_of_its_row_for_every_kind_of_part() {
    use ew_api::part_fields::{Entry, Has, PART_FIELDS, field};
    use ew_api::parts_set::{CABLE_CORES, SHARED_SIZES, field_columns};
    let tmp = ew_testdir::Tmp::new("parts-set-left-out");
    let s = project(&tmp.0);
    let mut said = 0;
    for kind in ew_api::part_kinds() {
        // A part of that kind as its sheet reads it.
        let mut sheet = s.new_part_draft().expect("a new part");
        s.set_draft_field(&mut sheet, "kind", &kind).expect("the kind");
        let mut shape = sheet.read().clone();
        shape.kind = serde_json::from_value(serde_json::json!(kind)).expect("a kind of part");
        let has_size = |word: &str| {
            PART_FIELDS.iter().any(|f| {
                f.entry == Entry::Field
                    && f.path.contains('.')
                    && !f.path.contains('[')
                    && f.path.rsplit('.').next() == Some(word)
                    && f.has.holds(&shape, &Default::default())
            })
        };
        // The columns the kind lacks, each with a value that would be right for a kind that has it.
        let mut lacking: Vec<(&str, &str)> = Vec::new();
        for column in field_columns() {
            if column.starts_with("tech_data.") {
                continue;
            }
            if SHARED_SIZES.contains(&column) {
                if !has_size(column) {
                    lacking.push((column, "10"));
                }
            } else if CABLE_CORES.contains(&column) {
                if kind != "cable" {
                    lacking.push((column, if column == CABLE_CORES[0] { "3" } else { "1.5" }));
                }
            } else if field(column)
                .is_some_and(|f| matches!(f.has, Has::Kinds(kinds) if !kinds.contains(&shape.kind)))
            {
                lacking.push((column, "abc"));
            }
        }
        let header = |columns: &[(&str, &str)]| {
            columns
                .iter()
                .fold("Maker;Article;Kind".to_owned(), |h, (c, _)| format!("{h};{c}"))
        };
        let row = lacking
            .iter()
            .fold(format!("Example;P-{kind};{kind}"), |r, (_, v)| format!("{r};{v}"));
        let table = format!("{}\n{row}\n", header(&lacking));
        let input = ImportInput::new("t.csv", table.into_bytes()).expect("an input");
        let map = ColumnMap::new(
            None,
            [
                ("manufacturer", "Maker"),
                ("part_number", "Article"),
                ("kind", "Kind"),
            ]
            .into_iter()
            .chain(lacking.iter().map(|(c, _)| (*c, *c))),
        )
        .expect("the map");
        let set = s.table_set(&input, &map).expect("the set");
        assert_eq!(set.rows[0].status, SetStatus::New, "{kind}: {:?}", set.rows[0]);
        let mut noted: Vec<String> = set.rows[0].left_out.iter().map(column_of).collect();
        noted.sort();
        let mut want: Vec<String> = lacking.iter().map(|(c, _)| (*c).to_owned()).collect();
        want.sort();
        assert_eq!(noted, want, "{kind}");
        // The report holds each as the row's finding, a warning.
        let report: Vec<_> = set
            .import
            .report
            .entries
            .iter()
            .filter(|e| e.say.kind == "catalog-cell-no-field")
            .collect();
        assert_eq!(report.len(), want.len(), "{kind}");
        assert!(
            report
                .iter()
                .all(|e| e.severity == ew_api::import::Severity::Warning)
        );
        assert!(report.iter().all(|e| {
            e.location
                .as_ref()
                .is_some_and(|l| l.line == Some(set.rows[0].line))
        }));
        said += noted.len();
    }
    assert!(said > 0, "no kind of part lacked a column");
}

/// The cell says in words, in either language, what was left out and why.
#[test]
fn a_left_out_cell_is_worded_in_both_languages() {
    let tmp = ew_testdir::Tmp::new("parts-set-left-out-words");
    let s = project(&tmp.0);
    let table = "Maker;Article;Kind;Cores\nExample;W-1;wire;7\nExample;W-2;wire;\n";
    let input = ImportInput::new("t.csv", table.as_bytes().to_vec()).expect("an input");
    let map = ColumnMap::new(
        None,
        [
            ("manufacturer", "Maker"),
            ("part_number", "Article"),
            ("kind", "Kind"),
            ("cable.cores", "Cores"),
        ],
    )
    .expect("the map");
    let set = s.table_set(&input, &map).expect("the set");
    let (en, nl) = (
        set.rows[0].left_out_said("en-GB"),
        set.rows[0].left_out_said("nl-NL"),
    );
    assert_eq!(en.len(), 1, "{en:?}");
    for (words, why) in [(&en[0], "not have this field"), (&nl[0], "dit veld niet")] {
        assert!(
            words.contains("“Cores”") && words.contains("“7”") && words.contains(why),
            "{words}"
        );
    }
    assert!(set.rows[1].left_out.is_empty(), "an empty cell is no cell");
}

/// Two columns of a row that fill one field of the sheet (a size by the word kinds share and the field of its own
/// name): the later one wins, and the row says the earlier one's cell was left out and which column won.
#[test]
fn a_cell_another_column_wins_over_is_said_of_its_row() {
    let tmp = ew_testdir::Tmp::new("parts-set-same-field");
    let s = project(&tmp.0);
    let table = "Maker;Article;Kind;Own;Shared\nExample;D-1;device;40;45\n";
    let input = ImportInput::new("t.csv", table.as_bytes().to_vec()).expect("an input");
    let map = ColumnMap::new(
        None,
        [
            ("manufacturer", "Maker"),
            ("part_number", "Article"),
            ("kind", "Kind"),
            ("mech.width", "Own"),
            ("width", "Shared"),
        ],
    )
    .expect("the map");
    let set = s.table_set(&input, &map).expect("the set");
    let width = set.rows[0]
        .part
        .clone()
        .expect("a part")
        .mech
        .expect("its size")
        .width;
    assert_eq!(width, Some(ew_units::Nm(45_000_000)));
    let [said] = set.rows[0].left_out.as_slice() else {
        panic!("{:?}", set.rows[0].left_out)
    };
    assert_eq!(said.kind, "catalog-cell-same-field");
    assert_eq!(column_of(said), "Own");
    assert!(
        matches!(said.arg("other"), Some(ew_schema::RunArg::Text(t)) if t == "Shared"),
        "{said}"
    );
}

/// A row that ticks a cable as pre-assembled and sells it by the metre makes a cable by the metre, and says that the tick
/// was left out (doc 08 §7.3).
#[test]
fn a_tick_beside_the_metre_is_said_of_its_row() {
    let tmp = ew_testdir::Tmp::new("parts-set-tick-metre");
    let s = project(&tmp.0);
    let table = "Maker;Article;Kind;Made up;Sold by\nExample;C-1;cable;yes;m\nExample;C-2;cable;yes;piece\n";
    let input = ImportInput::new("t.csv", table.as_bytes().to_vec()).expect("an input");
    let map = ColumnMap::new(
        None,
        [
            ("manufacturer", "Maker"),
            ("part_number", "Article"),
            ("kind", "Kind"),
            ("sections.cable.pre_assembled", "Made up"),
            ("unit", "Sold by"),
        ],
    )
    .expect("the map");
    let set = s.table_set(&input, &map).expect("the set");
    let read = |i: usize| {
        let p = set.rows[i].part.clone().expect("a part");
        let ticked = p.sections.cable.is_some_and(|c| c.pre_assembled);
        let said: Vec<&str> = set.rows[i].left_out.iter().map(|x| x.kind).collect();
        (ticked, p.unit, said)
    };
    use ew_schema::OrderUnit::{Metre, Piece};
    assert_eq!(read(0), (false, Metre, vec!["catalog-cell-tick-by-metre"]));
    assert_eq!(read(1), (true, Piece, vec![]));
}

/// A row over a part of his own in My parts says what it leaves out as a new row does.
#[test]
fn a_row_over_a_part_of_his_own_says_the_cells_it_leaves_out() {
    let tmp = ew_testdir::Tmp::new("parts-set-left-out-held");
    let mut s = project(&tmp.0);
    let mut sheet = s.new_part_draft().expect("a new part");
    for (f, v) in [
        ("manufacturer", "Example"),
        ("part_number", "FT-2.5"),
        ("kind", "terminal"),
    ] {
        s.set_draft_field(&mut sheet, f, v).expect(f);
    }
    s.new_part_in_my_parts(&sheet).expect("saved into My parts");
    let table = "Maker;Article;Kind;Cores;Plate\nExample;FT-2.5;terminal;3;760\n";
    let input = ImportInput::new("t.csv", table.as_bytes().to_vec()).expect("an input");
    let map = ColumnMap::new(
        None,
        [
            ("manufacturer", "Maker"),
            ("part_number", "Article"),
            ("kind", "Kind"),
            ("cable.cores", "Cores"),
            ("sections.mounting_plate.width", "Plate"),
        ],
    )
    .expect("the map");
    let set = s.table_set(&input, &map).expect("the set");
    assert_ne!(
        set.rows[0].status,
        SetStatus::New,
        "the row is over the part he holds"
    );
    let mut noted: Vec<String> = set.rows[0].left_out.iter().map(column_of).collect();
    noted.sort();
    assert_eq!(noted, ["Cores", "Plate"], "{:?}", set.rows[0].left_out);
}

/// A cell that is left out can never refuse its row: where two columns go to one field only the winner is typed, so the
/// earlier column's text that is no length refuses nothing, and is said as left out. Two columns that give one value lose
/// nothing, and say nothing.
#[test]
fn a_cell_that_is_left_out_never_refuses_its_row_and_two_equal_cells_say_nothing() {
    let tmp = ew_testdir::Tmp::new("parts-set-same-field-probe");
    let s = project(&tmp.0);
    let table = "Maker;Article;Kind;Own;Shared\nExample;D-1;device;abc;45\nExample;D-2;device;45;45\n";
    let input = ImportInput::new("t.csv", table.as_bytes().to_vec()).expect("an input");
    let map = ColumnMap::new(
        None,
        [
            ("manufacturer", "Maker"),
            ("part_number", "Article"),
            ("kind", "Kind"),
            ("mech.width", "Own"),
            ("width", "Shared"),
        ],
    )
    .expect("the map");
    let set = s.table_set(&input, &map).expect("the set");
    let width = |row: usize| {
        set.rows[row]
            .part
            .clone()
            .expect("a part")
            .mech
            .expect("its size")
            .width
    };
    assert_eq!(set.rows[0].status, SetStatus::New, "{:?}", set.rows[0]);
    assert_eq!(width(0), Some(ew_units::Nm(45_000_000)));
    let [said] = set.rows[0].left_out.as_slice() else {
        panic!("{:?}", set.rows[0].left_out)
    };
    assert_eq!(
        (said.kind, column_of(said).as_str()),
        ("catalog-cell-same-field", "Own")
    );
    assert_eq!(set.rows[1].status, SetStatus::New);
    assert_eq!(width(1), Some(ew_units::Nm(45_000_000)));
    assert!(set.rows[1].left_out.is_empty(), "{:?}", set.rows[1].left_out);
}

/// A column map naming a field no part has, or one a part has that is not typed as one value (its clip point on the
/// rail, shown and derived), is refused when the map is made, in words; a map of the fields a column goes to is taken
/// (FT-2546). One read from its file is taken without such a field.
#[test]
fn a_map_naming_a_field_no_column_fills_is_refused_when_it_is_made() {
    use ew_api::catalog::MapError;
    use ew_api::parts_set::column_map;
    let with = |member: &'static str| {
        column_map(
            None,
            [
                ("manufacturer", "Maker"),
                ("part_number", "Article"),
                (member, "X"),
            ],
        )
    };
    assert!(with("mech.width").is_ok());
    let Err(read_only) = with("mech.rail_offset") else {
        panic!("the clip point is taken")
    };
    assert_eq!(read_only, MapError::ReadOnlyMember("mech.rail_offset".to_owned()));
    let Err(unknown) = with("sections.nothing.here") else {
        panic!("a field no part has is taken")
    };
    assert_eq!(
        unknown,
        MapError::UnknownMember("sections.nothing.here".to_owned())
    );
    let said = |e: &MapError, lang| ew_api::import::said(&e.say(), lang);
    for lang in ["en-GB", "nl-NL"] {
        let words = said(&read_only, lang);
        assert!(!words.contains("mech.rail_offset"), "{words}");
    }
    assert!(
        said(&read_only, "en-GB")
            .ends_with("is not a single value in the data of a part and cannot be mapped to a column")
    );
    assert!(said(&read_only, "nl-NL").ends_with(
        "is geen enkelvoudige waarde in de gegevens van een artikel en kan niet aan een kolom worden gekoppeld"
    ));
    // The same map read from its file, saved before such a field was refused: the file is read, without that field's
    // column, and what is left out comes back to be said.
    let tmp = ew_testdir::Tmp::new("parts-map-read-only");
    let file = tmp.0.join("map.toml");
    std::fs::write(
        &file,
        "[columns]\nmanufacturer = \"Maker\"\npart_number = \"Article\"\n\"mech.rail_offset\" = \"X\"\n\"mech.width\" = \"W\"\n",
    )
    .expect("written");
    let (map, left_out) = ew_api::catalog::read_column_map(&file).expect("an older map is read");
    assert_eq!(left_out, [read_only]);
    let names: Vec<String> = map.columns().map(|(m, _)| m.name()).collect();
    assert_eq!(names, ["manufacturer", "mech.width", "part_number"]);
}

/// A row over a wire part of My parts, with a column of the wire's own data, changes that data; where the wire has no
/// cross-section, which its other data go with, the row says so in words.
#[test]
fn a_row_over_a_held_wire_part_changes_its_wire_data() {
    let tmp = ew_testdir::Tmp::new("parts-set-held-wire");
    let mut s = project(&tmp.0);
    let mut sheet = s.new_part_draft().expect("a new part");
    sheet.to_library = true;
    for (f, v) in [
        ("manufacturer", "Example"),
        ("part_number", "H07-1.5-BU"),
        ("kind", "wire"),
    ] {
        s.set_draft_field(&mut sheet, f, v).expect(f);
    }
    let cmd = s.new_part_command(&sheet).expect("its command").command;
    let preview = s.preview(&cmd).expect("previewed");
    s.commit(preview).expect("committed");
    let map = ColumnMap::new(
        None,
        [
            ("manufacturer", "Maker"),
            ("part_number", "Article"),
            ("kind", "Kind"),
            ("sections.wire.csa", "Size"),
            ("sections.wire.colour", "Colour"),
        ],
    )
    .expect("the map");
    let status = |row: &str| {
        let table = format!("Maker;Article;Kind;Size;Colour\nExample;H07-1.5-BU;wire;{row}\n");
        let input = ImportInput::new("t.csv", table.into_bytes()).expect("an input");
        s.table_set(&input, &map).expect("the set").rows[0].status.clone()
    };
    assert_eq!(status("1.5;BU"), SetStatus::Changed);
    let SetStatus::Refused(SetRefusal::Field { why, .. }) = status(";BU") else {
        panic!("refused")
    };
    let ew_api::PartDraftError::Field(m) = *why else {
        panic!("at a field: {why:?}")
    };
    assert_eq!(
        (m.text.key(), m.field.as_str()),
        ("error-part-value-needed", "sections.wire.csa")
    );
}

/// A maker's file can give a part's description in two dozen languages: the set lists it in English, not in the first
/// of them in tag order; made-up texts.
#[test]
fn an_eplan_set_lists_a_description_of_many_languages_in_english() {
    let tmp = ew_testdir::Tmp::new("parts-set-languages");
    let s = project(&tmp.0);
    let xml = r#"<part P_ARTICLE_PARTNR="1001" P_ARTICLE_MANUFACTURER="Acme"
        P_ARTICLE_DESCR1="bg_BG@B;de_DE@D;en_US@Valve;nl_NL@Klep;"/>"#;
    let input = ImportInput::new("p.xml", xml.as_bytes().to_vec()).expect("an input");
    let fndefs = ew_api::eplan::fndef_map(None).expect("the table");
    let import = ew_api::parts_set::SetTarget::of(s.libraries())
        .read_eplan(&input, &fndefs)
        .expect("the read");
    let set = s.eplan_set(&input, &fndefs, import);
    assert_eq!(set.rows[0].description, "Valve");
}

/// A cylinder of his own in My parts lists no category: a table read over it reads its kind by its piece, so the row's
/// piston and stroke are typed, not left out as fields it has not, and what it lacks is a cylinder's.
#[test]
fn a_row_over_a_cylinder_of_his_own_types_its_piston_and_stroke() {
    let tmp = ew_testdir::Tmp::new("parts-set-cylinder");
    let mut s = project(&tmp.0);
    let start = ew_api::parts::start_named("cylinder").expect("the cylinder's start");
    let mut sheet = s.start_sheet(start).expect("a cylinder");
    for (f, v) in [("manufacturer", "Example"), ("part_number", "CY-1")] {
        s.set_draft_field(&mut sheet, f, v).expect(f);
    }
    s.new_part_in_my_parts(&sheet).expect("saved into My parts");
    let table = "Maker;Article;Piston;Stroke\nExample;CY-1;32;100\n";
    let input = ImportInput::new("t.csv", table.as_bytes().to_vec()).expect("an input");
    let map = ColumnMap::new(
        None,
        [
            ("manufacturer", "Maker"),
            ("part_number", "Article"),
            ("sections.fluid.cylinder.piston", "Piston"),
            ("sections.fluid.cylinder.stroke", "Stroke"),
        ],
    )
    .expect("the map");
    let set = s.table_set(&input, &map).expect("the set");
    let row = &set.rows[0];
    assert!(row.left_out.is_empty(), "{:?}", row.left_out);
    assert_eq!(row.status, SetStatus::Changed, "{row:?}");
    let sizes = (row.part.as_ref())
        .and_then(|p| p.sections.fluid.as_ref()?.cylinder.clone())
        .expect("its sizes");
    let mm = |n: i64| Some(ew_units::Nm(n * 1_000_000));
    assert_eq!((sizes.piston, sizes.stroke), (mm(32), mm(100)));
    assert_eq!(
        ew_derive::part_fields::pneumatic_kind(row.part.as_ref().unwrap(), &row.pieces),
        Some(ew_derive::part_fields::PneuKind::Cylinder)
    );
}

/// My parts as an earlier program could leave it, with one maker twice, once as a table's and once as a sheet's, and a
/// part under each: a new part of the maker is saved, a table of it reads both parts as the ones he has, and what comes
/// in new names the same maker as the new part.
#[test]
fn a_maker_my_parts_has_twice_is_one_again() {
    let tmp = ew_testdir::Tmp::new("parts-set-maker-twice");
    let mut s = project(&tmp.0);
    let terminal = |s: &Session, maker: &str, number: &str| {
        let mut sheet = s.new_part_draft().expect("a new part");
        for (f, v) in [
            ("manufacturer", maker),
            ("part_number", number),
            ("kind", "terminal"),
        ] {
            s.set_draft_field(&mut sheet, f, v).expect(f);
        }
        sheet
    };
    let first = terminal(&s, "Other", "FT-0");
    let (lib, _) = s.new_part_in_my_parts(&first).expect("My parts is made");
    let id = |n: u8| format!("019a0000-0000-4000-8000-0000000000{n:02}");
    let doc = |kind: &str, n: u8, version: &str, mut item: serde_json::Value| {
        let copy: ew_ids::Id<()> = ew_ids::v5::lib_copy_id(lib, id(n).parse().expect("an ID"));
        for (k, v) in [
            ("$k", kind.to_owned()),
            ("id", copy.to_string()),
            ("library_id", lib.to_string()),
            ("item_id", id(n)),
            ("version", version.to_owned()),
            ("sha256", format!("sha256:{}", "0".repeat(64))),
        ] {
            item[k] = serde_json::json!(v);
        }
        item["v"] = serde_json::json!(1);
        let parsed = ew_schema::LibDocument::from_value(item.clone()).expect("a document");
        let hash = ew_format::library_copy_hash(&parsed).expect("its hash");
        item["sha256"] = serde_json::json!(ew_schema::Sha256(hash).to_string());
        ew_schema::LibDocument::from_value(item).expect("a document")
    };
    let maker = |key: &str| serde_json::json!({"key": key, "name": "Example"});
    let part = |number: &str, maker: u8, req: &str| {
        serde_json::json!({"meta": {"key": number}, "kind": "terminal", "part_number": number,
            "manufacturer": {"library": lib.to_string(), "item": id(maker), "version_req": req}})
    };
    let docs = [
        doc("manufacturer", 1, "1.0.0", maker("EXAMPLE")),
        doc("manufacturer", 2, "0.1.0", maker("Example")),
        doc("part", 3, "1.0.0", part("FT-1", 1, "^1")),
        doc("part", 4, "0.1.0", part("FT-2", 2, "^0.1")),
    ];
    s.libraries_mut().write(lib, &docs).expect("My parts as it was");
    let new = terminal(&s, "Example", "FT-3");
    s.new_part_command(&new).expect("saved into My parts");
    let table = "Maker;Article;Kind\nExample;FT-1;terminal\nExample;FT-2;terminal\nExample;FT-4;terminal\n";
    let input = ImportInput::new("list.csv", table.as_bytes().to_vec()).expect("an input");
    let map = ColumnMap::new(
        None,
        [
            ("manufacturer", "Maker"),
            ("part_number", "Article"),
            ("kind", "Kind"),
        ],
    )
    .expect("the map");
    let set = s.table_set(&input, &map).expect("the set");
    let read: Vec<&SetStatus> = set.rows.iter().map(|r| &r.status).collect();
    assert_eq!(read, [&SetStatus::Same, &SetStatus::Same, &SetStatus::New]);
    s.save_set(&set).expect("saved");
    let maker_of = |number: &str| {
        let parts = s.library_parts();
        let part = parts.iter().find(|c| c.item.part_number.as_str() == number);
        part.map(|c| c.item.manufacturer.item)
    };
    assert!(maker_of("FT-3").is_some());
    assert_eq!(maker_of("FT-3"), maker_of("FT-4"));
}

/// A new part's description is its row's words alone, in whichever language the row has a column for; the part its Like
/// names gives its own only where the row says nothing (doc 07 §5.5). A row over a part of his writes the languages it
/// names and leaves the others.
#[test]
fn a_row_with_like_takes_no_words_of_the_part_it_is_like() {
    let tmp = ew_testdir::Tmp::new("parts-set-words-like");
    let mut s = project(&tmp.0);
    const LIKE: &str = "EW-GEN-CON-1";
    let starter = (s.library_parts().into_iter())
        .find(|c| c.item.part_number.as_str() == LIKE)
        .expect("the starter contactor");
    let read = |s: &Session, columns: &[&str], cells: &str| {
        let table = format!("{}\n{cells}\n", columns.join(";"));
        let input = ImportInput::new("t.csv", table.into_bytes()).expect("an input");
        let map = ColumnMap::new(None, columns.iter().map(|c| (*c, *c))).expect("the map");
        s.table_set(&input, &map).expect("the set")
    };
    let words = |set: &ew_api::parts_set::PartsSet| {
        let part = set.rows[0]
            .part
            .as_ref()
            .unwrap_or_else(|| panic!("{:#?}", set.rows));
        part.description.clone()
    };
    let tag = |t: &str| t.parse::<ew_mltext::LangTag>().expect("a tag");
    let who = ["manufacturer", "part_number", "like"];
    let row = |more: &[&'static str], cells: &str| {
        let columns: Vec<&str> = who.iter().copied().chain(more.iter().copied()).collect();
        read(&s, &columns, &format!("Example;C-1;{LIKE}{cells}"))
    };
    for (columns, cells) in [
        (vec!["description"], ";My contactor"),
        (vec!["description.en"], ";My contactor"),
        (vec!["description.nl"], ";My contactor"),
    ] {
        let said = words(&row(&columns, cells));
        for lang in ["en-GB", "nl-NL"] {
            assert_eq!(
                said.text_in(Some(&tag(lang))),
                "My contactor",
                "{columns:?} in {lang}"
            );
        }
    }
    assert_eq!(words(&row(&[], "")), starter.item.description, "nothing said");
    // His own part with both languages from a table: a row, and a sheet, write the language they name.
    let both = row(
        &["description.en", "description.nl"],
        ";My contactor;Mijn schakelaar",
    );
    s.save_set(&both).expect("saved");
    let columns = ["manufacturer", "part_number", "description.en"];
    let one = read(&s, &columns, "Example;C-1;My contactor, 9 A");
    let kept = serde_json::json!({"en": "My contactor, 9 A", "nl": "Mijn schakelaar"});
    assert_eq!(serde_json::to_value(words(&one)).expect("JSON"), kept);
    s.save_set(&one).expect("saved");
    // Another like it on that part, a description typed: his words are the new part's one text.
    let mine = (s.library_parts().into_iter())
        .find(|c| c.item.part_number.as_str() == "C-1")
        .expect("his part");
    let sheet = s
        .library_part_draft(mine.library_id.as_uuid(), mine.item_id.as_uuid())
        .expect("its sheet");
    let mut new = s.new_part_draft_copying(&sheet).expect("Another like it");
    for (f, v) in [("part_number", "C-2"), ("description", "The small one")] {
        s.set_draft_field(&mut new, f, v).expect(f);
    }
    assert_eq!(
        s.sheet_part(&new).description,
        ew_mltext::MlText::neutral("The small one")
    );
}
