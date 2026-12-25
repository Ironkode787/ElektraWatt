// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `parse_parts_tables`, the strict parts import into an existing project. The test tables give the
//! bootstrap's part copies (but for the provenance), deterministically; a missing or unknown column and a bad row
//! refuse the whole import with their pointer.

use crate::common;

use common::{fixture_dir, fixture_inputs, library};
use ew_ids::{Id, Uuid};
use ew_import_tables::{SiblingTables, TablesImporter, bootstrap_context, ids, parse_parts_tables};
use ew_interop_api::ImportError;
use ew_schema::{LibCopy, LibDocument, Part, Project};

fn read(name: &str) -> String {
    std::fs::read_to_string(fixture_dir().join(name)).unwrap()
}

/// The test tables' parts tables, all five.
fn fixture() -> (String, Vec<(&'static str, String)>) {
    let siblings = SiblingTables::FILE_NAMES.iter().map(|n| (*n, read(n))).collect();
    (read("parts.csv"), siblings)
}

fn parse(
    parts: &str,
    siblings: &[(&'static str, String)],
    project: Id<Project>,
) -> Result<Vec<LibCopy<Part>>, ImportError> {
    let mut s = SiblingTables::default();
    for (n, t) in siblings {
        assert!(s.set(n, t));
    }
    parse_parts_tables(parts, &s, project, "some/dir/parts.csv", &library()).map(|t| t.parts)
}

#[test]
fn the_tables_give_the_bootstraps_manufacturer_copies() {
    // One project-local manufacturer copy per manufacturer name, in name order, the bootstrap's
    // but for the provenance; the part references name them and keep no `key`.
    let (parts, siblings) = fixture();
    let mut s = SiblingTables::default();
    for (n, t) in &siblings {
        assert!(s.set(n, t));
    }
    let tables_project = ids::project_id("J-E-2416");
    let read =
        parse_parts_tables(&parts, &s, tables_project, "parts.csv", &library()).expect("the tables import");
    assert!(!read.manufacturers.is_empty());
    let batch = TablesImporter::new(library())
        .import(&fixture_inputs(), &bootstrap_context())
        .unwrap();
    for m in &read.manufacturers {
        assert_eq!(m.library_id.as_uuid(), tables_project.as_uuid());
        assert_eq!(m.item.key.as_str(), m.item.name.as_neutral().unwrap_or_default());
        let b = batch
            .lib
            .iter()
            .find_map(|d| match d {
                LibDocument::Manufacturer(b) if b.id == m.id => Some(b),
                _ => None,
            })
            .expect("the bootstrap's copy");
        assert_eq!((&b.item.key, &b.item.name), (&m.item.key, &m.item.name));
    }
    for p in &read.parts {
        assert!(p.item.manufacturer.extra.is_empty(), "{}", p.item.part_number);
        assert!(
            read.manufacturers
                .iter()
                .any(|m| m.item_id == p.item.manufacturer.item)
        );
    }
}

fn project() -> Id<Project> {
    Id::from_uuid(Uuid::from_u128(0x0190_0000_0000_7000_8000_0000_0000_0001))
}

#[test]
fn the_tables_give_the_bootstraps_part_copies() {
    let (parts, siblings) = fixture();
    let tables_project = ids::project_id("J-E-2416");
    let copies = parse(&parts, &siblings, tables_project).expect("the parts tables import");
    let batch = TablesImporter::new(library())
        .import(&fixture_inputs(), &bootstrap_context())
        .unwrap();
    let boot: Vec<&LibCopy<Part>> = batch
        .lib
        .iter()
        .filter_map(|d| match d {
            LibDocument::Part(c) => Some(c),
            _ => None,
        })
        .collect();
    assert_eq!(copies.len(), boot.len());
    for c in &copies {
        let b = boot
            .iter()
            .find(|b| b.id == c.id)
            .expect("the same copy identity");
        assert_eq!(
            (c.library_id, c.item_id, &c.version),
            (b.library_id, b.item_id, &b.version)
        );
        assert_eq!(
            c.item.meta.sources,
            vec!["parts.csv".to_owned()],
            "the base name only"
        );
        // The bootstrap's copies ship as the sample and carry CC0-1.0; a user's import states none.
        assert_eq!(c.item.meta.licence, None, "no licence on a user's import");
        assert_eq!(b.item.meta.licence.as_deref(), Some("CC0-1.0"));
        let mut item = c.item.clone();
        item.meta.sources.clone_from(&b.item.meta.sources);
        item.meta.licence.clone_from(&b.item.meta.licence);
        assert_eq!(item, b.item, "{}", c.item.part_number);
    }
}

#[test]
fn copies_are_project_local_and_deterministic() {
    let (parts, siblings) = fixture();
    let a = parse(&parts, &siblings, project()).unwrap();
    let b = parse(&parts, &siblings, project()).unwrap();
    assert_eq!(a, b);
    for c in &a {
        assert_eq!(c.library_id.as_uuid(), project().as_uuid());
        let key = c.item.meta.key.as_ref().unwrap().to_string();
        assert_eq!(c.item_id, ids::record_id("parts", &key));
        assert_eq!(
            c.id,
            ew_ids::v5::lib_copy_id(c.library_id.as_uuid(), c.item_id.as_uuid())
        );
    }
}

#[test]
fn without_siblings_the_import_is_parts_only() {
    let (parts, _) = fixture();
    let copies = parse(&parts, &[], project()).unwrap();
    assert!(!copies.is_empty());
    assert!(
        copies
            .iter()
            .all(|c| c.item.cp_pattern.is_empty() && c.item.function_template.is_empty())
    );
}

/// A defect anywhere refuses the whole import, with the table, the row, the line and the reason.
#[test]
fn a_defect_refuses_the_whole_import_with_its_pointer() {
    const PARTS: &str = "key,manufacturer,part_number\nA,Acme,A1\n";
    // The parts table, part_cps.csv where there is one, and what is said of which table, row and line.
    let cases = [
        (
            "key,part_number\nA,A1\n",
            None,
            (
                "parts.csv",
                None,
                1,
                "tables-columns-missing: columns=manufacturer",
            ),
        ),
        (
            "key,manufacturer,part_number,colour\nA,Acme,A1,red\n",
            None,
            ("parts.csv", None, 1, "tables-column-unknown: column=colour"),
        ),
        (
            "key,manufacturer,part_number,kind\nA,Acme,A1,device\nB,Acme,B1,gizmo\n",
            None,
            (
                "parts.csv",
                Some("B"),
                3,
                "tables-cell-not-one-of: column=kind, value=gizmo",
            ),
        ),
        (
            "key,manufacturer,part_number,kind,accessory_kind\nA,Acme,A1,accessory,lid\n",
            None,
            (
                "parts.csv",
                Some("A"),
                2,
                "tables-cell-not-one-of: column=accessory_kind, value=lid",
            ),
        ),
        // A control character inside the key: the copy's key cannot be set.
        (
            "key,manufacturer,part_number\nA,Acme,A1\nB\tC,Acme,B1\n",
            None,
            ("parts.csv", Some("B\tC"), 3, "tables-cell-not-ident: column=key"),
        ),
        (
            PARTS,
            Some("key,part,idx,designation\nX:0,X,0,1\n"),
            (
                "part_cps.csv",
                Some("X:0"),
                2,
                "tables-unknown: what=part, value=X",
            ),
        ),
    ];
    for (parts, cps, (file, row, line, said)) in cases {
        let siblings: Vec<_> = cps.map(|c| ("part_cps.csv", c.to_owned())).into_iter().collect();
        match parse(parts, &siblings, project()) {
            Err(ImportError::Said {
                file: f,
                row: r,
                line: l,
                say,
            }) => {
                assert_eq!((f.as_str(), r.as_deref(), l), (file, row, Some(line)), "{said}");
                assert!(say.to_string().starts_with(said), "{said}: {say}");
            }
            other => panic!("{said}: {other:?}"),
        }
    }
}

/// The column `accessory_kind` says what strip accessory an accessory part is; on a part of another kind it is read
/// and not kept.
#[test]
fn an_accessory_parts_kind_is_read_from_its_column() {
    let text = "key,manufacturer,part_number,kind,accessory_kind\nA,Acme,A1,accessory,cover\nB,Acme,B1,accessory,\n\
                C,Acme,C1,device,cover\n";
    let said: Vec<Option<ew_schema::AccessoryKind>> =
        (parse(text, &[], project()).expect("the import").iter())
            .map(|c| c.item.accessory_kind.clone())
            .collect();
    assert_eq!(said, [Some(ew_schema::AccessoryKind::Cover), None, None]);
}
