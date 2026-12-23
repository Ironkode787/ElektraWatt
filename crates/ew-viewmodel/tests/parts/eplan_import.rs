// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! EPLAN parts files through the doors of Parts (doc 07 §3.6, doc 14 §5) on a writable copy of the sample: the Data
//! Portal terms notice cannot be skipped, whichever door; past it the file's parts stand in Parts as a set against My
//! parts, and Save writes them there. Not here: the window's steps (`ew-ui`'s `eplan_import.rs`).

use crate::common::{SAMPLE, Tmp, copy_dir, done, library_tiers};

use ew_viewmodel::shell::{Dialog, EplanStep, Mode, ShellModel};
use ew_viewmodel::{key, strings};
use serde_json::json;
use std::path::Path;

const EDZ: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../ew-import-eplan/tests/fixtures/synthetic-psu-7z.edz"
);

/// The sample's copy open in the window, its person's user folder under `tmp`.
fn on_sample(tmp: &Tmp) -> ShellModel {
    let config = tmp.config().with_libraries(Some(library_tiers(&tmp.0)));
    let mut s = ShellModel::new(Mode::Gui, config);
    let project = tmp.sample_copy();
    copy_dir(Path::new(SAMPLE), &project);
    done(&mut s, "file.open", json!({"dir": project.to_string_lossy()}));
    s
}

/// The terms notice cannot be skipped: an EDZ under another name stops at the notice through File ▸ Import… and through
/// Import… of Parts, and nothing is written.
#[test]
fn an_edz_under_another_name_stops_at_the_terms_through_either_door() {
    let tmp = Tmp::new("eplan-terms");
    let disguised = tmp.0.join("psu.xml");
    std::fs::copy(EDZ, &disguised).unwrap();
    let mut s = on_sample(&tmp);
    let file = disguised.to_string_lossy().into_owned();
    for (action, params) in [
        ("file.import_eplan", json!({ "file": file })),
        ("parts.import", json!({ "path": file })),
    ] {
        done(&mut s, action, params);
        // The file is read as a job: its end opens the notice.
        s.wait_jobs();
        assert!(
            matches!(
                s.dialog(),
                Some(Dialog::ImportEplan {
                    step: EplanStep::Terms,
                    ..
                })
            ),
            "{action}: {:?}",
            s.dialog()
        );
        done(&mut s, "ui.dismiss", json!({}));
    }
    assert!(s.import_set().is_none(), "no set before the notice");
    assert!(
        !tmp.0
            .join("data")
            .join("libraries")
            .join("user-parts.ewlib")
            .exists()
    );
    // The notice's Continue closes it, and the file's set stands in Parts.
    done(&mut s, "file.import_eplan", json!({ "file": file }));
    s.wait_jobs();
    done(
        &mut s,
        "file.import_eplan",
        json!({ "file": file, "terms": true }),
    );
    s.wait_jobs();
    assert!(s.dialog().is_none(), "{:?}", s.dialog());
    assert!(s.import_set().is_some());
    s.shutdown();
}

/// The project's copy of the file's part is offered its update from the set (FR-PRT-014): the update's card lists what
/// changes before anything does.
#[test]
fn the_project_s_copy_of_an_edz_s_part_is_updated_from_its_set() {
    let tmp = Tmp::new("eplan-update");
    let mut s = on_sample(&tmp);
    // The sample holds no copy of the EDZ's part: the test tables' row gives it one whose fields the EDZ changes.
    let table = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/tables/parts.csv"),
    )
    .unwrap();
    let row = table
        .lines()
        .find(|l| l.contains("2904602"))
        .expect("the test tables' row");
    crate::common::import_parts(&mut s, &tmp, &format!("{row}\n"));
    done(&mut s, "parts.import", json!({"path": EDZ, "terms": true}));
    s.wait_jobs();
    assert_eq!(s.import_set().and_then(|i| i.project), Some((1, 1)));
    done(&mut s, "parts.import", json!({"update": true}));
    assert!(s.property_grid().card().is_some(), "the update's card");
    // The card counts the one copy it updates wherever it counts (its summary, its Changes list, the status bar), as
    // the sentence after Apply does, never the records of its difference.
    assert_eq!(s.preview_summary().as_deref(), Some("1 library item"));
    assert_eq!(s.preview_pane().entities().len(), 1);
    assert_eq!(
        ew_viewmodel::status::waiting_text(&s).as_deref(),
        Some("1 change waits for Apply")
    );
    done(&mut s, "preview.apply", json!({}));
    assert_eq!(
        s.toast().map(|t| t.text.as_str()),
        Some("1 library item updated."),
        "the set's update"
    );
    s.shutdown();
}

/// Past the notice the file's parts stand in Parts as a set against My parts; Save writes them there, and the file read
/// again brings them as the same.
#[test]
fn an_edz_s_parts_come_into_parts_as_a_set_and_save_writes_my_parts() {
    let tmp = Tmp::new("eplan-set");
    let mut s = on_sample(&tmp);
    done(&mut s, "parts.import", json!({"path": EDZ, "terms": true}));
    s.wait_jobs();
    let set = s.import_set().and_then(|i| i.set.clone()).expect("the set");
    // The terms notice it was read past is logged first in its report (EW-IMP-201, doc 14 §5).
    assert_eq!(
        set.import.report.entries.first().map(|e| e.code.number()),
        Some(201)
    );
    let (new, changed, _, _) = set.counts();
    assert!(new > 0 && changed == 0, "{:#?}", set.rows);
    assert!(
        s.import_set().unwrap().map.is_none(),
        "an EPLAN file has no columns to map"
    );
    done(&mut s, "parts.save", json!({}));
    assert!(
        tmp.0
            .join("data")
            .join("libraries")
            .join("user-parts.ewlib")
            .exists()
    );
    done(&mut s, "parts.import", json!({"path": EDZ}));
    s.wait_jobs();
    let again = s
        .import_set()
        .and_then(|i| i.set.clone())
        .expect("the set read again");
    let (new, changed, same, _) = again.counts();
    assert_eq!((new, changed), (0, 0), "{:#?}", again.rows);
    assert!(same > 0);
    s.shutdown();
}

/// A parts file that cannot be read ends its read in the banner with the words that name it, and no set stands in Parts:
/// the read's end comes after the step that started it, so the window shows its failure there.
#[test]
fn an_edz_that_cannot_be_read_says_so_at_its_read_s_end() {
    let tmp = Tmp::new("eplan-unreadable");
    let mut s = on_sample(&tmp);
    s.dismiss_banner();
    let missing = tmp.0.join("absent.edz");
    done(&mut s, "parts.import", json!({"path": missing.to_string_lossy()}));
    s.wait_jobs();
    assert_eq!(
        s.banner().map(str::to_owned),
        Some(strings::format(key!("error-import-read"), &["absent.edz"]))
    );
    assert!(s.import_set().is_none());
    s.shutdown();
}

/// An older script's step of an EPLAN parts file (`how` `update` or `library`, which Parts took over) is refused in words
/// that name the way there, not done otherwise without a word (review finding 10 of lane 3).
#[test]
fn an_older_script_s_parts_step_is_refused_with_the_way_into_parts() {
    let tmp = Tmp::new("eplan-how-old");
    let mut s = on_sample(&tmp);
    for how in ["update", "library"] {
        assert_eq!(
            crate::common::refused(&mut s, "file.import_eplan", json!({"file": EDZ, "how": how})),
            "reason-eplan-how-parts"
        );
    }
    assert!(s.import_set().is_none());
    s.shutdown();
}

/// What was read says, row by row, an EPLAN file's notes on its part after the row's status (doc 14 §5.2.1): an
/// imported proximity switch's row says it comes in as its mark with its wires waiting (EW-IMP-210); made-up part.
#[test]
fn what_was_read_says_the_files_notes_on_its_part() {
    let tmp = Tmp::new("eplan-notes");
    let mut s = on_sample(&tmp);
    let file = tmp.0.join("sensor.xml");
    let wire = |name: &str| {
        format!(r#"<functiontemplate connectionDesignation="{name}" functiondefinition="1302.1.1"/>"#)
    };
    std::fs::write(
        &file,
        format!(
            r#"<part P_ARTICLE_PARTNR="SNS-1" P_ARTICLE_MANUFACTURER="Acme"><functiontemplate functiondefinition="603.99.1"/>{}{}{}</part>"#,
            wire("BK"),
            wire("BN"),
            wire("BU")
        ),
    )
    .unwrap();
    done(&mut s, "parts.import", json!({"path": file.to_string_lossy()}));
    s.wait_jobs();
    let set = s.import_set().and_then(|i| i.set.clone()).expect("the set");
    let sentence = ew_viewmodel::shell::parts::row_sentence(&set.rows[0]).expect("a sentence");
    assert!(
        sentence.contains("SNS-1: sensor part “SNS-1” comes in as its cylinder sensor mark")
            && sentence.contains("its wires BK, BN, BU")
            && !sentence.contains("Plugged only"),
        "{sentence}"
    );
    s.shutdown();
}

/// Doc 07 §5.14.5 rule 1: the list for an imported sensor's waiting wires begins with the function that has points of
/// the wires' names, then the other sensors', then the contacts; a coil comes after them.
#[test]
fn the_list_for_a_sensor_s_wires_begins_with_what_fits_a_sensor() {
    let tmp = Tmp::new("eplan-sensor-wires");
    let mut s = on_sample(&tmp);
    let wire = |name: &str| {
        format!(r#"<functiontemplate connectionDesignation="{name}" functiondefinition="1302.1.1"/>"#)
    };
    let file = tmp.0.join("sensor.xml");
    let xml = format!(
        r#"<part P_ARTICLE_PARTNR="SNS-1" P_ARTICLE_MANUFACTURER="Acme"><functiontemplate functiondefinition="603.99.1"/>{}{}{}</part>"#,
        wire("BK"),
        wire("BN"),
        wire("BU")
    );
    std::fs::write(&file, xml).unwrap();
    done(
        &mut s,
        "parts.import",
        json!({"path": file.to_string_lossy(), "terms": true}),
    );
    s.wait_jobs();
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "parts.find", json!({"text": "SNS-1", "scope": "mine"}));
    s.wait_jobs();
    let mine = s.parts_place().unwrap().found[0].param();
    done(&mut s, "parts.open", json!({"part": mine}));
    done(&mut s, "parts.row", json!({"table": "pieces"}));
    let open = (s.parts_place().and_then(|p| p.sheet.as_ref())).expect("the sensor's sheet");
    let keys: Vec<String> = open.piece_choices(1).into_iter().map(|c| c.key).collect();
    let at = |key: &str| {
        keys.iter()
            .position(|k| k == key)
            .unwrap_or_else(|| panic!("{key}: {keys:?}"))
    };
    assert_eq!(at("ew.fn.proximity-sensor-pnp"), 0, "{keys:?}");
    assert!(
        at("ew.fn.position-switch-no") < at("ew.fn.contact-no"),
        "{keys:?}"
    );
    assert!(at("ew.fn.contact-no") < at("ew.fn.coil"), "{keys:?}");
    s.shutdown();
}
