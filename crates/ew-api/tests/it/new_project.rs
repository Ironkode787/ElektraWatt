// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `Session::new_project` (FR-PRJ-009): the built-in basic project, a company basic project directory,
//! the kind, and the new identities of a copy (doc 07 §2.8).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use ew_api::{NewProjectKind, ProjectTemplate, Recovery, Session, SessionOptions, StoreOptions};
use ew_testids::seeded_ids;

const SAMPLE: &str = ew_testdir::SAMPLE;

fn temp(tag: &str) -> ew_testdir::Tmp {
    ew_testdir::Tmp::new(&format!("ew-api-newproject-{tag}"))
}

fn store(state: &Path) -> StoreOptions {
    let mut o = StoreOptions::new("ElektraWatt test");
    o.state_dir = Some(state.to_path_buf());
    o
}

fn options(seed: u64) -> SessionOptions {
    SessionOptions {
        ids: Some(seeded_ids(seed)),
        ..SessionOptions::default()
    }
}

/// The sample, read only.
fn open_sample() -> Session {
    Session::open_read_only(Path::new(SAMPLE), "ElektraWatt test")
        .unwrap()
        .0
}

/// A project directory reopened for editing with the store state in `state`; the open is sound: it has write access
/// and no finding above Info.
fn reopen_sound(dir: &Path, state: &Path) -> Session {
    let (session, report) =
        Session::open(dir, store(state), SessionOptions::default(), Recovery::Keep).unwrap();
    assert!(matches!(report.access, ew_api::Access::Edit));
    assert!(
        ew_api::integrity_items(&report)
            .iter()
            .all(|i| i.severity == ew_api::checks::Severity::Info),
        "{:?}",
        ew_api::integrity_items(&report)
    );
    session
}

fn project_text(dir: &Path) -> String {
    std::fs::read_to_string(dir.join("project.jsonl")).unwrap()
}

/// Every UUID that appears in the lines of a session's model.
fn ids_of(session: &Session) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for (_, line) in ew_commands::rows::model_lines(&session.world().model).unwrap() {
        let v: serde_json::Value = serde_json::from_str(&line).unwrap();
        if let Some(id) = v.get("id").and_then(serde_json::Value::as_str) {
            out.insert(id.to_owned());
        }
    }
    out
}

#[test]
fn the_built_in_basic_project_has_one_empty_page_and_round_trips() {
    let work = temp("builtin");
    let mut session =
        Session::new_project(ProjectTemplate::Builtin, NewProjectKind::Schematic, options(1)).unwrap();
    assert_eq!(session.page_labels(), ["1"]);
    assert!(!session.is_dirty());
    let dir = work.join("p.ew");
    session.create(&dir, store(&work.join("state"))).unwrap();
    assert!(!session.is_dirty(), "a created project is saved");
    session.close();
    let text = project_text(&dir);
    assert!(text.contains("\"derivation_profile\":\"2027.1\""), "{text}");
    assert!(text.contains("EN81346-2:2009"), "{text}");
    assert!(
        !text.contains("\"kind\""),
        "a schematic project writes no kind: {text}"
    );

    let reopened = reopen_sound(&dir, &work.join("state"));
    assert_eq!(reopened.page_labels(), ["1"]);
    // The page derives and exports on the built-in frame.
    let pdf = reopened
        .export_pdf(&ew_api::output::ExportOptions::default())
        .unwrap();
    assert!(pdf.bytes.starts_with(b"%PDF"));
    reopened.close();
}

#[test]
fn the_kind_basic_is_written_and_a_basic_project_is_a_template() {
    let work = temp("basic");
    let mut basic =
        Session::new_project(ProjectTemplate::Builtin, NewProjectKind::Basic, options(2)).unwrap();
    let basic_dir = work.join("company.ew");
    basic.create(&basic_dir, store(&work.join("state"))).unwrap();
    basic.close();
    assert!(project_text(&basic_dir).contains("\"kind\":\"basic\""));

    let mut copy = Session::new_project(
        ProjectTemplate::Directory(&basic_dir),
        NewProjectKind::Schematic,
        options(3),
    )
    .unwrap();
    let copy_dir = work.join("new.ew");
    copy.create(&copy_dir, store(&work.join("state"))).unwrap();
    copy.close();
    let text = project_text(&copy_dir);
    assert!(
        !text.contains("\"kind\""),
        "the copy is a schematic project: {text}"
    );
    assert_ne!(text, project_text(&basic_dir), "a new project ID");
}

#[test]
fn a_directory_template_copies_the_records_under_new_ids() {
    let work = temp("sample");
    let sample = open_sample();
    let mut copy = Session::new_project(
        ProjectTemplate::Directory(Path::new(SAMPLE)),
        NewProjectKind::Schematic,
        options(4),
    )
    .unwrap();
    assert_eq!(copy.page_labels(), sample.page_labels(), "the same pages");
    let (old, new) = (ids_of(&sample), ids_of(&copy));
    assert!(old.len() > 100, "{} records", old.len());
    assert_eq!(old.len(), new.len(), "the same records");
    // Instantiated records are re-identified; library copies keep their IDs (their IDs derive from library and item).
    let shared = old.intersection(&new).count();
    assert!(
        shared < old.len() / 2,
        "{shared} of {} IDs survived; only library copies and the like may",
        old.len()
    );
    // The result is a sound project: it saves, reopens without integrity findings and derives the same page texts.
    let dir = work.join("copy.ew");
    copy.create(&dir, store(&work.join("state"))).unwrap();
    copy.close();
    let reopened = reopen_sound(&dir, &work.join("state"));
    assert_eq!(reopened.page_labels(), sample.page_labels());
    reopened.close();
}

#[test]
fn a_directory_that_is_no_project_is_an_error() {
    let work = temp("missing");
    let err = Session::new_project(
        ProjectTemplate::Directory(&work.join("nope.ew")),
        NewProjectKind::Schematic,
        options(5),
    )
    .unwrap_err();
    assert!(matches!(err, ew_api::OpenError::NotADirectory(_)), "{err}");
    let err = Session::new_project(
        ProjectTemplate::Directory(&work),
        NewProjectKind::Schematic,
        options(5),
    )
    .unwrap_err();
    assert!(matches!(err, ew_api::OpenError::NoProject(_)), "{err}");
}

// ---------------------------------------------------------------------------------------------------------------
// The copy: ordered lists, derived channel IDs, determinism, page texts

fn lines_of(session: &Session) -> Vec<serde_json::Value> {
    ew_commands::rows::model_lines(&session.world().model)
        .unwrap()
        .into_iter()
        .map(|(key, line)| {
            let mut v: serde_json::Value = serde_json::from_str(&line).unwrap();
            // The row text has no `$k`; the key names the kind.
            v["$k"] = serde_json::Value::from(key.0.name());
            v
        })
        .collect()
}

fn uuid_of(v: &serde_json::Value, member: &str) -> Option<ew_ids::Uuid> {
    v.get(member)
        .and_then(serde_json::Value::as_str)
        .and_then(|s| s.parse().ok())
}

/// The ID map of a copy: the set of `v5(new project, old ID)` handed out in the order of the old IDs, and for a PLC
/// channel `plc_channel_id(new module, number)` (a stored way's follows its wire's and is not mapped here). A library
/// copy keeps its ID, so an ID that `new` holds as well is none of the copied records.
fn id_map(
    old: &[serde_json::Value],
    new: &[serde_json::Value],
    new_project: ew_ids::Uuid,
) -> std::collections::BTreeMap<String, String> {
    let kept: BTreeSet<ew_ids::Uuid> = new.iter().filter_map(|v| uuid_of(v, "id")).collect();
    let olds: BTreeSet<ew_ids::Uuid> = old
        .iter()
        .filter(|v| {
            !["channel", "project", "committed_route"].contains(&v["$k"].as_str().unwrap_or_default())
        })
        .filter_map(|v| uuid_of(v, "id"))
        .filter(|id| !kept.contains(id))
        .collect();
    let mut news: Vec<ew_ids::Uuid> = olds
        .iter()
        .map(|id| ew_ids::v5::imported_id::<()>(new_project, &id.hyphenated().to_string()).as_uuid())
        .collect();
    news.sort_unstable();
    let mut map: std::collections::BTreeMap<String, String> = olds
        .iter()
        .zip(&news)
        .map(|(o, n)| (o.to_string(), n.to_string()))
        .collect();
    for v in old.iter().filter(|v| v["$k"] == "channel") {
        let module = map[&uuid_of(v, "module").unwrap().to_string()].parse().unwrap();
        let number = u16::try_from(v["number"].as_u64().unwrap()).unwrap();
        let new: ew_ids::Id<()> = ew_ids::v5::plc_channel_id(ew_ids::Id::<()>::from_uuid(module), number);
        map.insert(uuid_of(v, "id").unwrap().to_string(), new.as_uuid().to_string());
    }
    map
}

fn copy_of_sample(seed: u64) -> Session {
    Session::new_project(
        ProjectTemplate::Directory(Path::new(SAMPLE)),
        NewProjectKind::Schematic,
        options(seed),
    )
    .unwrap()
}

/// A project made from the routed sample reads its ways: each stored way's ID is derived from its wire's
/// (`v5(wire, "route")`, doc 12-3d §8.5), so it follows the wire's new ID, and every wire keeps the length and its
/// source it has in the sample.
#[test]
fn a_copy_of_a_routed_project_reads_its_ways() {
    // Per wire its number, its length and where the length comes from (a core's cable is another ID in the copy).
    type Length = (String, Option<ew_units::Nm>, String);
    let lengths = |s: &Session| -> Vec<Length> {
        let q = s.query();
        q.get::<ew_derive::WireRecordSet>(())
            .iter()
            .map(|r| {
                let from = ew_derive::text::wire_length_source(&r.length).english();
                (r.number.clone().unwrap_or_default(), r.length.value(), from)
            })
            .collect()
    };
    let sample = open_sample();
    let copy = copy_of_sample(5);
    let (was, now) = (lengths(&sample), lengths(&copy));
    assert!(
        was.iter().any(|(_, _, from)| from == "routed"),
        "the sample is routed"
    );
    assert_eq!(now, was);
    let q = copy.query();
    for (id, way) in q.table::<ew_schema::CommittedRoute>().iter() {
        assert_eq!(
            id,
            ew_ids::v5::route_id(way.wire),
            "a stored way's ID follows its wire's"
        );
    }
}

#[test]
fn ordered_lists_keep_their_order_in_a_copy() {
    let sample = open_sample();
    let copy = copy_of_sample(4);
    let (old, new) = (lines_of(&sample), lines_of(&copy));
    let new_project = uuid_of(new.iter().find(|v| v["$k"] == "project").unwrap(), "id").unwrap();
    let map = id_map(&old, &new, new_project);
    let by_id: std::collections::BTreeMap<String, &serde_json::Value> = new
        .iter()
        .filter_map(|v| uuid_of(v, "id").map(|id| (id.to_string(), v)))
        .collect();
    let mapped = |list: &serde_json::Value| -> Vec<String> {
        list.as_array()
            .unwrap()
            .iter()
            .map(|e| {
                map.get(e.as_str().unwrap())
                    .cloned()
                    .unwrap_or_else(|| e.as_str().unwrap().to_owned())
            })
            .collect()
    };
    let (mut checked, mut unsorted_images) = (0, 0);
    for (kind, member) in [("junction", "sequence"), ("representation", "functions")] {
        for v in old.iter().filter(|v| v["$k"] == kind && v.get(member).is_some()) {
            let expected = mapped(&v[member]);
            let id = map[&uuid_of(v, "id").unwrap().to_string()].clone();
            let copy_line = by_id
                .get(&id)
                .unwrap_or_else(|| panic!("the copy has {kind} {id}"));
            let got: Vec<String> = copy_line[member]
                .as_array()
                .unwrap()
                .iter()
                .map(|e| e.as_str().unwrap().to_owned())
                .collect();
            assert_eq!(got, expected, "{kind}.{member} of {id} keeps its order");
            checked += 1;
            let mut sorted = expected.clone();
            sorted.sort();
            if sorted != expected {
                unsorted_images += 1;
            }
        }
    }
    assert!(checked > 50, "{checked} ordered lists compared");
    assert!(
        unsorted_images > 0,
        "the data has an ordered list whose image is not in sorted order, so that this test can catch a re-sort"
    );
}

#[test]
fn plc_channel_ids_are_derived_from_the_new_module() {
    let copy = copy_of_sample(4);
    let lines = lines_of(&copy);
    let channels: Vec<_> = lines.iter().filter(|v| v["$k"] == "channel").collect();
    assert!(!channels.is_empty(), "the sample has PLC channels");
    for c in channels {
        let module = uuid_of(c, "module").unwrap();
        let number = u16::try_from(c["number"].as_u64().unwrap()).unwrap();
        let expected: ew_ids::Id<()> =
            ew_ids::v5::plc_channel_id(ew_ids::Id::<()>::from_uuid(module), number);
        assert_eq!(
            uuid_of(c, "id").unwrap(),
            expected.as_uuid(),
            "channel {number} of {module}"
        );
    }
}

fn files_of(dir: &Path) -> std::collections::BTreeMap<String, Vec<u8>> {
    fn walk(base: &Path, dir: &Path, out: &mut std::collections::BTreeMap<String, Vec<u8>>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                walk(base, &p, out);
            } else {
                let name = p.strip_prefix(base).unwrap().to_string_lossy().replace('\\', "/");
                out.insert(name, std::fs::read(&p).unwrap());
            }
        }
    }
    let mut out = std::collections::BTreeMap::new();
    walk(dir, dir, &mut out);
    out
}

#[test]
fn two_copies_with_one_seed_are_byte_equal() {
    let work = temp("determinism");
    let mut written = Vec::new();
    for n in 0..2 {
        let mut copy = copy_of_sample(9);
        let dir = work.join(format!("copy-{n}.ew"));
        copy.create(&dir, store(&work.join("state"))).unwrap();
        copy.close();
        written.push(files_of(&dir));
    }
    assert!(written[0].len() > 100);
    assert_eq!(
        written[0].keys().collect::<Vec<_>>(),
        written[1].keys().collect::<Vec<_>>()
    );
    for (name, bytes) in &written[0] {
        assert!(
            bytes == &written[1][name],
            "{name} differs between the two copies"
        );
    }
}

/// A copy under any new project ID prints what its original prints: the same tags, cross-references and list rows on
/// every page. The rules that take the smallest ID (a device's main representation, and with it the page in its tag)
/// read the copy's IDs, which keep the order of the original's; several new project IDs, because one hash per record
/// gave the right order under some of them by chance (-201K1 became -104K1 under others).
#[test]
fn a_copy_derives_the_page_texts_of_the_original() {
    let sample = open_sample();
    let options = ew_api::output::ExportOptions::default();
    let a = sample.export_pages(&options).unwrap();
    assert!(!a.pages.is_empty());
    for seed in 1..=8 {
        let copy = copy_of_sample(seed);
        let b = copy.export_pages(&options).unwrap();
        assert_eq!(a.pages.len(), b.pages.len());
        page_texts_agree(&sample, &a, &b, seed);
    }
}

/// A copy under any new project ID prints the wire numbers of its original, and they stand in the copy's drawing order
/// as in the original's: Renumber wires on the copy changes no number (doc 08 §5.2; the drawing order falls to the
/// wire ID only last, which a copy keeps in the original's order).
#[test]
fn a_copy_prints_the_wire_numbers_of_the_original() {
    let sample = open_sample();
    let labels = |s: &Session| {
        let mut l: Vec<String> = s.wire_numbers().into_iter().map(|(_, n)| n).collect();
        l.sort();
        l
    };
    let original = labels(&sample);
    assert!(!original.is_empty());
    for seed in 1..=8 {
        let mut copy = copy_of_sample(seed);
        assert_eq!(labels(&copy), original, "seed {seed}");
        let cmd = ew_api::AnyCommand {
            name: "numbering.renumber_wires".into(),
            params: serde_json::json!({ "scope": "project" }),
        };
        let preview = copy.preview(&cmd).expect("the preview");
        let (_, changed, _) = copy.renumber_wires_counts(&preview).expect("its counts");
        assert_eq!(
            changed, 0,
            "seed {seed}: the copy's numbers stand in its drawing order"
        );
    }
}

/// The page texts of `a` and `b`, page by page, are the same.
fn page_texts_agree(
    sample: &Session,
    a: &ew_api::output::ExportPages,
    b: &ew_api::output::ExportPages,
    seed: u64,
) {
    // The page texts: every quoted text of a page's display list (tags, cross references, titles, report rows) as
    // a sorted list, because the drawing order inside a page may follow record IDs. A quoted text ends at its first
    // unescaped quote, so a text holding an escaped quote ("Connecting cable 7/8\"" on 901) does not turn the record
    // IDs between the texts (a report row link's representation) into texts.
    let texts = |content: &dyn std::fmt::Debug| -> Vec<String> {
        let debug = format!("{content:?}");
        let mut out: Vec<String> = Vec::new();
        let mut chars = debug.chars();
        while let Some(c) = chars.next() {
            if c != '"' {
                continue;
            }
            let mut text = String::new();
            while let Some(c) = chars.next() {
                match c {
                    '\\' => text.extend(chars.next()),
                    '"' => break,
                    c => text.push(c),
                }
            }
            out.push(text);
        }
        out.sort();
        out
    };
    let mut total = 0;
    for (i, (x, y)) in a.pages.iter().zip(&b.pages).enumerate() {
        let (tx, ty) = (texts(&x.content), texts(&y.content));
        total += tx.len();
        assert_eq!(
            tx,
            ty,
            "the texts of page {i} ({}), copy {seed}",
            sample.page_labels()[i]
        );
    }
    assert!(total > 1000, "{total} texts compared");
}

/// The shipped frame and title-block forms (`content/forms`), the `lib/` JSON form `library.embed` takes.
fn shipped_forms() -> Vec<serde_json::Value> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/forms");
    let mut names: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .collect();
    names.sort();
    names
        .iter()
        .map(|p| serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap())
        .collect()
}

/// The keys of the frame form the page output gives folio 1 and of its title block.
fn frame_of_folio_1(session: &Session) -> (Option<String>, Option<String>) {
    let q = session.query();
    let order = q.get::<ew_derive::PageOrder>(());
    let entry = order.entries.first().expect("folio 1");
    let frame = (*q.get::<ew_api::output::PageFrameOf>(entry.page)).clone();
    let key = |f: &ew_schema::FormDef| f.meta.key.as_ref().map(|k| k.as_str().to_owned());
    match frame {
        None => (None, None),
        Some(f) => (key(&f.form), f.title_block.as_deref().and_then(key)),
    }
}

/// Runs one command, previewed and committed when it is Bulk.
fn run_cmd(session: &mut Session, name: &str, params: serde_json::Value) {
    let cmd = ew_api::AnyCommand {
        name: name.into(),
        params,
    };
    let bulk = session
        .registry()
        .get(name)
        .is_some_and(|c| c.meta().cost == ew_commands::Cost::Bulk);
    if bulk {
        let p = session.preview(&cmd).unwrap();
        session.commit(p).unwrap();
    } else {
        session.execute(&cmd).unwrap();
    }
}

/// A new empty project's page prints on the program's frame: the project holds the shipped frames and names the one
/// with the grid for drawn pages, so folio 1 has its frame and title block (a person saw an empty sheet), its file
/// holds them, and its cell grid is the frame's.
#[test]
fn a_new_empty_projects_page_prints_on_the_programs_frame() {
    let session =
        Session::new_project(ProjectTemplate::Builtin, NewProjectKind::Schematic, options(4)).unwrap();
    assert_eq!(
        frame_of_folio_1(&session),
        (
            Some("ew.frame.qet-a4-landscape-grid".to_owned()),
            Some("ew.titleblock.qet-a4".to_owned())
        )
    );
}

/// A drawn page without a form of its own takes the frame of the frame defaults (doc 03 §5.1) in the page
/// output, as in the cell grid; without frame defaults it keeps the no-grid frame.
#[test]
fn a_page_without_a_form_takes_the_frame_defaults_in_the_page_output() {
    let mut session =
        Session::new_project(ProjectTemplate::Builtin, NewProjectKind::Basic, options(3)).unwrap();
    assert_eq!(
        frame_of_folio_1(&session),
        (None, None),
        "no form in the template"
    );
    let (grid, cover) = (
        shipped_id("ew.frame.qet-a4-landscape-grid"),
        shipped_id("ew.frame.qet-a4-landscape-cover"),
    );
    run_cmd(
        &mut session,
        "library.embed",
        serde_json::json!({ "copies": shipped_forms() }),
    );
    let nogrid = (
        Some("ew.frame.qet-a4-landscape-nogrid".to_owned()),
        Some("ew.titleblock.qet-a4".to_owned()),
    );
    assert_eq!(frame_of_folio_1(&session), nogrid, "the no-grid frame by key");
    run_cmd(
        &mut session,
        "project.settings.set",
        serde_json::json!({ "member": "frames", "value": { "default": grid } }),
    );
    assert_eq!(
        frame_of_folio_1(&session).0.as_deref(),
        Some("ew.frame.qet-a4-landscape-grid"),
        "the default of the frame defaults"
    );
    run_cmd(
        &mut session,
        "project.settings.set",
        serde_json::json!({ "member": "frames", "value": {
            "default": grid,
            "per_page_type": [{ "page_type": "multi_line", "form": cover }],
        } }),
    );
    assert_eq!(
        frame_of_folio_1(&session).0.as_deref(),
        Some("ew.frame.qet-a4-landscape-cover"),
        "the entry of the page's type wins over the default"
    );
    session.undo(&ew_api::Origin::Gui).unwrap();
    session.undo(&ew_api::Origin::Gui).unwrap();
    assert_eq!(
        frame_of_folio_1(&session),
        nogrid,
        "undo restores the no-grid frame"
    );
}

/// The ID of the shipped form with `key`.
fn shipped_id(key: &str) -> serde_json::Value {
    shipped_forms()
        .into_iter()
        .find(|f| f["meta"]["key"] == key)
        .unwrap_or_else(|| panic!("{key}"))["id"]
        .clone()
}

/// A basic project with folio 1 (multi-line, no form of its own), section 1 with a divider, the shipped forms, and
/// `frames` as its frame defaults, written as records (the shim can name copies the project does not hold, which no
/// command writes).
fn with_frames(frames: serde_json::Value) -> Session {
    let mut built =
        Session::new_project(ProjectTemplate::Builtin, NewProjectKind::Basic, options(5)).unwrap();
    run_cmd(
        &mut built,
        "section.create",
        serde_json::json!({"number": 1, "folio_range": [100, 199], "title": "A", "divider": true}),
    );
    let mut project = None;
    let mut records = Vec::new();
    // The library copies the project holds (its workshop stock) stay; the forms are the shipped ones below.
    let mut held = Vec::new();
    for (key, line) in ew_commands::rows::model_lines(&built.world().model).unwrap() {
        let mut v: serde_json::Value = serde_json::from_str(&line).unwrap();
        if matches!(key.0, ew_schema::Kind::Part | ew_schema::Kind::Manufacturer) {
            v["$k"] = serde_json::Value::String(key.0.to_string());
            held.push(ew_schema::LibDocument::from_value(v).unwrap());
        } else if key.0 == ew_schema::Kind::Project {
            v.as_object_mut().unwrap().remove("$k");
            v["settings"]["frames"] = frames.clone();
            project = Some(serde_json::from_value::<ew_schema::Project>(v).unwrap());
        } else {
            v["$k"] = serde_json::Value::String(key.0.to_string());
            records.push(ew_schema::Record::from_value(v).unwrap());
        }
    }
    let lib = shipped_forms()
        .into_iter()
        .map(|f| ew_schema::LibDocument::from_value(f).unwrap())
        .chain(held);
    Session::from_records(project.unwrap(), records, lib, options(5)).unwrap()
}

/// The frame key the page output gives each page the window shows (`"-"` without a frame; the divider of a section that
/// holds nothing is a place, drawn with its frame) and the drawn pages' cell grids.
fn frames_of(session: &Session) -> (Vec<String>, Vec<Option<ew_schema::FrameGrid>>) {
    let q = session.query();
    let order = q.get::<ew_derive::PageOrder>(());
    let mut keys = Vec::new();
    let mut grids = Vec::new();
    for (e, _) in order.shown_entries() {
        let frame = (*q.get::<ew_api::output::PageFrameOf>(e.page)).clone();
        keys.push(
            frame
                .and_then(|f| f.form.meta.key.as_ref().map(|k| k.as_str().to_owned()))
                .unwrap_or_else(|| "-".to_owned()),
        );
        if let ew_derive::PageRef::Drawn(p) = e.page {
            grids.push((*q.get::<ew_derive::FrameGridOf>(p)).clone());
        }
    }
    (keys, grids)
}

/// A frame-defaults rule that names a copy the project does not hold falls through to the next
/// rule, identically in the page output and the cell grid (one resolution, `ew_derive::frame_form_of`); a divider
/// takes the `section_divider` entry.
#[test]
fn a_missing_frame_copy_falls_through_in_the_page_output_and_the_cell_grid_alike() {
    let missing = "0190d1a0-0000-7000-8000-00000000f00d";
    let (grid, cover) = (
        shipped_id("ew.frame.qet-a4-landscape-grid"),
        shipped_id("ew.frame.qet-a4-landscape-cover"),
    );
    let grid_form: ew_schema::FrameGrid = serde_json::from_value(
        shipped_forms().into_iter().find(|f| f["id"] == grid).unwrap()["grid"].clone(),
    )
    .unwrap();
    // The entry of the page's type is missing: the default decides, in both.
    let s = with_frames(serde_json::json!({"default": grid, "per_page_type": [
        {"page_type": "multi_line", "form": missing},
        {"page_type": "section_divider", "form": cover},
    ]}));
    let (keys, grids) = frames_of(&s);
    assert_eq!(
        keys,
        [
            "ew.frame.qet-a4-landscape-grid",
            "ew.frame.qet-a4-landscape-cover"
        ],
        "folio 1, then the divider of section 1"
    );
    assert_eq!(grids, [Some(grid_form.clone())]);
    // The default is missing too: the built-in frame, in both (the no-grid frame of the page output, the built-in
    // QET grid of the cell grid); the divider without its entry takes the no-grid frame.
    let s = with_frames(serde_json::json!({"default": missing, "per_page_type": [
        {"page_type": "multi_line", "form": missing},
        {"page_type": "section_divider", "form": missing},
    ]}));
    let (keys, grids) = frames_of(&s);
    assert_eq!(
        keys,
        [
            "ew.frame.qet-a4-landscape-nogrid",
            "ew.frame.qet-a4-landscape-nogrid"
        ]
    );
    assert_eq!(grids, [Some(ew_derive::default_frame_grid())]);
}

// ---------------------------------------------------------------------------------------------------------------
// The basic project is recorded and saved

/// The project line of a session.
fn project_line(session: &Session) -> serde_json::Value {
    lines_of(session)
        .into_iter()
        .find(|v| v["$k"] == "project")
        .unwrap()
}

/// The number of lines of each kind.
fn kind_counts(session: &Session) -> std::collections::BTreeMap<String, usize> {
    let mut out = std::collections::BTreeMap::new();
    for v in lines_of(session) {
        *out.entry(v["$k"].as_str().unwrap().to_owned()).or_default() += 1;
    }
    out
}

/// The titles and first folios of a session's report blocks, sorted.
fn report_blocks(session: &Session) -> Vec<String> {
    let mut out: Vec<String> = lines_of(session)
        .into_iter()
        .filter(|v| v["$k"] == "report_block")
        .map(|v| format!("{} {}", v["first_folio"], v["title"]))
        .collect();
    out.sort();
    out
}

/// [`report_blocks`] of the blocks with pages of their own (a block embedded in a drawn page goes with the page, and so
/// does a layout page's legend list).
fn report_blocks_with_own_pages(session: &Session) -> Vec<String> {
    let mut out: Vec<String> = lines_of(session)
        .into_iter()
        .filter(|v| {
            v["$k"] == "report_block" && v.get("first_folio").is_some() && v.get("layout_page").is_none()
        })
        .map(|v| format!("{} {}", v["first_folio"], v["title"]))
        .collect();
    out.sort();
    assert!(out.len() > 5, "{out:?}");
    out
}

/// A project made from a company basic project records `basic_project` with the basic
/// project's ID and its manifest generation when copied; the built-in basic project records nothing.
#[test]
fn a_project_from_a_basic_project_records_it() {
    let work = temp("bp1");
    let state = work.join("state");
    let mut basic =
        Session::new_project(ProjectTemplate::Builtin, NewProjectKind::Basic, options(11)).unwrap();
    assert_eq!(project_line(&basic).get("basic_project"), None);
    let basic_dir = work.join("company.ew");
    basic.create(&basic_dir, store(&state)).unwrap();
    // A second generation: the record names the generation that was copied, not the first.
    run_cmd(
        &mut basic,
        "section.create",
        serde_json::json!({"number": 1, "folio_range": [100, 199], "title": "A", "divider": false}),
    );
    basic.save().unwrap();
    let basic_id = project_line(&basic)["id"].clone();
    basic.close();

    let mut copy = Session::new_project(
        ProjectTemplate::Directory(&basic_dir),
        NewProjectKind::Schematic,
        options(12),
    )
    .unwrap();
    let line = project_line(&copy);
    assert_ne!(line["id"], basic_id);
    assert_eq!(
        line["basic_project"],
        serde_json::json!({"id": basic_id, "generation": 2})
    );
    // It is written with the project.
    let dir = work.join("new.ew");
    copy.create(&dir, store(&state)).unwrap();
    copy.close();
    let text = project_text(&dir);
    assert!(text.contains("\"basic_project\":{"), "{text}");

    // The sample as a template: its project ID and the generation of its manifest.
    let sample = project_line(&open_sample());
    let manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(Path::new(SAMPLE).join("manifest.json")).unwrap()).unwrap();
    assert_eq!(
        project_line(&copy_of_sample(13))["basic_project"],
        serde_json::json!({"id": sample["id"], "generation": manifest["generation"]})
    );
}

/// The frame of folio 1 as the page output resolves it: the frame form, its title block and its geometry.
fn folio_1_frame(
    session: &Session,
) -> (
    ew_schema::FormDef,
    Option<ew_schema::FormDef>,
    ew_scene::forms::FrameGeometry,
) {
    let q = session.query();
    let order = q.get::<ew_derive::PageOrder>(());
    let entry = order.entries.first().expect("folio 1");
    let frame = (*q.get::<ew_api::output::PageFrameOf>(entry.page))
        .clone()
        .expect("folio 1 has a frame");
    let tb = frame.title_block.as_deref().cloned();
    let geometry = ew_scene::forms::FrameGeometry::of(&frame.form, tb.as_ref()).expect("a frame grid");
    ((*frame.form).clone(), tb, geometry)
}

/// The sample saved as a basic project without devices is a project of kind basic under a
/// new ID that keeps the frames and forms, the project's profiles and settings, the sections, the structure, the
/// report blocks and the pages, and has no device, function, representation or connection.
/// A project made from it draws folio 1 in the frame and title block of the sample, exactly
/// (stricter than the ±0.2 mm of REF-096).
#[test]
fn the_sample_saved_as_basic_without_devices_keeps_its_conventions() {
    let work = temp("bp2");
    let state = work.join("state");
    let sample = open_sample();
    let dir = work.join("basic.ew");
    sample.save_as_basic(&dir, false, true, store(&state)).unwrap();
    let basic = reopen_sound(&dir, &state);
    let (g, b) = (project_line(&sample), project_line(&basic));
    assert_eq!(b["kind"], "basic");
    assert_ne!(b["id"], g["id"], "a new project ID");
    assert_eq!(b.get("basic_project"), None);
    for member in ["master", "derivation_profile", "languages"] {
        assert_eq!(b.get(member), g.get(member), "the project's {member}");
    }
    // The settings name the structure's nodes (the estimates' locations) by the basic project's own IDs.
    assert_eq!(
        crate::common::ids_numbered(&b["settings"].to_string()),
        crate::common::ids_numbered(&g["settings"].to_string()),
        "the project's settings"
    );
    let (gc, bc) = (kind_counts(&sample), kind_counts(&basic));
    for kind in [
        "device",
        "function",
        "representation",
        "connection",
        "conductor",
        "junction",
    ] {
        assert!(
            gc.get(kind).copied().unwrap_or(0) > 0,
            "the sample has {kind} lines"
        );
        assert_eq!(bc.get(kind), None, "no {kind} is left");
    }
    for kind in ["page", "section", "structure_node", "report_block"] {
        assert!(
            gc.get(kind).copied().unwrap_or(0) > 0,
            "the sample has {kind} lines"
        );
        assert_eq!(bc.get(kind), gc.get(kind), "every {kind} is kept");
    }
    // The report blocks of one strip or module are kept (they lose the omitted devices from their lists).
    assert_eq!(report_blocks(&basic), report_blocks(&sample));
    // The library copies (the frames and forms among them) are kept under their IDs.
    let lib_ids = |s: &Session| -> BTreeSet<String> {
        ew_commands::rows::model_lines(&s.world().model)
            .unwrap()
            .into_iter()
            .filter(|(key, _)| key.0.to_string().starts_with("lib"))
            .map(|(key, _)| key.1.to_string())
            .collect()
    };
    assert_eq!(lib_ids(&basic), lib_ids(&sample));
    assert_eq!(
        frame_of_folio_1(&basic),
        frame_of_folio_1(&sample),
        "folio 1 keeps its frame"
    );

    // A project from this basic project draws folio 1 as the sample does.
    let copy = Session::new_project(
        ProjectTemplate::Directory(&dir),
        NewProjectKind::Schematic,
        options(14),
    )
    .unwrap();
    assert_eq!(project_line(&copy)["basic_project"]["id"], b["id"]);
    let (gf, gt, gg) = folio_1_frame(&sample);
    let (cf, ct, cg) = folio_1_frame(&copy);
    assert_eq!(cf, gf, "the frame form");
    assert!(gt.is_some(), "the sample's folio 1 has a title block");
    assert_eq!(ct, gt, "the title-block form");
    assert_eq!(cg, gg, "the frame and title-block geometry");
    basic.close();
}

/// A new location node `code` of the session's project.
fn location(s: &mut Session, code: &str) -> ew_ids::Uuid {
    let params = serde_json::json!({"aspect": "location", "code": code});
    crate::common::made(&crate::common::run_cmd(s, "structure.create_node", params))
}

/// The project's estimates as `(a, b, length in nm)`.
fn estimates(s: &Session) -> Vec<(ew_ids::Uuid, ew_ids::Uuid, i64)> {
    let q = s.query();
    let rows = &q.project().settings.fluid.estimates;
    rows.iter()
        .map(|e| (e.a.as_uuid(), e.b.as_uuid(), e.length.0))
        .collect()
}

/// An estimate names its locations without a link (doc 11 §2.4): a location deleted under it leaves the row as it was,
/// which a save writes and a reopen reads unchanged and without a finding. A basic project saved from the project names
/// its own copy of the location that stays and keeps the removed one's ID, which names nothing there either.
#[test]
fn an_estimate_keeps_a_removed_location_through_a_save_and_a_copy() {
    let work = temp("estimates");
    let state = work.join("state");
    let mut s =
        Session::new_project(ProjectTemplate::Builtin, NewProjectKind::Schematic, options(19)).unwrap();
    let dir = work.join("p.ew");
    s.create(&dir, store(&state)).unwrap();
    let (cab, gone) = (location(&mut s, "CAB"), location(&mut s, "GONE"));
    let row = |a: ew_ids::Uuid, b: ew_ids::Uuid, mm: i64| serde_json::json!({"a": a, "b": b, "length": mm * 1_000_000});
    let value = serde_json::json!({"estimates": [row(cab, cab, 500), row(cab, gone, 3000)]});
    crate::common::run_cmd(
        &mut s,
        "project.settings.set",
        serde_json::json!({"member": "fluid", "value": value}),
    );
    let before = estimates(&s);
    crate::common::run_cmd(&mut s, "structure.delete_node", serde_json::json!({"node": gone}));
    let node = |s: &Session, id: ew_ids::Uuid| {
        let q = s.query();
        let node = q
            .table::<ew_schema::StructureNode>()
            .get(ew_ids::Id::from_uuid(id));
        node.map(|n| n.code.as_str().to_owned())
    };
    assert_eq!(node(&s, gone), None, "+GONE is deleted");
    assert_eq!(estimates(&s), before, "the removed location's row stays");
    s.save().unwrap();
    s.close();
    let reopened = reopen_sound(&dir, &state);
    assert_eq!(estimates(&reopened), before, "written and read unchanged");

    let basic_dir = work.join("basic.ew");
    reopened
        .save_as_basic(&basic_dir, false, true, store(&state))
        .unwrap();
    let basic = reopen_sound(&basic_dir, &state);
    let copied = estimates(&basic);
    let own = copied[0].0;
    assert_ne!(own, cab, "a new ID");
    assert_eq!(
        node(&basic, own).as_deref(),
        Some("CAB"),
        "the basic project's own +CAB"
    );
    assert_eq!(node(&basic, gone), None, "+GONE names nothing there either");
    assert_eq!(copied, [(own, own, 500_000_000), (own, gone, 3_000_000_000)]);
    basic.close();
    reopened.close();
}

/// The lines of each kind in a project directory's `layout/` files, and the number of those files.
fn layout_files(dir: &Path) -> (usize, std::collections::BTreeMap<String, usize>) {
    let mut counts = std::collections::BTreeMap::new();
    let mut files = 0;
    let Ok(entries) = std::fs::read_dir(dir.join("layout")) else {
        return (0, counts);
    };
    for e in entries {
        let path = e.unwrap().path();
        files += 1;
        for line in std::fs::read_to_string(&path).unwrap().lines() {
            let v: serde_json::Value = serde_json::from_str(line).expect("a JSON line");
            *counts.entry(v["$k"].as_str().unwrap().to_owned()).or_default() += 1;
        }
    }
    (files, counts)
}

/// FR-MAC-011: without devices the basic project keeps the sample's
/// one layout space and nothing of its panel layout (no enclosure, mounting surface, carrier or placement), its
/// `layout/<space>.jsonl` reopens without integrity findings and its derived values verify; with the devices kept
/// the layout is whole.
#[test]
fn a_basic_project_without_devices_keeps_only_the_layout_space() {
    let layout_kinds = [
        "layout_space",
        "enclosure",
        "mounting_surface",
        "carrier",
        "placement",
    ];
    let work = temp("bp2-layout");
    let state = work.join("state");
    let sample = open_sample();
    // The sample has a layout of every kind: its space, enclosure, surfaces, carriers and placements.
    let gc = kind_counts(&sample);
    for kind in &layout_kinds {
        assert!(gc.get(*kind).is_some_and(|n| *n > 0), "the sample's {kind} lines");
    }

    let dir = work.join("without.ew");
    sample.save_as_basic(&dir, false, true, store(&state)).unwrap();
    let basic = reopen_sound(&dir, &state);
    let bc = kind_counts(&basic);
    assert_eq!(bc.get("layout_space"), Some(&1), "the layout space stays");
    for kind in &layout_kinds[1..] {
        assert_eq!(bc.get(*kind), None, "no {kind} is left");
    }
    let (files, lines) = layout_files(&dir);
    assert_eq!(files, 1, "one layout file");
    assert_eq!(
        lines.into_iter().collect::<Vec<_>>(),
        [("layout_space".to_owned(), 1)]
    );
    let verified = ew_api::verify::verify_derived(&basic).expect("memo on");
    assert!(verified.is_clean(), "{:?}", verified.differences);
    basic.close();

    let dir = work.join("with.ew");
    sample.save_as_basic(&dir, false, false, store(&state)).unwrap();
    let (whole, _) = Session::open_read_only(&dir, "ElektraWatt test").unwrap();
    let wc = kind_counts(&whole);
    for kind in &layout_kinds {
        assert_eq!(wc.get(*kind), gc.get(*kind), "every {kind} is kept");
    }
}

/// FR-MAC-011: without pages and devices the basic project keeps the sections, the structure and the report blocks
/// and has no page; the session that saved it is unchanged, and a directory that holds a project is refused.
#[test]
fn a_basic_project_without_pages_and_devices() {
    let work = temp("bp2-nopages");
    let state = work.join("state");
    let sample = open_sample();
    let before = kind_counts(&sample);
    let dir = work.join("basic.ew");
    sample.save_as_basic(&dir, true, true, store(&state)).unwrap();
    assert_eq!(kind_counts(&sample), before, "the session is not changed");
    let (basic, _) = Session::open_read_only(&dir, "ElektraWatt test").unwrap();
    let counts = kind_counts(&basic);
    for kind in ["page", "device", "representation"] {
        assert_eq!(counts.get(kind), None, "no {kind} is left");
    }
    for kind in ["section", "structure_node"] {
        assert_eq!(counts.get(kind), before.get(kind), "every {kind} is kept");
    }
    assert_eq!(report_blocks(&basic), report_blocks_with_own_pages(&sample));
    let err = sample.save_as_basic(&dir, true, true, store(&state)).unwrap_err();
    assert!(matches!(err, ew_api::SaveAsBasicError::Write(_)), "{err}");
}

/// A project saved without
/// `wire_numbers` opens and saves back with the same `project.jsonl`; the setting turned on is written as
/// `"wire_numbers": true`, and turned off again leaves the line as it was.
#[test]
fn the_wire_numbers_member_is_additive() {
    let work = temp("wire-numbers");
    let state = work.join("state");
    let dir = work.join("p.ew");
    let mut s =
        Session::new_project(ProjectTemplate::Builtin, NewProjectKind::Schematic, options(17)).unwrap();
    s.create(&dir, store(&state)).unwrap();
    s.close();
    let before = project_text(&dir);
    assert!(!before.contains("wire_numbers"));
    let mut s = reopen_sound(&dir, &state);
    s.save().unwrap();
    assert_eq!(project_text(&dir), before, "opened and saved unchanged");
    run_cmd(
        &mut s,
        "project.settings.set",
        serde_json::json!({ "member": "drawing", "value": {"wire_numbers": true} }),
    );
    s.save().unwrap();
    assert!(project_text(&dir).contains("\"wire_numbers\":true"));
    run_cmd(
        &mut s,
        "project.settings.set",
        serde_json::json!({ "member": "drawing", "value": {"wire_numbers": null} }),
    );
    s.save().unwrap();
    assert_eq!(
        project_text(&dir),
        before,
        "the member removed leaves the line as it was"
    );
    s.close();
}

/// A new project from a template without its pages (the New project dialog's default): the template's sections,
/// structure and settings come along, its pages and devices do not, and the project starts with one empty page; the
/// summary names what the template would bring.
#[test]
fn a_project_from_a_template_without_its_pages_starts_with_one_empty_page() {
    let sample = open_sample();
    let before = kind_counts(&sample);
    let summary = ew_api::template_summary(Path::new(SAMPLE)).unwrap();
    assert!(summary.pages > 0 && summary.devices > 0, "{summary:?}");
    assert_eq!(Some(&summary.sections), before.get("section"), "{summary:?}");
    assert!(!summary.template, "the sample is a project, not a template");

    let copy = Session::new_project(
        ProjectTemplate::DirectoryWithoutPages(Path::new(SAMPLE)),
        NewProjectKind::Schematic,
        options(18),
    )
    .unwrap();
    let counts = kind_counts(&copy);
    assert_eq!(counts.get("page"), Some(&1), "one page");
    assert_eq!(
        copy.page_labels().first().map(String::as_str),
        Some("1"),
        "folio 1, before the template's dividers and report pages"
    );
    // Of the type of the template's first page: the sample's title page.
    let q = copy.query();
    let kinds: Vec<_> = q
        .pages()
        .ids()
        .filter_map(|id| q.pages().get(id))
        .map(|p| p.kind.clone())
        .collect();
    assert_eq!(kinds, [ew_api::PageType::TitlePage]);
    for kind in ["device", "representation", "conductor"] {
        assert_eq!(counts.get(kind), None, "no {kind} is copied");
    }
    for kind in ["section", "structure_node"] {
        assert_eq!(counts.get(kind), before.get(kind), "every {kind} is kept");
    }
    assert!(!copy.is_dirty(), "a new project starts unchanged");
    assert!(!copy.history().can_undo(), "nothing to undo");
    // Written as a template, the copy brings no page: its one page is empty.
    let work = temp("without-pages");
    let dir = work.join("t.ew");
    copy.save_as_basic(&dir, false, false, store(&work.join("state")))
        .unwrap();
    let summary = ew_api::template_summary(&dir).unwrap();
    assert_eq!((summary.pages, summary.devices), (0, 0), "{summary:?}");
    assert!(summary.template);
}

/// The one page a copy without the template's pages makes takes its ID from the session's source, so two
/// copies with one seed hold one set of IDs.
#[test]
fn a_copy_without_pages_takes_its_page_id_from_the_session_source() {
    let copy = |seed| {
        Session::new_project(
            ProjectTemplate::DirectoryWithoutPages(Path::new(SAMPLE)),
            NewProjectKind::Schematic,
            options(seed),
        )
        .unwrap()
    };
    assert_eq!(ids_of(&copy(19)), ids_of(&copy(19)));
}
