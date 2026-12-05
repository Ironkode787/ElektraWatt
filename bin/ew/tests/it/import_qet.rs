// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! End-to-end tests of `ew import qet`: the summary, `--out` and `--into`, the report and `--strict`.

use std::path::PathBuf;

use crate::cli::ew;
use crate::support::{CONTENT, Tmp, stderr, stdout};

/// The QElectroTech project of the import tests.
trait QetTmp {
    fn project(&self) -> PathBuf;
    fn project_with(&self, xml: &str) -> PathBuf;
}

impl QetTmp for Tmp {
    fn project(&self) -> PathBuf {
        self.project_with(PROJECT)
    }

    fn project_with(&self, xml: &str) -> PathBuf {
        let p = self.path("t.qet");
        std::fs::write(&p, xml).unwrap();
        p
    }
}

const LOST: &str = r#"<project version="0.100" title="T"><diagram order="1" folio="1" title="P"><elements/><conductors><conductor terminal1="999" terminal2="998"/></conductors></diagram></project>"#;
const PROJECT: &str = r#"<project version="0.100" title="T"><diagram order="1" folio="1" title="P"><elements/><conductors/></diagram></project>"#;

#[test]
fn import_summary_with_content() {
    let t = Tmp::new("ew-cli-test");
    let f = t.project();
    let o = ew(&[
        "import".as_ref(),
        "qet".as_ref(),
        f.as_os_str(),
        "--content".as_ref(),
        CONTENT.as_ref(),
    ]);
    assert_eq!(o.status.code(), Some(0), "{}", String::from_utf8_lossy(&o.stderr));
    let out = stdout(&o);
    assert!(out.starts_with("imported t.qet:"), "{out}");
    assert!(out.contains("report:"), "{out}");
    assert!(out.contains("derived: 1 pages"), "{out}");
    assert!(
        !out.contains(&t.0.to_string_lossy().into_owned()),
        "the name is never a path"
    );
}

/// With `--out` the import is written as a new project with its run under `imports/`; without it
/// nothing is written; a target that holds something is refused.
#[test]
fn import_qet_out_writes_a_project_with_its_run() {
    let t = Tmp::new("ew-cli-test");
    let f = t.project();
    let before: Vec<_> = std::fs::read_dir(&t.0)
        .unwrap()
        .flatten()
        .map(|e| e.file_name())
        .collect();
    let o = ew(&["import".as_ref(), "qet".as_ref(), f.as_os_str()]);
    assert_eq!(o.status.code(), Some(0));
    let after: Vec<_> = std::fs::read_dir(&t.0)
        .unwrap()
        .flatten()
        .map(|e| e.file_name())
        .collect();
    assert_eq!(before, after, "without --out nothing is written");
    let out = t.0.join("imported.ew");
    let o = ew(&[
        "import".as_ref(),
        "qet".as_ref(),
        f.as_os_str(),
        "--content".as_ref(),
        CONTENT.as_ref(),
        "--out".as_ref(),
        out.as_os_str(),
    ]);
    assert_eq!(o.status.code(), Some(0), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(
        stdout(&o).ends_with(&format!("project written to {}\n", out.display())),
        "{}",
        stdout(&o)
    );
    let runs = std::fs::read_dir(out.join("imports")).unwrap().count();
    assert_eq!(runs, 1);
    assert!(out.join("manifest.json").is_file());
    let again = ew(&[
        "import".as_ref(),
        "qet".as_ref(),
        f.as_os_str(),
        "--out".as_ref(),
        out.as_os_str(),
    ]);
    assert_eq!(again.status.code(), Some(2));
    assert_eq!(
        String::from_utf8_lossy(&again.stderr)
            .lines()
            .last()
            .unwrap_or_default(),
        format!(
            "error: {}: not an empty directory; the new project needs a new or empty directory",
            out.display()
        )
    );
}

/// `--into` prints the rows and writes nothing; `--apply` commits and
/// saves; the same file again is unchanged; a file of another project is refused.
#[test]
fn import_qet_into_re_imports_into_the_earlier_import() {
    let t = Tmp::new("ew-cli-test");
    let f = t.project();
    let out = t.0.join("p.ew");
    let o = ew(&[
        "import".as_ref(),
        "qet".as_ref(),
        f.as_os_str(),
        "--out".as_ref(),
        out.as_os_str(),
    ]);
    assert_eq!(o.status.code(), Some(0), "{}", String::from_utf8_lossy(&o.stderr));
    let into = |file: &std::path::Path, apply: bool| {
        let mut args: Vec<&std::ffi::OsStr> = vec![
            "import".as_ref(),
            "qet".as_ref(),
            file.as_os_str(),
            "--into".as_ref(),
            out.as_os_str(),
        ];
        if apply {
            args.push("--apply".as_ref());
        }
        ew(&args)
    };
    let same = into(&f, false);
    assert_eq!(
        same.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&same.stderr)
    );
    assert_eq!(
        stdout(&same),
        "Re-import of t.qet: 0 added, 0 changed in the source, 0 kept with your changes, 0 changed on both sides and kept, 0 removed in the source and kept, 1 unchanged.\n"
    );
    let renamed = t.project_with(&PROJECT.replace(r#"title="P""#, r#"title="Q""#));
    let manifest = std::fs::read(out.join("project.jsonl")).unwrap();
    let dry = into(&renamed, false);
    assert_eq!(
        dry.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&dry.stderr)
    );
    assert_eq!(
        stdout(&dry),
        "t.qet matches the earlier import of t.qet (100 % of its items). Re-import it into that import?\n\
         Re-import of t.qet: 0 added, 1 changed in the source, 0 kept with your changes, 0 changed on both sides and kept, 0 removed in the source and kept, 0 unchanged.\n\
         changed in the source: page 1\n\
         nothing was written: add --apply to commit the re-import\n"
    );
    assert_eq!(
        std::fs::read(out.join("project.jsonl")).unwrap(),
        manifest,
        "nothing was written"
    );
    let applied = into(&renamed, true);
    assert_eq!(
        applied.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&applied.stderr)
    );
    assert!(
        stdout(&applied).ends_with("re-import applied; saved\n"),
        "{}",
        stdout(&applied)
    );
    let again = into(&renamed, false);
    assert!(
        stdout(&again).ends_with(
            "Re-import of t.qet: 0 added, 0 changed in the source, 0 kept with your changes, 0 changed on both sides and kept, 0 removed in the source and kept, 1 unchanged.\n"
        ),
        "{}",
        stdout(&again)
    );
    let foreign = t.0.join("other.qet");
    std::fs::write(&foreign, LOST).unwrap();
    let refused = into(&foreign, false);
    assert_eq!(refused.status.code(), Some(2));
    assert_eq!(
        String::from_utf8_lossy(&refused.stderr)
            .lines()
            .last()
            .unwrap_or_default(),
        "error: other.qet is not an earlier import of this project; import it into a new project instead."
    );
}

/// Two folios joined by a linked folio-report pair, each report wired to a lamp.
const REPORTS: &str = r#"<project version="0.100" title="T">
<diagram order="1" folio="1" title="A"><elements>
<element type="embed://import/lamp.elmt" uuid="{00000000-0000-4000-8000-000000000001}" x="100" y="100" orientation="0"><terminals/></element>
<element type="embed://import/next.elmt" uuid="{00000000-0000-4000-8000-000000000002}" x="300" y="100" orientation="0"><terminals/><links_uuids><link_uuid uuid="{00000000-0000-4000-8000-000000000003}"/></links_uuids></element>
</elements><conductors><conductor element1="{00000000-0000-4000-8000-000000000001}" terminal1="{00000000-0000-4000-9000-000000000001}" element2="{00000000-0000-4000-8000-000000000002}" terminal2="{00000000-0000-4000-9000-000000000002}"/></conductors></diagram>
<diagram order="2" folio="2" title="B"><elements>
<element type="embed://import/previous.elmt" uuid="{00000000-0000-4000-8000-000000000003}" x="100" y="100" orientation="0"><terminals/><links_uuids><link_uuid uuid="{00000000-0000-4000-8000-000000000002}"/></links_uuids></element>
<element type="embed://import/lamp.elmt" uuid="{00000000-0000-4000-8000-000000000004}" x="300" y="100" orientation="0"><terminals/></element>
</elements><conductors><conductor element1="{00000000-0000-4000-8000-000000000003}" terminal1="{00000000-0000-4000-9000-000000000003}" element2="{00000000-0000-4000-8000-000000000004}" terminal2="{00000000-0000-4000-9000-000000000001}"/></conductors></diagram>
<collection><category name="import">
<element name="lamp.elmt"><definition type="element" version="0.100.0" link_type="simple" width="20" height="20" hotspot_x="10" hotspot_y="10"><description><terminal x="10" y="0" orientation="e" uuid="{00000000-0000-4000-9000-000000000001}"/></description></definition></element>
<element name="next.elmt"><definition type="element" version="0.100.0" link_type="next_report" width="20" height="20" hotspot_x="10" hotspot_y="10"><description><terminal x="-10" y="0" orientation="w" uuid="{00000000-0000-4000-9000-000000000002}"/></description></definition></element>
<element name="previous.elmt"><definition type="element" version="0.100.0" link_type="previous_report" width="20" height="20" hotspot_x="10" hotspot_y="10"><description><terminal x="10" y="0" orientation="e" uuid="{00000000-0000-4000-9000-000000000003}"/></description></definition></element>
</category></collection></project>"#;

#[test]
fn import_without_content_keeps_folio_reports() {
    // Without `--content` the import takes the compiled-in documents, so the folio reports and their wires stay.
    let t = Tmp::new("ew-cli-test");
    let f = t.project_with(REPORTS);
    let o = ew(&["import".as_ref(), "qet".as_ref(), f.as_os_str()]);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    assert!(stdout(&o).contains(" 2 connections,"), "{}", stdout(&o));
    assert!(stdout(&o).contains(" 0 lost connections"), "{}", stdout(&o));
}

#[test]
fn report_json_to_stdout() {
    let t = Tmp::new("ew-cli-test");
    let f = t.project();
    let o = ew(&[
        "import".as_ref(),
        "qet".as_ref(),
        f.as_os_str(),
        "--content".as_ref(),
        CONTENT.as_ref(),
        "--report".as_ref(),
        "json".as_ref(),
    ]);
    assert_eq!(o.status.code(), Some(0));
    let out = stdout(&o);
    let v: serde_json::Value = serde_json::from_str(&out).expect("stdout is exactly the report");
    assert_eq!(v["source"], "t.qet");
    assert!(v["groups"].is_array());
    assert!(v["live"].is_array());
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("imported t.qet:"), "{err}");
    assert!(err.contains("derived: 1 pages"), "{err}");
}

#[test]
fn strict_fails_on_error_finding_lenient_does_not() {
    let t = Tmp::new("ew-cli-test");
    let clean = t.project();
    let o = ew(&[
        "import".as_ref(),
        "qet".as_ref(),
        clean.as_os_str(),
        "--strict".as_ref(),
    ]);
    assert_eq!(o.status.code(), Some(0), "{}", String::from_utf8_lossy(&o.stderr));
    let f = t.project_with(LOST);
    let lenient = ew(&["import".as_ref(), "qet".as_ref(), f.as_os_str()]);
    assert_eq!(
        lenient.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&lenient.stderr)
    );
    let strict = ew(&[
        "import".as_ref(),
        "qet".as_ref(),
        f.as_os_str(),
        "--strict".as_ref(),
    ]);
    assert_eq!(strict.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&strict.stderr).contains("strict:"));
}

/// `--strict` that fails writes no project into `--out`, as `ew import csv --strict`; without it
/// the same file is written.
#[test]
fn strict_with_out_writes_nothing_when_it_fails() {
    let t = Tmp::new("ew-cli-test");
    let f = t.project_with(LOST);
    let out = t.0.join("strict.ew");
    let strict = ew(&[
        "import".as_ref(),
        "qet".as_ref(),
        f.as_os_str(),
        "--content".as_ref(),
        CONTENT.as_ref(),
        "--strict".as_ref(),
        "--out".as_ref(),
        out.as_os_str(),
    ]);
    assert_eq!(strict.status.code(), Some(1));
    let err = String::from_utf8_lossy(&strict.stderr);
    assert_eq!(err.lines().last(), Some("strict: nothing was written"), "{err}");
    assert!(!out.exists(), "nothing was written");
    let lenient = ew(&[
        "import".as_ref(),
        "qet".as_ref(),
        f.as_os_str(),
        "--content".as_ref(),
        CONTENT.as_ref(),
        "--out".as_ref(),
        out.as_os_str(),
    ]);
    assert_eq!(
        lenient.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&lenient.stderr)
    );
    assert!(out.join("manifest.json").is_file());
}

#[test]
fn report_csv_to_file() {
    let t = Tmp::new("ew-cli-test");
    let f = t.project();
    let out_file = t.0.join("report.csv");
    let o = ew(&[
        "import".as_ref(),
        "qet".as_ref(),
        f.as_os_str(),
        "--report".as_ref(),
        "csv".as_ref(),
        "--report-out".as_ref(),
        out_file.as_os_str(),
    ]);
    assert_eq!(o.status.code(), Some(0));
    assert!(stdout(&o).contains(&format!("report written to {}", out_file.display())));
    let text = std::fs::read_to_string(&out_file).unwrap();
    assert!(text.starts_with("code,severity"), "{text}");
}
