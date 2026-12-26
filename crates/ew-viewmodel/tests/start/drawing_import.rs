// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A drawing imported through `file.import_drawing` on a writable copy of the sample (doc 14 §13): the import
//! runs as a job of the Jobs pane that Cancel ends with nothing imported, and a drawing added as a page takes a folio no
//! page has. Not here: File ▸ Import…, its dialog and its toasts in the window (`ew-ui`'s `drawing_import.rs`).

use crate::common::{Tmp, done};

use ew_viewmodel::navigators::NavKind;
use ew_viewmodel::shell::Mode;
use serde_json::json;

/// A drawing without a unit: one rectangle.
const PLAN: &str = "0\nSECTION\n2\nENTITIES\n0\nLWPOLYLINE\n8\n0\n90\n4\n70\n1\n10\n20\n20\n20\n10\n120\n20\n20\n\
10\n120\n20\n70\n10\n20\n20\n70\n0\nENDSEC\n0\nEOF\n";

/// A drawing import runs as a job of the Jobs pane, off the window's thread: held at its start, it is listed
/// as running, and its Cancel ends it with nothing imported and the cancel said in words. The test waits until the job
/// stands at its gate before it cancels and releases (a release before the job arrived left it held for good on a
/// loaded machine), then for the job's own end: no clock is in it.
#[test]
fn a_drawing_import_runs_as_a_job_with_cancel() {
    let tmp = Tmp::new("drawing-cancel");
    let dxf = tmp.0.join("plan.dxf");
    std::fs::write(&dxf, PLAN).unwrap();
    let mut s = tmp.sample_in(Mode::Gui, true, "101");
    let pages = s.page_rows().len();
    let gate = ew_viewmodel::ew_api::ew_jobs::Gate::new();
    gate.hold("drawing");
    s.set_job_gate_for_tests(Some(gate.clone()));
    done(
        &mut s,
        "file.import_drawing",
        json!({"file": dxf.to_string_lossy(), "as": "page", "units": "mm"}),
    );
    let running: Vec<String> = s
        .jobs()
        .entries()
        .filter(|e| e.is_running())
        .map(|e| e.kind.word().to_owned())
        .collect();
    assert_eq!(running, ["import"], "the shell answers while the job runs");
    gate.wait_reached("drawing");
    done(&mut s, "jobs.cancel", json!({}));
    gate.release();
    s.wait_jobs();
    assert_eq!(s.page_rows().len(), pages, "nothing imported");
    let toast = s.toast().map(|t| t.text.clone()).unwrap_or_default();
    assert_eq!(
        toast,
        "The import of plan.dxf was cancelled; nothing was imported."
    );
    s.shutdown();
}

/// On the sample, whose last drawn page is followed by generated report pages, a drawing imported as a page takes a folio
/// no page has, after every page of its section.
#[test]
fn a_drawing_page_takes_a_folio_no_page_has() {
    let tmp = Tmp::new("drawing-folio");
    let dxf = tmp.0.join("plan.dxf");
    std::fs::write(&dxf, PLAN).unwrap();
    let mut s = tmp.sample_in(Mode::Gui, true, "101");
    let before: Vec<String> = s.page_rows().iter().map(|r| r.folio.clone()).collect();
    done(
        &mut s,
        "file.import_drawing",
        json!({"file": dxf.to_string_lossy(), "as": "page", "units": "mm"}),
    );
    s.wait_jobs();
    let shown = s.current_folio().map(str::to_owned).unwrap();
    assert!(!before.contains(&shown), "{shown} is a new folio: {before:?}");
    let rows = s.page_rows();
    assert_eq!(
        rows.iter().filter(|r| r.folio == shown).count(),
        1,
        "one page {shown}"
    );
    s.shutdown();
}

/// A drawing import's end comes after the step that started it: a drawing that cannot be read is said in the banner, as
/// it was before the import became a job.
#[test]
fn a_drawing_that_cannot_be_read_says_so_in_the_banner() {
    let tmp = Tmp::new("drawing-unread");
    let mut s = tmp.sample_in(Mode::Gui, true, "101");
    let pages = s.page_rows().len();
    let absent = tmp.0.join("absent.dxf");
    done(
        &mut s,
        "file.import_drawing",
        json!({"file": absent.to_string_lossy(), "as": "page", "units": "mm"}),
    );
    s.wait_jobs();
    assert_eq!(s.page_rows().len(), pages, "nothing imported");
    assert_eq!(s.banner(), Some("Cannot read absent.dxf."));
    s.shutdown();
}

/// A file the DXF reader refuses is said in the window's language: in Dutch the reader's reason in the program's
/// words (review pass 4: it read as a fixed sentence that dropped the reason).
#[test]
fn a_dxf_refusal_reads_in_the_windows_language() {
    let tmp = Tmp::new("drawing-refused");
    let dxf = tmp.0.join("plan.dxf");
    std::fs::write(&dxf, "no drawing at all\n").unwrap();
    let mut s = tmp.sample_in(Mode::Gui, true, "101");
    done(&mut s, "view.language", json!({"value": "nl"}));
    let pages = s.page_rows().len();
    let _ = s.dispatch(
        "file.import_drawing",
        &json!({"file": dxf.to_string_lossy(), "as": "page", "units": "mm"}),
    );
    s.wait_jobs();
    assert_eq!(s.page_rows().len(), pages, "nothing imported");
    let banner = s.banner().unwrap_or_default().to_owned();
    assert_eq!(
        banner,
        "Kan plan.dxf niet importeren: onjuiste invoer op regel 1: een groepscode is geen getal."
    );
    s.shutdown();
}

/// A drawing in millimetres of one line, and with `lossy` a line on a frozen layer and a `3DSOLID` beside it.
fn one_line(lossy: bool) -> String {
    let line = |layer: &str, y: u8| format!("0\nLINE\n8\n{layer}\n10\n0\n20\n{y}\n11\n24\n21\n{y}\n");
    let mut entities = line("0", 0);
    if lossy {
        entities += &line("OLD", 5);
        entities += "0\n3DSOLID\n8\n0\n";
    }
    format!(
        "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nTABLES\n0\nTABLE\n2\nLAYER\n\
         0\nLAYER\n2\nOLD\n70\n1\n62\n7\n0\nENDTAB\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n{entities}\
         0\nENDSEC\n0\nEOF\n"
    )
}

/// A drawing whose import left something out leaves the person with it, as a page and as an underlay: the toast counts
/// the findings and Messages opens on the migration report, which lists them. A drawing that came in whole says only
/// that it did.
#[test]
fn a_drawing_with_findings_opens_on_them() {
    for (locale, target, said, found, layer, kind) in [
        (
            "en",
            "page",
            "Imported {f} as page {p}.",
            " 2 findings are in the migration report.",
            "on the layer OLD, which is off or frozen",
            "3DSOLID",
        ),
        (
            "nl",
            "underlay",
            "{f} onder pagina {p} gelegd.",
            " 2 bevindingen staan in het migratierapport.",
            "op de laag OLD, die uit of bevroren is",
            "3DSOLID",
        ),
    ] {
        let tmp = Tmp::new("drawing-findings");
        for (name, lossy) in [("whole.dxf", false), ("lossy.dxf", true)] {
            std::fs::write(tmp.0.join(name), one_line(lossy)).unwrap();
        }
        let mut s = tmp.sample_in(Mode::Gui, true, "101");
        done(&mut s, "view.language", json!({"value": locale}));
        let mut import = |name: &str| {
            let file = tmp.0.join(name);
            done(
                &mut s,
                "file.import_drawing",
                json!({"file": file.to_string_lossy(), "as": target}),
            );
            s.wait_jobs();
            let folio = s.current_folio().unwrap_or_default();
            let said = said.replace("{f}", name).replace("{p}", folio);
            let toast = s.toast().map(|t| t.text.clone()).unwrap_or_default();
            let rows: Vec<String> = s
                .nav(NavKind::Messages)
                .and_then(|n| n.table())
                .map(|t| {
                    t.nodes
                        .iter()
                        .flat_map(|n| n.cells.iter().map(ToString::to_string))
                        .collect()
                })
                .unwrap_or_default();
            (said, toast, s.messages_shows_migration(), rows)
        };
        let (said, toast, shown, _) = import("whole.dxf");
        assert_eq!((toast, shown), (said, false), "{target}");
        let (said, toast, shown, rows) = import("lossy.dxf");
        assert_eq!((toast, shown), (format!("{said}{found}"), true), "{target}");
        for finding in [layer, kind] {
            assert!(
                rows.iter().any(|c| c.contains(finding)),
                "{target}: {finding} in {rows:?}"
            );
        }
        s.shutdown();
    }
}

/// A fake ODA File Converter that copies the DWG as a DXF into its output folder.
fn fake_converter(tmp: &Tmp) -> std::path::PathBuf {
    if cfg!(windows) {
        let path = tmp.0.join("converter.cmd");
        std::fs::write(
            &path,
            "@echo off\r\ncopy /y \"%~1\\*.dwg\" \"%~2\\drawing.dxf\" >nul\r\n",
        )
        .unwrap();
        path
    } else {
        let path = tmp.0.join("converter.sh");
        std::fs::write(&path, "#!/bin/sh\ncp \"$1\"/*.dwg \"$2\"/drawing.dxf\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        path
    }
}

/// A DWG without losses records its ODA conversion provenance (EW-IMP-257) in the migration report without opening
/// Messages on every import; a DWG with actual findings opens Messages and counts those findings.
#[test]
fn a_clean_dwg_does_not_open_messages_for_its_conversion_note() {
    let tmp = Tmp::new("dwg-clean-note");
    let converter = fake_converter(&tmp);
    let clean = tmp.0.join("whole.dwg");
    let lossy = tmp.0.join("lossy.dwg");
    std::fs::write(&clean, one_line(false)).unwrap();
    std::fs::write(&lossy, one_line(true)).unwrap();
    let mut s = tmp.sample_in(Mode::Gui, true, "101");
    done(
        &mut s,
        "file.import_drawing",
        json!({
            "file": clean.to_string_lossy(),
            "as": "page",
            "converter": converter.to_string_lossy(),
        }),
    );
    s.wait_jobs();
    let folio = s.current_folio().unwrap().to_owned();
    assert_eq!(
        s.toast().map(|t| t.text.clone()),
        Some(format!("Imported whole.dxf as page {folio}."))
    );
    assert!(!s.messages_shows_migration());

    done(
        &mut s,
        "file.import_drawing",
        json!({
            "file": lossy.to_string_lossy(),
            "as": "page",
        }),
    );
    s.wait_jobs();
    let folio = s.current_folio().unwrap().to_owned();
    assert_eq!(
        s.toast().map(|t| t.text.clone()),
        Some(format!(
            "Imported lossy.dxf as page {folio}. 2 findings are in the migration report."
        ))
    );
    assert!(s.messages_shows_migration());
    s.shutdown();
}
