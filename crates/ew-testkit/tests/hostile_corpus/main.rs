// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The hostile corpus test (NFR-SEC-02): every file of `crates/ew-testkit/hostile/` (its index is
//! the folder's `README.md`) through the public entry point of its parser, the importers through their front
//! door, with its verdict asserted whole (a refusal's text, or the findings a reader reports) and at most 256
//! MiB of extra peak allocation each, counted by this binary's own global allocator ([`alloc`]). No time is
//! asserted. The SQL files are `ew-sqlview`'s (`the_hostile_sql_corpus_is_refused_file_by_file`): SQLite
//! allocates through its own allocator, not this one, and its limits are the sandbox's (`SQLITE_LIMIT_*`, the
//! deadline).

mod alloc;
mod generate;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use ew_api::import::{Said, StarterLibrary, front_door, import_qet};
use ew_api::{MemoMode, Session, StoreOptions};

#[global_allocator]
static COUNTING: alloc::Counting = alloc::Counting;

/// NFR-SEC-02's bound: the extra peak allocation of one hostile file (doc 14 §11's 256 MB, §12 O3).
const BOUND: usize = 256 << 20;

/// The program name the opens give the store.
const APP: &str = "hostile-corpus";

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn hostile() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("hostile")
}

/// The files of the class `class`: the committed ones (the generated binaries compared with the generator, which
/// `EW_BLESS=1` writes) and the ones made at each run, by name.
fn files(class: &str) -> BTreeMap<String, Vec<u8>> {
    let prefix = format!("{class}/");
    for (path, bytes) in generate::committed() {
        if path.starts_with(&prefix) {
            let on_disk = hostile().join(path);
            ew_testdir::compare_or_bless(&on_disk, &bytes);
        }
    }
    let mut out: BTreeMap<String, Vec<u8>> = std::fs::read_dir(hostile().join(class))
        .unwrap()
        .map(|e| {
            let e = e.unwrap();
            (
                e.file_name().to_string_lossy().into_owned(),
                std::fs::read(e.path()).unwrap(),
            )
        })
        .collect();
    for (path, bytes) in generate::large() {
        if let Some(name) = path.strip_prefix(&prefix) {
            assert!(
                out.insert(name.to_owned(), bytes).is_none(),
                "{path} is generated, not committed"
            );
        }
    }
    out
}

/// Runs every file of `class` through `verdict` and asserts the verdicts whole, in file order, and each file's extra
/// peak allocation within [`BOUND`].
fn class(class: &str, expected: &[(&str, &str)], verdict: impl Fn(&str, &[u8]) -> String) {
    let files = files(class);
    let mut got = Vec::new();
    for (name, bytes) in &files {
        let (text, peak) = alloc::extra_peak(|| verdict(name, bytes));
        assert!(
            peak <= BOUND,
            "{class}/{name}: {peak} bytes of extra peak allocation, over {BOUND}"
        );
        got.push((name.clone(), text));
    }
    let want: Vec<(String, String)> = expected
        .iter()
        .map(|(n, v)| ((*n).to_owned(), (*v).to_owned()))
        .collect();
    assert_eq!(got, want, "the verdicts of {class}/");
}

/// The starter content the importers resolve built-in keys in, read once before any measurement.
fn library() -> &'static StarterLibrary {
    static LIB: OnceLock<StarterLibrary> = OnceLock::new();
    LIB.get_or_init(|| StarterLibrary::from_dir(&repo().join("content")).expect("the starter content"))
}

/// The import's report entries, one `<code> <severity> <message>` each.
fn report(entries: &[ew_api::import::ReportEntry]) -> String {
    let lines: Vec<String> = entries
        .iter()
        .map(|e| {
            format!(
                "{} {:?} {}",
                e.code,
                e.severity,
                ew_api::import::said_by_default(&e.say)
            )
        })
        .collect();
    format!("imported; report: {}", lines.join(" | "))
}

/// A QElectroTech project through the front door into a new project (`import.apply`).
#[test]
fn qet_projects() {
    let lib = library();
    class(
        "qet",
        &[
            (
                "attributes-over-the-limit.qet",
                "input exceeds the XML attributes per element limit of 8192",
            ),
            (
                "billion-laughs.qet",
                "malformed input at line 1: a DOCTYPE is not accepted",
            ),
            (
                "depth-over-the-limit.qet",
                "input exceeds the XML depth limit of 256",
            ),
            (
                "external-entity.qet",
                "malformed input at line 1: a DOCTYPE is not accepted",
            ),
            (
                "infinite-coordinate.qet",
                "imported; report: EW-IMP-002 Error element skipped: bad x/y",
            ),
            (
                "nan-coordinate.qet",
                "imported; report: EW-IMP-002 Error element skipped: bad x/y",
            ),
        ],
        |name, bytes| match import_qet(name, bytes.to_vec(), lib) {
            Ok(imported) => report(&imported.batch.report.entries),
            Err(r) => r.said_by_default(),
        },
    );
}

/// A QElectroTech element definition as the window's Import and `ew import qet` take one: through the front door
/// (`import_qet`). The standalone element importer has no caller outside the project importer at 0.1.0; it is the fuzz
/// target `qet_element`'s, and `ew-import-qet` is confined to `ew-api` (ADR-0024 decision 4).
#[test]
fn qet_elements() {
    let lib = library();
    class(
        "elmt",
        &[
            (
                "billion-laughs.elmt",
                "malformed input at line 1: a DOCTYPE is not accepted",
            ),
            (
                "external-entity.elmt",
                "malformed input at line 1: a DOCTYPE is not accepted",
            ),
        ],
        |name, bytes| match import_qet(name, bytes.to_vec(), lib) {
            Ok(imported) => report(&imported.batch.report.entries),
            Err(r) => r.said_by_default(),
        },
    );
}

/// A DXF drawing as `ew import dxf` and the window's Import take one: through the front door into a new page of an
/// empty project (`dxf_page_batch`), drawn in millimetres where it names no unit.
#[test]
fn dxf_drawings() {
    let session = Session::from_records(
        serde_json::from_str(
            r#"{"id":"7f0c2a91-5d3e-7b48-9a61-0e2f4c8d1b39","derivation_profile":"2027.1"}"#,
        )
        .unwrap(),
        [],
        [],
        ew_api::SessionOptions::default(),
    )
    .unwrap();
    let options = ew_api::dxf::DxfOptions {
        unit: Some(ew_api::dxf::Unit::Millimetre),
        ..Default::default()
    };
    // The one finding of a drawing that is read without trouble but names no unit.
    const UNIT_CHOSEN: &str = "imported; report: EW-IMP-251 Warning The drawing names no unit; it was read in millimetres as chosen.";
    class(
        "dxf",
        &[
            (
                "block-doubling.dxf",
                "input exceeds the DXF memory limit of 192\u{a0}MiB",
            ),
            (
                "code-not-a-number.dxf",
                "malformed input at line 5: a group code is not a number",
            ),
            (
                "entities-over-the-limit.dxf",
                "input exceeds the DXF memory limit of 192\u{a0}MiB",
            ),
            ("hatch-empty-loops.dxf", UNIT_CHOSEN),
            (
                "insert-cycle.dxf",
                "imported; report: EW-IMP-001 Error An item was not imported: the block A is nested deeper than 32 \
                 levels.",
            ),
            (
                "line-over-1-mib.dxf",
                "input exceeds the DXF line length limit of 1\u{a0}MiB",
            ),
            ("long-handles.dxf", UNIT_CHOSEN),
            (
                "minsert-bomb.dxf",
                "input exceeds the DXF block expansion (shapes) limit of 1\u{a0}000\u{a0}000",
            ),
            (
                "minsert-nested.dxf",
                "input exceeds the DXF memory limit of 192\u{a0}MiB",
            ),
            (
                "nan-coordinate.dxf",
                "imported; report: EW-IMP-002 Error An item has a coordinate that is not a number and was not \
                 imported.",
            ),
            (
                "truncated-binary.dxf",
                "malformed input: the binary file ends inside a value",
            ),
        ],
        |name, bytes| match session.dxf_page_batch(name, bytes.to_vec(), &options) {
            Ok(batch) => report(&batch.report.entries),
            Err(e) => e.said_by_default(),
        },
    );
}

/// An EPLAN symbol input as `ew symbol import` and the editor's Open take one: through the front door
/// (`import_eplan`, M25-p2#3), its refusal in the words `ew` prints.
#[test]
fn eplan_symbol_inputs() {
    const DEPTH: &str = "input exceeds the XML depth limit of 64";
    const DECLARED: &str = "The EPLAN XML is malformed or contains forbidden declarations.";
    class(
        "eplan",
        &[
            ("billion-laughs.xml", DECLARED),
            ("depth-10000.xml", DEPTH),
            (
                "element-of-200000-attributes.xml",
                "input exceeds the XML attributes per element limit of 256",
            ),
            (
                "entry-parent.edz",
                "malformed input: the archive entry name leads out of the archive (“..”): “../x.xml”",
            ),
            ("external-entity.xml", DECLARED),
            (
                "parts-pins-over-the-budget.xml",
                "input exceeds the graphics per import limit of 65\u{a0}536",
            ),
            (
                "ratio-over-200.edz",
                "input exceeds the archive entry expansion ratio limit of 200\u{a0}:\u{a0}1",
            ),
            (
                "seven-zip-dictionary-4-gib.edz",
                "input exceeds the expanded archive size limit of 64\u{a0}MiB",
            ),
            (
                "seven-zip-entries-over-the-limit.edz",
                "input exceeds the archive entry count limit of 4096",
            ),
        ],
        |name, bytes| match ew_api::symbols::import_eplan(bytes, name, "hostile") {
            Ok(drafts) => format!("imported {} drafts", drafts.len()),
            Err(e) => e.to_string(),
        },
    );
}

/// The same files as the EDZ and parts XML part reader takes them (`eplan::parts_import`), through the
/// front door: the verdict is the kind of refusal; a file the reader reads gives its parts, never more than the pin
/// budget.
#[test]
fn eplan_part_inputs() {
    use ew_api::catalog::{CatalogTarget, ImportInput};
    let sha_target = CatalogTarget::new(ew_ids::Uuid::from_u128(7));
    class(
        "eplan",
        &[
            ("billion-laughs.xml", "malformed"),
            ("depth-10000.xml", "limit"),
            ("element-of-200000-attributes.xml", "limit"),
            ("entry-parent.edz", "malformed"),
            ("external-entity.xml", "malformed"),
            ("parts-pins-over-the-budget.xml", "parts: 17"),
            ("ratio-over-200.edz", "limit"),
            ("seven-zip-dictionary-4-gib.edz", "limit"),
            ("seven-zip-entries-over-the-limit.edz", "limit"),
        ],
        |name, bytes| {
            let input = ImportInput::new(name, bytes.to_vec()).expect("a file name");
            let sizes = [bytes.len() as u64];
            let run = ew_api::import::front_door(name, &sizes, &sha_target.limits, None, || {
                ew_api::eplan::parts_import(
                    &input,
                    &ew_api::eplan::FndefMap::shipped(),
                    &[],
                    &sha_target,
                    &ew_api::part_store::Functions::default().lay(ew_api::part_store::Word::File),
                )
            });
            match run {
                Ok(i) => format!("parts: {}", i.rows.len()),
                Err(ew_api::import::Refusal::Import(ew_api::import::ImportError::LimitExceeded {
                    ..
                })) => "limit".to_owned(),
                Err(ew_api::import::Refusal::Import(_)) => "malformed".to_owned(),
                Err(other) => format!("other: {}", other.said_by_default()),
            }
        },
    );
}

/// A supplier's parts workbook through the front door (`parse_parts`, as `ew import parts` and the window read one).
#[test]
fn xlsx_parts_tables() {
    use ew_api::catalog::{CatalogTarget, ColumnMap, ImportInput, parse_parts};
    let map = ColumnMap::new(
        None,
        [("manufacturer", "Manufacturer"), ("part_number", "Part number")],
    )
    .expect("a valid map");
    class(
        "xlsx",
        &[
            (
                "billion-laughs.xlsx",
                "malformed input: not a readable XLSX workbook: a part declares a DOCTYPE, and DTDs are refused",
            ),
            (
                "entry-absolute.xlsx",
                "malformed input: not a readable XLSX workbook: the archive entry name is an absolute path: “/x”",
            ),
            (
                "entry-drive.xlsx",
                "malformed input: not a readable XLSX workbook: the archive entry name contains “:” (a drive \
                 path): “C:x”",
            ),
            (
                "entry-parent.xlsx",
                "malformed input: not a readable XLSX workbook: the archive entry name leads out of the archive \
                 (“..”): “../../x”",
            ),
            (
                "external-entity.xlsx",
                "malformed input: not a readable XLSX workbook: a part declares a DOCTYPE, and DTDs are refused",
            ),
            (
                "ratio-over-200.xlsx",
                "input exceeds the archive entry expansion ratio limit of 200\u{a0}:\u{a0}1",
            ),
            (
                "zip-bomb.xlsx",
                "input exceeds the unpacked size of _rels/.rels limit of 4\u{a0}KiB",
            ),
        ],
        |name, bytes| {
            let input = ImportInput::new(name, bytes.to_vec()).expect("a file name");
            let target =
                CatalogTarget::new(ew_ids::Uuid::from_u128(0x0190_d8a4_6d3e_7c41_8f00_0000_0000_0001));
            let sizes = [bytes.len() as u64];
            match front_door(name, &sizes, &target.limits, None, || {
                parse_parts(
                    &input,
                    &map,
                    &[],
                    &target,
                    &ew_api::part_store::Functions::default().lay(ew_api::part_store::Word::File),
                )
            }) {
                Ok(p) => format!("imported {} parts", p.parts.len()),
                Err(r) => r.said_by_default(),
            }
        },
    );
}

/// An `.ewz` opened as every reader opens one (`Session::open_ewz`).
#[test]
fn ewz_archives() {
    let dir = ew_testdir::Tmp::new("ew-hostile-ewz");
    class(
        "ewz",
        &[
            (
                "65536-entries.ewz",
                "the .ewz is refused: not an archive of the expected form: bytes between the central directory \
                 and the end record",
            ),
            (
                "parent-entry.ewz",
                "the .ewz is refused: the entry name `../x` is not allowed: a `..` segment",
            ),
        ],
        |name, bytes| {
            let path = dir.join(name);
            std::fs::write(&path, bytes).unwrap();
            match Session::open_ewz(&path, APP) {
                Ok(_) => "opened".to_owned(),
                Err(e) => e.to_string(),
            }
        },
    );
}

/// The sample project's files, read once.
fn sample_files() -> &'static BTreeMap<String, Vec<u8>> {
    static FILES: OnceLock<BTreeMap<String, Vec<u8>>> = OnceLock::new();
    FILES.get_or_init(|| {
        fn walk(dir: &Path, base: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
            for e in std::fs::read_dir(dir).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    walk(&p, base, out);
                } else {
                    let rel = p.strip_prefix(base).unwrap().to_string_lossy().replace('\\', "/");
                    out.insert(rel, std::fs::read(&p).unwrap());
                }
            }
        }
        let dir = Path::new(ew_testdir::SAMPLE);
        let mut out = BTreeMap::new();
        walk(dir, dir, &mut out);
        out
    })
}

/// The sample's first page file.
fn first_page() -> String {
    sample_files()
        .keys()
        .find(|p| p.starts_with("pages/"))
        .expect("the sample has page files")
        .clone()
}

/// What an open reports about `page`: the access, then each finding on the file.
fn open_verdict(report: &ew_api::OpenReport, page: &str) -> String {
    let findings: Vec<String> = report
        .findings
        .iter()
        .filter(|f| f.file.as_ref().is_some_and(|p| p.as_str() == page))
        .map(ToString::to_string)
        .collect();
    format!("{:?}; {}", report.access, findings.join(" | "))
}

/// A JSONL line in place of the sample's first page file, opened from memory as `ew diff`'s revision side opens one.
#[test]
fn jsonl_lines() {
    let page = first_page();
    sample_files();
    let changed = format!(
        "ReadOnly(Requested); {page}: changed outside ElektraWatt (the hash differs from the manifest)"
    );
    class(
        "jsonl",
        &[
            (
                "line-over-16-mib.jsonl",
                &format!(
                    "{changed} | EW-CORE-019 {page}:1: line of 16777217 bytes, more than the limit of 16777216"
                ),
            ),
            (
                "nested-past-depth-64.jsonl",
                &format!("{changed} | EW-CORE-019 {page}:1: nesting deeper than 64"),
            ),
        ],
        |_, bytes| {
            let mut files = sample_files().clone();
            files.insert(page.clone(), bytes.to_vec());
            match Session::open_in_memory(&files, StoreOptions::new(APP), "open", MemoMode::default()) {
                Ok((_, report)) => open_verdict(&report, &page),
                Err(e) => e.to_string(),
            }
        },
    );
}

/// SVG assets as the window and `item.place` take a picked or dropped file (`asset_ref_of`, `sniff`).
#[test]
fn svg_assets() {
    class(
        "svg",
        &[
            (
                "external-href.svg",
                "the SVG file is refused: it references something outside the document; remove linked or \
                 embedded images and fonts (convert text to outlines) and export it again as a plain SVG; add a \
                 raster picture as its own PNG or JPEG file",
            ),
            (
                "internal-subset.svg",
                "the SVG file is refused: it declares an entity; this is the editing data Illustrator writes \
                 with \"Preserve Illustrator Editing Capabilities\": save the SVG again with that option off \
                 (File > Save As, SVG Options), or save it from Inkscape as \"Plain SVG\"",
            ),
            (
                "script.svg",
                "the SVG file is refused: it has a script; a drawing's image never runs code: remove the \
                 scripts and interactivity, then export it again as a plain SVG",
            ),
        ],
        |_, bytes| match ew_api::asset_ref_of(bytes) {
            Ok(r) => format!("accepted as {:?}", r.format),
            // The refusal as a person reads it (the commands' keys), in English.
            Err(e) => ew_api::asset_error_text(&e).english(),
        },
    );
}

/// Raster assets: taken as an asset (`asset_ref_of`), then decoded as every renderer and writer decodes one.
#[test]
fn raster_assets() {
    use ew_dl::ImageFormat;
    class(
        "raster",
        &[
            (
                "jpeg-without-end-marker.jpg",
                "taken as Jpeg of Some((16, 8)); not decoded",
            ),
            // The gate refuses a declared size over the decode limit, in words.
            (
                "png-2-31-pixels.png",
                "the PNG image is 65536 × 32768 pixels, more than a drawing can show (at most 16777216 pixels and \
                 65535 on a side); scale it down and add it again",
            ),
        ],
        |_, bytes| match ew_api::asset_ref_of(bytes) {
            Ok(r) => {
                let format = match r.format {
                    ew_schema::AssetFormat::Png => ImageFormat::Png,
                    ew_schema::AssetFormat::Jpeg => ImageFormat::Jpeg,
                    ew_schema::AssetFormat::Svg => ImageFormat::Svg,
                    other => return format!("taken as {other:?}; not an image"),
                };
                let decoded = ew_render_cpu::decode_image(format, bytes);
                format!(
                    "taken as {:?} of {:?}; {}",
                    r.format,
                    r.size,
                    if decoded.is_some() {
                        "decoded"
                    } else {
                        "not decoded"
                    }
                )
            }
            Err(e) => e.to_string(),
        },
    );
}

/// NFR-SEC-16: a project copy whose page file is a symbolic link opens read-only with the page missing; the link is
/// never followed (Unix only: making a link needs no privilege there).
#[cfg(unix)]
#[test]
fn a_page_file_that_is_a_symbolic_link_is_not_followed() {
    let root = ew_testdir::Tmp::new("ew-hostile-link");
    let dir = root.join("sample.ew");
    for (rel, bytes) in sample_files() {
        let path = dir.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }
    let page = first_page();
    let target = root.join("elsewhere.jsonl");
    std::fs::write(&target, &sample_files()[&page]).unwrap();
    std::fs::remove_file(dir.join(&page)).unwrap();
    std::os::unix::fs::symlink(&target, dir.join(&page)).unwrap();
    let mut store = StoreOptions::new(APP);
    store.state_dir = Some(root.join("state"));
    let (verdict, peak) = alloc::extra_peak(|| {
        match Session::open(
            &dir,
            store,
            ew_api::SessionOptions::default(),
            ew_api::Recovery::Keep,
        ) {
            Ok((_, report)) => open_verdict(&report, &page),
            Err(e) => e.to_string(),
        }
    });
    assert!(
        peak <= BOUND,
        "{peak} bytes of extra peak allocation, over {BOUND}"
    );
    assert_eq!(
        verdict,
        format!(
            "ReadOnly(Integrity); EW-CORE-003 {page}: listed in the manifest but is not a regular file; links are not \
             followed (NFR-SEC-16)"
        )
    );
}
