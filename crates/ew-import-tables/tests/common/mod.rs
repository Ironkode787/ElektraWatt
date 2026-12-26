// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Shared helpers of the integration tests: the built-in library from `content/`, table inputs from memory or
//! from the test tables `fixtures/tables/`, a default import, the small base tables most tests start from and the
//! check of a table of defects.

#![allow(dead_code)]

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use ew_ids::Id;
use ew_import_tables::csv::{self, TableLimits};
use ew_import_tables::{BuiltinLibrary, TablesImporter, ids};
use ew_interop_api::{ImportBatch, ImportContext, ImportError, ImportInput, Severity};
use ew_schema::{Device, LibDocument, LibItem, Record};

/// The repository root.
pub fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The test tables directory `fixtures/tables/`.
pub fn fixture_dir() -> PathBuf {
    repo().join("fixtures/tables")
}

/// Every `*.json` library document of `content/<sub>` (not recursive).
pub fn content_docs(sub: &str) -> Vec<LibDocument> {
    let dir = repo().join("content").join(sub);
    let mut paths: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("reading content/{sub}: {e}"))
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .collect();
    paths.sort();
    paths
        .iter()
        .map(|p| {
            let text = std::fs::read_to_string(p).unwrap();
            LibDocument::from_json(&text).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
        })
        .collect()
}

/// The built-in library of the tables: the `@qet10` symbols, the FnDefs and the forms. Read from
/// `content/` once per test binary; every call returns a copy.
pub fn library() -> BuiltinLibrary {
    static LIBRARY: OnceLock<BuiltinLibrary> = OnceLock::new();
    LIBRARY
        .get_or_init(|| {
            let mut docs = content_docs("symbols/qet10");
            docs.extend(content_docs("fndefs"));
            docs.extend(content_docs("forms"));
            BuiltinLibrary::new(docs).expect("the starter content is a valid built-in library")
        })
        .clone()
}

/// Inputs from `(file name, text)` pairs.
pub fn inputs(files: &[(&str, &str)]) -> Vec<ImportInput> {
    files
        .iter()
        .map(|(n, t)| ImportInput::new(n, t.as_bytes().to_vec()).unwrap())
        .collect()
}

/// The test tables `fixtures/tables/` as inputs, in file-name order.
pub fn fixture_inputs() -> Vec<ImportInput> {
    csv_inputs(&fixture_dir())
}

/// The `*.csv` files of `dir` as inputs, in file-name order.
fn csv_inputs(dir: &Path) -> Vec<ImportInput> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("reading {}: {e}", dir.display()))
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "csv"))
        .collect();
    paths.sort();
    paths
        .iter()
        .map(|p| {
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            ImportInput::new(&name, std::fs::read(p).unwrap()).unwrap()
        })
        .collect()
}

/// A default context (the project ID is not used by the bootstrap).
pub fn context() -> ImportContext {
    ImportContext::new(Id::from_uuid(ew_ids::Uuid::nil()))
}

/// Imports `inputs` with the built-in library and the default context.
pub fn import(inputs: &[ImportInput]) -> Result<ImportBatch, ImportError> {
    TablesImporter::new(library()).import(inputs, &context())
}

/// The minimal valid project table.
pub const PROJECT_CSV: &str = "key,derivation_profile\nJ-E-2416,2027.1\n";

/// One schematic page.
pub const PAGES: &str =
    "key,number,kind,form,grid\n101,101,multi_line,ew.frame.qet-a4-landscape-grid,qet10\n";

/// The base tables: page 101, three breakers of the points 1, 2, N and N, of which -1F1 is drawn, and one cable.
const BASE: [(&str, &str); 5] = [
    ("project.csv", PROJECT_CSV),
    ("pages.csv", PAGES),
    (
        "devices.csv",
        "key,letter,counter,cable\n-1F1,F,1,\n-2F1,F,2,\n-3F1,F,3,\n-1W1,W,1,true\n",
    ),
    (
        "functions.csv",
        "key,device,fndef\n-1F1,-1F1,ew.fn.mcb-1pn\n-2F1,-2F1,ew.fn.mcb-1pn\n-3F1,-3F1,ew.fn.mcb-1pn\n",
    ),
    (
        "representations.csv",
        "key,functions,page,symbol,cell\n-1F1,-1F1,101,ew.iec.mcb-1pn@qet10,B2\n",
    ),
];

/// Imports the base tables with `files`, each in the place of the base table of its name or beside them.
pub fn run(files: &[(&str, &str)]) -> ImportBatch {
    run_in(&context(), files)
}

/// [`run`] in the context `ctx`.
pub fn run_in(ctx: &ImportContext, files: &[(&str, &str)]) -> ImportBatch {
    let base = BASE.iter().filter(|(b, _)| files.iter().all(|(n, _)| n != b));
    let all: Vec<_> = base.chain(files).copied().collect();
    let batch = (TablesImporter::new(library()).import(&inputs(&all), ctx)).expect("the import succeeds");
    let mut ids = BTreeSet::new();
    let parts = (batch.lib.iter()).filter_map(|d| match d {
        LibDocument::Part(p) => Some(p.item_id.as_uuid()),
        _ => None,
    });
    for id in batch.records.iter().filter_map(Record::id).chain(parts) {
        assert!(
            ids.insert(id),
            "two records of one ID {id}, a repeated row among them"
        );
    }
    batch
}

/// The whole report, one line per finding: `<code> <table>|<row> <text key and arguments>`; the severity stands in
/// front where it is no error.
pub fn findings(b: &ImportBatch) -> Vec<String> {
    b.report
        .entries
        .iter()
        .map(|e| {
            let severity = match e.severity {
                Severity::Error => "",
                Severity::Warning => "warning ",
                Severity::Info => "info ",
            };
            let code = e.code.to_string();
            let code = code.trim_start_matches("EW-IMP-");
            let at = e.location.as_ref().map_or(String::new(), |l| {
                let table = l.file.trim_end_matches(".csv");
                (l.item.as_ref()).map_or(table.to_owned(), |i| format!("{table}|{i}"))
            });
            format!("{severity}{code} {at} {}", e.say)
        })
        .collect()
}

/// Asserts that the import says nothing.
#[track_caller]
pub fn assert_clean(b: &ImportBatch) {
    assert_eq!(findings(b), [""; 0]);
}

/// The rows of `files` the batch holds a record or a part of, as `<table>|<key>`; the rows of a table that adds to a
/// part (`part_cps`, `part_templates`, `part_plc`, `cable_cores`) as `<table>|<part> x<how many the part has>`.
fn kept(b: &ImportBatch, files: &[(&str, &str)]) -> Vec<String> {
    let source = |r: &Record| {
        let value = serde_json::to_value(r).expect("a record is JSON");
        value["source_ref"]["key"].as_str().map(str::to_owned)
    };
    let sources: Vec<String> = b.records.iter().filter_map(source).collect();
    let mut out = Vec::new();
    for (file, text) in files {
        let table = file.trim_end_matches(".csv");
        for doc in &b.lib {
            let LibDocument::Part(p) = doc else { continue };
            let n = match table {
                "part_cps" => p.item.cp_pattern.len(),
                "part_templates" => p.item.function_template.len(),
                "part_plc" => usize::from(p.item.sections.plc.is_some()),
                "cable_cores" => p.item.sections.cable_cores.len(),
                _ => continue,
            };
            let key = p
                .item
                .meta
                .key
                .as_ref()
                .expect("a part of the tables has its key");
            out.push(format!("{table}|{key} x{n}"));
        }
        let Ok(rows) = csv::parse(text.as_bytes(), &TableLimits::default()) else {
            continue;
        };
        for i in 0..rows.row_count() {
            let key = rows.cell(text.as_bytes(), i, 0);
            let id: Id<LibItem> = ids::record_id(table, key);
            let at = ids::source_key(table, key);
            // The layout records name no source row: their ID does.
            let made = sources.contains(&at)
                || b.records.iter().any(|r| r.id() == Some(id.as_uuid()))
                || (b.lib.iter()).any(|d| matches!(d, LibDocument::Part(p) if p.item_id == id));
            if made && !out.contains(&at) {
                out.push(at);
            }
        }
    }
    out
}

/// A defect: its name, the tables that hold it (they join the base tables or take their place), the whole report as
/// [`findings`] writes it (the start of a line is enough) and the rows of those tables that are kept.
pub type Defect<'a> = (&'a str, &'a [(&'a str, &'a str)], &'a [&'a str], &'a [&'a str]);

/// Asserts of every defect that it is reported at its row, that its row is dropped and that the good rows stay.
/// The tables of `also` are base tables too.
#[track_caller]
pub fn check_defects(also: &[(&str, &str)], defects: &[Defect]) {
    let mut wrong = String::new();
    for (name, files, says, keeps) in defects {
        let also = also.iter().filter(|(a, _)| files.iter().all(|(n, _)| n != a));
        let all: Vec<_> = also.chain(*files).copied().collect();
        let b = run(&all);
        let (said, kept) = (findings(&b), kept(&b, files));
        if said.len() != says.len() || !said.iter().zip(*says).all(|(s, start)| s.starts_with(start)) {
            wrong += &format!("{name}: reported {said:#?}, expected {says:#?}\n");
        }
        if kept != *keeps {
            wrong += &format!("{name}: kept {kept:?}, expected {keeps:?}\n");
        }
    }
    assert!(wrong.is_empty(), "{wrong}");
}

/// The device of row `key`.
pub fn device<'b>(b: &'b ImportBatch, key: &str) -> Option<&'b Device> {
    let id: Id<Device> = ids::record_id("devices", key);
    b.records.iter().find_map(|r| match r {
        Record::Device(d) if d.id == id => Some(d),
        _ => None,
    })
}
