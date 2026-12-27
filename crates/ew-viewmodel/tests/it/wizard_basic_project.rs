// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! NFR-UX-08 (SC-8): the company-standard wizard with the pilot's choices (its defaults) writes a basic project; a
//! project made from it with `file.new` carries the effective conventions of the sample project, member by
//! member, except the members of [`EXCLUDED`]; its text styles are the readable ones of a new project.

use crate::common;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use common::{SAMPLE, Tmp, done};
use ew_viewmodel::ew_api::output::NavRole;
use ew_viewmodel::navigators::NavKind;
use ew_viewmodel::command_bar::shown_command_bar;
use ew_viewmodel::shell::{Dialog, Mode, Screen, ShellConfig, ShellModel};
use serde_json::{Value, json};

/// The members the comparison leaves out, each with its reason.
const EXCLUDED: &[(&str, &str)] = &[
    (
        "parties and master data",
        "the project's own: its customer, numbers and dates",
    ),
    (
        "report blocks 903 to 905, and the title of 908",
        "the per-strip and per-device blocks: their selection names project records (908's names its station)",
    ),
    (
        "report blocks 912 to 915",
        "the workshop lists and the order list the sample shows; a new project makes them from Output ▸ Workshop and Output ▸ Order list when the shop needs them",
    ),
    (
        "report blocks 930 to 933",
        "the fluid lists of the sample's machine; a new project makes them from Output ▸ Reports ▸ Report block… when it has one",
    ),
    (
        "the legend list of a layout page",
        "it goes with the project's own panel layout (doc 12 §5.4), which Enclosure… makes",
    ),
    (
        "the hole table 925",
        "it lists the holes of the project's own surfaces, which the basic project has none of",
    ),
    (
        "the location nodes",
        "the project's own cabinets and process field; the wizard's location field is empty by default",
    ),
    (
        "the title-block cell mapping",
        "no command maps a form's cells yet",
    ),
    (
        "settings.text_styles",
        "a template starts with readable text styles, the sample project keeps QElectroTech's small ones",
    ),
];

/// Every JSON Lines record of `files` under `dir` (a file, or a directory of files).
fn records(dir: &Path, files: &[&str]) -> Vec<Value> {
    let mut out = Vec::new();
    for f in files {
        let p = dir.join(f);
        let mut paths: Vec<PathBuf> = if p.is_dir() {
            std::fs::read_dir(&p)
                .unwrap()
                .map(|e| e.unwrap().path())
                .collect()
        } else {
            vec![p]
        };
        paths.sort();
        for path in paths {
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            out.extend(
                text.lines()
                    .filter(|l| !l.is_empty())
                    .map(|l| serde_json::from_str::<Value>(l).unwrap()),
            );
        }
    }
    out
}

/// The key of a form copy of a project directory (`lib/forms/<id>.json`'s `meta.key`).
fn form_key(dir: &Path, id: &Value) -> String {
    let Some(id) = id.as_str() else {
        return "(none)".to_owned();
    };
    let text = std::fs::read_to_string(dir.join("lib/forms").join(format!("{id}.json"))).unwrap();
    let v: Value = serde_json::from_str(&text).unwrap();
    v["meta"]["key"].as_str().unwrap().to_owned()
}

/// The effective conventions of a project directory, by member: the settings the derivation reads (an absent member
/// is the derivation profile's default on either side), the derivation profile, the frame of each page type (the form
/// its pages name, else the frame defaults), the sections, the structure aspect signs and the report blocks.
fn conventions(dir: &Path, page_types: &BTreeSet<String>) -> Vec<(String, Value)> {
    let project = &records(dir, &["project.jsonl"])[0];
    let settings = &project["settings"];
    let mut out: Vec<(String, Value)> = [
        "identifier_set",
        "numbering",
        "xref_format",
        "colour_profile",
        "size_profile",
        "formatting",
        "revision_format",
        "check_scheme",
    ]
    .iter()
    .map(|m| (format!("settings.{m}"), settings[*m].clone()))
    .collect();
    out.push(("derivation_profile".into(), project["derivation_profile"].clone()));
    let pages: Vec<Value> = records(dir, &["pages"])
        .into_iter()
        .filter(|r| r["$k"] == "page")
        .collect();
    let frames = &settings["frames"];
    for ty in page_types {
        let named: BTreeSet<String> = pages
            .iter()
            .filter(|p| p["kind"] == ty.as_str() && p.get("form").is_some())
            .map(|p| form_key(dir, &p["form"]))
            .collect();
        let frame = if named.is_empty() {
            let per_type = frames["per_page_type"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|e| e["page_type"] == ty.as_str())
                .map(|e| e["form"].clone());
            form_key(dir, &per_type.unwrap_or_else(|| frames["default"].clone()))
        } else {
            named.into_iter().collect::<Vec<_>>().join(", ")
        };
        out.push((format!("frame of {ty} pages"), Value::from(frame)));
    }
    let structure = records(dir, &["structure.jsonl"]);
    let mut sections: Vec<Value> = structure
        .iter()
        .filter(|r| r["$k"] == "section")
        .map(|s| json!([s["number"], s["folio_range"], s["divider"]]))
        .collect();
    sections.sort_by_key(|s| s[0].as_u64());
    out.push(("sections".into(), Value::from(sections)));
    // The function aspect's nodes (the location nodes are the project's own, EXCLUDED); the identifier set gives
    // every aspect its sign.
    let function: BTreeSet<String> = structure
        .iter()
        .filter(|r| r["$k"] == "structure_node" && r["aspect"] == "function")
        .filter_map(|n| n["code"].as_str().map(str::to_owned))
        .collect();
    out.push(("structure: the function aspect's nodes".into(), json!(function)));
    let mut blocks: Vec<Value> = records(dir, &["report-blocks.jsonl"])
        .into_iter()
        .filter(|b| b["$k"] == "report_block")
        .filter(|b| {
            let folio = b["first_folio"].as_u64().unwrap_or(0);
            !(903..=905).contains(&folio) && !(912..=915).contains(&folio) && !(930..=933).contains(&folio)
        })
        .filter(|b| b.get("layout_page").is_none())
        .filter(|b| b["source"]["kind"] != "hole_table")
        .map(|b| {
            let title = if b["first_folio"] == 908 {
                Value::Null
            } else {
                b["title"].clone()
            };
            json!([
                b["source"]["kind"],
                b["first_folio"],
                form_key(dir, &b["form"]),
                title
            ])
        })
        .collect();
    blocks.sort_by_key(|b| b[1].as_u64());
    out.push(("report blocks".into(), Value::from(blocks)));
    out
}

/// A project made with `file.new` from the basic project the wizard writes with its defaults, in folders named `choice`.
fn new_project(tmp: &Tmp, choice: &str) -> PathBuf {
    let mut shell = ShellModel::new(
        Mode::Headless,
        ShellConfig::in_dir(&tmp.0.join(format!("config-{choice}")), "0.0.0-test"),
    );
    done(&mut shell, "tools.company_standard", json!({}));
    let basic = tmp.0.join(format!("company-{choice}.ew"));
    done(
        &mut shell,
        "wizard.finish",
        json!({ "dir": basic.to_string_lossy() }),
    );
    let new = tmp.0.join(format!("job-{choice}.ew"));
    done(&mut shell, "file.new", json!({ "dir": new.to_string_lossy() }));
    shell.shutdown();
    new
}

#[test]
fn the_sample_from_the_basic_project() {
    let tmp = Tmp::new("nfr-ux-08");
    let sample = Path::new(SAMPLE);
    let types: BTreeSet<String> = records(sample, &["pages"])
        .into_iter()
        .filter(|r| r["$k"] == "page")
        .filter_map(|p| p["kind"].as_str().map(str::to_owned))
        .collect();
    let new = new_project(&tmp, "sample");
    let (want, got) = (conventions(sample, &types), conventions(&new, &types));
    let differ: Vec<String> = want
        .iter()
        .zip(&got)
        .filter(|(w, g)| w != g)
        .map(|(w, g)| format!("{}: sample {} | basic {}", w.0, w.1, g.1))
        .collect();
    assert_eq!(differ, Vec::<String>::new(), "excluded: {EXCLUDED:?}");
}

/// A project that opens, and Parts, take the screen from the wizard, finished or not; its answers are kept for the next
/// time.
#[test]
fn a_project_or_parts_takes_the_screen_from_the_wizard() {
    let tmp = Tmp::new("wizard-gives-way");
    let mut shell = ShellModel::new(
        Mode::Headless,
        ShellConfig::in_dir(&tmp.0.join("config"), "0.0.0-test"),
    );
    let dir = |name: &str| json!({ "dir": tmp.0.join(name).to_string_lossy() });
    let shows = |shell: &ShellModel| (shell.screen(), shell.wizard().is_some());
    done(&mut shell, "tools.company_standard", json!({}));
    done(&mut shell, "wizard.finish", dir("company.ew"));
    done(&mut shell, "file.new", dir("job.ew"));
    assert_eq!(shows(&shell), (Screen::Project, false));
    done(&mut shell, "tools.company_standard", json!({}));
    let answer = json!({ "field": "company_name", "value": "Example Panels" });
    done(&mut shell, "wizard.set", answer);
    let name = shell.wizard_name();
    done(&mut shell, "parts.open", json!({}));
    assert_eq!(shows(&shell), (Screen::Parts, false));
    done(&mut shell, "tools.company_standard", json!({}));
    assert_eq!(shell.wizard_name(), name, "the answers are kept");
    // Over Parts too, the wizard's screen has no command row.
    assert_eq!(shows(&shell), (Screen::Wizard, true));
    assert!(shown_command_bar(&shell).collapsed);
    shell.shutdown();
}

/// What the Sections field lets through Create builds: a section from folio 3 where no profile makes the wire table,
/// and one right after the front matter where one does (the reviewer's "1 3-99 Power" was refused at Create).
#[test]
fn sections_the_wizard_allows_are_built_by_create() {
    let tmp = Tmp::new("wizard-sections");
    for (choice, fields) in [
        (
            "no-profile",
            &[
                ("colour", "default"),
                ("size", "default"),
                ("sections", "1 3-99 Power"),
            ][..],
        ),
        ("profile", &[("sections", "1 4-99 Power")][..]),
    ] {
        let mut shell = ShellModel::new(
            Mode::Headless,
            ShellConfig::in_dir(&tmp.0.join(format!("config-{choice}")), "0.0.0-test"),
        );
        done(&mut shell, "tools.company_standard", json!({}));
        for (field, value) in fields {
            done(
                &mut shell,
                "wizard.set",
                json!({ "field": field, "value": value }),
            );
        }
        let basic = tmp.0.join(format!("company-{choice}.ew"));
        done(
            &mut shell,
            "wizard.finish",
            json!({ "dir": basic.to_string_lossy() }),
        );
        shell.shutdown();
        let sections: Vec<Value> = records(&basic, &["structure.jsonl"])
            .into_iter()
            .filter(|r| r["$k"] == "section")
            .collect();
        assert_eq!(sections.len(), 1, "{choice}");
    }
}

/// The first page of a project made from a standard is its title page, printed on the cover frame the frame defaults
/// name for title pages, as the wizard's Example shows it.
#[test]
fn a_project_made_from_a_standard_opens_with_its_title_page() {
    let tmp = Tmp::new("standard-cover");
    let new = new_project(&tmp, "cover");
    let pages = records(&new, &["pages"]);
    let first = pages
        .iter()
        .filter(|r| r["$k"] == "page")
        .min_by_key(|p| p["folio"]["number"].as_u64())
        .expect("a page");
    assert_eq!(first["kind"], "title_page", "{first}");
    let project = &records(&new, &["project.jsonl"])[0];
    let frames = &project["settings"]["frames"]["per_page_type"];
    let cover = frames
        .as_array()
        .into_iter()
        .flatten()
        .find(|e| e["page_type"] == "title_page")
        .expect("the frame of title pages");
    assert_eq!(form_key(&new, &cover["form"]), ew_api::output::COVER_FRAME);
}

/// The check names the cells its title page prints empty; the finding opens Title block fields… on that page, wherever
/// the person is, and the cells filled there are named no more.
#[test]
fn the_check_names_the_title_page_s_empty_cells_and_opens_their_fields() {
    let tmp = Tmp::new("title-page-empty");
    let new = new_project(&tmp, "title-page");
    let mut s = ShellModel::new(
        Mode::Headless,
        ShellConfig::in_dir(&tmp.0.join("config-title-page-check"), "0.0.0-test"),
    );
    done(&mut s, "file.open", json!({ "dir": new.to_string_lossy() }));
    done(
        &mut s,
        "page.new",
        json!({"folio": "101", "title": "Supply", "type": "multi_line"}),
    );
    done(&mut s, "messages.show", json!({"on": true}));
    let finding = |s: &ShellModel| {
        let table = s.nav(NavKind::Messages)?.table()?;
        (table.nodes.iter())
            .find(|n| n.role == NavRole::Finding && n.cells.get(1).is_some_and(|c| c == "EW-CORE-028"))
            .cloned()
    };
    let found = finding(&s).expect("the title page has empty cells");
    let offer = s.finding_offer(&found.key).expect("its fix");
    assert!(offer.enabled, "{:?}", offer.reason);
    done(&mut s, offer.id, offer.params.clone());
    let Some(Dialog::Form(form)) = s.dialog() else {
        panic!("Title block fields… is open")
    };
    let empty: Vec<String> = (form.fields.iter())
        .filter(|f| f.value.is_empty() && !f.name.starts_with("revision."))
        .map(|f| f.name.to_string())
        .collect();
    assert!(empty.iter().any(|f| f == "project.object"), "{empty:?}");
    let values: serde_json::Map<String, Value> = (form.fields.iter())
        .map(|f| {
            let value = match f.value.as_str() {
                "" if f.name == "project.created" => "31-12-2026",
                "" => "Filled",
                typed => typed,
            };
            (f.name.to_string(), json!(value))
        })
        .collect();
    done(&mut s, "page.title_block", Value::Object(values));
    assert!(finding(&s).is_none(), "every cell is filled");
}

/// SC-8: a project made from a template the wizard wrote carries the readable text styles of a new project: no style of
/// it prints under the readable minimum.
#[test]
fn a_template_of_the_wizard_carries_the_readable_text_styles() {
    let tmp = Tmp::new("nfr-ux-08-readable");
    let new = new_project(&tmp, "readable");
    let project = &records(&new, &["project.jsonl"])[0];
    assert_eq!(
        project["settings"]["text_styles"],
        serde_json::to_value(ew_api::new_project_text_styles()).unwrap()
    );
}

/// A new project and the wizard's basic project start with the decimal mark of the window's language: a Dutch window
/// writes a comma into both.
#[test]
fn a_new_project_of_a_dutch_window_writes_a_comma() {
    let tmp = Tmp::new("wizard-comma");
    let mut shell = ShellModel::new(
        Mode::Headless,
        ShellConfig::in_dir(&tmp.0.join("config"), "0.0.0-test"),
    );
    done(&mut shell, "view.language", json!({"value": "nl"}));
    let basic = tmp.0.join("company.ew");
    done(&mut shell, "tools.company_standard", json!({}));
    done(
        &mut shell,
        "wizard.finish",
        json!({ "dir": basic.to_string_lossy() }),
    );
    let new = tmp.0.join("new.ew");
    done(
        &mut shell,
        "file.new",
        json!({"dir": new.to_string_lossy(), "template": "builtin"}),
    );
    done(&mut shell, "view.language", json!({"value": "en"}));
    shell.shutdown();
    for dir in [&basic, &new] {
        let project = &records(dir, &["project.jsonl"])[0];
        assert_eq!(
            project["settings"]["formatting"]["decimal_separator"], "comma",
            "{dir:?}"
        );
    }
}
