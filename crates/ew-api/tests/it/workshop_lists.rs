// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The workshop lists on the sample (doc 13 §6, §9.3): a strip whose end plate was left off is EW-MFG-020 and its fix
//! adds one back, a bridge without a part is EW-MFG-021 and prints TBD, the cut increment rounds each piece once, and a
//! `tube_cut_list` block prints the cut list's Tubes group, which Report block… no longer offers; the assembly heading
//! of a strip against another's bracket, turned, on no rail and of unknown width; a wire part's rows among their size's.
//! The lists' rows on the whole sample are the kind CSVs of `report_kinds`.

use crate::common;

use ew_api::output::{RowExport, page_report_kinds, row_export};
use ew_api::{AnyCommand, Session};
use ew_checks::{CheckMode, FULL, Finding};
use serde_json::{Value, json};

fn run(s: &mut Session, name: &str, params: Value) {
    let cmd = AnyCommand {
        name: name.into(),
        params: params.clone(),
    };
    match s.execute(&cmd) {
        Err(ew_api::CmdError::NeedsPreview { .. }) => s.preview(&cmd).and_then(|p| s.commit(p)),
        other => other,
    }
    .unwrap_or_else(|e| panic!("{name} {params}: {e:?}"));
}

/// The CSV lines of the export by kind `kind`, without the line ending.
fn lines(s: &Session, kind: &str) -> Vec<String> {
    let q = s.query();
    let out =
        row_export(&q, &RowExport::Kind(kind.to_owned()), None).unwrap_or_else(|e| panic!("{kind}: {e}"));
    out.csv.lines().map(str::to_owned).collect()
}

/// The findings of `rule` in `mode`.
fn findings(s: &Session, rule: &str, mode: CheckMode) -> Vec<Finding> {
    let q = s.query();
    ew_checks::run(&q, &FULL, mode)
        .findings
        .into_iter()
        .filter(|f| f.rule == rule)
        .collect()
}

/// The ID of the device tagged `tag`.
fn device(s: &Session, tag: &str) -> String {
    s.resolve_reference(&format!("tag:{tag}"))
        .unwrap_or_else(|e| panic!("no device {tag}: {e:?}"))
        .to_string()
}

/// The project copy numbered `number`.
fn copy(s: &Session, number: &str) -> String {
    s.query()
        .parts()
        .iter()
        .find(|(_, c)| c.item.part_number.as_str() == number)
        .map(|(id, _)| id.to_string())
        .unwrap_or_else(|| panic!("no copy {number}"))
}

/// The rows of `-X1031` in the assembly lists: from its heading to the next heading.
fn x1031(s: &Session) -> Vec<String> {
    lines(s, "assembly_list")
        .into_iter()
        .skip_while(|l| !l.starts_with("heading,+CAB-X1031 "))
        .skip(1)
        .take_while(|l| !l.starts_with("heading,"))
        .collect()
}

/// EW-MFG-020: -X1031 with its end plate left off (a choice without a part) has none after SH; the quick fix adds the
/// end plate its terminals' parts name as the strip's own after SH, which the assembly list notes as added.
#[test]
fn a_strip_whose_end_plate_was_left_off_is_ew_mfg_020_and_its_fix_adds_one() {
    let mut s = common::sample();
    assert!(
        findings(&s, "EW-MFG-020", CheckMode::Online).is_empty(),
        "silent on the sample"
    );
    let strip = device(&s, "-X1031");
    let plate = copy(&s, "EW-GEN-EP-1");
    run(
        &mut s,
        "fields.set",
        json!({"kind": "device", "targets": [strip], "path": "accessory_choices", "value": [{"of": plate}]}),
    );
    assert!(
        !x1031(&s).iter().any(|l| l.contains("EW-GEN-EP-1")),
        "the end plate is off: {:?}",
        x1031(&s)
    );
    let found = findings(&s, "EW-MFG-020", CheckMode::Online);
    assert_eq!(found.len(), 1, "{found:#?}");
    assert!(
        found[0]
            .message()
            .ends_with("-X1031 has no end plate after its last terminal SH"),
        "{}",
        found[0].message()
    );
    let fix = found[0].fix.clone().expect("a quick fix");
    assert_eq!(
        ew_checks::messages::fix_label(&fix, "en-GB"),
        "Add the end plate EW-GEN-EP-1 after SH"
    );
    run(&mut s, &fix.command, fix.params);
    assert!(findings(&s, "EW-MFG-020", CheckMode::Online).is_empty());
    let rows = x1031(&s);
    assert!(
        rows.iter()
            .any(|l| l.starts_with("data,7,End plate,,,EW-GEN-EP-1,") && l.ends_with(",added")),
        "{rows:#?}"
    );
}

/// EW-MFG-021: BR1 of -X1021 without its part is a warning, online and in release (a project made before a bridge
/// could have a part releases as it did), and the assembly list and the wire list print TBD for it.
#[test]
fn a_bridge_without_a_part_is_ew_mfg_021_and_prints_tbd() {
    let mut s = common::sample();
    assert!(
        findings(&s, "EW-MFG-021", CheckMode::Release).is_empty(),
        "silent on the sample"
    );
    let carrier = {
        let q = s.query();
        let (_, _, g) = ew_derive::bridge_groups(&q)
            .into_iter()
            .find(|(label, _, _)| label == "BR1")
            .expect("BR1");
        g.carrier.to_string()
    };
    run(
        &mut s,
        "fields.set",
        json!({"kind": "connection", "targets": [carrier], "path": "overrides.wire_part", "value": null}),
    );
    let online = findings(&s, "EW-MFG-021", CheckMode::Online);
    assert_eq!(online.len(), 1, "{online:#?}");
    assert_eq!(online[0].severity, ew_checks::Severity::Warning);
    assert!(
        online[0].message().starts_with("The bridge BR1 of ")
            && online[0]
                .message()
                .ends_with("-X1021 (terminals 1 to 4) has no part"),
        "{}",
        online[0].message()
    );
    let release = findings(&s, "EW-MFG-021", CheckMode::Release);
    assert_eq!(
        release[0].severity,
        ew_checks::Severity::Warning,
        "it refuses no release"
    );
    assert!(
        lines(&s, "assembly_list")
            .iter()
            .any(|l| l.starts_with("data,,Bridge BR1,,1 to 4,TBD,")),
        "the assembly list"
    );
    assert!(
        lines(&s, "wire_list")
            .iter()
            .any(|l| l.starts_with("data,BR1,") && l.contains(",TBD,")),
        "the wire list"
    );
}

/// Cut to 25 mm: the 470 mm rails are cut to 475 mm, each on a row of its own, in the cut list and in the assembly
/// list's heading; a wire keeps the length the wire list prints (103.8's typed 800 mm).
#[test]
fn the_cut_increment_rounds_each_piece_once() {
    let mut s = common::sample();
    let stock = serde_json::to_value(&s.query().project().settings.workshop.stock).unwrap();
    run(
        &mut s,
        "workshop.stock",
        json!({"stock": stock, "cut_increment": 25_000_000}),
    );
    let cut = lines(&s, "cut_list");
    assert_eq!(
        cut.iter()
            .filter(|l| l.starts_with("data,EW-GEN-RAIL-1,") && l.ends_with(",1,475,0.475,"))
            .count(),
        2,
        "{cut:#?}"
    );
    assert!(
        cut.iter()
            .any(|l| l.contains(",103.8,") && l.contains(",1,800,0.8")),
        "{cut:#?}"
    );
    assert!(
        lines(&s, "assembly_list")
            .iter()
            .any(|l| l
                .starts_with("heading,+CAB-X1011 · on rail 1 from 30 to 78.2 mm · rail cut to 475 mm · ")),
        "the heading"
    );
}

/// The cut list says at its head what a tube's piece holds beside the length the tube list prints: the sample cuts with
/// 15 mm at each end. Without an allowance neither it nor the order list's Counted from names one.
#[test]
fn the_cut_list_says_at_its_head_what_a_tubes_piece_holds() {
    let mut s = common::sample();
    for kind in ["cut_list", "tube_cut_list"] {
        let cut = lines(&s, kind);
        assert!(
            cut.iter()
                .any(|l| l.contains("a cut allowance of 15 mm at each end")),
            "{cut:#?}"
        );
    }
    // Without an allowance a piece is the tube's length, and nothing says more.
    let mut fluid = serde_json::to_value(&s.query().project().settings.fluid).unwrap();
    fluid.as_object_mut().unwrap().remove("cut_allowance");
    run(
        &mut s,
        "project.settings.set",
        json!({"member": "fluid", "value": fluid}),
    );
    let cut = lines(&s, "cut_list");
    assert!(!cut.iter().any(|l| l.contains("cut allowance")), "{cut:#?}");
    let order = lines(&s, "order_list");
    assert!(
        order.iter().any(|l| l.contains("tubes, lengths summed")),
        "{order:#?}"
    );
    assert!(
        !order.iter().any(|l| l.contains("mm more at each end")),
        "{order:#?}"
    );
}

/// A tube cut to the project's estimate prints after "≈", and both cut lists say once at their head what that means;
/// with every length typed they do not.
#[test]
fn the_cut_list_says_at_its_head_that_a_tubes_length_is_an_estimate() {
    const WORDS: &str =
        "is an estimate from the project for the two locations. Measure the tube before it is cut";
    let mut s = common::sample();
    let lines_typed: Vec<String> = {
        let q = s.query();
        let rows = q.get::<ew_derive::TubeRows>(());
        let typed = rows
            .iter()
            .filter(|t| matches!(t.length, ew_derive::TubeLength::Typed(_)));
        let lines = typed.flat_map(|t| &t.constituents);
        lines.map(|l| l.as_uuid().to_string()).collect()
    };
    let emptied = json!({"kind": "connection", "targets": lines_typed, "path": "tube_length", "value": null});
    run(&mut s, "fields.set", emptied);
    for (s, times) in [(&s, 1), (&common::sample(), 0)] {
        for kind in ["cut_list", "tube_cut_list"] {
            let cut = lines(s, kind);
            assert_eq!(
                cut.iter().any(|l| l.contains(",≈ ")),
                times > 0,
                "{kind}: {cut:#?}"
            );
            assert_eq!(
                cut.iter().filter(|l| l.contains(WORDS)).count(),
                times,
                "{kind}: {cut:#?}"
            );
        }
    }
}

/// A list that holds the cabinet's share alone says so at its head: the sample has tubes to the field, and here single
/// wires, which are cut and laid on site.
#[test]
fn a_list_of_the_cabinets_share_says_what_it_leaves_out() {
    let mut s = common::sample();
    let said = [
        (
            "cut_list",
            "Wires and tubes with an end outside the cabinet are cut on site",
        ),
        (
            "tube_cut_list",
            "Tubes with an end outside the cabinet are cut on site",
        ),
        (
            "consumables",
            "Wires with an end outside the cabinet are laid on site",
        ),
        (
            "order_list",
            "Wires with an end outside the cabinet are laid on site",
        ),
    ];
    let wired = common::sample_with_field_wires(true);
    for (kind, words) in said {
        let out = lines(&wired, kind);
        assert!(out[1].contains(words), "{kind}: {out:#?}");
    }
    let tubes = |s: &Session| {
        lines(s, "tube_cut_list")
            .iter()
            .filter(|l| l.starts_with("data,"))
            .count()
    };
    let of_the_cabinet = tubes(&s);
    let merge_field_into_cabinet = |s: &mut Session| {
        let location = |code: &str| {
            let q = s.query();
            let node = q
                .table::<ew_schema::StructureNode>()
                .iter()
                .find(|(_, n)| n.code.as_str() == code);
            node.unwrap_or_else(|| panic!("the sample's {code}"))
                .0
                .as_uuid()
                .to_string()
        };
        let merge = json!({ "from": location("FLD"), "into": location("CAB") });
        run(s, "structure.merge_nodes", merge);
    };
    // With the field's location merged into the cabinet's the cylinders still stand on the machine (doc 12 §2.7): their
    // tubes are cut on site and the list says so.
    merge_field_into_cabinet(&mut s);
    assert_eq!(tubes(&s), of_the_cabinet);
    assert!(lines(&s, "tube_cut_list")[1].contains("outside the cabinet"));
    // With the cylinders placed in the cabinet's layout as well (the places of two devices of its door) nothing is
    // outside it: every tube is listed and nothing says otherwise.
    let (project, mut records, lib) = common::sample_records();
    for (cylinder, placed) in [("-201M1", "-102E1"), ("-201M2", "-102S1")] {
        let (cylinder, placed) = (device(&s, cylinder), device(&s, placed));
        let mut taken = 0;
        for r in &mut records {
            if let ew_schema::Record::Placement(p) = r
                && p.device.to_string() == placed
            {
                p.device = cylinder.parse().expect("an ID");
                taken += 1;
            }
        }
        assert!(taken > 0, "a place for a cylinder");
    }
    let mut s = common::session_of(project, records, lib);
    merge_field_into_cabinet(&mut s);
    for (kind, _) in said {
        let out = lines(&s, kind);
        assert!(
            !out.iter().any(|l| l.contains("outside the cabinet")),
            "{kind}: {out:#?}"
        );
    }
    assert!(
        tubes(&s) > of_the_cabinet,
        "the field's tubes are on the list again"
    );
}

/// A `tube_cut_list` block lists the cut list's Tubes group with the cut list's columns; Report block… offers the three
/// workshop lists and not the tube cut list.
#[test]
fn the_tube_cut_list_is_the_cut_lists_tubes_group() {
    let s = common::sample();
    let cut = lines(&s, "cut_list");
    let tubes: Vec<String> = cut
        .iter()
        .skip_while(|l| !l.starts_with("heading,Tubes,"))
        .skip(1)
        .cloned()
        .collect();
    assert!(!tubes.is_empty(), "the sample has tubes");
    let old = lines(&s, "tube_cut_list");
    assert_eq!(old[0], cut[0], "the cut list's columns");
    // Past its head.
    let rows: Vec<&String> = old[1..]
        .iter()
        .skip_while(|l| l.starts_with("heading,"))
        .collect();
    assert_eq!(rows, tubes.iter().collect::<Vec<_>>());
    let offered = page_report_kinds();
    assert!(!offered.contains(&"tube_cut_list"), "{offered:?}");
    for kind in ["assembly_list", "cut_list", "consumables"] {
        assert!(offered.contains(&kind), "{kind}: {offered:?}");
    }
}

/// The sample with two tubes of 1001 mm each (single connections) and a `tube_cut_list` block at folio 960 as a
/// project of 0.3.5 stored it: the old column choice (with a heading of its own on the part), a sort by the old count,
/// a row of one's own under the old keys and the first of the two tubes left out by hand (its row's identity in 0.3.5).
/// Returns the session, the block and the tube left out.
fn sample_with_old_tube_cut_list() -> (Session, String, String) {
    use ew_schema::{ConnectionKind, LengthSource, Record};
    let (project, mut records, lib) = common::sample_records();
    let (two, left_out) = {
        let s = common::session_of(project.clone(), records.clone(), lib.clone());
        let q = s.query();
        let tubes = q.get::<ew_derive::TubeRows>(());
        let single: Vec<_> = tubes
            .iter()
            .filter(|t| !t.site && t.constituents.len() == 1)
            .collect();
        assert!(
            single.len() >= 3,
            "the sample has cabinet tubes of one connection each"
        );
        (
            [single[0].constituents[0], single[1].constituents[0]],
            single[0].id.to_string(),
        )
    };
    for r in &mut records {
        if let Record::Connection(c) = r
            && two.contains(&c.id)
            && let ConnectionKind::Fluid(l) = &mut c.kind
        {
            l.length = LengthSource::Manual(ew_units::Nm::from_mm(1001));
        }
    }
    let wire_list = records
        .iter()
        .find_map(|r| match r {
            Record::ReportBlock(b) if b.first_folio == Some(907) => Some(b.clone()),
            _ => None,
        })
        .expect("the wire list block");
    let mut block = serde_json::to_value(&wire_list).unwrap();
    block["id"] = json!(ew_ids::Uuid::from_u128(0x5050_0001).to_string());
    block["source"] = json!({"kind": "tube_cut_list"});
    block["first_folio"] = json!(960);
    block["title"] = json!({"en-GB": "Tube cut list"});
    block["columns"] = json!([
        {"key": "material", "weight": 10}, {"key": "size", "weight": 10}, {"key": "colour", "weight": 8},
        {"key": "part", "weight": 16, "heading": {"en-GB": "Tube"}}, {"key": "count", "weight": 8},
        {"key": "length", "weight": 12}
    ]);
    block["sort"] = json!([{"key": "count"}]);
    block["manual"] = json!({"exclude": [left_out]});
    block["added_rows"] = json!([{"cells": {"material": "PA", "size": "8×6", "part": "EW-OWN-1", "count": "2",
        "length": "3"}}]);
    let block: ew_schema::ReportBlock = serde_json::from_value(block).expect("a report block");
    let id = block.id.to_string();
    records.push(Record::ReportBlock(block));
    (common::session_of(project, records, lib), id, left_out)
}

/// A `tube_cut_list` block of 0.3.5 reads its stored keys as the cut list's columns at one place: it prints Description
/// (material, size and colour, once, as wide as they were), Part number under its own heading "Tube", Pieces and Total;
/// it sorts by the pieces (each tube one piece, the row of one's own of two after them, the part's order row of seven
/// and the four cut on site last, the tube left out counted); its row of one's own keeps its texts; the row of the tube left out stays out; List
/// columns… offers the new keys. The two tubes of 1001 mm are two pieces of 1035 mm in the cut list: the sample's cut
/// allowance of 15 mm at each end, each piece rounded once.
#[test]
fn an_old_tube_cut_list_block_reads_its_stored_keys_as_the_new_columns() {
    let (s, block, left_out) = sample_with_old_tube_cut_list();
    let printed = s.page_list_table("960").expect("folio 960 prints a list");
    assert_eq!(printed.columns, ["Description", "Tube", "Pieces", "Total m"]);
    // Past its head, a line across the table.
    let rows: Vec<Vec<String>> = (printed.rows.iter())
        .map(|r| r.cells.clone())
        .skip_while(|c| c.len() == 1)
        .collect();
    let (order, rows) = rows.split_last().expect("rows");
    assert_eq!(
        order[..3],
        ["Tube PU 6 × 4 mm, blue", "EW-GEN-TUB-6", "11"],
        "the part's order row last"
    );
    let (own, tubes) = rows.split_last().expect("rows");
    assert_eq!(
        own,
        &["PA 8×6", "EW-OWN-1", "2", "3"],
        "the row of one's own last"
    );
    assert!(
        tubes
            .iter()
            .all(|r| r[..3] == ["Tube PU 6 × 4 mm, blue", "EW-GEN-TUB-6", "1"]),
        "{rows:?}"
    );
    // The sample's seven cabinet tubes (site tubes leave the cut list) but the one left out: one of the two of 1001 mm is
    // out. Each is cut 15 mm longer at both ends.
    let mut totals: Vec<&str> = tubes.iter().map(|r| r[3].as_str()).collect();
    totals.sort_unstable();
    assert_eq!(
        totals,
        ["0.13", "0.13", "0.43", "0.53", "0.53", "1.035"],
        "the row of the tube left out is out"
    );
    assert_eq!(
        lines(&s, "cut_list")
            .iter()
            .filter(|l| l.starts_with("data,EW-GEN-TUB-6,") && l.ends_with(",1,1035,1.035,"))
            .count(),
        2,
        "two pieces of 1001 mm and twice 15 mm cut to 1035 mm"
    );
    let q = s.query();
    let set = q.get::<ew_reports::BlockRows>(ew_ids::Id::from_uuid(block.parse().unwrap()));
    let order = ew_reports::RowKey::Name("order".to_owned());
    assert!(
        set.rows
            .iter()
            .filter(|r| !r.id.0.contains(&order))
            .all(|r| !r.id.entities().any(|e| e.to_string() == left_out)),
        "the tube left out"
    );
    drop(q);
    let look = s
        .block_look(block.parse().unwrap(), "en-GB")
        .expect("the block's look");
    let shown: Vec<(&str, u32, &str)> = look
        .columns
        .iter()
        .filter(|c| c.shown)
        .map(|c| (c.key.as_str(), c.width, c.heading.as_str()))
        .collect();
    assert_eq!(
        shown,
        [
            ("description", 28, ""),
            ("part_number", 16, "Tube"),
            ("pieces", 8, ""),
            ("total", 12, "")
        ]
    );
    assert_eq!(
        look.added,
        [vec![
            ("part_number".to_owned(), "EW-OWN-1".to_owned()),
            ("description".to_owned(), "PA 8×6".to_owned()),
            ("pieces".to_owned(), "2".to_owned()),
            ("total".to_owned(), "3".to_owned()),
        ]]
    );
}

/// Every row of the cut list names what it is cut for: each rail and duct row its carriers, a cover row its duct's, a
/// cable row its cable, a wire row its wires, a tube row its tubes, a tube part's order row the tubes of its pieces; the
/// row is its first record's.
#[test]
fn every_cut_list_row_names_what_it_is_cut_for() {
    let s = common::sample();
    let q = s.query();
    let set = ew_reports::project_rows(&q, &ew_schema::ReportKind::CutList, None).expect("the cut list");
    for (i, r) in set.rows.iter().enumerate() {
        if r.kind != ew_reports::RowKind::Data {
            continue;
        }
        assert!(!r.sources.is_empty(), "row {i} names its records");
        let first = r.id.entities().next().expect("the row is a record's");
        assert_eq!(first, r.sources[0].as_uuid(), "row {i}");
    }
    let tubes = q
        .get::<ew_derive::TubeRows>(())
        .iter()
        .filter(|t| !t.site)
        .count();
    let order = ew_reports::RowKey::Name("order".to_owned());
    let named: usize = set
        .rows
        .iter()
        .filter(|r| !r.id.0.contains(&order))
        .filter(|r| {
            r.sources
                .iter()
                .any(|s| q.get::<ew_derive::TubeRows>(()).iter().any(|t| t.id.cast() == *s))
        })
        .map(|r| r.sources.len())
        .sum();
    assert_eq!(named, tubes, "every cabinet tube on one row");
    drop(q);
    // A tube row's For names each of its tubes as its markers do: its tag, the sample's tubes being numbered per page.
    let rows: Vec<String> = lines(&s, "cut_list")
        .into_iter()
        .skip_while(|l| !l.starts_with("heading,Tubes,"))
        .skip(1)
        .collect();
    let q = s.query();
    for t in q.get::<ew_derive::TubeRows>(()).iter() {
        let name = t.name_arg(&q, &ew_derive::short_names(&q)).english();
        assert_eq!(name, t.tag, "a numbered tube is named by its tag");
        assert_eq!(
            rows.iter().any(|l| l.contains(&format!(",{name},"))),
            !t.site,
            "{name}: {rows:#?}"
        );
    }
}

/// A rail's name counts on its own surface, and the cut list is the project's: a rail in the door beside the plate's is
/// "Rail 1" there too, so each row says on which surface, in the assembly list's words.
#[test]
fn the_cut_list_tells_the_rails_of_two_surfaces_apart() {
    let s = sample_changed(|records, _| {
        let door = records
            .iter()
            .find_map(|r| match r {
                ew_schema::Record::MountingSurface(s) if s.kind == ew_schema::SurfaceKind::Door => Some(s.id),
                _ => None,
            })
            .expect("the door");
        let mut rail = records
            .iter()
            .find_map(|r| match r {
                ew_schema::Record::Carrier(c) if c.kind == ew_schema::CarrierKind::Rail => Some(c.clone()),
                _ => None,
            })
            .expect("a rail");
        rail.id = ew_ids::Id::from_uuid(ew_ids::Uuid::from_u128(0x7_0001));
        rail.surface = door;
        records.push(ew_schema::Record::Carrier(rail));
    });
    let rails: Vec<String> = lines(&s, "cut_list")
        .into_iter()
        .skip_while(|l| !l.starts_with("heading,Rails,"))
        .skip(1)
        .take_while(|l| l.starts_with("data,"))
        .collect();
    let named = |what: &str| rails.iter().filter(|l| l.contains(what)).count();
    assert_eq!(rails.len(), 3, "{rails:#?}");
    assert_eq!(named("Rail 1 · Door, page 90"), 1, "{rails:#?}");
    assert_eq!(named("Rail 1 · Mounting plate, page 90"), 1, "{rails:#?}");
}

/// Each cabinet has its own door, plate and Rail 1, so with a second enclosure every heading of the shop lists names
/// its enclosure, and where both are -UC1 in their own location, each by its full designation.
#[test]
fn the_shop_lists_name_the_enclosure_of_a_place_where_the_project_has_two() {
    let mut s = common::sample();
    let headings = |s: &Session| -> Vec<String> {
        (lines(s, "assembly_list").into_iter().chain(lines(s, "cut_list")))
            .filter(|l| {
                ["Rail 1 ·", " · devices without a rail", " · on rail "]
                    .iter()
                    .any(|w| l.contains(w))
            })
            .collect()
    };
    let one = headings(&s);
    assert!(
        !one.is_empty() && one.iter().all(|l| !l.contains("UC1")),
        "{one:#?}"
    );
    let field = s
        .query()
        .structure_nodes()
        .iter()
        .find(|(_, n)| n.code.as_str() == "FLD")
        .map(|(id, _)| id.to_string())
        .expect("+FLD");
    let before: Vec<_> = s.query().table::<ew_schema::MountingSurface>().ids().collect();
    let part = copy(&s, "EW-GEN-ENC-1");
    run(
        &mut s,
        "layout.enclosure.create_from_part",
        json!({"location": field, "part": part}),
    );
    let plate = (s.query().table::<ew_schema::MountingSurface>().ids())
        .find(|id| !before.contains(id))
        .expect("the new plate");
    run(
        &mut s,
        "layout.carrier.add",
        json!({"surface": plate.to_string(), "kind": "rail",
               "path": [[25_000_000, 120_000_000], [495_000_000, 120_000_000]],
               "params": {"rail": {"profile": "ts35x7_5"}}}),
    );
    run(
        &mut s,
        "page.create",
        json!({"number": 920, "kind": "panel_layout", "title": "Field cabinet"}),
    );
    let page = (s.page_rows().into_iter().find(|r| r.folio == "920")).expect("page 920");
    run(
        &mut s,
        "page.surface_view.set",
        json!({"page": page.id.to_string(), "surface": plate.to_string(), "datum_at": [40_000_000, 160_000_000]}),
    );
    let two = headings(&s);
    assert!(
        two.iter().all(|l| l.contains("-UC1 ") || l.contains("-UC2 ")),
        "{two:#?}"
    );
    let of = |all: &[String], what: &str| all.iter().filter(|l| l.contains(what)).count();
    assert_eq!(of(&two, "Rail 1 · -UC1 mounting plate, page 902"), 2, "{two:#?}");
    assert_eq!(of(&two, "Rail 1 · -UC2 mounting plate, page 920"), 2, "{two:#?}");
    assert_eq!(of(&two, "heading,\"-UC1 door, page "), 1, "{two:#?}");
    // Drilling… offers its surfaces by the same words.
    let offered: Vec<String> = (s.drilling_surfaces(ew_derive::layout::Paper::A4).iter())
        .map(|o| ew_api::catalogue().text_for(&o.words, None))
        .collect();
    assert_eq!(of(&offered, "-UC1 door"), 1, "{offered:?}");
    assert!(offered.iter().all(|o| o.starts_with("-UC")), "{offered:?}");
    let device = {
        let q = s.query();
        let enclosure = q
            .table::<ew_schema::MountingSurface>()
            .get(plate)
            .unwrap()
            .enclosure;
        q.table::<ew_schema::Enclosure>().get(enclosure).unwrap().device
    };
    run(
        &mut s,
        "fields.set",
        json!({"kind": "device", "targets": [device.to_string()], "path": "tag.frozen", "value": {"text": "UC1"}}),
    );
    let alike = headings(&s);
    assert_eq!(
        of(&alike, "Rail 1 · +CAB-UC1 mounting plate, page 902"),
        2,
        "{alike:#?}"
    );
    assert_eq!(
        of(&alike, "Rail 1 · +FLD-UC1 mounting plate, page 920"),
        2,
        "{alike:#?}"
    );
}

/// The sample's records changed by `change` (given the IDs of -X1011, -X1021 and -X1031), as a session.
fn sample_changed(
    change: impl FnOnce(&mut Vec<ew_schema::Record>, [ew_ids::Id<ew_schema::Device>; 3]),
) -> Session {
    let (project, mut records, lib) = common::sample_records();
    let strips = {
        let s = common::session_of(project.clone(), records.clone(), lib.clone());
        ["-X1011", "-X1021", "-X1031"].map(|t| device(&s, t).parse().expect("an ID"))
    };
    change(&mut records, strips);
    common::session_of(project, records, lib)
}

/// The rows of the strip `tag` in the assembly lists: its heading, then its items up to the next heading.
fn strip_rows(s: &Session, tag: &str) -> Vec<String> {
    let all = lines(s, "assembly_list");
    let at = all
        .iter()
        // A heading with a comma in it stands in quotes.
        .position(|l| {
            l.starts_with(&format!("heading,+CAB{tag} ")) || l.starts_with(&format!("heading,\"+CAB{tag} "))
        })
        .unwrap_or_else(|| panic!("no heading of {tag}: {all:#?}"));
    let mut rows = vec![all[at].clone()];
    rows.extend(
        all[at + 1..]
            .iter()
            .take_while(|l| !l.starts_with("heading,"))
            .cloned(),
    );
    rows
}

/// The assembly list's heading in each of its forms (doc 13 §6.1): -X1011 put on -X1031's rail right after it owns the one
/// bracket between them as its start bracket, which holds its marker, and -X1031 ends at its end plate, closed by
/// -X1011's bracket; -X1021 turned half round on its rail lists its last
/// terminal first; -X1031 taken off its rail (its placement removed) is on no rail with both its end brackets, and with
/// its terminal SH without a part (no width) its length is "at least".
#[test]
fn the_assembly_heading_says_against_turned_on_no_rail_and_at_least() {
    use ew_schema::{CarrierRef, Record};
    let s = sample_changed(|records, [x1011, x1021, x1031]| {
        let rail2 = records
            .iter()
            .find_map(|r| match r {
                Record::Placement(p) if p.device == x1031 => Some(p.carrier.clone()),
                _ => None,
            })
            .expect("-X1031 on a rail");
        // The rail holds the strips alone.
        records.retain(|r| {
            !matches!(r, Record::Placement(p)
                if p.carrier == rail2 && ![x1011, x1021, x1031].contains(&p.device))
        });
        for r in records.iter_mut() {
            let Record::Placement(p) = r else { continue };
            if p.device == x1031 {
                // -X1031 stands with its end brackets from 0 to 48.2 mm.
                p.pose.t[0] = ew_units::Nm::from_mm(10);
            } else if p.device == x1011 {
                p.carrier = rail2.clone();
                p.pose.t[0] = ew_units::Nm::from_um(48_200);
            } else if p.device == x1021 {
                p.pose.q = ew_units::Quat9::new(0, 0, 0, 1_000_000_000).expect("a half turn");
                p.pose.t[0] = ew_units::Nm::from_mm(270);
            }
        }
        assert!(matches!(rail2, CarrierRef::Carrier(_)));
    });
    // The one bracket between -X1031 and -X1011 is -X1011's start bracket, which holds its marker; -X1031 ends at its
    // end plate and says that -X1011's bracket closes it.
    let x1011 = strip_rows(&s, "-X1011");
    assert!(
        x1011[0].starts_with("heading,+CAB-X1011 · on rail ")
            && x1011[0].contains(" · end bracket against +CAB-X1031 · 5 terminals · ")
            && x1011[0].contains(" mm with its end brackets,"),
        "{x1011:#?}"
    );
    assert!(
        x1011[1].starts_with("data,1,End bracket,,,EW-GEN-EB-1,") && x1011[1].contains(",-X1011,"),
        "its own start bracket with its marker: {x1011:#?}"
    );
    let x1031 = strip_rows(&s, "-X1031");
    assert!(
        x1031[0].contains(" · closed by the end bracket of +CAB-X1011 · ")
            && x1031[0].contains(" mm with its end bracket,"),
        "{x1031:#?}"
    );
    assert!(
        x1031.last().is_some_and(|l| l.contains(",End plate,")),
        "it ends at its end plate: {x1031:#?}"
    );
    let x1021 = strip_rows(&s, "-X1021");
    assert!(
        x1021[0].contains(" · turned, first terminal at the right · 8 terminals · "),
        "{x1021:#?}"
    );
    let terminals: Vec<&str> = x1021
        .iter()
        .filter_map(|l| {
            let cells: Vec<&str> = l.split(',').collect();
            (cells.get(2) == Some(&"Terminal")).then(|| cells[4])
        })
        .collect();
    assert_eq!(terminals, ["8", "7", "6", "5", "4", "3", "2", "1"], "{x1021:#?}");

    let s = sample_changed(|records, [_, _, x1031]| {
        records.retain(|r| !matches!(r, Record::Placement(p) if p.device == x1031));
        for r in records.iter_mut() {
            if let Record::Device(d) = r
                && d.aspects
                    .terminal
                    .as_ref()
                    .is_some_and(|t| t.strip == x1031 && t.designation.as_str() == "SH")
            {
                d.parts.clear();
            }
        }
    });
    let x1031 = strip_rows(&s, "-X1031");
    assert_eq!(
        x1031[0],
        "heading,+CAB-X1031 · not on a rail · 5 terminals · at least 43 mm with its end brackets,,,,,,,,,,",
        "{x1031:#?}"
    );
    assert!(x1031[1].starts_with("data,1,End bracket,"), "{x1031:#?}");
    assert!(
        x1031.last().is_some_and(|l| l.starts_with("data,8,End bracket,")),
        "{x1031:#?}"
    );
    assert!(
        x1031
            .iter()
            .any(|l| l.starts_with("data,7,Terminal,,SH,") && l.contains(",width missing,")),
        "{x1031:#?}"
    );
}

/// A cable of 10001 mm is one piece of 10005 mm in the cut list (cut to 5 mm, once), 10.005 m in total.
#[test]
fn a_cable_with_a_length_is_cut_up_once() {
    use ew_schema::{LengthSource, Record};
    let s = sample_changed(|records, _| {
        let cable = records
            .iter_mut()
            .find_map(|r| match r {
                Record::Device(d) => d
                    .aspects
                    .cable
                    .as_mut()
                    .filter(|c| c.length == LengthSource::Manual(ew_units::Nm::from_mm(10_000))),
                _ => None,
            })
            .expect("a cable of 10 m");
        cable.length = LengthSource::Manual(ew_units::Nm::from_mm(10_001));
    });
    let cut = lines(&s, "cut_list");
    assert!(
        cut.iter().any(|l| l.starts_with("data,EW-GEN-CBL-17,")
            && l.contains(",-101W1,")
            && l.ends_with(",1,10005,10.005,")),
        "{cut:#?}"
    );
}

/// A length that is not known is "length missing" on every list, as the cut list says it (doc 13 §9.3): the 10 m cable
/// -101W1 with its length taken off prints it in the parts list and, alone on its row, in the parts summary, where they
/// printed "0"; beside a cable of its part with a length, the summary prints that length and the piece without one.
#[test]
fn a_cable_without_a_length_says_so_on_every_list() {
    use ew_schema::{LengthSource, Record};
    let take_off = |records: &mut Vec<Record>| {
        let cable = records
            .iter_mut()
            .find_map(|r| match r {
                Record::Device(d) => d
                    .aspects
                    .cable
                    .as_mut()
                    .filter(|c| c.length == LengthSource::Manual(ew_units::Nm::from_mm(10_000))),
                _ => None,
            })
            .expect("a cable of 10 m");
        cable.length = LengthSource::Missing;
    };
    let s = sample_changed(|records, _| take_off(records));
    let row = |kind: &str, number: &str| {
        lines(&s, kind)
            .into_iter()
            .find(|l| l.contains(&format!(",{number},")))
            .unwrap_or_else(|| panic!("no {number} in {kind}"))
    };
    let cut = lines(&s, "cut_list");
    assert!(
        cut.iter()
            .any(|l| l.contains(",-101W1,") && l.contains("length missing")),
        "{cut:#?}"
    );
    assert!(
        row("parts_list", "EW-GEN-CBL-17").starts_with("data,-101W1,length missing,m,"),
        "{}",
        row("parts_list", "EW-GEN-CBL-17")
    );
    assert!(
        row("parts_summary", "EW-GEN-CBL-17").contains(",length missing,m,Generic,EW-GEN-CBL-17,"),
        "{}",
        row("parts_summary", "EW-GEN-CBL-17")
    );
    // A second cable of the part, of 5 m: the summary prints the 5 m and the piece without a length.
    let s = sample_changed(|records, _| {
        let mut twin = records
            .iter()
            .find_map(|r| match r {
                Record::Device(d)
                    if d.aspects
                        .cable
                        .as_ref()
                        .is_some_and(|c| c.length == LengthSource::Manual(ew_units::Nm::from_mm(10_000))) =>
                {
                    Some(d.clone())
                }
                _ => None,
            })
            .expect("a cable of 10 m");
        twin.id = ew_ids::Id::from_uuid(ew_ids::Uuid::from_u128(0x5e47_0000_0000_4000_8000_0000_0000_0f20));
        if let Some(c) = twin.aspects.cable.as_mut() {
            c.length = LengthSource::Manual(ew_units::Nm::from_mm(5_000));
        }
        take_off(records);
        records.push(Record::Device(twin));
    });
    let summary = lines(&s, "parts_summary");
    let row = summary
        .iter()
        .find(|l| l.contains(",EW-GEN-CBL-17,"))
        .expect("the cable's row");
    assert!(
        row.contains(",5 and 1 piece without a length,m,Generic,EW-GEN-CBL-17,"),
        "{row}"
    );
}

/// A wire part of one's own first in the stock: the 2.5 mm² BK wires take it before the generic one, and its rows in
/// the cut list and in the consumables stand among the rows of their size and colour (after those of 0.75 mm², before
/// 2.5 mm² BU), not before every size.
#[test]
fn a_wire_part_row_stands_among_the_rows_of_its_size() {
    let mut s = common::sample();
    let (part, doc) = common::wire_part(0x7201, "WIRE-2.5-BK", "2.5", &json!(["BK"]));
    let mut stock = serde_json::to_value(&s.query().project().settings.workshop.stock).unwrap();
    stock
        .as_array_mut()
        .expect("the stock")
        .insert(0, json!({"copy": part.to_string()}));
    run(&mut s, "workshop.stock", json!({"stock": stock, "copies": [doc]}));
    for (kind, group) in [("cut_list", "heading,Wires,"), ("consumables", "heading,Wire,")] {
        let rows: Vec<String> = lines(&s, kind)
            .into_iter()
            .skip_while(|l| !l.starts_with(group))
            .skip(1)
            .take_while(|l| !l.starts_with("heading,"))
            .collect();
        let part_row = rows
            .iter()
            .position(|l| l.contains("WIRE-2.5-BK"))
            .unwrap_or_else(|| panic!("{kind}: no row of the own part: {rows:#?}"));
        let last_small = rows.iter().rposition(|l| l.contains("0.75 mm²"));
        let blue = rows
            .iter()
            .position(|l| l.contains("2.5 mm², fine-stranded, blue"));
        assert!(
            last_small.is_some_and(|i| i < part_row) && blue.is_some_and(|i| part_row < i),
            "{kind}: {rows:#?}"
        );
    }
}

/// With the datum corner at the bottom right, every block of the assembly lists counts from that corner (doc 13 §6.1):
/// a rail from its right end (-X1011, at 0–48.2 mm from the left end of the 470 mm rail, stands at 421.8–470), a strip's
/// own block from the same end as its rail's (its PE terminal first, L1 last), and the door's devices from the door's
/// right edge (-101Q1's handle, at X 140.2, Y 620 of the 600 mm door from the left, at X 459.8, Y 620).
#[test]
fn the_assembly_lists_count_from_a_datum_corner_on_the_right() {
    let (mut project, records, lib) = common::sample_records();
    project.settings.workshop.datum = Some(ew_schema::Corner::BottomRight);
    let s = common::session_of(project, records, lib);
    let all = lines(&s, "assembly_list");
    let row = |starts: &str| {
        all.iter()
            .find(|l| l.starts_with(starts))
            .unwrap_or_else(|| panic!("no {starts}: {all:#?}"))
            .clone()
    };
    assert!(
        row("heading,\"Rail 1 ").contains("positions from the right end"),
        "{all:#?}"
    );
    let strip = all
        .iter()
        .find(|l| l.contains(",Strip,+CAB-X1011,"))
        .expect("-X1011 on its rail");
    assert!(strip.contains(",391.8–440,"), "{strip}");
    assert!(
        row("heading,+CAB-X1011 ").contains("on rail 1 from 391.8 to 440 mm"),
        "{all:#?}"
    );
    let terminals: Vec<String> = all
        .iter()
        .skip_while(|l| !l.starts_with("heading,+CAB-X1011 "))
        .skip(1)
        .take_while(|l| !l.starts_with("heading,"))
        .filter(|l| l.contains(",Terminal,"))
        .map(|l| l.split(',').nth(4).unwrap_or_default().to_owned())
        .collect();
    assert_eq!(
        (
            terminals.first().map(String::as_str),
            terminals.last().map(String::as_str)
        ),
        (Some("PE"), Some("L1")),
        "{terminals:?}"
    );
    let handle = all
        .iter()
        .find(|l| l.contains(",Device,+CAB-101Q1,") && l.contains("EW-GEN-HDL-1"))
        .expect("the door's handle");
    assert!(handle.contains("X 429.8, Y 620"), "{handle}");
}

/// What is mounted on no rail has its block too (doc 13 §6.1): the mounting plate in its enclosure (the 520 × 720 mm
/// plate centred in the 600 × 800 mm enclosure, 40 mm from each edge), the duct with where it lies, how it stands on the
/// plate and the holes it is fixed in, and the silencers, which mount on the ends of their tubes, under "Mounted on
/// another device". A silencer of one's own (a copy of the part made here, as Parts makes one) stands there the same
/// way: its mount kind decides, not the starter part.
#[test]
fn the_plate_the_duct_and_what_mounts_on_another_device_have_their_place() {
    use ew_schema::{LibCopy, LibDocument, Part, Sha256};
    let mut s = common::sample();
    let all = lines(&s, "assembly_list");
    let find = |all: &[String], starts: &str| {
        all.iter()
            .find(|l| l.starts_with(starts))
            .unwrap_or_else(|| panic!("no {starts}: {all:#?}"))
            .clone()
    };
    let heading = find(&all, "heading,\"-UC1 · Mounting plate, page 902 · ");
    assert!(
        heading.contains("measured from the bottom-left corner of the enclosure, seen from the front"),
        "{heading}"
    );
    let plate = find(&all, "data,,Mounting plate,+CAB-UC1-U1,");
    assert!(plate.contains(",\"X 40–560, Y 40–760\","), "{plate}");
    let duct = find(
        &all,
        "heading,\"Duct 1 · Mounting plate, page 902 · cut to 470 mm · centre line at Y ",
    );
    assert!(
        duct.ends_with(" · 40 mm wide on the plate, 60 mm high\",,,,,,,,,,"),
        "{duct}"
    );
    let row = find(&all, "data,,Duct,,,EW-GEN-DUCT-1,");
    assert!(row.contains("in holes H"), "{row}");
    assert!(
        all.iter()
            .any(|l| l
                == "heading,\"Mounted on another device, on a tube's end or in a port in +CAB\",,,,,,,,,,"),
        "{all:#?}"
    );
    let on_tube = |all: &[String], silencer: &str| {
        all.iter()
            .find(|l| l.contains(&format!(",Device,+CAB{silencer},")))
            .unwrap_or_else(|| panic!("no {silencer}: {all:#?}"))
            .clone()
    };
    for (silencer, port) in [("-201X2", "-201K1:3"), ("-201X3", "-201K1:5")] {
        let r = on_tube(&all, silencer);
        assert!(r.contains(&format!(",on the tube from +CAB{port},")), "{r}");
    }
    // A silencer of one's own on -201X2.
    let x2 = ew_ids::Id::from_uuid(s.resolve_reference("tag:-201X2").expect("-201X2"));
    let q = s.query();
    let old = q.devices().get(x2).expect("-201X2").parts[0].part.copy;
    let mut copy: LibCopy<Part> = LibCopy::clone(q.table::<LibCopy<Part>>().get(old).expect("the part"));
    drop(q);
    let item = ew_ids::Uuid::from_u128(0x5e42_0000_0000_4000_8000_0000_0000_0502);
    copy.item_id = ew_ids::Id::from_uuid(item);
    copy.library_id =
        ew_ids::Id::from_uuid(ew_ids::Uuid::from_u128(0x5e42_0000_0000_4000_8000_0000_0000_0001));
    copy.id = ew_ids::v5::lib_copy_id(copy.library_id.as_uuid(), item);
    copy.item.meta.key = Some("SIL-OWN".parse().unwrap());
    copy.item.part_number = "SIL-OWN".parse().unwrap();
    copy.sha256 = Sha256(ew_format::library_copy_hash(&LibDocument::Part(copy.clone())).unwrap());
    run(
        &mut s,
        "part.assign",
        json!({"devices": [x2.to_string()], "part": copy.id.to_string(),
               "copies": [serde_json::to_value(LibDocument::Part(copy.clone())).unwrap()],
               "mode": "replace", "from": old.to_string()}),
    );
    let own = on_tube(&lines(&s, "assembly_list"), "-201X2");
    assert!(
        own.contains(",SIL-OWN,") && own.contains(",on the tube from +CAB-201K1:3,"),
        "{own}"
    );
}

/// The plate's sides are measured from the enclosure's corner only where the cabinet's own size is known (doc 13 §6.1):
/// measured from the bottom-right corner, the sample's plate stands at X 40–560, Y 40–760; its cabinet set with an
/// enclosure part without a width and a height (as a part of one's own may come) leaves the plate's place unsaid, where
/// it printed the offsets from the left edge as if they were measured from the right.
#[test]
fn the_plate_has_no_place_in_an_enclosure_of_no_known_size() {
    use ew_schema::{LibDocument, Sha256};
    let plate = |lib: Vec<LibDocument>| {
        let (mut project, mut records, _) = common::sample_records();
        project.settings.workshop.datum = Some(ew_schema::Corner::BottomRight);
        // The cabinet set with its part as `lib` holds it: its own size is taken from it on open.
        for r in &mut records {
            if let ew_schema::Record::Enclosure(e) = r {
                e.section = None;
            }
        }
        let s = common::session_of(project, records, lib);
        lines(&s, "assembly_list")
            .into_iter()
            .find(|l| l.starts_with("data,,Mounting plate,+CAB-UC1-U1,"))
            .expect("the plate's row")
    };
    let (_, _, lib) = common::sample_records();
    assert!(
        plate(lib.clone()).contains(",\"X 40–560, Y 40–760\","),
        "{}",
        plate(lib.clone())
    );
    let no_size: Vec<LibDocument> = lib
        .into_iter()
        .map(|d| match d {
            LibDocument::Part(mut copy) if copy.item.part_number.as_str() == "EW-GEN-ENC-1" => {
                let section = copy
                    .item
                    .sections
                    .enclosure
                    .as_mut()
                    .expect("its enclosure section");
                section.width = None;
                section.height = None;
                copy.sha256 = Sha256(ew_format::library_copy_hash(&LibDocument::Part(copy.clone())).unwrap());
                LibDocument::Part(copy)
            }
            other => other,
        })
        .collect();
    let row = plate(no_size);
    assert!(!row.contains("X "), "{row}");
    assert!(row.ends_with(",520,,,in -UC1"), "{row}");
}

/// A gap beside a device without a width is not measured from the page's placeholder (doc 13 §6.1): the sample's air
/// unit -201X1 given a copy of its part without its mechanical data (as a part of one's own may come), the list says
/// its width is missing and that the place after it is not known.
#[test]
fn a_gap_after_a_device_without_a_width_is_not_known() {
    use ew_schema::{LibCopy, LibDocument, Part, Sha256};
    let mut s = common::sample();
    let x1 = ew_ids::Id::from_uuid(s.resolve_reference("tag:-201X1").expect("-201X1"));
    let q = s.query();
    let old = q.devices().get(x1).expect("-201X1").parts[0].part.copy;
    let mut copy: LibCopy<Part> = LibCopy::clone(q.table::<LibCopy<Part>>().get(old).expect("the part"));
    drop(q);
    let item = ew_ids::Uuid::from_u128(0x5e42_0000_0000_4000_8000_0000_0000_0501);
    copy.item_id = ew_ids::Id::from_uuid(item);
    copy.library_id =
        ew_ids::Id::from_uuid(ew_ids::Uuid::from_u128(0x5e42_0000_0000_4000_8000_0000_0000_0001));
    copy.id = ew_ids::v5::lib_copy_id(copy.library_id.as_uuid(), item);
    copy.item.meta.key = Some("AIR-NO-WIDTH".parse().unwrap());
    copy.item.part_number = "AIR-NO-WIDTH".parse().unwrap();
    copy.item.mech = None;
    copy.sha256 = Sha256(ew_format::library_copy_hash(&LibDocument::Part(copy.clone())).unwrap());
    run(
        &mut s,
        "part.assign",
        json!({"devices": [x1.to_string()], "part": copy.id.to_string(),
               "copies": [serde_json::to_value(LibDocument::Part(copy.clone())).unwrap()],
               "mode": "replace", "from": old.to_string()}),
    );
    let all = lines(&s, "assembly_list");
    let at = all
        .iter()
        .position(|l| l.contains(",Device,+CAB-201X1,"))
        .expect("-201X1 on its rail");
    assert!(all[at].contains("width missing"), "{}", all[at]);
    let next = &all[at + 1];
    assert!(
        next.starts_with("data,,Gap,") && next.ends_with(",after +CAB-201X1: not known"),
        "{next}"
    );
    assert!(!next.contains('–'), "no span: {next}");
}

/// Placed cable glands stand on the assembly list of their surface (doc 13 §6.1): the sample's Bottom lists its
/// placed glands beside its bulkhead fittings (item "Cable gland" / Dutch "Kabelwartel", part, nut width, centre and
/// hole), and a surface carrying only cable glands still gets a surface block.
#[test]
fn placed_cable_glands_are_on_their_surfaces_assembly_list() {
    use ew_schema::Record;
    let s = common::sample();
    let bottom: Vec<String> = lines(&s, "assembly_list")
        .into_iter()
        .skip_while(|l| !l.starts_with("heading,\"Bottom,"))
        .skip(1)
        .take_while(|l| !l.starts_with("heading,"))
        .collect();
    for expected in [
        (
            ",Cable gland,-101W1,,EW-GEN-GLD-M20,",
            ",27,\"X 80, Y 125\",,in hole H1",
        ),
        (
            ",Cable gland,-103W1,,EW-GEN-GLD-M20,",
            ",27,\"X 112, Y 125\",,in hole H2",
        ),
        (
            ",Cable gland,-104W1,,EW-GEN-GLD-M16,",
            ",22,\"X 141.5, Y 125\",,in hole H3",
        ),
    ] {
        assert!(
            bottom
                .iter()
                .any(|l| l.contains(expected.0) && l.ends_with(expected.1)),
            "missing gland row matching {expected:?} in Bottom:\n{bottom:#?}"
        );
    }

    let mut s_nl = common::sample();
    run(
        &mut s_nl,
        "project.settings.set",
        json!({"member": "languages", "value": {"source": "nl-NL"}}),
    );
    let q_nl = s_nl.query();
    let opts_nl = ew_reports::render::RenderOptions {
        lang: ew_derive::print_language(&q_nl),
        ..ew_reports::render::RenderOptions::default()
    };
    let rows_nl = ew_reports::project_rows(&q_nl, &ew_schema::ReportKind::AssemblyList, None)
        .expect("nl-NL assembly_list rows");
    let nl_rendered: Vec<Vec<String>> = rows_nl
        .rows
        .iter()
        .map(|r| {
            r.cells
                .iter()
                .map(|c| ew_reports::render::render(&q_nl, c, &opts_nl))
                .collect()
        })
        .collect();
    assert!(
        nl_rendered
            .iter()
            .any(|r| r.iter().any(|c| c == "Kabelwartel") && r.iter().any(|c| c == "-101W1")),
        "expected Dutch item Kabelwartel for -101W1"
    );
    drop(q_nl);

    // A surface carrying only cable glands (no placed devices) still appears on the assembly list.
    let (project, records, lib) = common::sample_records();
    let bottom_surface = records
        .iter()
        .find_map(|r| match r {
            Record::SurfaceFeature(f) if f.cable.is_some() => Some(f.surface),
            _ => None,
        })
        .expect("a gland feature");
    let only_glands: Vec<Record> = records
        .into_iter()
        .filter(|r| !matches!(r, Record::Placement(p) if matches!(p.carrier, ew_schema::CarrierRef::Surface(sf) if sf == bottom_surface)))
        .collect();
    let s_only = common::session_of(project, only_glands, lib);
    let only_bottom: Vec<String> = lines(&s_only, "assembly_list")
        .into_iter()
        .skip_while(|l| !l.starts_with("heading,\"Bottom,"))
        .skip(1)
        .take_while(|l| !l.starts_with("heading,"))
        .collect();
    assert!(
        only_bottom
            .iter()
            .any(|l| l.contains(",Cable gland,-101W1,,EW-GEN-GLD-M20,")),
        "a surface with only placed cable glands still lists them:\n{only_bottom:#?}"
    );
}

/// An accessory a part brings is on every paper the part is on (doc 13 §6.1): -101W1 given a gland of the person's own
/// (OWN-GLD-1, from a library of his own) that names a locknut of his own (OWN-LKN-1) prints the locknut under its
/// gland's row on the assembly list, with the gland it comes with, the legend of the gland's page lists it, and the
/// parts summary prints the locknut on the pages of its gland; the starter glands' locknuts stand under theirs too.
#[test]
fn a_glands_locknut_stands_under_it_and_on_its_pages() {
    use ew_schema::{LibDocument, Record};
    let own = ew_ids::Uuid::from_u128(0x5e47_0000_0000_4000_8000_0000_0000_0f10);
    let (gland_item, nut_item) = (
        ew_ids::Uuid::from_u128(0x5e47_0000_0000_4000_8000_0000_0000_0f11),
        ew_ids::Uuid::from_u128(0x5e47_0000_0000_4000_8000_0000_0000_0f12),
    );
    let (project, mut records, mut lib) = common::sample_records();
    let starter = |number: &str| {
        lib.iter()
            .find_map(|d| match d {
                LibDocument::Part(c) if c.item.part_number.as_str() == number => Some(c.clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("no {number}"))
    };
    let (mut gland, mut nut) = (starter("EW-GEN-GLD-M20"), starter("EW-GEN-LKN-M20"));
    for (c, item, number) in [
        (&mut gland, gland_item, "OWN-GLD-1"),
        (&mut nut, nut_item, "OWN-LKN-1"),
    ] {
        c.library_id = ew_ids::Id::from_uuid(own);
        c.item_id = ew_ids::Id::from_uuid(item);
        c.id = ew_ids::v5::lib_copy_id(own, item);
        c.item.part_number = number.parse().expect("a part number");
    }
    for a in &mut gland.item.accessories {
        a.part.library = ew_ids::Id::from_uuid(own);
        a.part.item = ew_ids::Id::from_uuid(nut_item);
    }
    let gland_copy = gland.id;
    lib.push(LibDocument::Part(gland));
    lib.push(LibDocument::Part(nut));
    let cable: ew_ids::Id<ew_schema::Device> = {
        let s = common::session_of(project.clone(), records.clone(), lib.clone());
        device(&s, "-101W1").parse().expect("an ID")
    };
    for r in &mut records {
        if let Record::Device(d) = r
            && d.id == cable
        {
            d.gland = Some(ew_schema::PartRef::new(gland_copy));
        }
    }
    let s = common::session_of(project, records, lib);
    let all = lines(&s, "assembly_list");
    let at = all
        .iter()
        .position(|l| l.contains(",Cable gland,-101W1,,OWN-GLD-1,"))
        .unwrap_or_else(|| panic!("no own gland row: {all:#?}"));
    assert!(
        all[at + 1].starts_with("data,,Accessory,,,OWN-LKN-1,") && all[at + 1].ends_with(",with OWN-GLD-1"),
        "the locknut under its gland: {:#?}",
        &all[at..]
    );
    let starter_gland = all
        .iter()
        .position(|l| l.contains(",Cable gland,-104W1,,EW-GEN-GLD-M16,"))
        .expect("the starter gland");
    assert!(
        all[starter_gland + 1].contains(",EW-GEN-LKN-M16,"),
        "{:#?}",
        &all[starter_gland..]
    );
    let legend: Vec<String> = lines(&s, "enclosure_legend")
        .into_iter()
        .skip_while(|l| !l.starts_with("heading,Layout 905"))
        .skip(1)
        .take_while(|l| !l.starts_with("heading,"))
        .collect();
    assert!(
        legend
            .iter()
            .any(|l| l.starts_with("data,") && l.contains(",OWN-LKN-1,")),
        "the gland's page lists its locknut: {legend:#?}"
    );
    let summary = lines(&s, "parts_summary");
    // The Folios cell by its heading: the offered columns follow it.
    let at = summary[0]
        .split(',')
        .position(|h| h == "Folios")
        .expect("a Folios column");
    let folios = |number: &str| {
        let row = summary
            .iter()
            .find(|l| l.contains(&format!(",{number},")))
            .unwrap_or_else(|| panic!("no {number}: {summary:#?}"));
        // The cells of a CSV line, a quoted cell whole.
        let mut cells = vec![String::new()];
        let mut quoted = false;
        for c in row.chars() {
            match c {
                '"' => quoted = !quoted,
                ',' if !quoted => cells.push(String::new()),
                c => cells.last_mut().expect("a cell").push(c),
            }
        }
        cells.get(at).cloned().expect("a Folios cell")
    };
    assert!(!folios("OWN-GLD-1").is_empty(), "{summary:#?}");
    assert_eq!(folios("OWN-LKN-1"), folios("OWN-GLD-1"), "{summary:#?}");
}

/// A layout page shows every piece the assembly list fixes on its rails (doc 12 §5.4): the legend of 902 lists the
/// strips' end plates, as many as the strips' blocks of the assembly list name.
#[test]
fn the_layout_legend_lists_the_end_plates_the_assembly_list_fixes() {
    let s = common::sample();
    let plates = lines(&s, "assembly_list")
        .iter()
        .filter(|l| l.contains(",End plate,,,EW-GEN-EP-1,"))
        .count();
    assert!(plates > 0, "the sample's strips have end plates");
    let legend: Vec<String> = lines(&s, "enclosure_legend")
        .into_iter()
        .skip_while(|l| !l.starts_with("heading,Layout 902"))
        .skip(1)
        .take_while(|l| !l.starts_with("heading,"))
        .collect();
    let row = legend
        .iter()
        .find(|l| l.contains(",EW-GEN-EP-1,"))
        .unwrap_or_else(|| panic!("no end plate row: {legend:#?}"));
    let cells: Vec<&str> = row.split(',').collect();
    assert_eq!(cells[cells.len() - 2], plates.to_string(), "{row}");
}

/// A silencer drawn on a valve terminal's exhaust and joined to it by a line without a tube of its own is screwed into
/// that port (doc 11 §8.2): no cut-list row, no tube markers, no length missing; the silencer is on the parts list and
/// on the assembly list in its port. The sample's silencers, whose lines carry a tube part and a length of their own,
/// stay on their tubes.
#[test]
fn a_silencer_drawn_on_a_port_is_screwed_into_it() {
    use ew_schema::{ConnectionKind, LengthSource, Record};
    let sample = common::sample();
    // The lines of the two silencers.
    let ids: Vec<String> = {
        let silencers = ["-201X2", "-201X3"].map(|t| device(&sample, t));
        let q = sample.query();
        q.connections()
            .iter()
            .filter(|(_, c)| matches!(c.kind, ConnectionKind::Fluid(_)))
            .filter(|(_, c)| {
                [&c.a, &c.b].into_iter().any(|e| {
                    e.function()
                        .and_then(|f| q.functions().get(f)?.device)
                        .is_some_and(|d| silencers.contains(&d.to_string()))
                })
            })
            .map(|(id, _)| id.to_string())
            .collect()
    };
    assert_eq!(ids.len(), 2, "one line to each silencer");
    // The lists name the tubes by their tags.
    let tags = ["-201X2:1", "-201X3:1"].map(|p| format!(",{},", common::tube_at(&sample, p)));
    assert!(
        lines(&sample, "cut_list").iter().any(|l| l.contains(&tags[0])),
        "on a tube of its own it is a tube"
    );
    drop(sample);
    let s = sample_changed(|records, _| {
        for r in records.iter_mut() {
            if let Record::Connection(c) = r
                && ids.contains(&c.id.to_string())
                && let ConnectionKind::Fluid(line) = &mut c.kind
            {
                line.tube = ew_schema::TubeSpec::default();
                line.length = LengthSource::Missing;
            }
        }
    });
    for kind in ["cut_list", "tube_list", "labels"] {
        let rows = lines(&s, kind);
        assert!(
            !rows.iter().any(|l| {
                l.contains("-201X2:1")
                    || l.contains("-201X3:1")
                    || tags.iter().any(|t| l.contains(t.as_str()))
            }),
            "{kind}: {rows:#?}"
        );
    }
    let assembly = lines(&s, "assembly_list");
    assert!(
        assembly
            .iter()
            .any(|l| l.contains(",+CAB-201X2,,EW-GEN-SIL-1,") && l.contains(",in port +CAB-201K1:3,")),
        "{assembly:#?}"
    );
    let parts = lines(&s, "parts_list");
    assert!(
        parts
            .iter()
            .any(|l| l.starts_with("data,+CAB-201X2,1,pc,") && l.contains("EW-GEN-SIL-1")),
        "{parts:#?}"
    );
    let q = s.query();
    let found: Vec<String> = ew_checks::run(&q, &FULL, CheckMode::Release)
        .findings
        .into_iter()
        .map(|f| f.message().to_string())
        .filter(|m| m.contains("-201X2") || m.contains("-201X3"))
        .collect();
    assert!(found.is_empty(), "{found:#?}");
}

/// Tubes with an end in another location (+CAB to +FLD) are cut and fitted on site: `cut_list` and `tube_cut_list`
/// leave them out, while `tube_list` and cabinet tubes remain (doc 13 §9.3).
#[test]
fn site_tubes_are_left_out_of_cut_lists() {
    let s = common::sample();
    let tube_list = lines(&s, "tube_list");
    assert!(
        tube_list.iter().any(|l| l.contains("-201M1")),
        "tube_list keeps +FLD tubes:\n{tube_list:#?}"
    );
    // The lists name the tubes by their tags.
    let named = |port: &str| format!(",{},", common::tube_at(&s, port));
    let site = ["-201M1:A", "-201M1:B", "-201M2:A", "-201M2:B"].map(named);
    for kind in ["cut_list", "tube_cut_list"] {
        let rows = lines(&s, kind);
        assert!(
            !rows.iter().any(|l| site.iter().any(|t| l.contains(t.as_str()))),
            "{kind} must leave +CAB to +FLD tubes out:\n{rows:#?}"
        );
        assert!(
            rows.iter().any(|l| l.contains(&named("-201X2:1"))),
            "{kind} keeps cabinet tubes:\n{rows:#?}"
        );
    }
}

#[test]
fn main_switch_and_its_door_handle_line_up_across_the_cabinet() {
    let s = common::sample();
    let q = s.query();
    let dev_id = q
        .devices()
        .iter()
        .find(|(id, _)| {
            q.get::<ew_derive::DeviceTag>(*id)
                .as_ref()
                .as_ref()
                .is_some_and(|t| t.product == "101Q1")
        })
        .map(|(id, _)| id)
        .expect("-101Q1 device");
    let mut enc: Vec<(ew_units::Pt2, ew_ids::Id<ew_schema::MountingSurface>)> = Vec::new();
    for (_, p) in q.table::<ew_schema::Placement>().iter() {
        if p.device != dev_id {
            continue;
        }
        let geom = q.get::<ew_derive::layout::PlacementGeometry>(p.id);
        let g = geom.as_ref().as_ref().expect("placement geometry");
        let centre = ew_units::Pt2::new(
            ew_units::Nm((g.footprint.min().x.0 + g.footprint.max().x.0) / 2),
            ew_units::Nm((g.footprint.min().y.0 + g.footprint.max().y.0) / 2),
        );
        let at = ew_derive::layout::to_enclosure(&q, g.surface, centre).expect("enclosure coords");
        enc.push((at, g.surface));
    }
    assert_eq!(enc.len(), 2, "expected switch and handle placements: {enc:?}");
    assert_eq!(
        (enc[0].0.x, enc[0].0.y),
        (enc[1].0.x, enc[1].0.y),
        "main switch and door handle must line up in enclosure coordinates: {enc:?}"
    );
}

/// A duct is cut into the pieces it lies in (FR-MFG-030): crossed right through by one duct two, by two ducts three, met
/// at its end one shorter piece; two pieces of one length are one row with the count 2. Its cover is cut to the same
/// pieces, its Length and the assembly list say them, and its metres are the pieces' sum. A rail that a duct crosses
/// stays whole.
#[test]
fn a_crossed_duct_and_its_cover_are_listed_by_the_pieces_they_are_cut_to() {
    const MM: i64 = 1_000_000;
    let mut s = common::sample();
    let (duct_1, plate, part, rail) = {
        let q = s.query();
        let carriers = q.table::<ew_schema::Carrier>();
        let (id, c) = (carriers.iter())
            .find(|(_, c)| c.kind == ew_schema::CarrierKind::Duct)
            .expect("Duct 1");
        let rail = (carriers.iter())
            .find(|(_, r)| r.kind == ew_schema::CarrierKind::Rail && r.path[0].y.0 == 270 * MM)
            .expect("the rail at 270 mm");
        (id, c.surface, c.part.as_ref().map(|p| p.copy), rail.0)
    };
    let draw = |s: &mut Session, path: [[i64; 2]; 2]| {
        let path = path.map(|p| p.map(|x| x * MM));
        let add = AnyCommand {
            name: "layout.carrier.add".into(),
            params: json!({"surface": plate, "kind": "duct", "part": part, "path": path,
                           "params": {"duct": {"width": 40 * MM, "height": 60 * MM}}}),
        };
        let receipt = s.execute(&add).expect("the duct");
        receipt.outcome.primary.expect("the new duct").1.as_uuid()
    };
    // The rows of a carrier: pieces, length and metres, each part's by itself.
    let rows = |s: &Session, c: ew_ids::Uuid| -> Vec<[String; 4]> {
        let q = s.query();
        let set = ew_reports::project_rows(&q, &ew_schema::ReportKind::CutList, None).expect("the cut list");
        let ids: std::collections::BTreeSet<_> = set.rows.iter().map(|r| r.id.to_string()).collect();
        assert_eq!(ids.len(), set.rows.len(), "each row has an ID of its own");
        let cell = |r: &ew_reports::Row, key: &str| {
            let at = set.column(key).expect("a column");
            ew_reports::render::render(&q, &r.cells[at], &Default::default())
        };
        (set.rows.iter())
            .filter(|r| r.sources.iter().any(|x| x.as_uuid() == c))
            .map(|r| ["part_number", "pieces", "piece_length", "total"].map(|k| cell(r, k)))
            .collect()
    };
    let with_cover = |cuts: &[(&str, &str, &str)]| -> Vec<[String; 4]> {
        (cuts.iter())
            .flat_map(|(n, mm, m)| {
                ["EW-GEN-DUCT-1", "EW-GEN-COV-40"].map(|p| [p, n, mm, m].map(str::to_owned))
            })
            .collect()
    };
    let note = |s: &Session, c: ew_ids::Uuid| {
        let sheet = s.property_sheet(&[c]);
        (sheet.sections.iter().flat_map(|x| &x.rows))
            .find(|r| r.key == "carrier/derived.length")
            .and_then(|r| r.note.as_ref().map(ew_api::Text::english))
    };
    let duct = draw(&mut s, [[10, 100], [480, 100]]);
    /// Where other ducts cross it, its rows (count, length, metres) and the lengths its words name.
    type Case<'a> = (&'a [i64], &'a [(&'a str, &'a str, &'a str)], Option<&'a str>);
    let cases: [Case<'_>; 5] = [
        (&[], &[("1", "470", "0.47")], None),
        (
            &[180],
            &[("1", "150", "0.15"), ("1", "280", "0.28")],
            Some("150 and 280"),
        ),
        (&[245], &[("2", "215", "0.43")], Some("2 × 215")),
        (
            &[130, 320],
            &[("1", "100", "0.1"), ("1", "150", "0.15"), ("1", "140", "0.14")],
            Some("100, 150 and 140"),
        ),
        (&[480], &[("1", "450", "0.45")], Some("450")),
    ];
    for (across, cuts, said) in cases {
        for x in across {
            draw(&mut s, [[*x, 40], [*x, 160]]);
        }
        assert_eq!(rows(&s, duct), with_cover(cuts), "crossed at {across:?}");
        let words = said.map(|mm| format!("Cut to {mm} mm where ducts meet"));
        assert_eq!(note(&s, duct), words, "crossed at {across:?}");
        let heading = said.map_or("cut to 470 mm ·".to_owned(), |mm| {
            format!("cut to {mm} mm where ducts meet ·")
        });
        assert!(
            lines(&s, "assembly_list")
                .iter()
                .any(|l| l.contains("at Y 100 mm, from X 10 to 480 mm") && l.contains(&heading)),
            "{heading}: {:#?}",
            lines(&s, "assembly_list")
        );
        for _ in across {
            s.undo(&ew_api::Origin::Gui).expect("undo");
        }
    }
    assert_eq!(rows(&s, duct_1.as_uuid()), with_cover(&[("1", "470", "0.47")]));
    draw(&mut s, [[245, 200], [245, 340]]);
    let whole = ["EW-GEN-RAIL-1", "1", "470", "0.47"].map(str::to_owned);
    assert_eq!(rows(&s, rail.as_uuid()), [whole], "a rail is never cut by a duct");
}

/// An added part without a placement of its own (such as a person's own contact block made in Parts, with no mount kind)
/// stands in the assembly list under its device and in the mounting plate's legend with its device's tag, just as the
/// parts list names it. A door device's added part does the same on the door's legend and surface block, and an added
/// part that mounts on its own (rail-mounted) is not duplicated under the device's own row.
#[test]
fn an_added_part_without_its_own_placement_stands_in_assembly_list_and_legend() {
    use ew_schema::{LibCopy, LibDocument, Part, Sha256};

    let mut s = common::sample();
    let k1 = device(&s, "-102F1");
    // A person's own contact block made in Parts: no mech / mount_kind.
    let (own_id, mut doc) = common::own_breaker(&s, "11");
    let mut copy: LibCopy<Part> = match LibDocument::from_value(doc.clone()).expect("a part document") {
        LibDocument::Part(p) => p,
        _ => unreachable!(),
    };
    copy.item.part_number = "OWN-CB-11".parse().unwrap();
    copy.item.description = ew_mltext::MlText::neutral("Own contact block 1 NO + 1 NC");
    copy.item.mech = None;
    copy.sha256 = Sha256(ew_format::library_copy_hash(&LibDocument::Part(copy.clone())).unwrap());
    doc = serde_json::to_value(LibDocument::Part(copy)).unwrap();

    run(
        &mut s,
        "part.assign",
        json!({"devices": [k1], "part": own_id, "copies": [doc]}),
    );
    // Also add a rail-mounted added part (mounts on its own -> waits in Unplaced, not fitted on -102F1's own row).
    let mcb = self::copy(&s, "EW-GEN-MCB-4");
    run(&mut s, "part.assign", json!({"devices": [k1], "part": mcb}));

    let assembly = lines(&s, "assembly_list");
    let added_row = assembly
        .iter()
        .find(|l| l.contains("OWN-CB-11"))
        .unwrap_or_else(|| panic!("expected OWN-CB-11 in assembly_list:\n{}", assembly.join("\n")));
    assert!(
        added_row.contains("Added part")
            && added_row.contains("-102F1")
            && added_row.contains("on +CAB-102F1"),
        "{added_row}"
    );
    // The rail-mounted added part waits in Unplaced ("place missing"), never as an Added part row on the rail.
    assert!(
        !assembly
            .iter()
            .any(|l| l.contains("Added part") && l.contains("EW-GEN-MCB-4")),
        "{assembly:#?}"
    );

    let legend = lines(&s, "enclosure_legend");
    let legend_row = legend
        .iter()
        .find(|l| l.contains("OWN-CB-11"))
        .unwrap_or_else(|| panic!("expected OWN-CB-11 in enclosure_legend:\n{}", legend.join("\n")));
    assert!(
        legend_row.contains("-102F1") && legend_row.contains("Own contact block 1 NO + 1 NC"),
        "{legend_row}"
    );
    assert!(
        !legend
            .iter()
            .any(|l| l.contains("-102F1") && l.contains("EW-GEN-MCB-4")),
        "unplaced rail-mounted added part must not stand in legend for -102F1: {legend:#?}"
    );
    // And on a door device (surface placement without a rail): same rule in surface_block and door legend.
    let s1 = device(&s, "-102S1");
    run(&mut s, "part.assign", json!({"devices": [s1], "part": own_id}));
    let assembly = lines(&s, "assembly_list");
    assert!(
        assembly.iter().any(|l| l.contains("Added part")
            && l.contains("-102S1")
            && l.contains("OWN-CB-11")
            && l.contains("on +CAB-102S1")),
        "expected OWN-CB-11 under door device -102S1:\n{}",
        assembly.join("\n")
    );
    let legend = lines(&s, "enclosure_legend");
    assert!(
        legend
            .iter()
            .any(|l| l.contains("-102S1") && l.contains("OWN-CB-11")),
        "expected OWN-CB-11 in door legend for -102S1:\n{}",
        legend.join("\n")
    );
}

/// Every cabinet owner — a device with a part of its own, a device without one (placed and not placed), an enclosure,
/// a mounting plate, a terminal strip and a single terminal — lists a part added with Add part… ONCE in the assembly
/// list, once in the legend where the owner is on a plate, and with the same count as the parts list.
#[test]
fn an_added_part_stands_once_for_every_cabinet_owner() {
    use ew_schema::{LibCopy, LibDocument, Part, Sha256};

    enum Case {
        DeviceWithPart,
        DeviceWithoutPartUnplaced,
        DeviceWithoutPartPlaced,
        DeviceWithoutPartBarePlacement,
        Enclosure,
        Plate,
        Strip,
        Terminal,
    }

    let own_part = |s: &Session, suffix: &str, number: &str, desc: &str| {
        let (id, doc) = common::own_breaker(s, suffix);
        let mut copy: LibCopy<Part> = match LibDocument::from_value(doc).expect("part doc") {
            LibDocument::Part(p) => p,
            _ => unreachable!(),
        };
        copy.item.part_number = number.parse().unwrap();
        copy.item.description = ew_mltext::MlText::neutral(desc);
        copy.item.mech = None;
        copy.sha256 = Sha256(ew_format::library_copy_hash(&LibDocument::Part(copy.clone())).unwrap());
        (id, serde_json::to_value(LibDocument::Part(copy)).unwrap())
    };

    let cases = [
        (
            Case::DeviceWithPart,
            "device with a part",
            "-102F1",
            "OWN-BLK-1",
            1usize,
        ),
        (
            Case::DeviceWithoutPartUnplaced,
            "device without a part (unplaced)",
            "-102F1",
            "OWN-BLK-2",
            0,
        ),
        (
            Case::DeviceWithoutPartPlaced,
            "device without a part (placed)",
            "-102F1",
            "OWN-BLK-3",
            1,
        ),
        (
            Case::DeviceWithoutPartBarePlacement,
            "device without a part (bare placement)",
            "-102F1",
            "OWN-BLK-4",
            0,
        ),
        (Case::Enclosure, "enclosure", "-UC1", "OWN-LCK-5", 1),
        (Case::Plate, "mounting plate", "-UC1-U1", "OWN-FAN-6", 1),
        (Case::Strip, "terminal strip", "-X1011", "OWN-TAG-7", 1),
        (Case::Terminal, "terminal", "-X1011:L1", "OWN-COV-8", 1),
    ];

    for (idx, (case, label, tag, number, want_legend)) in cases.into_iter().enumerate() {
        let mut s = common::sample();
        let owner = device(&s, tag);
        let suffix = (idx + 1).to_string();
        let (part_id, doc) = own_part(&s, &suffix, number, &format!("Own part {number}"));
        match case {
            Case::DeviceWithoutPartUnplaced => {
                let dev_id: ew_ids::Id<ew_schema::Device> = owner.parse().unwrap();
                let pl = s
                    .query()
                    .idx()
                    .placements_of_device(dev_id)
                    .next()
                    .expect("placement of -102F1");
                run(&mut s, "layout.remove", json!({"placement": pl.as_uuid()}));
                run(
                    &mut s,
                    "fields.set",
                    json!({"kind": "device", "targets": [owner], "path": "parts", "value": []}),
                );
                run(
                    &mut s,
                    "part.assign",
                    json!({"devices": [owner], "part": part_id, "copies": [doc]}),
                );
            }
            Case::DeviceWithoutPartPlaced => {
                let dev_id: ew_ids::Id<ew_schema::Device> = owner.parse().unwrap();
                let (pl_id, carrier, pose) = {
                    let q = s.query();
                    let pl_id = q
                        .idx()
                        .placements_of_device(dev_id)
                        .next()
                        .expect("placement of -102F1");
                    let pl = q.table::<ew_schema::Placement>().get(pl_id).unwrap();
                    (pl_id, pl.carrier.clone(), pl.pose)
                };
                run(&mut s, "layout.remove", json!({"placement": pl_id.as_uuid()}));
                run(
                    &mut s,
                    "fields.set",
                    json!({"kind": "device", "targets": [owner], "path": "parts", "value": []}),
                );
                run(
                    &mut s,
                    "part.assign",
                    json!({"devices": [owner], "part": part_id, "copies": [doc]}),
                );
                run(
                    &mut s,
                    "layout.place",
                    json!({"device": owner, "carrier": carrier, "pose": pose, "mode": "push"}),
                );
            }
            Case::DeviceWithoutPartBarePlacement => {
                run(
                    &mut s,
                    "fields.set",
                    json!({"kind": "device", "targets": [owner], "path": "parts", "value": []}),
                );
                run(
                    &mut s,
                    "part.assign",
                    json!({"devices": [owner], "part": part_id, "copies": [doc]}),
                );
            }
            Case::DeviceWithPart | Case::Enclosure | Case::Plate | Case::Strip | Case::Terminal => {
                run(
                    &mut s,
                    "part.assign",
                    json!({"devices": [owner], "part": part_id, "copies": [doc]}),
                );
            }
        }

        let bom_rows: Vec<String> = lines(&s, "parts_summary")
            .into_iter()
            .filter(|l| l.contains(&format!(",{number},")))
            .collect();
        assert_eq!(bom_rows.len(), 1, "{label}: parts_summary {bom_rows:#?}");
        let bom_qty = bom_rows[0].split(',').nth(2).unwrap_or("");
        assert_eq!(bom_qty, "1", "{label}: parts_summary qty in {}", bom_rows[0]);

        let asm_rows: Vec<String> = lines(&s, "assembly_list")
            .into_iter()
            .filter(|l| l.contains(&format!(",{number},")))
            .collect();
        assert_eq!(
            asm_rows.len(),
            1,
            "{label}: expected {number} once in assembly_list, got:\n{}",
            asm_rows.join("\n")
        );

        let leg_rows: Vec<String> = lines(&s, "enclosure_legend")
            .into_iter()
            .filter(|l| l.contains(&format!(",{number},")))
            .collect();
        assert_eq!(
            leg_rows.len(),
            want_legend,
            "{label}: expected {number} {want_legend}× in enclosure_legend, got:\n{}",
            leg_rows.join("\n")
        );
    }
}

/// The cut list's "Order m" column belongs to tube order rows alone: a project with tubes prints it, and an
/// electrical-only project without tubes leaves the empty column out.
#[test]
fn the_cut_list_omits_order_m_when_the_project_has_no_tubes() {
    use ew_schema::{ConnectionKind, Record};

    let with_tubes = common::sample();
    assert!(
        lines(&with_tubes, "cut_list")[0].contains(",Order m"),
        "project with tubes keeps Order m: {}",
        lines(&with_tubes, "cut_list")[0]
    );
    let without_tubes = sample_changed(|records, _| {
        records.retain(|r| !matches!(r, Record::Connection(c) if matches!(c.kind, ConnectionKind::Fluid(_))));
    });
    let header = &lines(&without_tubes, "cut_list")[0];
    assert!(
        !header.contains("Order m"),
        "electrical-only cut list must omit empty Order m column: {header}"
    );
    assert!(header.ends_with(",Total m"), "{header}");
}
