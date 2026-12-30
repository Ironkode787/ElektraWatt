// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! EPLAN part data through the host (doc 14 §5.2, §5.3): an EDZ for a held part updates the project's copy
//! through a previewed command that lists the changed fields, the library write, the function-definition table.
//! The held part is Phoenix Contact's power supply 2904602, which the synthetic EDZ describes: the sample's power
//! supply -101G1 is given a copy of it in the test.

use crate::common::{self, Dir};

use std::collections::BTreeMap;
use std::path::Path;

use ew_api::catalog::{CatalogError, ImportInput};
use ew_api::eplan::{self, FndefMap};
use ew_api::import::Said;
use ew_api::library::{LibraryTiers, Registry};
use ew_api::{Session, SessionOptions};
use ew_ids::{Id, Uuid};
use ew_schema::starter;
use ew_schema::{LibDocument, LibRef};
use serde_json::json;

/// A synthetic EDZ of the repository's own making (`ew-import-eplan`'s fixtures): the part 2904602.
fn fixture(name: &str) -> ImportInput {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../ew-import-eplan/tests/fixtures")
        .join(name);
    ImportInput::new(
        name,
        std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display())),
    )
    .unwrap()
}

/// A library copy of `doc` with its hash.
fn copy(mut doc: serde_json::Value) -> LibDocument {
    let hash = ew_format::library_copy_hash(&LibDocument::from_value(doc.clone()).unwrap()).unwrap();
    doc["sha256"] = json!(ew_schema::Sha256(hash).to_string());
    LibDocument::from_value(doc).unwrap()
}

/// The sample with a project copy (version 1.0.0) of Phoenix Contact's power supply 2904602 and of its maker: a
/// description, two technical data and the potential roles of its seven CPs. The sample's power supply -101G1 uses it
/// in place of its generic part.
fn with_held_2904602() -> Session {
    with_held_2904602_of(&[0, 1, 2, 3, 4, 5, 6])
}

/// The same, its one piece naming the pins `cps` alone.
fn with_held_2904602_of(cps: &[u16]) -> Session {
    const STARTER: &str = "d76f5765-c456-5393-935c-4cec32a87b01";
    // Replaced by the copy's own hash in `copy`.
    const PLACEHOLDER: &str = "sha256:0000000000000000000000000000000000000000000000000000000000000000";
    // The copy identities v5(NS_LIBCOPY, library_id ‖ item_id).
    let part: Uuid = "68075c2c-1eed-5753-8749-88e37b4496d5".parse().unwrap();
    let maker: Uuid = "bd612847-36e1-5b4e-a47a-bd9b685fe3c4".parse().unwrap();
    let (project, mut records, mut lib) = common::sample_records();
    let generic = lib
        .iter()
        .find_map(|d| match d {
            LibDocument::Part(p) if p.item.part_number.as_str() == "EW-GEN-PSU-1" => Some(p.id),
            _ => None,
        })
        .expect("the sample's generic power supply");
    let fndef = lib
        .iter()
        .find_map(|d| match d {
            LibDocument::Fndef(f)
                if f.item
                    .meta
                    .key
                    .as_ref()
                    .is_some_and(|k| k.as_str() == "ew.fn.psu-ac-dc") =>
            {
                Some(f.clone())
            }
            _ => None,
        })
        .expect("the power supply's FnDef");
    lib.push(copy(json!({
        "$k": "manufacturer", "id": maker.to_string(), "library_id": STARTER,
        "item_id": "c7cc7426-9bee-56de-807e-d6db02ca0d01", "version": "1.0.0", "sha256": PLACEHOLDER,
        "key": "Phoenix Contact", "name": "Phoenix Contact"
    })));
    lib.push(copy(json!({
        "$k": "part", "id": part.to_string(), "library_id": STARTER,
        "item_id": "801e4bf5-b638-575e-81cb-175e0345d825", "version": "1.0.0", "sha256": PLACEHOLDER,
        "meta": {"key": "2904602"},
        "manufacturer": {"library": STARTER, "item": "c7cc7426-9bee-56de-807e-d6db02ca0d01", "version_req": "*"},
        "part_number": "2904602",
        "description": "Power supply 1 AC / DC",
        "tech_data": [
            {"key": "output_voltage", "value": {"value": "24", "unit": "V"}},
            {"key": "rated_current", "value": {"value": "20", "unit": "A"}}
        ],
        "cp_pattern": [
            {"idx": 0, "designation": "L", "potential_role": "l"},
            {"idx": 1, "designation": "N", "potential_role": "n"},
            {"idx": 2, "designation": "PE", "potential_role": "pe"},
            {"idx": 3, "designation": "+", "potential_role": "l_plus"},
            {"idx": 4, "designation": "+", "potential_role": "l_plus"},
            {"idx": 5, "designation": "−", "potential_role": "m"},
            {"idx": 6, "designation": "−", "potential_role": "m"}
        ],
        "function_template": [{
            "fndef": {"library": fndef.library_id.to_string(), "item": fndef.item_id.to_string(),
                "version_req": "^0.1", "key": "ew.fn.psu-ac-dc"},
            "main": true, "cps": cps
        }],
        "mech": {"width": 70000000, "height": 130000000, "depth": 125000000, "mount_kind": "ts35x7_5"}
    })));
    for r in &mut records {
        if let ew_schema::Record::Device(d) = r {
            for u in &mut d.parts {
                if u.part.copy == generic {
                    u.part.copy = Id::from_uuid(part);
                }
            }
        }
    }
    common::session_of(project, records, lib)
}

fn held_part(s: &Session, number: &str) -> ew_schema::LibCopy<ew_schema::Part> {
    let q = s.query();
    q.parts()
        .iter()
        .find(|(_, c)| c.item.part_number.as_str() == number)
        .map(|(_, c)| (**c).clone())
        .expect("a held part")
}

/// An EDZ for the held part 2904602 updates the project's copy through a previewed `library.update` that
/// lists the changed fields and the device that uses the part; what the EDZ does not carry stays; nothing changes
/// before the commit; the commit is one undo step.
#[test]
fn an_edz_updates_the_held_part_copy_through_a_previewed_command_listing_the_changed_fields() {
    let mut s = with_held_2904602();
    let before = held_part(&s, "2904602");
    let import = s
        .eplan_parts(&fixture("synthetic-psu-7z.edz"), &FndefMap::shipped(), None)
        .unwrap();
    let updates = s.update_parts_from_import(&import).unwrap();
    assert_eq!(updates.matched.len(), 1);
    assert!(updates.unmatched.is_empty() && updates.ambiguous.is_empty());
    let plan = updates.plan.expect("the copy differs");
    // The card's field diff.
    let [copy] = plan.copies.as_slice() else {
        panic!("one copy")
    };
    let fields: Vec<&str> = copy.fields.iter().map(|f| f.member.as_str()).collect();
    for changed in ["description", "free_props", "mech", "meta"] {
        assert!(fields.contains(&changed), "{changed} in {fields:?}");
    }
    assert!(
        !fields.contains(&"tech_data") && !fields.contains(&"function_template"),
        "{fields:?}"
    );
    assert_eq!((copy.from.as_str(), copy.to.as_str()), ("1.0.0", "1.0.1"));
    assert_eq!(plan.devices.len(), 1);
    // A preview: the model is as it was until the commit.
    assert_eq!(held_part(&s, "2904602"), before);
    let preview = s.preview(&plan.command).unwrap();
    s.commit(preview).unwrap();
    let after = held_part(&s, "2904602");
    assert_eq!(after.version, "1.0.1");
    assert_eq!(
        serde_json::to_value(&after.item.description).unwrap(),
        json!({"de-DE": "Stromversorgung, 1-phasig", "en-US": "Power supply, single phase"})
    );
    // Kept: the technical data and the pins' potential roles, which the file does not carry.
    assert_eq!(after.item.tech_data, before.item.tech_data);
    let roles = |p: &ew_schema::LibCopy<ew_schema::Part>| -> Vec<_> {
        p.item
            .cp_pattern
            .iter()
            .map(|c| (c.idx, c.designation.clone(), c.potential_role.clone()))
            .collect()
    };
    assert_eq!(roles(&after), roles(&before));
    assert!(after.item.meta.foreign_terms);
    assert!(after.item.extra.contains_key("eplan.accessories"));
    s.undo(&ew_api::Origin::Gui).unwrap();
    assert_eq!(held_part(&s, "2904602"), before);
    // The same file again changes nothing more than its provenance: a second preview lists no copy once committed.
}

/// Parts of the file that the project holds no copy of are listed and never created.
#[test]
fn parts_the_project_does_not_hold_are_listed_not_created() {
    let s = common::sample();
    let xml = r#"<partsmanagement>
        <part P_ARTICLE_PARTNR="9999-X" P_ARTICLE_MANUFACTURER="Acme" P_ARTICLE_DESCR1="Gadget"/></partsmanagement>"#;
    let input = ImportInput::new("p.xml", xml.as_bytes().to_vec()).unwrap();
    let import = s.eplan_parts(&input, &FndefMap::shipped(), None).unwrap();
    let updates = s.update_parts_from_import(&import).unwrap();
    assert!(updates.plan.is_none() && updates.matched.is_empty());
    assert_eq!(updates.unmatched, ["9999-X"]);
    assert!(
        s.query()
            .parts()
            .iter()
            .all(|(_, c)| c.item.part_number.as_str() != "9999-X")
    );
}

/// The part number alone does not make a match: another manufacturer's part of the same number is a part the project
/// does not hold, the held manufacturer's is the copy.
#[test]
fn a_part_number_of_another_manufacturer_is_not_the_projects_copy() {
    let s = with_held_2904602();

    let xml = |maker: &str| {
        let xml = format!(
            r#"<partsmanagement><part P_ARTICLE_PARTNR="2904602" P_ARTICLE_MANUFACTURER="{maker}"
                P_ARTICLE_DESCR1="Gadget"/></partsmanagement>"#
        );
        let input = ImportInput::new("p.xml", xml.into_bytes()).unwrap();
        let import = s.eplan_parts(&input, &FndefMap::shipped(), None).unwrap();
        s.update_parts_from_import(&import).unwrap()
    };
    let other = xml("Acme");
    assert!(other.matched.is_empty() && other.plan.is_none(), "{other:?}");
    assert_eq!(other.unmatched, ["2904602"]);
    let held = xml("Phoenix Contact");
    assert_eq!(held.matched.len(), 1, "{held:?}");
    assert!(held.unmatched.is_empty() && held.ambiguous.is_empty());
}

/// A library write: the parts of an EDZ go into a user library with their provenance and the vendor terms; a second
/// import of the same file writes nothing; a changed part under its held version is refused unless it is bumped.
#[test]
fn an_edz_is_written_into_a_library_and_a_changed_part_needs_a_bump() {
    let root = Dir(ew_testdir::fresh_dir("eplan-library"));
    let tiers = LibraryTiers {
        company: vec![root.0.join("company")],
        ..common::tiers(&root.0)
    };
    let mut reg = Registry::open(&tiers).unwrap();
    let lib = reg
        .create(
            &root.0.join("company").join("mine.ewlib"),
            "mine",
            "Mine",
            "NOASSERTION",
        )
        .unwrap();
    let edz = fixture("synthetic-psu-zip.edz");
    let write = (None, false, false);
    let first = eplan::import_into_library(&mut reg, lib, &edz, &FndefMap::shipped(), write, true).unwrap();
    assert_eq!(first.import.counts().new, 1);
    assert_eq!(
        first.write.as_ref().map(|w| w.added.len()),
        Some(2),
        "the part and its manufacturer"
    );
    assert_eq!(
        first.import.report.entries[0].code.number(),
        201,
        "the notice is logged first"
    );
    let part = match &first.import.parts[0] {
        LibDocument::Part(p) => p.clone(),
        _ => unreachable!(),
    };
    assert!(part.item.meta.foreign_terms);
    assert!(
        part.item
            .meta
            .sources
            .iter()
            .any(|s| s.contains("synthetic-psu-zip.edz"))
    );
    let again = eplan::import_into_library(&mut reg, lib, &edz, &FndefMap::shipped(), write, false).unwrap();
    assert_eq!(again.import.counts().unchanged, 1);
    // The same part with another description: refused under the held version, written bumped.
    let xml = r#"<part P_ARTICLE_PARTNR="2904602" P_ARTICLE_MANUFACTURER="Phoenix Contact" P_ARTICLE_DESCR1="Power supply, new">
        <functiontemplate connectionDesignation="L&#10;N" functiondefcategory="2" functiondefgroup="1" functiondefid="1"/></part>"#;
    let edited = ImportInput::new("2904602.xml", xml.as_bytes().to_vec()).unwrap();
    let refused = eplan::import_into_library(&mut reg, lib, &edited, &FndefMap::shipped(), write, false);
    assert!(matches!(refused, Err(CatalogError::NeedsBump(_))));
    let bumped = eplan::import_into_library(
        &mut reg,
        lib,
        &edited,
        &FndefMap::shipped(),
        (None, true, false),
        false,
    )
    .unwrap();
    assert_eq!(bumped.import.counts().updated, 1);

    // A user adds technical data to the held part; a later import of other EPLAN data keeps it.
    let held = |reg: &Registry| match reg
        .resolve(&LibRef {
            library: Id::from_uuid(lib),
            item: Id::from_uuid(part.item_id.as_uuid()),
            version_req: "*".into(),
            extra: Default::default(),
        })
        .unwrap()
    {
        LibDocument::Part(p) => p,
        _ => unreachable!(),
    };
    let mut mine = held(&reg);
    mine.item.tech_data.insert(
        serde_json::from_value(json!({"key": "i_out", "value": {"value": "10", "unit": "A"}})).unwrap(),
    );
    mine.version = "1.0.2".into();
    reg.write(lib, &[LibDocument::Part(mine)]).unwrap();
    let xml = xml.replace("Power supply, new", "Power supply, newest");
    let newest = ImportInput::new("2904602.xml", xml.into_bytes()).unwrap();
    let done = eplan::import_into_library(
        &mut reg,
        lib,
        &newest,
        &FndefMap::shipped(),
        (None, true, false),
        false,
    )
    .unwrap();
    assert_eq!(done.import.counts().updated, 1);
    let after = held(&reg);
    assert_eq!(after.version, "1.0.3");
    assert!(
        serde_json::to_string(&after.item.description)
            .unwrap()
            .contains("newest"),
        "the file's description"
    );
    assert!(
        after.item.tech_data.iter().any(|t| t.key.as_str() == "i_out"),
        "the user's technical data stays"
    );
}

fn report(name: &str, text: &str, preset: &str) -> ew_api::import::ImportBatch {
    let map = eplan::report_presets().remove(preset).expect("a shipped preset");
    let input = ImportInput::new(name, text.as_bytes().to_vec()).unwrap();
    eplan::report_batch(&input, &map, preset).unwrap()
}

/// FR-IMP-029: a terminal diagram becomes strips and terminals (rising levels of one designation folded, EW-IMP-207;
/// an unmapped column reported, EW-IMP-206), a connection list joins the terminals it names and drops an end that is
/// none; the records make a valid project, and a newer export of the list is the same records plus the new ones.
#[test]
fn a_report_spreadsheet_becomes_a_project_without_drawings_and_a_newer_export_updates_in_place() {
    use ew_schema::Record;
    let diagram = "Terminal strip;Terminal;Level;Part number;Remark\n-X1;1;1;;a\n-X1;2;1;;b\n-X1;2;2;;b\n-X1;PE;1;;\n-X2;1;1;;\n";
    let batch = report("terminals.csv", diagram, "terminals-en");
    let terminals: Vec<_> = batch
        .records
        .iter()
        .filter_map(|r| match r {
            Record::Device(d) => d.aspects.terminal.clone(),
            _ => None,
        })
        .collect();
    assert_eq!(terminals.len(), 4, "X1:1, X1:2 (two levels), X1:PE, X2:1");
    assert_eq!(
        terminals
            .iter()
            .map(|t| t.strip)
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
        2
    );
    assert!(terminals.iter().any(|t| t.levels.len() == 2));
    assert!(
        terminals.iter().all(|t| !t.rail_bonded),
        "a report says nothing of the rail"
    );
    let code = |n: u16| {
        batch
            .report
            .entries
            .iter()
            .filter(|e| e.code.number() == n)
            .count()
    };
    assert_eq!((code(206), code(207)), (1, 1));
    assert!(ew_api::import::session_from_batch(&batch, SessionOptions::default()).is_ok());
    // The connection list: one wire between two terminals, one with an end no terminal answers... the second end is
    // a device pin and joins no terminal.
    let wires = "Source;Target\n-X1:1;-X2:1\n-X1:2;-K1:A1\n";
    let batch = report("wires.csv", wires, "connections-en");
    let connections = batch
        .records
        .iter()
        .filter(|r| matches!(r, Record::Connection(_)))
        .count();
    assert_eq!(connections, 1);
    assert!(
        batch.report.entries.iter().any(|e| e.code.number() == 3),
        "the dropped end is said"
    );
    assert!(ew_api::import::session_from_batch(&batch, SessionOptions::default()).is_ok());
    // A newer export: the old records keep their IDs.
    let newer = report("terminals.csv", &format!("{diagram}-X2;2;1;;\n"), "terminals-en");
    let ids = |b: &ew_api::import::ImportBatch| -> std::collections::BTreeSet<_> {
        b.records.iter().filter_map(|r| r.id()).collect()
    };
    let (old, new) = (ids(&batch_of(diagram)), ids(&newer));
    assert!(old.is_subset(&new) && new.len() > old.len());
    // A column of the mapping that the table lacks refuses the file in words.
    let map = eplan::report_presets().remove("terminals-de").unwrap();
    let input = ImportInput::new("terminals.csv", diagram.as_bytes().to_vec()).unwrap();
    assert!(eplan::report_batch(&input, &map, "terminals-de").is_err());
}

fn batch_of(diagram: &str) -> ew_api::import::ImportBatch {
    report("terminals.csv", diagram, "terminals-en")
}

/// What a report import leaves out is said, and what the map names is read: a terminal listed twice, a level that is
/// no number, the part of a terminal; an optional column the table lacks is a finding, not a refusal; a connection
/// list names a terminal once per connection and that is no finding.
#[test]
fn a_report_import_says_what_it_leaves_out_and_reads_what_the_map_names() {
    use ew_schema::Record;
    let messages = |b: &ew_api::import::ImportBatch| -> Vec<String> {
        b.report
            .entries
            .iter()
            .map(|e| ew_api::import::said_by_default(&e.say))
            .collect()
    };
    let diagram = "Terminal strip;Terminal;Level;Part number\n-X1;1;1;P-1\n-X1;2;x;\n-X1;1;1;P-1\n";
    let batch = report("terminals.csv", diagram, "terminals-en");
    let text = messages(&batch);
    assert!(
        text.iter()
            .any(|m| m.contains("-X1:1") && m.contains("listed twice")),
        "{text:?}"
    );
    assert!(
        text.iter().any(|m| m.contains("“x”") && m.contains("Level 1")),
        "{text:?}"
    );
    let parts: Vec<_> = batch
        .records
        .iter()
        .filter_map(|r| match r {
            Record::Device(d) => d.extra.get("eplan.part").cloned(),
            _ => None,
        })
        .collect();
    assert_eq!(
        parts,
        [json!("P-1")],
        "the part column of a terminal diagram is read"
    );

    // The part column is named by the mapping and not in the table: the rest is imported.
    let batch = report(
        "terminals.csv",
        "Terminal strip;Terminal;Level\n-X1;1;1\n",
        "terminals-en",
    );
    let text = messages(&batch);
    assert!(
        text.iter()
            .any(|m| m.contains("Part number") && m.contains("not in the table")),
        "{text:?}"
    );
    assert!(
        batch
            .records
            .iter()
            .any(|r| matches!(r, Record::Device(d) if d.aspects.terminal.is_some()))
    );

    let wires = "Source;Target\n-X1:1;-X2:1\n-X1:1;-X2:2\n";
    let text = messages(&report("wires.csv", wires, "connections-en"));
    assert!(!text.iter().any(|m| m.contains("listed twice")), "{text:?}");
}

/// Every finding names the line of the file, below a title and between blank lines; a row listed twice with other cells
/// is a warning; a mapping an earlier version saved, with the row of the header, reads and finds the header by its names.
#[test]
fn a_report_finding_names_the_files_line() {
    use ew_interop_api::Severity::{Info, Warning};
    let findings = |name: &str, text: &str, map: &ew_api::eplan::ReportMap| {
        let input = ImportInput::new(name, text.as_bytes().to_vec()).unwrap();
        let batch = eplan::report_batch(&input, map, "lines").unwrap();
        (batch.report.entries.iter())
            .filter_map(|e| {
                let line = e.location.as_ref()?.line?;
                Some((line, e.severity, ew_api::import::said_by_default(&e.say)))
            })
            .collect::<Vec<_>>()
    };
    let naming = |found: &[(u32, ew_interop_api::Severity, String)], words: &str| {
        (found.iter())
            .filter(|(_, _, said)| said.contains(words))
            .map(|(line, severity, _)| (*line, *severity))
            .collect::<Vec<_>>()
    };
    let saved = eplan::ReportMap::from_toml(
        "target = \"terminals\"\nheader_row = 1\n[columns]\nstrip = \"Terminal strip\"\n\
         designation = \"Terminal\"\nlevel = \"Level\"\npart = \"Part number\"\n",
    )
    .unwrap();
    let diagram = "Terminals of cabinet 1\n\nTerminal strip;Terminal;Level;Part number;Remark\n\n-X1;1;1;P-1;\n\
                   -X1;2;x;;\n-X1;1;1;P-1;again\n-X1;1;1;P-2;\n";
    let found = findings("terminals.csv", diagram, &saved);
    assert_eq!(naming(&found, "Remark"), [(3, Warning)], "{found:?}");
    assert_eq!(naming(&found, "“x”"), [(6, Warning)], "{found:?}");
    assert_eq!(
        naming(&found, "listed twice"),
        [(7, Info), (8, Warning)],
        "{found:?}"
    );
    let devices = eplan::report_presets().remove("devices-en").unwrap();
    let list = "Device tag;Part number\n-K1;P-1\n-K1;P-1\n-K1;P-2\n";
    let found = findings("devices.csv", list, &devices);
    assert_eq!(
        naming(&found, "listed twice"),
        [(3, Info), (4, Warning)],
        "{found:?}"
    );
}

/// A report says what a terminal is for, not how it is mounted: the earth of two strips, each drawn with its wire and
/// none between them, is the two PE networks EW-POT-008 names, until a person ticks Rail bonded.
#[test]
fn the_pe_terminals_of_a_report_drawn_unconnected_are_a_pe_island() {
    let wires = "Source;Target\n-X1:PE;-X1:1\n-X2:PE;-X2:1\n";
    let batch = report("wires.csv", wires, "connections-en");
    let mut s = ew_api::import::session_from_batch(&batch, SessionOptions::default()).unwrap();
    let section = common::made(&common::run_cmd(
        &mut s,
        "section.create",
        json!({"number": 1, "folio_range": [100, 199], "title": "Power", "divider": false}),
    ));
    let page = common::made(&common::run_cmd(
        &mut s,
        "page.create",
        json!({"section": section.to_string(), "number": 101}),
    ));
    let tags = ["-X1:PE", "-X2:PE", "-X1:1", "-X2:1"];
    let terminals = tags.map(|t| s.resolve_reference(&format!("tag:{t}")).expect(t));
    for (i, terminal) in (1..).zip(terminals) {
        let pe = i <= 2;
        let key = if pe {
            "ew.iec.terminal-pe@qet10"
        } else {
            "ew.iec.terminal@qet10"
        };
        if let Some(embed) = s.starter_embed(key) {
            common::run_cmd(&mut s, "library.embed", json!(embed));
        }
        let symbol = s.starter_symbol_copy(key).expect("the terminal's symbol");
        let function = (s
            .query()
            .idx()
            .functions_of_device(Id::from_uuid(terminal))
            .next())
        .expect("its function");
        common::run_cmd(
            &mut s,
            "device.place",
            json!({"page": page.to_string(), "symbol": symbol.to_string(), "pos": [i * 79_375_000, 79_375_000],
                "target": {"existing_function": {"function": function.to_string()}}}),
        );
    }
    let islands = |s: &Session| {
        s.check(&ew_api::checks::PRE_DELIVERY, ew_api::checks::CheckMode::Release)
            .findings
            .iter()
            .filter(|f| f.rule == "EW-POT-008")
            .count()
    };
    assert_eq!(islands(&s), 2, "each of the two networks is named");
    let devices = [terminals[0].to_string(), terminals[1].to_string()];
    common::run_cmd(
        &mut s,
        "fields.set",
        json!({"kind": "device", "targets": devices, "path": "terminal.rail_bonded", "value": true}),
    );
    assert_eq!(islands(&s), 0, "the person bonds them");
}

/// The names a report gives its earth terminals: `PE` with a number is a PE terminal, whose wire is green-yellow; `PEN`
/// is none, and the import says so once.
#[test]
fn a_numbered_pe_terminal_of_a_report_has_an_earth_wire_and_a_pen_terminal_is_said() {
    let wires = "Source;Target\n-X1:PE1;-X2:PE.2\n-X1:PE 3;-X2:pe-4\n-X1:5PE;-X2:PE/6\n-X1:PEN;-X2:1\n-X1:PEN;-X2:2\n";
    let batch = report("wires.csv", wires, "connections-en");
    let s = ew_api::import::session_from_batch(&batch, SessionOptions::default()).unwrap();
    let list = ew_api::output::row_export(
        &s.query(),
        &ew_api::output::RowExport::Kind("wire_list".to_owned()),
        None,
    )
    .expect("the wire list")
    .csv;
    for (end, earth) in [
        ("-X1:PE1,", true),
        ("-X1:PE 3,", true),
        ("-X1:5PE,", true),
        ("-X1:PEN,", false),
    ] {
        let wires: Vec<&str> = (list.lines())
            .filter(|l| l.starts_with("data,") && l.contains(end))
            .collect();
        assert!(!wires.is_empty(), "{end} {list}");
        for wire in wires {
            assert_eq!(wire.contains(",GNYE,"), earth, "{wire}");
        }
    }
    let pen: Vec<String> = (batch.report.entries.iter())
        .map(|e| ew_api::import::said_by_default(&e.say))
        .filter(|m| m.contains("PEN"))
        .collect();
    assert_eq!(pen.len(), 1, "{pen:?}");
    assert!(pen[0].contains("“-X1:PEN”"), "{pen:?}");
}

/// The tag a device of a report prints: the place before the product goes to Properties, which the import says, a tag of
/// several levels stays whole with the letters of its last level that has any, after the page's digits, a designation
/// that is all place is no device, and the header a report repeats on each printed page is none either. A connection
/// list's end names its strip before the first `:`.
#[test]
fn a_device_list_keeps_the_levels_of_a_tag_and_passes_over_a_repeated_header() {
    let header = "Betriebsmittel;Artikelnummer;Benennung";
    let text = format!(
        "{header}\n-K1;P-1;Pump\n-A1-K1;P-2;Card\n{header}\n=A1+S1-K2;P-3;Fan\n+S1-A2-K3;;\n-K5-2;;\nK4;;\n-101Q7;;\n\
         -K6-A;;\n=A1+S1;;\n"
    );
    let batch = report("devices.csv", &text, "devices-de");
    let s = ew_api::import::session_from_batch(&batch, SessionOptions::default()).unwrap();
    let q = s.query();
    let tags: std::collections::BTreeSet<(String, String)> = (q.devices().iter())
        .map(|(id, d)| (ew_derive::short_tag(&q, id), d.tag.letter.to_string()))
        .collect();
    let wanted = [
        ("-101Q7", "Q"),
        ("-A1-K1", "K"),
        ("-K1", "K"),
        ("-K2", "K"),
        ("-K3", "K"),
        ("-K4", "K"),
        ("-K5-2", "K"),
        ("-K6-A", "A"),
    ];
    assert_eq!(tags, wanted.map(|(t, l)| (t.to_owned(), l.to_owned())).into());
    let said = |batch: &ew_api::import::ImportBatch| -> Vec<String> {
        (batch.report.entries.iter())
            .map(|e| ew_api::import::said_by_default(&e.say))
            .collect()
    };
    let text = said(&batch);
    assert!(
        text.iter()
            .any(|m| m.contains("“=A1+S1”") && m.contains("not a designation")),
        "{text:?}"
    );
    assert!(
        text.iter()
            .any(|m| m.starts_with("2 designations begin with a place")),
        "{text:?}"
    );
    // A strip below another device, one numbered in front of its letter and one whose terminal holds a `:` are strips of
    // a connection list, each under its whole tag.
    let wires = "Source;Target\n-A1-X1:1;-X2-1:1\n1X1:4;-X3:5:a\n";
    let batch = report("wires.csv", wires, "connections-en");
    let s = ew_api::import::session_from_batch(&batch, SessionOptions::default()).unwrap();
    for end in ["-A1-X1:1", "-X2-1:1", "-1X1:4", "-X3:5:a"] {
        s.resolve_reference(&format!("tag:{end}")).expect(end);
    }
    assert!(said(&batch).iter().all(|m| !m.contains("designations")));
}

/// The fluid rows of doc 14 §5.2 with the starter's function definitions, on made-up parts: a cylinder's type gives
/// its sizes; a 5/2 valve's coil template makes it a valve part with its coil and solenoid 14, two make it bistable;
/// a 4/2 valve, which no row maps, is generic pins (EW-IMP-202).
#[test]
fn the_fluid_rows_give_a_cylinders_sizes_and_a_valves_coil() {
    let xml = r#"<partsmanagement>
        <part P_ARTICLE_PARTNR="1001" P_ARTICLE_MANUFACTURER="Acme" P_ARTICLE_TYPENR="CY-32-100-X">
            <functiontemplate connectionDesignation="1&#10;2" functiondefinition="5500.2.1"/></part>
        <part P_ARTICLE_PARTNR="1002" P_ARTICLE_MANUFACTURER="Acme">
            <functiontemplate connectionDesignation="A1&#10;A2" functiondefinition="200.1.0"/>
            <functiontemplate connectionDesignation="1&#10;2&#10;3&#10;4&#10;5" functiondefinition="5100.7.3"/></part>
        <part P_ARTICLE_PARTNR="1003" P_ARTICLE_MANUFACTURER="Acme">
            <functiontemplate connectionDesignation="1&#10;2&#10;3&#10;4" functiondefinition="5100.4.1"/></part>
        <part P_ARTICLE_PARTNR="1004" P_ARTICLE_MANUFACTURER="Acme">
            <functiontemplate connectionDesignation="A1&#10;A2" functiondefinition="200.1.0"/>
            <functiontemplate connectionDesignation="1&#10;2&#10;3&#10;4&#10;5" functiondefinition="5100.7.3"/>
            <functiontemplate connectionDesignation="B1&#10;B2" functiondefinition="200.1.0"/></part>
        <part P_ARTICLE_PARTNR="1005" P_ARTICLE_MANUFACTURER="Acme">
            <functiontemplate connectionDesignation="A1&#10;A2" functiondefinition="200.1.0"/>
            <functiontemplate connectionDesignation="1&#10;2&#10;3&#10;4&#10;5" functiondefinition="5100.8.3"/></part>
        </partsmanagement>"#;
    let input = ImportInput::new("p.xml", xml.as_bytes().to_vec()).unwrap();
    let fndefs = eplan::fndef_map(None).unwrap();
    let read = ew_import_eplan::read_parts(&input, &fndefs, &Default::default()).unwrap();
    let [cylinder, valve, other, bistable, mid] = read.drafts.as_slice() else {
        panic!("five parts")
    };
    let fluid = |d: &ew_interop_api::PartDraft| -> ew_schema::FluidSection {
        serde_json::from_value(d.body["sections"]["fluid"].clone()).unwrap()
    };
    let sizes = fluid(cylinder).cylinder.unwrap();
    assert_eq!(
        (sizes.piston, sizes.stroke),
        (Some(ew_units::Nm(32_000_000)), Some(ew_units::Nm(100_000_000)))
    );
    assert_eq!(
        fluid(valve).solenoids,
        [ew_mltext::Ident::from_input("14").unwrap()]
    );
    let keys = |d: &ew_interop_api::PartDraft| -> Vec<(String, bool)> {
        (d.body["function_template"].as_array().unwrap().iter())
            .map(|f| (f["fndef"]["key"].as_str().unwrap().to_owned(), f["main"] == true))
            .collect()
    };
    assert_eq!(
        keys(valve),
        [
            (starter::FN_VALVE_COIL.to_owned(), false),
            ("ew.fn.valve-5-2-sol-spring".to_owned(), true)
        ]
    );
    assert_eq!(keys(other), [(starter::FN_BLACKBOX.to_owned(), true)]);
    assert!(
        read.entries
            .iter()
            .any(|e| e.code == ew_api::import::Code::imp(202))
    );
    // Two coils make the mapped monostable valve its bistable variant; one coil on a 5/3 valve, which has none with
    // one solenoid, stays with solenoid 14, and the notes say so.
    let named = |d| -> Vec<String> {
        (fluid(d).solenoids.iter())
            .map(|s| s.as_str().to_owned())
            .collect()
    };
    assert_eq!(keys(bistable)[1], ("ew.fn.valve-5-2-sol-sol".to_owned(), true));
    assert_eq!(named(bistable), ["14", "12"]);
    assert_eq!(keys(mid)[1], ("ew.fn.valve-5-3-cc".to_owned(), true));
    assert_eq!(named(mid), ["14"]);
    assert!(
        (read.entries.iter()).any(|e| e.say.kind == "eplan-valve-coils-kept"),
        "{:?}",
        read.entries
    );
}

/// Rule 9 of doc 14 §5.2.1: a power supply whose pins are not the points of its function by name, nor as many, is a box
/// of them and a note says so, as no pin may carry L+ by a guess; what each carries is then set in Parts. The pins of
/// a file that has them all stand on their points, and a function whose points carry nothing keeps its piece.
#[test]
fn a_supply_whose_pins_the_file_does_not_tell_apart_is_a_box_that_parts_can_name() {
    let part = |number: &str, pins: &str, definition: &str| {
        format!(
            r#"<part P_ARTICLE_PARTNR="{number}" P_ARTICLE_MANUFACTURER="Acme"><functiontemplate
            connectionDesignation="{pins}" functiondefinition="{definition}"/></part>"#,
            pins = pins.replace(' ', "&#10;")
        )
    };
    let cases = [
        ("PSU-1", "L N PE + \u{2212}", "2.1.1", starter::FN_BLACKBOX),
        ("PSU-2", "L N PE + -", "2.1.1", starter::FN_BLACKBOX),
        ("PSU-3", "1 2 3 4 5", "2.1.1", starter::FN_BLACKBOX),
        ("PSU-4", "L N PE + - 13 14", "2.1.1", starter::FN_BLACKBOX),
        (
            "PSU-5",
            "L N PE + + \u{2212} \u{2212}",
            "2.1.1",
            "ew.fn.psu-ac-dc",
        ),
        ("PSU-6", "+ + - - L N PE", "2.1.1", "ew.fn.psu-ac-dc"),
        ("REL-1", "13", "4.2.1", "ew.fn.contact-no"),
    ];
    let parts: String = (cases.iter()).map(|(n, pins, d, _)| part(n, pins, d)).collect();
    let xml = format!("<partsmanagement>{parts}</partsmanagement>");
    let input = ImportInput::new("p.xml", xml.into_bytes()).unwrap();
    let fndefs = eplan::fndef_map(None).unwrap();
    let read = ew_import_eplan::read_parts(&input, &fndefs, &Default::default()).unwrap();
    for (draft, (number, pins, _, key)) in read.drafts.iter().zip(&cases) {
        let template = &draft.body["function_template"];
        assert_eq!(template[0]["fndef"]["key"], *key, "{number}");
        let count = draft.body["cp_pattern"].as_array().unwrap().len();
        assert_eq!(
            count,
            pins.split(' ').count(),
            "{number} has the file's pins alone"
        );
    }
    let said = (read.entries.iter()).filter(|e| e.say.kind == "eplan-pins-not-known");
    assert_eq!(
        said.count(),
        cases.iter().filter(|c| c.3 == starter::FN_BLACKBOX).count()
    );

    let root = Dir(ew_testdir::fresh_dir("eplan-supply-box"));
    let tiers = common::tiers(&root.0);
    let mut reg = Registry::open(&tiers).unwrap();
    let lib = (reg.create(
        &tiers.user.join("my-parts.ewlib"),
        eplan::USER_PARTS_KEY,
        "My parts",
        "NOASSERTION",
    ))
    .unwrap();
    let done =
        eplan::import_into_library(&mut reg, lib, &input, &fndefs, (None, true, false), false).unwrap();
    let item = (done.import.parts.iter())
        .find_map(|d| match d {
            LibDocument::Part(p) if p.item.part_number.as_str() == "PSU-1" => Some(p.item_id.as_uuid()),
            _ => None,
        })
        .expect("the supply");
    drop(reg);
    let mut s = Session::libraries_only(
        SessionOptions {
            libraries: Some(tiers),
            ..SessionOptions::default()
        },
        None,
    );
    let mut d = s.library_part_draft(lib, item).expect("its sheet");
    d.set_pin(3, None, Some("l_plus"), Some("24 V DC")).unwrap();
    d.set_pin(4, None, Some("m"), Some("0 V")).unwrap();
    s.own_parts_save(&[&d])
        .expect("Parts takes what each pin carries");
}

/// A piece the part holds with fewer pins than its function has points, as an earlier import made it, is no mistake of
/// the sheet: what a pin carries is mended there and saved, where Save asked for names of pins the device has not.
#[test]
fn a_held_piece_with_fewer_pins_than_points_does_not_stop_a_save() {
    let mut s = with_held_2904602_of(&[0, 1, 2, 3, 4]);
    let copy = held_part(&s, "2904602").id.as_uuid();
    let mut d = s.part_draft(copy).expect("its sheet");
    d.set_pin(4, None, Some("m"), None).unwrap();
    let plan = s.part_edit_plan(&d).expect("Save takes it");
    let p = s.preview(&plan.command).expect("a preview");
    s.commit(p).expect("saved");
    let role = |p: &ew_schema::Part| {
        p.cp_pattern
            .iter()
            .find(|c| c.idx == 4)
            .unwrap()
            .potential_role
            .clone()
    };
    assert_eq!(
        role(&held_part(&s, "2904602").item),
        Some(ew_schema::PotentialType::M)
    );
}

/// A file read again over the parts an earlier import left (doc 14 §5.2): its cylinder sizes fill what a held part
/// lacks, and a stroke a person typed stays; made-up parts.
#[test]
fn a_re_import_lays_the_file_s_cylinder_sizes_over_what_the_held_part_lacks() {
    let root = Dir(ew_testdir::fresh_dir("eplan-fluid-again"));
    let tiers = LibraryTiers {
        company: vec![root.0.join("company")],
        ..common::tiers(&root.0)
    };
    let mut reg = Registry::open(&tiers).unwrap();
    let lib = (reg.create(
        &root.0.join("company").join("mine.ewlib"),
        "mine",
        "Mine",
        "NOASSERTION",
    ))
    .unwrap();
    let xml = r#"<partsmanagement>
        <part P_ARTICLE_PARTNR="1001" P_ARTICLE_MANUFACTURER="Acme" P_ARTICLE_TYPENR="CY-32-100-X">
            <functiontemplate connectionDesignation="1&#10;2" functiondefinition="5500.2.1"/></part>
        <part P_ARTICLE_PARTNR="1002" P_ARTICLE_MANUFACTURER="Acme" P_ARTICLE_TYPENR="CY-40-200-X">
            <variant P_ARTICLE_VARIANT="1" P_ARTICLE_CONNECTIONDESIGNATION="G1/8&#10;G1/8">
            <functiontemplate connectionDesignation="1&#10;2" functiondefinition="5500.2.1"/></variant></part>
        </partsmanagement>"#;
    let input = ImportInput::new("p.xml", xml.as_bytes().to_vec()).unwrap();
    let write = (None, true, false);
    let fndefs = eplan::fndef_map(None).unwrap();
    let first = eplan::import_into_library(&mut reg, lib, &input, &fndefs, write, false).unwrap();
    let held = |reg: &Registry, number: &str| -> ew_schema::LibCopy<ew_schema::Part> {
        let item = (first.import.parts.iter())
            .find_map(|d| match d {
                LibDocument::Part(p) if p.item.part_number.as_str() == number => Some(p.item_id.as_uuid()),
                _ => None,
            })
            .expect(number);
        match reg.resolve(&LibRef {
            library: Id::from_uuid(lib),
            item: Id::from_uuid(item),
            version_req: "*".into(),
            extra: Default::default(),
        }) {
            Ok(LibDocument::Part(p)) => p,
            other => panic!("{number}: {other:?}"),
        }
    };
    // As an earlier build left them: 1001 without its sizes, 1002 with only a stroke the person typed.
    let mut without = held(&reg, "1001");
    without.item.sections.fluid = None;
    without.version = "1.0.5".into();
    let mut typed = held(&reg, "1002");
    typed.item.sections.fluid = Some(
        serde_json::from_value(json!({"cylinder": {"stroke": 250_000_000}, "ports": [
                {"designation": "1", "connection": "internal_thread", "thread": "M5"},
                {"designation": "2", "connection": "external_thread"}]}))
        .unwrap(),
    );
    typed.version = "1.0.5".into();
    reg.write(lib, &[LibDocument::Part(without), LibDocument::Part(typed)])
        .unwrap();
    let again = eplan::import_into_library(&mut reg, lib, &input, &fndefs, write, false).unwrap();
    assert_eq!(again.import.counts().updated, 2);
    let sizes = |number: &str| {
        let c = held(&reg, number)
            .item
            .sections
            .fluid
            .and_then(|f| f.cylinder)
            .expect(number);
        (
            c.piston.map(|n| n.0 / 1_000_000),
            c.stroke.map(|n| n.0 / 1_000_000),
        )
    };
    assert_eq!(sizes("1001"), (Some(32), Some(100)), "the file's sizes");
    assert_eq!(sizes("1002"), (Some(40), Some(250)), "the typed stroke stays");
    // A thread typed stays; the file's fills a port that has none (doc 14 §5.2.1 rule 12). What a person said the port
    // is stays too, beside the file's thread (doc 11 §2.8): no file says it.
    let ports = held(&reg, "1002").item.sections.fluid.unwrap().ports;
    use ew_schema::PortConnection::{ExternalThread, InternalThread};
    assert_eq!(
        ports.iter().map(|p| p.connection.clone()).collect::<Vec<_>>(),
        [Some(InternalThread), Some(ExternalThread)]
    );
    let threads: Vec<(String, Option<String>)> = (ports.iter())
        .map(|p| {
            (
                p.designation.as_str().to_owned(),
                p.thread.as_ref().map(|t| t.as_str().to_owned()),
            )
        })
        .collect();
    assert_eq!(
        threads,
        [
            ("1".to_owned(), Some("M5".to_owned())),
            ("2".to_owned(), Some("G1/8".to_owned()))
        ]
    );
}

/// Doc 14 §5.2.1 rule 12: parts an earlier importer left as black boxes, read again, come in as the file's reading
/// gives them: the sensor its mark alone with its wires waiting (a clamp typed on a wire going over to it), the tube
/// with no piece and no pin (a line names the pin that goes with the clamp typed on it); a sensor whose black box a person
/// replaced by a function keeps that function; made-up parts.
#[test]
fn a_re_import_repairs_the_black_boxes_an_earlier_import_left() {
    let root = Dir(ew_testdir::fresh_dir("eplan-black-boxes"));
    let tiers = LibraryTiers {
        company: vec![root.0.join("company")],
        ..common::tiers(&root.0)
    };
    let mut reg = Registry::open(&tiers).unwrap();
    let lib = (reg.create(
        &root.0.join("company").join("mine.ewlib"),
        "mine",
        "Mine",
        "NOASSERTION",
    ))
    .unwrap();
    let wires = |def: &str| {
        ["BK", "BN", "BU"]
            .map(|w| format!(r#"<functiontemplate connectionDesignation="{w}" functiondefinition="{def}"/>"#))
            .concat()
    };
    let parts = |sensor: &str, wire: &str, tube: &str| {
        format!(
            r#"<partsmanagement>
            <part P_ARTICLE_PARTNR="SNS-1" P_ARTICLE_MANUFACTURER="Acme">{sensor}{w}</part>
            <part P_ARTICLE_PARTNR="SNS-2" P_ARTICLE_MANUFACTURER="Acme">{sensor}{w}</part>
            <part P_ARTICLE_PARTNR="TUB-1" P_ARTICLE_MANUFACTURER="Acme" {tube}>
                <functiontemplate connectionDesignation="BU" functiondefinition="4.1.15"/></part>
            </partsmanagement>"#,
            w = wires(wire)
        )
    };
    // As the earlier importer left them: every template a black box, the tube a device with a pin.
    let old = parts("", "9999.9.9", "");
    let new = parts(
        r#"<functiontemplate functiondefinition="603.99.1"/>"#,
        "1302.1.1",
        r#"P_ARTICLE_PRODUCTSUBGROUP="82""#,
    );
    let write = (None, true, false);
    let fndefs = eplan::fndef_map(None).unwrap();
    let input = |xml: &str| ImportInput::new("p.xml", xml.as_bytes().to_vec()).unwrap();
    let first = eplan::import_into_library(&mut reg, lib, &input(&old), &fndefs, write, false).unwrap();
    let held = |reg: &Registry, number: &str| -> ew_schema::LibCopy<ew_schema::Part> {
        let item = (first.import.parts.iter())
            .find_map(|d| match d {
                LibDocument::Part(p) if p.item.part_number.as_str() == number => Some(p.item_id.as_uuid()),
                _ => None,
            })
            .expect(number);
        match reg.resolve(&LibRef {
            library: Id::from_uuid(lib),
            item: Id::from_uuid(item),
            version_req: "*".into(),
            extra: Default::default(),
        }) {
            Ok(LibDocument::Part(p)) => p,
            other => panic!("{number}: {other:?}"),
        }
    };
    let key = |t: &ew_schema::TemplateFn| {
        [
            starter::FN_BLACKBOX,
            "ew.fn.cylinder-sensor",
            "ew.fn.proximity-sensor-pnp",
        ]
        .into_iter()
        .find(|k| t.fndef.item.as_uuid() == Uuid::new_v5(&starter::LIBRARY, k.as_bytes()))
        .unwrap_or("another")
    };
    assert!(
        ["SNS-1", "SNS-2", "TUB-1"].iter().all(|n| held(&reg, n)
            .item
            .function_template
            .iter()
            .all(|t| key(t) == starter::FN_BLACKBOX)),
        "the earlier import's black boxes"
    );
    // A person typed a clamp on a sensor's wire, what the tube's pin gives, and replaced SNS-2's black box by a
    // function.
    let clamp = |p: &mut ew_schema::LibCopy<ew_schema::Part>, pin: &str| {
        let mut c = p
            .item
            .cp_pattern
            .iter()
            .find(|c| c.designation.as_str() == pin)
            .unwrap()
            .clone();
        c.max_conductors = Some(2);
        p.item.cp_pattern.insert(c);
        p.version = "1.0.5".into();
    };
    let mut sensor = held(&reg, "SNS-1");
    clamp(&mut sensor, "BK");
    let mut tube = held(&reg, "TUB-1");
    let mut gives = (tube.item.cp_pattern.iter())
        .find(|c| c.designation.as_str() == "BU")
        .expect("BU")
        .clone();
    gives.output = serde_json::from_value(serde_json::json!({"voltage": "24"})).expect("an output");
    tube.item.cp_pattern.insert(gives);
    tube.version = "1.0.5".into();
    let mut chosen = held(&reg, "SNS-2");
    chosen.item.function_template[0].fndef.item =
        Id::from_uuid(Uuid::new_v5(&starter::LIBRARY, b"ew.fn.proximity-sensor-pnp"));
    chosen.version = "1.0.5".into();
    let docs = [sensor, tube, chosen].map(LibDocument::Part);
    reg.write(lib, &docs).unwrap();
    let again = eplan::import_into_library(&mut reg, lib, &input(&new), &fndefs, write, false).unwrap();
    // The sensor: its mark alone, the wires no entry takes, the typed clamp on its wire.
    let sensor = held(&reg, "SNS-1").item;
    let entries: Vec<(&str, Vec<u16>)> = (sensor.function_template.iter())
        .map(|t| (key(t), t.cps.clone()))
        .collect();
    assert_eq!(entries, [("ew.fn.cylinder-sensor", vec![])]);
    let bk = sensor
        .cp_pattern
        .iter()
        .find(|c| c.designation.as_str() == "BK")
        .expect("BK");
    assert_eq!(bk.max_conductors, Some(2));
    assert_eq!(sensor.cp_pattern.iter().count(), 3);
    // The tube: no piece, no pin, and a note names the pin typed on.
    let tube = held(&reg, "TUB-1").item;
    assert_eq!(tube.kind, ew_schema::PartKind::Tube);
    assert!(tube.function_template.is_empty() && tube.cp_pattern.iter().next().is_none());
    let row = (again.import.rows.iter())
        .find(|r| r.part_number == "TUB-1")
        .expect("its row");
    let said: Vec<String> = row.laid.iter().map(ew_api::import::said_by_default).collect();
    assert!(
        (said.iter()).any(|l| l.contains("Pin BU is removed, with the data entered for it (output voltage)")),
        "the pin that went with what it gives: {said:?}"
    );
    // The function a person chose stays on the wires.
    let chosen = held(&reg, "SNS-2").item;
    let keys: Vec<&str> = chosen.function_template.iter().map(key).collect();
    assert_eq!(keys, ["ew.fn.proximity-sensor-pnp", "ew.fn.cylinder-sensor"]);
}

/// An imported proximity switch (doc 14 §5.2.1 rule 8, doc 07 §5.14.5): its sheet shows the mark alone and its wires
/// waiting; the electrical piece chosen with its cells empty takes them by their names (the three-wire PNP sensor's
/// BN, BK, BU, whatever the file's order), and Save binds each to its point; made-up part.
#[test]
fn an_imported_sensor_s_electrical_piece_takes_its_wires_by_name() {
    let root = Dir(ew_testdir::fresh_dir("eplan-sensor"));
    let tiers = common::tiers(&root.0);
    let mut reg = Registry::open(&tiers).unwrap();
    let lib = (reg.create(
        &tiers.user.join("my-parts.ewlib"),
        eplan::USER_PARTS_KEY,
        "My parts",
        "NOASSERTION",
    ))
    .unwrap();
    let wire = |name: &str| {
        format!(
            r#"<functiontemplate connectionDesignation="{name}" connectiondescription="{name} wire" functiondefinition="1302.1.1"/>"#
        )
    };
    let xml = format!(
        r#"<part P_ARTICLE_PARTNR="SNS-1" P_ARTICLE_MANUFACTURER="Acme"><functiontemplate functiondefinition="603.99.1"/>{}{}{}</part>"#,
        wire("BK"),
        wire("BN"),
        wire("BU")
    );
    let input = ImportInput::new("p.xml", xml.into_bytes()).unwrap();
    let fndefs = eplan::fndef_map(None).unwrap();
    let done =
        eplan::import_into_library(&mut reg, lib, &input, &fndefs, (None, true, false), false).unwrap();
    let item = (done.import.parts.iter())
        .find_map(|d| match d {
            LibDocument::Part(p) => Some(p.item_id.as_uuid()),
            _ => None,
        })
        .expect("the sensor");
    drop(reg);
    let s = Session::libraries_only(
        SessionOptions {
            libraries: Some(common::tiers(&root.0)),
            ..SessionOptions::default()
        },
        None,
    );
    let mut d = s.library_part_draft(lib, item).expect("its sheet");
    let pieces = |d: &ew_api::PartSheet| -> Vec<(String, Vec<String>)> {
        (d.pieces.iter())
            .map(|p| (p.what.clone(), p.named().map(str::to_owned).collect()))
            .collect()
    };
    assert_eq!(pieces(&d), [("ew.fn.cylinder-sensor".to_owned(), vec![])]);
    assert_eq!(d.waiting_pins(), ["BK", "BN", "BU"]);
    // The card asks for its electrical piece while no row is being chosen; the row added for it lists the functions
    // with electrical pins alone (doc 07 §5.14.5 rule 1).
    assert!(d.asks_electrical_piece());
    d.add_piece();
    assert!(!d.asks_electrical_piece() && d.piece_takes_wires(1) && !d.piece_takes_wires(0));
    let electrical = ew_api::part_pieces::has_electrical_pins;
    assert!(electrical("ew.fn.proximity-sensor-pnp") && electrical("ew.fn.coil"));
    assert!(!electrical("ew.fn.cylinder-sensor") && !electrical("ew.fn.cylinder-double-acting"));
    s.set_draft_field(&mut d, "pieces[1].what", "ew.fn.proximity-sensor-pnp")
        .unwrap();
    assert_eq!(
        pieces(&d)[1],
        (
            "ew.fn.proximity-sensor-pnp".to_owned(),
            vec!["BN".to_owned(), "BK".to_owned(), "BU".to_owned()]
        )
    );
    assert!(d.waiting_pins().is_empty());
    let mut s = s;
    let save = s.own_parts_save(&[&d]).expect("planned");
    s.write_own_save(&save).expect("written");
    let again = s.library_part_draft(lib, item).expect("saved");
    assert_eq!(pieces(&again)[1], pieces(&d)[1]);
    let reg = Registry::open(&tiers).unwrap();
    let LibDocument::Part(p) = reg
        .resolve(&LibRef {
            library: Id::from_uuid(lib),
            item: Id::from_uuid(item),
            version_req: "*".into(),
            extra: Default::default(),
        })
        .unwrap()
    else {
        panic!("a part")
    };
    let bound: Vec<(&str, Option<&serde_json::Value>)> = p.item.function_template[1]
        .cps
        .iter()
        .map(|i| {
            let c = p.item.cp_pattern.iter().find(|c| c.idx == *i).unwrap();
            (c.designation.as_str(), c.extra.get("eplan.description"))
        })
        .collect();
    assert_eq!(
        bound,
        [
            ("BN", Some(&json!("BN wire"))),
            ("BK", Some(&json!("BK wire"))),
            ("BU", Some(&json!("BU wire")))
        ]
    );
    // Read again, the file gives its wires no piece: the piece he chose stays on them (rule 12).
    drop(s);
    let mut reg = reg;
    eplan::import_into_library(&mut reg, lib, &input, &fndefs, (None, true, false), false).unwrap();
    let Ok(LibDocument::Part(after)) = reg.resolve(&LibRef {
        library: Id::from_uuid(lib),
        item: Id::from_uuid(item),
        version_req: "*".into(),
        extra: Default::default(),
    }) else {
        panic!("a part")
    };
    assert_eq!(after.item.function_template, p.item.function_template);
}

/// Doc 07 §5.14.5 rule 2: a sensor with more wires than the piece chosen has points gives the piece those of its
/// points' names, and the wire left over waits on, said by the card and kept by Save, never put in a cell beyond the
/// piece's points; made-up part.
#[test]
fn a_wire_the_chosen_piece_has_no_point_for_waits_on() {
    let root = Dir(ew_testdir::fresh_dir("eplan-sensor-four"));
    let tiers = common::tiers(&root.0);
    let mut reg = Registry::open(&tiers).unwrap();
    let lib = (reg.create(
        &tiers.user.join("my-parts.ewlib"),
        eplan::USER_PARTS_KEY,
        "My parts",
        "NOASSERTION",
    ))
    .unwrap();
    let wires: String = ["WH", "BK", "BN", "BU"]
        .map(|n| format!(r#"<functiontemplate connectionDesignation="{n}" functiondefinition="1302.1.1"/>"#))
        .concat();
    let xml = format!(
        r#"<part P_ARTICLE_PARTNR="SNS-4" P_ARTICLE_MANUFACTURER="Acme"><functiontemplate functiondefinition="603.99.1"/>{wires}</part>"#
    );
    let input = ImportInput::new("p.xml", xml.into_bytes()).unwrap();
    let fndefs = eplan::fndef_map(None).unwrap();
    let done =
        eplan::import_into_library(&mut reg, lib, &input, &fndefs, (None, true, false), false).unwrap();
    let item = (done.import.parts.iter())
        .find_map(|d| match d {
            LibDocument::Part(p) => Some(p.item_id.as_uuid()),
            _ => None,
        })
        .expect("the sensor");
    drop(reg);
    let mut s = Session::libraries_only(
        SessionOptions {
            libraries: Some(common::tiers(&root.0)),
            ..SessionOptions::default()
        },
        None,
    );
    let mut d = s.library_part_draft(lib, item).expect("its sheet");
    d.add_piece();
    s.set_draft_field(&mut d, "pieces[1].what", "ew.fn.proximity-sensor-pnp")
        .unwrap();
    assert_eq!(d.pieces[1].pins, ["BN", "BK", "BU"]);
    assert_eq!(d.waiting_pins(), ["WH"]);
    assert!(d.asks_electrical_piece());
    let save = s.own_parts_save(&[&d]).expect("planned");
    s.write_own_save(&save).expect("written");
    let mut again = s.library_part_draft(lib, item).expect("saved");
    assert_eq!(again.waiting_pins(), ["WH"]);
    assert!(again.has_electrical_piece());
    // The file read again asks no more for the piece it has (EW-IMP-210), and what is left waits or is taken away.
    let mut reg = Registry::open(&tiers).unwrap();
    let read = |reg: &mut Registry| {
        let import =
            eplan::import_into_library(reg, lib, &input, &fndefs, (None, true, false), false).unwrap();
        import.import.report
    };
    assert!(
        done.import
            .report
            .entries
            .iter()
            .any(|e| e.code == ew_api::import::Code::imp(210))
    );
    let report = read(&mut reg);
    assert!(
        !report
            .entries
            .iter()
            .any(|e| e.code == ew_api::import::Code::imp(210)),
        "{:?}",
        report.entries
    );
    let idx = again.pins.iter().find(|p| p.name == "WH").expect("WH").idx;
    assert!(again.remove_pin(idx));
    assert!(again.waiting_pins().is_empty());
    let save = s.own_parts_save(&[&again]).expect("planned");
    s.write_own_save(&save).expect("written");
    // Taken away once, it stays out (doc 14 §5.2.3 rule 7).
    let mut reg = Registry::open(&tiers).unwrap();
    let said: Vec<String> = (read(&mut reg).entries.iter())
        .map(|e| ew_api::import::said(&e.say, "en-GB"))
        .collect();
    assert!(said.iter().any(|l| l.contains("Pin WH from the")), "{said:?}");
}

/// An imported cylinder whose pins are the maker's 1 and 2 (doc 07 §5.14.1 rule 1): its table Ports has one row per
/// port under the name its pins give, each with the thread its file gave, and no row A or B of its function's own
/// names; made-up part.
#[test]
fn an_imported_cylinder_s_ports_are_named_by_its_pins() {
    const PORTS: &str = "sections.fluid.ports";
    let root = Dir(ew_testdir::fresh_dir("eplan-ports"));
    let tiers = common::tiers(&root.0);
    let mut reg = Registry::open(&tiers).unwrap();
    let lib = (reg.create(
        &tiers.user.join("my-parts.ewlib"),
        eplan::USER_PARTS_KEY,
        "My parts",
        "NOASSERTION",
    ))
    .unwrap();
    let xml = r#"<part P_ARTICLE_PARTNR="CYL-1" P_ARTICLE_MANUFACTURER="Acme" P_ARTICLE_TYPENR="CY-32-100-X">
        <variant P_ARTICLE_VARIANT="1" P_ARTICLE_CONNECTIONDESIGNATION="G1/8&#10;G1/4">
        <functiontemplate connectionDesignation="1&#10;2" functiondefinition="5500.2.1"/></variant></part>"#;
    let input = ImportInput::new("p.xml", xml.as_bytes().to_vec()).unwrap();
    let fndefs = eplan::fndef_map(None).unwrap();
    let done =
        eplan::import_into_library(&mut reg, lib, &input, &fndefs, (None, true, false), false).unwrap();
    let item = (done.import.parts.iter())
        .find_map(|d| match d {
            LibDocument::Part(p) => Some(p.item_id.as_uuid()),
            _ => None,
        })
        .expect("the cylinder");
    drop(reg);
    let s = Session::libraries_only(
        SessionOptions {
            libraries: Some(common::tiers(&root.0)),
            ..SessionOptions::default()
        },
        None,
    );
    let mut d = s.library_part_draft(lib, item).expect("its sheet");
    let rows = |d: &ew_api::PartSheet| -> Vec<Vec<String>> {
        let t = d.tables.iter().find(|t| t.path == PORTS).expect("Ports");
        let at = |m: &str| t.columns.iter().position(|(c, _)| *c == m).unwrap();
        (t.rows.iter())
            .map(|r| vec![r[at("designation")].clone(), r[at("thread")].clone()])
            .collect()
    };
    let expected = [["1", "G1/8"], ["2", "G1/4"]].map(|r| r.map(str::to_owned).to_vec());
    assert_eq!(rows(&d), expected);
    // The pieces follow a change, and the rows stay the pins'.
    s.set_draft_field(&mut d, "pieces[0].pins[1]", "2").unwrap();
    assert_eq!(rows(&d), expected);
}

/// Every function definition the shipped table names is one of the starter library; the user's own rows win over the
/// shipped ones and are read from the configuration directory.
#[test]
fn the_function_definition_table_names_starter_items_and_reads_the_users_rows() {
    let reg = Registry::starter_only();
    for key in FndefMap::shipped().fndef_keys() {
        let r = LibRef {
            library: Id::from_uuid(starter::LIBRARY),
            item: Id::from_uuid(Uuid::new_v5(&starter::LIBRARY, key.as_bytes())),
            version_req: "*".to_owned(),
            extra: Default::default(),
        };
        assert!(
            matches!(reg.resolve(&r), Ok(LibDocument::Fndef(_))),
            "{key} is not a starter function definition"
        );
    }
    let dir = Dir(ew_testdir::fresh_dir("eplan-fndef-map"));
    assert!(eplan::fndef_map(Some(&dir.0)).is_ok());
    std::fs::create_dir_all(dir.0.join("imports")).unwrap();
    std::fs::write(
        dir.0.join("imports").join(eplan::FNDEF_MAP_FILE),
        "[[map]]\ncategory = \"1\"\ngroup = \"1\"\nid = \"1\"\nfndef = \"ew.fn.terminal-pe\"\n",
    )
    .unwrap();
    let mine = eplan::fndef_map(Some(&dir.0)).unwrap();
    assert!(mine.fndef_keys().contains(&"ew.fn.terminal-pe"));
    // A row for a function definition the starter library does not hold is refused in words.
    std::fs::write(
        dir.0.join("imports").join(eplan::FNDEF_MAP_FILE),
        "[[map]]\ncategory = \"1\"\ngroup = \"1\"\nid = \"1\"\nfndef = \"ew.fn.nothing\"\n",
    )
    .unwrap();
    let e = eplan::fndef_map(Some(&dir.0)).unwrap_err();
    assert_eq!(
        (e.said_by_default(), e.said("nl-NL")),
        (
            "fndef-map.toml, line 1, character 1: “ew.fn.nothing” is not a function definition in the starter library"
                .to_owned(),
            "fndef-map.toml, regel 1, teken 1: “ew.fn.nothing” is geen functiedefinitie van de starterbibliotheek"
                .to_owned()
        )
    );
    std::fs::write(dir.0.join("imports").join(eplan::FNDEF_MAP_FILE), "not a table [").unwrap();
    assert!(eplan::fndef_map(Some(&dir.0)).is_err());
}

/// A note that counts says one in the singular, en-GB and nl-NL: a valve's coils and pilot ports (EW-IMP-202), an EDZ's
/// 3D models (EW-IMP-204).
#[test]
fn a_note_of_one_coil_or_one_model_says_it_in_the_singular() {
    use ew_interop_api::{Datum, EplanSay, Say};
    let valve = |coils: usize, pilots: usize| {
        Say::from(EplanSay::ValveCoilsKept {
            part: Datum::from_file("V-1"),
            coils: coils.into(),
            pilots: pilots.into(),
        })
    };
    let models = |count: usize| Say::from(EplanSay::EdzModelsIgnored { count: count.into() });
    let said = ew_api::import::said;
    assert!(said(&valve(1, 1), "en-GB").contains("has 1 coil and 1 pilot port."));
    assert!(said(&valve(2, 0), "en-GB").contains("has 2 coils and 0 pilot ports."));
    assert!(said(&valve(1, 1), "nl-NL").contains("heeft 1 spoel en 1 stuurpoort."));
    assert!(said(&models(1), "en-GB").starts_with("1 3D model file (.e3d) is ignored"));
    assert!(said(&models(2), "en-GB").starts_with("2 3D model files (.e3d) are ignored"));
    assert!(said(&models(1), "nl-NL").starts_with("1 3D-modelbestand (.e3d) genegeerd"));
}

/// A maker's parts file of the made-up cylinder 1001, as EPLAN writes one: the maker by its short code, which stands
/// before the number too, the maker's name in a record of its own, and a double-acting cylinder with the ports 1 and 2.
fn acme_file(descr: &str) -> ImportInput {
    let xml = format!(
        r#"<partsmanagement>
        <address P_PART_ADDRESS_SHORTNAME="ACM" P_PART_ADDRESS_LONGNAME="Acme Fluid"/>
        <part P_ARTICLE_PARTNR="ACM.1001" P_ARTICLE_MANUFACTURER="ACM" P_ARTICLE_ORDERNR="1001" P_ARTICLE_DESCR1="{descr}">
        <variant P_ARTICLE_VARIANT="1" P_ARTICLE_CONNECTIONDESIGNATION="G1/8&#10;G1/8">
        <functiontemplate connectionDesignation="1&#10;2" functiondefinition="5500.2.1"/></variant></part>
        </partsmanagement>"#
    );
    ImportInput::new("acme.xml", xml.into_bytes()).unwrap()
}

/// The parts of library `lib` with 1001 in their number: the key of their maker and the number.
fn acme_parts(reg: &Registry, lib: Uuid) -> Vec<(String, String)> {
    (reg.documents(lib, ew_schema::Kind::Part).iter())
        .filter_map(|d| match d {
            LibDocument::Part(p) if p.item.part_number.as_str().contains("1001") => {
                let Ok(LibDocument::Manufacturer(m)) = reg.resolve(&p.item.manufacturer) else {
                    panic!("a part without its maker");
                };
                let name = serde_json::to_value(&m.item.name).unwrap();
                Some((name.as_str().unwrap().to_owned(), p.item.part_number.to_string()))
            }
            _ => None,
        })
        .collect()
}

/// The one part of library `lib` with `number` in its number, as a new session reads it.
fn part_like(tiers: &LibraryTiers, lib: Uuid, number: &str) -> ew_schema::Part {
    let reg = Registry::open(tiers).unwrap();
    let mut found: Vec<ew_schema::Part> = (reg.documents(lib, ew_schema::Kind::Part).into_iter())
        .filter_map(|d| match d {
            LibDocument::Part(p) if p.item.part_number.as_str().contains(number) => Some(p.item),
            _ => None,
        })
        .collect();
    assert_eq!(found.len(), 1, "one part {number}");
    found.remove(0)
}

/// What part `p` is drawn as, each piece's function with its pins.
fn drawn(p: &ew_schema::Part) -> Vec<(String, Vec<String>)> {
    let pin = |i: &u16| (p.cp_pattern.iter()).find(|c| c.idx == *i).unwrap();
    (p.function_template.iter())
        .map(|t| {
            let key = t.fndef.extra.get("key").and_then(|k| k.as_str()).unwrap();
            let pins = t.cps.iter().map(|i| pin(i).designation.to_string()).collect();
            (key.to_owned(), pins)
        })
        .collect()
}

/// The names of the pins of part `p` and its ports with their threads.
fn pins_and_ports(p: &ew_schema::Part) -> (Vec<String>, Vec<(String, String)>) {
    let ports = p.sections.fluid.iter().flat_map(|f| f.ports.iter());
    (
        p.cp_pattern.iter().map(|c| c.designation.to_string()).collect(),
        ports
            .map(|p| {
                let thread = p.thread.as_ref().map(ToString::to_string);
                (p.designation.to_string(), thread.unwrap_or_default())
            })
            .collect(),
    )
}

/// A part of maker `maker` and number `number` made in Parts, drawn as `pieces` with the pins their greyed cells
/// name, into My parts.
fn make_part(s: &mut Session, maker: &str, number: &str, pieces: &[&str]) {
    let mut sheet = s.new_part_draft().unwrap();
    for (f, v) in [("manufacturer", maker), ("part_number", number)] {
        s.set_draft_field(&mut sheet, f, v).unwrap();
    }
    for (i, what) in pieces.iter().enumerate() {
        while sheet.pieces.len() <= i {
            sheet.add_piece();
        }
        s.set_draft_field(&mut sheet, &format!("pieces[{i}].what"), what)
            .unwrap();
        let pins: Vec<String> = (ew_api::part_pieces::piece_pins(what).into_iter())
            .map(|s| s.standard)
            .collect();
        s.set_draft_field(&mut sheet, &format!("pieces[{i}].pins"), &pins.join(", "))
            .unwrap();
    }
    s.new_part_in_my_parts(&sheet).unwrap();
}

/// A session over the libraries under `root`, on a new project.
fn new_session(root: &Dir) -> Session {
    Session::new_project(
        ew_api::ProjectTemplate::Builtin,
        ew_api::NewProjectKind::Schematic,
        SessionOptions {
            libraries: Some(common::tiers(&root.0)),
            ..SessionOptions::default()
        },
    )
    .unwrap()
}

/// One part of a maker is one part of My parts (doc 14 §5.3): imported twice, beside the twin a person made by hand
/// under the maker's name, and beside the part an earlier build imported under the short code, whose maker and number
/// it keeps; into a set of Parts as into a library. What the person chose it to be stays (§5.2.1 rule 12): the
/// cylinder that is cushioned with a magnetic piston, which the file cannot know, with its two ports.
#[test]
fn a_part_imported_again_or_made_by_hand_or_held_under_the_short_code_is_one_part() {
    let fndefs = eplan::fndef_map(None).unwrap();
    for (made, is) in [
        (None, ("Acme Fluid", "1001")),
        (Some(("Acme Fluid", "1001")), ("Acme Fluid", "1001")),
        (Some(("ACM", "ACM.1001")), ("ACM", "ACM.1001")),
        (Some(("ACM", "1001")), ("ACM", "1001")),
    ] {
        let root = Dir(ew_testdir::fresh_dir("eplan-one-part"));
        let mut s = new_session(&root);
        // Another maker's part, which makes My parts, and the part held before the import.
        make_part(&mut s, "Other", "9", &[]);
        if let Some((maker, number)) = made {
            let cylinder = "ew.fn.cylinder-double-acting-cushioned-magnetic";
            make_part(&mut s, maker, number, &[cylinder]);
        }
        let lib = eplan::find_user_parts_library(s.libraries()).unwrap();
        for descr in ["Cylinder", "Cylinder, 32 mm"] {
            let set = ew_api::parts_set::SetTarget::of(s.libraries());
            let set = set.read_eplan(&acme_file(descr), &fndefs).unwrap();
            assert_eq!(
                set.counts().new,
                usize::from(made.is_none() && descr == "Cylinder"),
                "{made:?}"
            );
            let done = eplan::import_into_library(
                s.libraries_mut(),
                lib,
                &acme_file(descr),
                &fndefs,
                (None, true, false),
                false,
            )
            .unwrap();
            assert_eq!(done.import.rows.len(), 1);
            assert_eq!(
                acme_parts(s.libraries(), lib),
                [(is.0.to_owned(), is.1.to_owned())],
                "{made:?} after {descr}"
            );
            let part = part_like(&common::tiers(&root.0), lib, "1001");
            let (piece, ports) = match made {
                Some(_) => ("ew.fn.cylinder-double-acting-cushioned-magnetic", ["A", "B"]),
                None => ("ew.fn.cylinder-double-acting", ["1", "2"]),
            };
            let ports = ports.map(str::to_owned);
            assert_eq!(drawn(&part), [(piece.to_owned(), ports.to_vec())], "{made:?}");
            let threads = ports.clone().map(|p| (p, "G1/8".to_owned())).to_vec();
            assert_eq!(pins_and_ports(&part), (ports.to_vec(), threads), "{made:?}");
            assert_eq!(part.description.as_neutral(), Some(descr), "the file's data");
        }
        let makers = s.libraries().documents(lib, ew_schema::Kind::Manufacturer);
        assert_eq!(makers.len(), 2, "no second maker of the part: {makers:?}");
    }
}

/// The project's copy of a part imported under the maker's short code takes the file's data again: the update finds it
/// though the part now has the maker's name and the bare number.
#[test]
fn the_update_of_a_project_finds_a_part_held_under_the_short_code() {
    let (project, records, mut lib) = common::sample_records();
    let own = project.id.to_string();
    let zero = format!("sha256:{}", "0".repeat(64));
    let (maker, part) = (Uuid::from_u128(0xA1), Uuid::from_u128(0xA2));
    let id = |item: Uuid| {
        ew_ids::v5::lib_copy_id::<()>(own.parse().unwrap(), item)
            .as_uuid()
            .to_string()
    };
    lib.push(copy(json!({
        "$k": "manufacturer", "id": id(maker), "library_id": own, "item_id": maker.to_string(),
        "version": "1.0.0", "sha256": zero, "key": "ACM", "name": "ACM"
    })));
    lib.push(copy(json!({
        "$k": "part", "id": id(part), "library_id": own, "item_id": part.to_string(),
        "version": "1.0.0", "sha256": zero, "meta": {"key": "acm.acm1001"},
        "manufacturer": {"library": own, "item": maker.to_string(), "version_req": "*"},
        "part_number": "ACM.1001", "description": "Valve"
    })));
    let s = common::session_of(project, records, lib);
    let import = s
        .eplan_parts(&acme_file("Valve, 5/2"), &eplan::fndef_map(None).unwrap(), None)
        .unwrap();
    let update = s.update_parts_from_import(&import).unwrap();
    assert!(update.unmatched.is_empty(), "{update:?}");
    assert_eq!(update.matched.len(), 1);
    assert!(update.plan.is_some(), "its description changes");
}

/// A function of a made-up card: its definition, its pins and the terminal block of each.
type CardFn = (&'static str, &'static str, &'static str);

/// A made-up card `ACM-PLC-16` of the functions `card`; without `blocks`, as importer 6 read it, which named a pin by
/// its number alone.
fn acme_card(card: &[CardFn], blocks: bool) -> ImportInput {
    let functions: String = (card.iter())
        .map(|(definition, pins, block)| {
            let list = |s: &str| s.replace(',', "&#10;");
            let nrs = blocks.then(|| format!(r#" terminalNr="{}""#, list(block)));
            format!(
                r#"<functiontemplate connectionDesignation="{}"{} functiondefinition="{definition}"/>"#,
                list(pins),
                nrs.unwrap_or_default()
            )
        })
        .collect();
    let xml =
        format!(r#"<part P_ARTICLE_PARTNR="ACM-PLC-16" P_ARTICLE_MANUFACTURER="Acme">{functions}</part>"#);
    ImportInput::new("acme-plc.xml", xml.into_bytes()).unwrap()
}

/// Doc 14 §5.2.1 rule 9 and §5.2.3 rule 4: two pins of one number on two terminal blocks were one point. The file
/// imported again names each by its block, and the project's copy that takes it, by Update them… from the file, from
/// My parts it was saved over, or from a part imported afresh, keeps each wire on its terminal and the two apart.
#[test]
fn a_card_of_two_terminal_blocks_imported_again_keeps_each_wire_on_its_terminal() {
    use crate::pins_of_a_part::{connect, draw_box, lamp, newest, part_copy};
    const BOX: &str = "99.1.1";
    const DEVICE: &str = "1302.1.1";
    const X10: CardFn = (BOX, "1,2", "X10,X10");
    const X11: CardFn = (BOX, "1,2", "X11,X11");
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Way {
        File,
        MyParts,
        Afresh,
    }
    // The card's functions, the names of the two wired pins before and after, and every pin of the card's box after.
    struct CardCase {
        card: &'static [CardFn],
        was: [&'static str; 2],
        is: [&'static str; 2],
        all: &'static [&'static str],
    }
    let cards: [CardCase; 3] = [
        CardCase {
            card: &[X10, X11],
            was: ["1", "1"],
            is: ["X10:1", "X11:1"],
            all: &["X10:1", "X11:1", "X10:2", "X11:2"],
        },
        // A PE without a block among them.
        CardCase {
            card: &[X10, X11, (BOX, "PE", "")],
            was: ["1", "1"],
            is: ["X10:1", "X11:1"],
            all: &["X10:1", "X10:2", "X11:1", "X11:2", "PE"],
        },
        // The device's own connections on X11, which importer 6 dropped, come in after the pins of X10 on the box.
        CardCase {
            card: &[X10, (DEVICE, "1", "X11"), (DEVICE, "2", "X11")],
            was: ["1", "2"],
            is: ["X10:1", "X10:2"],
            all: &["X10:1", "X10:2", "X11:1", "X11:2"],
        },
    ];
    let fndefs = eplan::fndef_map(None).unwrap();
    // The card in the My parts of a new session over `root`.
    let imported = |root: &Dir, card: &[CardFn], blocks: bool| {
        let mut s = new_session(root);
        // Another maker's part, which makes My parts.
        make_part(&mut s, "Other", "9", &[]);
        let lib = eplan::find_user_parts_library(s.libraries()).unwrap();
        let (reg, file) = (s.libraries_mut(), acme_card(card, blocks));
        let done = eplan::import_into_library(reg, lib, &file, &fndefs, (None, true, false), false).unwrap();
        assert!(
            !done
                .import
                .report
                .entries
                .iter()
                .any(|e| e.say.kind == "eplan-sensor-mark-only"),
            "a black box is no sensor mark: {:?}",
            done.import.report.entries
        );
        (s, lib)
    };
    // The one card of library `lib`.
    let in_library = |s: &Session, lib: Uuid| {
        (s.libraries().documents(lib, ew_schema::Kind::Part).into_iter())
            .find_map(|d| match d {
                LibDocument::Part(p) if p.item.part_number.as_str() == "ACM-PLC-16" => Some(p),
                _ => None,
            })
            .expect("the card")
    };
    let pins = |p: &ew_schema::Part| -> Vec<(u16, String)> {
        let pattern = p.cp_pattern.iter();
        pattern.map(|c| (c.idx, c.designation.to_string())).collect()
    };
    for CardCase {
        card,
        was,
        is,
        all: all_pins,
    } in cards
    {
        for way in [Way::File, Way::MyParts, Way::Afresh] {
            let case = format!("{way:?} {card:?}");
            // The card as a first import of 0.5.6 reads it.
            let fresh_root = Dir(ew_testdir::fresh_dir("eplan-terminal-blocks-fresh"));
            let (_, fresh_lib) = imported(&fresh_root, card, true);
            let fresh = part_like(&common::tiers(&fresh_root.0), fresh_lib, "ACM-PLC-16");
            let expected: Vec<(u16, String)> = (all_pins.iter().enumerate())
                .map(|(i, n)| (u16::try_from(i).unwrap(), (*n).to_owned()))
                .collect();
            assert_eq!(pins(&fresh), expected, "{case}: fresh pins");
            assert_eq!(
                fresh.function_template[0].cps,
                (0..expected.len())
                    .map(|i| u16::try_from(i).unwrap())
                    .collect::<Vec<_>>(),
                "{case}: every pin stands on the box"
            );

            let root = Dir(ew_testdir::fresh_dir("eplan-terminal-blocks"));
            let (mut s, lib) = imported(&root, card, false);
            let held = in_library(&s, lib);
            let part = LibRef {
                library: held.library_id,
                item: held.item_id,
                version_req: "*".into(),
                extra: Default::default(),
            };
            let embed = common::embed_of(&s, &[part]);
            common::run_cmd(&mut s, &embed.name, embed.params);
            let known = crate::pins_of_a_part::devices(&s);
            let target = json!({"from_part": {
                "part": part_copy(&s, "ACM-PLC-16").to_string(), "template": 0, "letter": "A",
            }});
            draw_box(&mut s, 50, &[None; 5], target);
            let function = crate::qet_elements::functions(&s, newest(&s, &known))[0].0;
            // The two pins of the names `was`.
            let named = |s: &Session, name: &str, not: Option<u16>| {
                let cps = s.query().get::<ew_derive::FunctionCps>(function);
                let pin = (cps.iter()).find(|p| p.designation.as_str() == name && Some(p.idx) != not);
                pin.unwrap_or_else(|| panic!("{case}: a pin {name}")).idx
            };
            let first = named(&s, was[0], None);
            let wired = [first, named(&s, was[1], Some(first))];
            for (col, idx, potential) in [(70, wired[0], "24V"), (80, wired[1], "0V")] {
                let load = lamp(&mut s, col);
                connect(&mut s, (function, idx), (load, 0));
                let at = json!({"cp": {"function": function.to_string(), "idx": idx}});
                common::run_cmd(&mut s, "potential.define", json!({"at": at, "name": potential}));
            }
            // The potential at a wired pin, its name and the far end of its wire.
            let at = |s: &Session, idx: u16| {
                let q = s.query();
                let end = ew_schema::Endpoint::Cp(function, idx);
                let to = q.connections().iter().find_map(|(_, c)| match () {
                    _ if c.a == end => Some(c.b.clone()),
                    _ if c.b == end => Some(c.a.clone()),
                    _ => None,
                });
                let potentials = q.get::<ew_derive::PotentialPartition>(());
                let potential = potentials.potential_at(ew_model::EndpointKey::Cp(function, idx));
                let cps = q.get::<ew_derive::FunctionCps>(function);
                let pin = cps.iter().find(|p| p.idx == idx).expect("a pin");
                (potential.map(|p| p.id), pin.designation.to_string(), to)
            };
            let conflicts = |s: &Session| -> Vec<&str> {
                let found = s.check(&ew_api::checks::PRE_DELIVERY, ew_api::checks::CheckMode::Release);
                (found.findings.into_iter())
                    .filter(|f| f.is_open() && ["EW-POT-001", "EW-POT-017"].contains(&f.rule))
                    .map(|f| f.rule)
                    .collect()
            };
            let before = wired.map(|idx| at(&s, idx));
            assert_eq!([&before[0].1, &before[1].1], was, "{case}");
            let one_point = before[0].0 == before[1].0;
            assert_eq!(one_point, was[0] == was[1], "{case}");
            assert_eq!(
                !conflicts(&s).is_empty(),
                one_point,
                "{case}: {:?}",
                conflicts(&s)
            );

            let plan = match way {
                Way::File => {
                    let import = s.eplan_parts(&acme_card(card, true), &fndefs, None).unwrap();
                    let updates = s.update_parts_from_import(&import).unwrap();
                    (updates.plan).unwrap_or_else(|| panic!("{case}: the pins' names differ"))
                }
                Way::MyParts => {
                    // The file imported over the card in My parts, then Update them… from there.
                    let (reg, file) = (s.libraries_mut(), acme_card(card, true));
                    eplan::import_into_library(reg, lib, &file, &fndefs, (None, true, false), false).unwrap();
                    let saved = in_library(&s, lib);
                    assert_eq!(pins(&saved.item), pins(&fresh), "{case}: each pin at its index");
                    s.update_from_documents(&[LibDocument::Part(saved)], &[]).unwrap()
                }
                Way::Afresh => {
                    // Under the identity the project's copy has.
                    let mut next = held_part(&s, "ACM-PLC-16");
                    let maker = next.item.manufacturer.clone();
                    next.item = fresh.clone();
                    next.item.manufacturer = maker;
                    next.version = ew_schema::next_patch(&next.version).unwrap();
                    let doc = copy(serde_json::to_value(LibDocument::Part(next)).unwrap());
                    s.update_from_documents(&[doc], &[]).unwrap()
                }
            };
            let named = plan
                .pins
                .first()
                .unwrap_or_else(|| panic!("{case}: its pins are named"));
            let renamed = &named.1.renamed;
            for (was, is) in was.into_iter().zip(is) {
                let said = renamed.iter().any(|(a, b)| a == was && b == is);
                assert!(said, "{case}: {was} is now {is}: {renamed:?}");
            }
            assert!(renamed.iter().all(|(a, _)| a != "PE"), "{case}: {renamed:?}");
            let preview = s.preview(&plan.command).unwrap();
            s.commit(preview).unwrap();

            let after = wired.map(|idx| at(&s, idx));
            assert_eq!([&after[0].1, &after[1].1], is, "{case}");
            assert_ne!(after[0].0, after[1].0, "{case}: two points");
            assert_eq!(conflicts(&s), Vec::<&str>::new(), "{case}");
            for i in 0..2 {
                assert!(after[i].2.is_some(), "{case}: the wire stays");
                assert_eq!(after[i].2, before[i].2, "{case}: and on its terminal");
            }
            assert_eq!(pins(&held_part(&s, "ACM-PLC-16").item), pins(&fresh), "{case}");
        }
    }
}

/// Doc 11 §3.2, "by every way there": a correction of the project's copy of a valve that stands on a terminal is refused
/// in words where it gives the valve a coil with pins to wire; the parts of an EDZ laid over that copy leave the
/// internal coil a person gave it (doc 14 §5.2.3 rule 5) and say what they read.
#[test]
fn no_change_of_a_seated_valve_s_part_leaves_a_coil_to_wire_on_a_terminal() {
    use crate::valve_count as vt;
    let fndefs = eplan::fndef_map(None).unwrap();
    let input = ImportInput::new(
        "v.xml",
        br#"<partsmanagement><part P_ARTICLE_PARTNR="V1" P_ARTICLE_MANUFACTURER="Acme" P_ARTICLE_ORDERNR="77">
            <functiontemplate connectionDesignation="A1&#10;A2" functiondefinition="200.1.0"/>
            <functiontemplate connectionDesignation="1&#10;2&#10;3&#10;4&#10;5" functiondefinition="5100.7.3"/></part>
            </partsmanagement>"#
            .to_vec(),
    )
    .unwrap();
    let mut s = vt::project(2110);
    let (_, doc) = vt::own_terminal(&s, "OWN-VTM-4", Some((4, 16)), 4);
    let t = vt::place_part(&mut s, &doc, None, (40_000_000, 40_000_000), None).expect("placed");
    let own = Uuid::from_u128(0xB0).to_string();
    let zero = format!("sha256:{}", "0".repeat(64));
    let id = |item: Uuid| ew_ids::v5::lib_copy_id::<()>(own.parse().unwrap(), item).as_uuid();
    let (maker, part) = (Uuid::from_u128(0xB1), Uuid::from_u128(0xB2));
    let starter = ew_schema::starter::LIBRARY;
    let piece = |key: &str, main: bool, cps: &[u16]| {
        json!({"fndef": {"library": starter.to_string(),
            "item": ew_ids::v5::library_item_id(starter, key).to_string(), "version_req": "*", "key": key},
            "main": main, "cps": cps})
    };
    // The valve a person made for the terminal: a 3/2 valve with the internal coil.
    let copies: Vec<_> = (["EW-GEN-VLV-2", "EW-GEN-VLV-3"].iter())
        .flat_map(|n| vt::valve_copies(&s, t, common::library_part(&s, n)))
        .filter(|d| d["$k"] == "fndef")
        .map(|d| (d["id"].to_string(), d))
        .collect::<BTreeMap<_, _>>()
        .into_values()
        .collect();
    let cps: Vec<_> = (["2", "1", "3"].iter().enumerate())
        .map(|(i, p)| json!({"idx": i, "designation": p}))
        .collect();
    let mut docs: Vec<serde_json::Value> = copies;
    docs.push(serde_json::to_value(copy(json!({
        "$k": "manufacturer", "id": id(maker).to_string(), "library_id": own, "item_id": maker.to_string(),
        "version": "1.0.0", "sha256": zero, "key": "Acme", "name": "Acme"
    }))).unwrap());
    docs.push(serde_json::to_value(copy(json!({
        "$k": "part", "id": id(part).to_string(), "library_id": own, "item_id": part.to_string(),
        "version": "1.0.0", "sha256": zero, "meta": {"key": "acme.v1"},
        "manufacturer": {"library": own, "item": maker.to_string(), "version_req": "*"},
        "part_number": "V1", "cp_pattern": cps,
        "function_template": [piece("ew.fn.valve-3-2-sol-spring", true, &[0, 1, 2]), piece("ew.fn.valve-solenoid", false, &[])],
        "sections": {"fluid": {"solenoids": ["12"]}}
    }))).unwrap());
    vt::run(&mut s, "library.embed", json!({"copies": docs})).expect("held");
    vt::run(
        &mut s,
        "valve.set_positions",
        json!({"terminal": t.to_string(), "rows": [
            {"position": 1, "holds": {"valve": {"state": "used", "part": id(part).to_string()}}}]}),
    )
    .expect("seated");
    // Corrected in the project, with no output bound to its coil.
    let bound: Vec<Uuid> = (s.query().table::<ew_schema::Channel>().iter())
        .filter(|(_, c)| c.binding.is_some())
        .map(|(id, _)| id.as_uuid())
        .collect();
    for ch in bound {
        let free = json!({"channel": ch.to_string(), "endpoint": null});
        vt::run(&mut s, "plc.bind_channel", free).expect("unbound");
    }
    let mut item = {
        let q = s.query();
        serde_json::to_value(&q.parts().get(ew_ids::Id::from_uuid(id(part))).expect("held").item).unwrap()
    };
    item["function_template"][1] = piece("ew.fn.valve-coil", false, &[3, 4]);
    item["cp_pattern"] = json!(
        (["2", "1", "3", "A1", "A2"].iter().enumerate())
            .map(|(i, p)| json!({"idx": i, "designation": p}))
            .collect::<Vec<_>>()
    );
    let correct = json!({"copy": id(part).to_string(), "part": item});
    let e = vt::run(&mut s, "part.edit_copy", correct).expect_err("corrected");
    assert!(e.contains("V1 has a coil with its own"), "{e}");
    // The file's data laid over it.
    let import = s.eplan_parts(&input, &fndefs, None).unwrap();
    let plan =
        (s.update_parts_from_import(&import).expect("laid over").plan).expect("its order number comes in");
    let stays: Vec<String> = plan
        .stays
        .iter()
        .map(|l| ew_api::catalogue().text_for(l, None))
        .collect();
    assert!(
        stays
            .iter()
            .any(|l| l.contains("internal coil") && l.contains("(A1, A2)")),
        "{stays:?}"
    );
    let done = s.preview(&plan.command).and_then(|p| s.commit(p));
    done.unwrap_or_else(|e| panic!("{e}"));
    let q = s.query();
    let held = &q.parts().get(ew_ids::Id::from_uuid(id(part))).expect("held").item;
    let keys: Vec<String> = drawn(held).into_iter().map(|(k, _)| k).collect();
    assert_eq!(keys, ["ew.fn.valve-3-2-sol-spring", "ew.fn.valve-solenoid"]);
}

/// Doc 14 §5.2.3 rule 5: whatever a person made a valve (its coil the internal one, a valve of fewer ports, a black
/// box) stays over a file that reads it otherwise, in My parts and in a project's copy; what the import says and the
/// update's lines name what the file reads.
#[test]
fn an_import_keeps_what_a_person_made_a_part_and_names_what_the_file_reads() {
    let fndefs = eplan::fndef_map(None).unwrap();
    let input = ImportInput::new(
        "v.xml",
        br#"<partsmanagement><part P_ARTICLE_PARTNR="V1" P_ARTICLE_MANUFACTURER="Acme" P_ARTICLE_ORDERNR="77">
            <functiontemplate connectionDesignation="A1&#10;A2" functiondefinition="200.1.0"/>
            <functiontemplate connectionDesignation="1&#10;2&#10;3&#10;4&#10;5" functiondefinition="5100.7.3"/></part>
            </partsmanagement>"#
            .to_vec(),
    )
    .unwrap();
    let ports = ["4", "2", "5", "1", "3"];
    let made: [&[&str]; 2] = [
        &["ew.fn.valve-5-2-sol-spring", "ew.fn.valve-solenoid"],
        &["ew.fn.valve-3-2-sol-spring"],
    ];
    for made in made {
        let root = Dir(ew_testdir::fresh_dir("eplan-own-piece"));
        let mut s = new_session(&root);
        make_part(&mut s, "Acme", "V1", made);
        let lib = eplan::find_user_parts_library(s.libraries()).unwrap();
        let tiers = common::tiers(&root.0);
        let before = part_like(&tiers, lib, "V1");
        let write = (None, true, false);
        let done = eplan::import_into_library(s.libraries_mut(), lib, &input, &fndefs, write, false).unwrap();
        let after = part_like(&tiers, lib, "V1");
        assert_eq!(
            after.order_number.as_ref().map(ToString::to_string),
            Some("77".into())
        );
        let keys = |p| drawn(p).into_iter().map(|(k, _)| k).collect::<Vec<_>>();
        assert_eq!(keys(&after), keys(&before), "{made:?}");
        let said: Vec<String> = (done.import.report.entries.iter())
            .filter(|e| e.code == ew_api::import::Code::imp(211))
            .map(|e| ew_api::import::said_by_default(&e.say))
            .collect();
        let theirs = if made.len() == 2 { "(A1, A2)" } else { "5/2 valve" };
        assert!(said.iter().any(|l| l.contains(theirs)), "{made:?}: {said:?}");
    }
    // The project's own copy, by the update: the same rule, and the plan's lines name what the file reads.
    for key in [
        "ew.fn.blackbox",
        "ew.fn.valve-3-2-sol-spring",
        "ew.fn.valve-5-2-lever",
    ] {
        let (project, records, mut lib) = common::sample_records();
        let own = project.id.to_string();
        let zero = format!("sha256:{}", "0".repeat(64));
        let id = |item: Uuid| {
            ew_ids::v5::lib_copy_id::<()>(own.parse().unwrap(), item)
                .as_uuid()
                .to_string()
        };
        let (maker, part) = (Uuid::from_u128(0xB1), Uuid::from_u128(0xB2));
        lib.push(copy(json!({
            "$k": "manufacturer", "id": id(maker), "library_id": own, "item_id": maker.to_string(),
            "version": "1.0.0", "sha256": zero, "key": "Acme", "name": "Acme"
        })));
        let pins: &[&str] = if key.contains("3-2") { &ports[1..4] } else { &ports };
        let starter = ew_schema::starter::LIBRARY;
        let cps: Vec<_> = (pins.iter().enumerate())
            .map(|(i, p)| json!({"idx": i, "designation": p}))
            .collect();
        lib.push(copy(json!({
            "$k": "part", "id": id(part), "library_id": own, "item_id": part.to_string(),
            "version": "1.0.0", "sha256": zero, "meta": {"key": "acme.v1"},
            "manufacturer": {"library": own, "item": maker.to_string(), "version_req": "*"},
            "part_number": "V1", "cp_pattern": cps,
            "function_template": [{
                "fndef": {"library": starter.to_string(), "item": ew_ids::v5::library_item_id(starter, key).to_string(),
                    "version_req": "^1", "key": key},
                "main": true, "cps": (0..pins.len()).collect::<Vec<_>>()
            }]
        })));
        let s = common::session_of(project, records, lib);
        let import = s.eplan_parts(&input, &fndefs, None).unwrap();
        let update = s.update_parts_from_import(&import).unwrap();
        let plan = update.plan.expect("its order number comes in");
        let lines: Vec<String> = plan.copies[0].summary.iter().map(ew_api::Text::english).collect();
        assert!(
            !lines.iter().any(|l| l.starts_with("Function: ")),
            "{key}: {lines:?}"
        );
        assert!(
            plan.stays
                .iter()
                .any(|l| ew_api::catalogue().text_for(l, None).contains("5/2 valve")),
            "{key}: {:?}",
            plan.stays
        );
    }
}

/// Doc 14 §5.2.3 rules 1, 3 to 5, 7 and 9, for each kind of piece a person made: it stays, a piece whose pins he left
/// unnamed takes their names from the file, and what the file has beside it comes in, with its ports. A piece with
/// other names stays with them; each keeps its place and the symbol he drew for it.
#[test]
fn a_piece_a_person_made_stays_and_the_file_adds_what_the_part_lacks() {
    let fndefs = eplan::fndef_map(None).unwrap();
    let (mark, pnp) = ("ew.fn.cylinder-sensor", "ew.fn.proximity-sensor-pnp");
    let (coil, contact) = ("ew.fn.coil", "ew.fn.contact-no");
    let sensor = "603.99.1:";
    let wires = "603.99.1: 1302.1.1:BK 1302.1.1:BN 1302.1.1:BU";
    // The pieces a person made (a `*` with a symbol of his own) with the pins he named, the file's functions with their
    // pins, and after it the pieces, the pins of the part and its ports.
    type Pieces<'a> = &'a [(&'a str, &'a str)];
    type Case<'a> = (Pieces<'a>, &'a str, Pieces<'a>, &'a str, &'a str);
    let cases: &[Case<'_>] = &[
        // A sensor as its card begins it, then with the numbers of its plug, then with a wire no piece has.
        (
            &[("*mark", ""), ("pnp", "")],
            wires,
            &[("*mark", ""), ("pnp", "BN BK BU")],
            "BN BK BU",
            "",
        ),
        (
            &[("*mark", ""), ("pnp", "1 4 3")],
            wires,
            &[("*mark", ""), ("pnp", "1 4 3")],
            "1 4 3",
            "",
        ),
        (
            &[("mark", ""), ("pnp", "")],
            "603.99.1: 1302.1.1:BK 1302.1.1:BN 1302.1.1:BU 1302.1.1:WH",
            &[("mark", ""), ("pnp", "BN BK BU")],
            "BN BK BU WH",
            "",
        ),
        (
            &[("pnp", "BN BK BU")],
            sensor,
            &[("pnp", "BN BK BU"), ("mark", "")],
            "BN BK BU",
            "",
        ),
        // A relay: its coil by its name, unnamed and by other names; a contact the file has beside his; another
        // function on the same pins.
        (
            &[("*coil", "A1 A2"), ("*contact", "13 14")],
            "4.1.1:A1,A2 4.2.1:13,14 4.2.1:23,24",
            &[("*coil", "A1 A2"), ("*contact", "13 14"), ("contact", "23 24")],
            "A1 A2 13 14 23 24",
            "",
        ),
        (&[("*coil", "")], "4.1.1:1,2", &[("*coil", "1 2")], "1 2", ""),
        (
            &[("*coil", "X1 X2")],
            "4.1.1:A1,A2",
            &[("*coil", "X1 X2")],
            "X1 X2",
            "",
        ),
        (
            &[("lamp", "A1 A2")],
            "4.1.1:A1,A2",
            &[("lamp", "A1 A2")],
            "A1 A2",
            "",
        ),
        // A contact the person did not make comes in beside, and the coil without a name takes its names.
        (
            &[("coil", "")],
            "4.1.1:A1,A2 4.2.1:13,14",
            &[("coil", "A1 A2"), ("contact", "13 14")],
            "A1 A2 13 14",
            "",
        ),
        // A valve he made monostable keeps its one solenoid.
        (
            &[("spring", "1 2 3 4 5"), ("solenoid", "14 14A")],
            "5100.7.1:1,2,3,4,5 1100.1.1:14,14A 1100.1.1:12,12A",
            &[("spring", "1 2 3 4 5"), ("solenoid", "14 14A")],
            "1 2 3 4 5 14 14A",
            "",
        ),
        // A cylinder of one port that the file gives two stays one; one of two takes the file's names.
        (&[("single", "A")], "5500.2.1:1,2", &[("single", "A")], "A", ""),
        (
            &[("double", "")],
            "5500.2.1:1,2",
            &[("double", "1 2")],
            "1 2",
            "1 2",
        ),
    ];
    let key = |short: &str| match short.trim_start_matches('*') {
        "mark" => mark,
        "pnp" => pnp,
        "coil" => coil,
        "contact" => contact,
        "lamp" => "ew.fn.lamp",
        "spring" => "ew.fn.valve-5-2-sol-spring",
        "solenoid" => "ew.fn.valve-coil",
        "single" => "ew.fn.cylinder-single-acting",
        "double" => "ew.fn.cylinder-double-acting",
        other => panic!("{other}"),
    };
    let own_symbol = LibRef {
        library: Id::from_uuid(Uuid::from_u128(0xD1)),
        item: Id::from_uuid(Uuid::from_u128(0xD2)),
        version_req: "*".into(),
        extra: Default::default(),
    };
    let root = Dir(ew_testdir::fresh_dir("eplan-each-piece"));
    let mut s = new_session(&root);
    let mut xml = String::new();
    for (n, (made, file, ..)) in cases.iter().enumerate() {
        let mut sheet = s.new_part_draft().unwrap();
        for (f, v) in [("manufacturer", "Acme"), ("part_number", &*format!("P-{n:02}"))] {
            s.set_draft_field(&mut sheet, f, v).unwrap();
        }
        for (i, (what, pins)) in made.iter().enumerate() {
            while sheet.pieces.len() <= i {
                sheet.add_piece();
            }
            for (f, v) in [("what", key(what)), ("pins", &*pins.replace(' ', ", "))] {
                s.set_draft_field(&mut sheet, &format!("pieces[{i}].{f}"), v)
                    .unwrap();
            }
        }
        s.new_part_in_my_parts(&sheet).unwrap();
        // The port's thread, which its pneumatic piece takes on.
        let templates: String = (file.split(' '))
            .map(|t| {
                let (code, pins) = t.split_once(':').unwrap();
                let pins = pins.replace(',', "&#10;");
                format!(r#"<functiontemplate connectionDesignation="{pins}" functiondefinition="{code}"/>"#)
            })
            .collect();
        xml += &format!(
            r#"<part P_ARTICLE_PARTNR="P-{n:02}" P_ARTICLE_MANUFACTURER="Acme"><variant P_ARTICLE_VARIANT="1" P_ARTICLE_CONNECTIONDESIGNATION="M5&#10;M5">{templates}</variant></part>"#
        );
    }
    let lib = eplan::find_user_parts_library(s.libraries()).unwrap();
    let docs: Vec<LibDocument> = (s.libraries().documents(lib, ew_schema::Kind::Part).into_iter())
        .map(|d| {
            let LibDocument::Part(mut p) = d else {
                panic!("a part")
            };
            let n: usize = p.item.part_number.as_str()[2..].parse().unwrap();
            for (t, (what, _)) in p.item.function_template.iter_mut().zip(cases[n].0) {
                t.symbol = what.starts_with('*').then(|| own_symbol.clone());
            }
            p.version = "1.0.5".into();
            LibDocument::Part(p)
        })
        .collect();
    s.libraries_mut().write(lib, &docs).unwrap();
    let input = ImportInput::new(
        "each.xml",
        format!("<partsmanagement>{xml}</partsmanagement>").into_bytes(),
    )
    .unwrap();
    // Read twice: what the first reading made stays.
    for pass in ["first", "again"] {
        let write = (None, true, false);
        eplan::import_into_library(s.libraries_mut(), lib, &input, &fndefs, write, false).unwrap();
        for (n, (made, file, pieces, pins, ports)) in cases.iter().enumerate() {
            let p = part_like(&common::tiers(&root.0), lib, &format!("P-{n:02}"));
            let words = |t: &str| -> Vec<String> { t.split_whitespace().map(str::to_owned).collect() };
            let want: Vec<(String, Vec<String>)> = (pieces.iter())
                .map(|(what, pins)| (key(what).to_owned(), words(pins)))
                .collect();
            let case = format!("{made:?} read from {file}, {pass}");
            assert_eq!(drawn(&p), want, "{case}");
            let own: Vec<bool> = p.function_template.iter().map(|t| t.symbol.is_some()).collect();
            let his: Vec<bool> = pieces.iter().map(|(what, _)| what.starts_with('*')).collect();
            assert_eq!(own, his, "{case}: the symbols he drew");
            let mains = p.function_template.iter().filter(|t| t.main).count();
            assert!(mains == 1 && p.function_template[0].main, "{case}");
            let (is, threads) = pins_and_ports(&p);
            assert_eq!(is, words(pins), "{case}");
            let threads: Vec<String> = threads.into_iter().map(|(p, _)| p).collect();
            assert_eq!(threads, words(ports), "{case}: the ports");
        }
    }
}
