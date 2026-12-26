// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Output ▸ Workshop ▸ Labels… and Workshop settings on a copy of the sample (doc 13 §5.4, §12): the dialog lists one
//! label file per label set and marker part with its tick and count, and the label file's profile in a line; Label
//! file… changes the files' columns and form and comes back to the dialog; Export writes the ticked files into the folder, each whole, and the toast names the
//! folder; Workshop settings shows the project's Properties at its Workshop rows.

use crate::common;
use ew_viewmodel::shell::outputs::dialogs::OutputsDialog;

use common::{Tmp, copy_dir, done, refused};
use ew_viewmodel::shell::Dialog;
use ew_viewmodel::shell::outputs::labels::LabelsDialog;
use serde_json::json;

fn labels(s: &ew_viewmodel::shell::ShellModel) -> &LabelsDialog {
    match s.dialog() {
        Some(Dialog::Outputs(OutputsDialog::Labels(d))) => d,
        other => panic!("no Labels… dialog: {other:?}"),
    }
}

#[test]
fn labels_lists_the_files_changes_their_columns_and_writes_the_ticked_ones() {
    let tmp = Tmp::new("labels");
    let mut s = tmp.sample_in(ew_viewmodel::shell::Mode::Gui, true, "101");
    done(&mut s, "labels.show", json!({}));
    assert!(
        labels(&s).misfits.is_empty(),
        "the generic stock's markers hold the sample's labels"
    );
    done(
        &mut s,
        "parts.stock",
        json!({"op": "remove", "part": "EW-GEN-MRK-6"}),
    );
    done(&mut s, "labels.show", json!({}));
    let d = labels(&s);
    let files = d.files.clone().expect("the label files");
    let wires = files
        .iter()
        .find(|f| f.set == "Wire markers")
        .expect("the wire markers' file");
    assert_eq!(wires.marker_part, "EW-GEN-MRK-1");
    assert!(wires.count > 0 && wires.on);
    assert_eq!(d.profile, "Excel · Text 1, Text 2, Text 3, Copies, For");
    // Show lists the labels that do not fit, each with its set and marker part; Hide counts them only.
    assert!(!d.misfits.is_empty() && !d.show_misfits);
    done(&mut s, "labels.misfits", json!({}));
    let d = labels(&s);
    assert!(d.show_misfits);
    assert!(
        d.misfits
            .iter()
            .all(|m| m.contains(", 1 line of 4 characters: ") && m.ends_with(" characters")),
        "{:?}",
        d.misfits
    );
    // A file left unticked is not written.
    let cables = files
        .iter()
        .find(|f| f.set == "Cable markers")
        .expect("the cable markers' file")
        .name
        .clone();
    done(&mut s, "labels.tick", json!({ "file": cables, "on": false }));
    // Label file…: Text 1 alone, headed "Line", as a CSV, then the dialog again with that profile. The Delimiter shows
    // for a CSV only; two columns with one heading are refused in words.
    done(&mut s, "labels.columns", json!({}));
    let form = common::form(&s);
    assert!(!form.shows("delimiter"), "Excel has no delimiter");
    let table = form.table.expect("the columns' table");
    let rows = |headed: &[(&str, &str)]| -> Vec<serde_json::Value> {
        table
            .rows
            .iter()
            .map(|r| {
                let heading = headed.iter().find(|(k, _)| *k == r.key).map(|(_, h)| *h);
                json!({"values": {
                    table.columns[0].0.clone(): if heading.is_some() { ew_viewmodel::shell::TICKED } else { "" },
                    table.columns[1].0.clone(): heading.unwrap_or(""),
                    table.columns[2].0.clone(): "",
                }})
            })
            .collect()
    };
    let twice = rows(&[("Text 1", "Line"), ("Text 2", "Line")]);
    let refusal = common::failed(
        &mut s,
        "labels.columns",
        json!({ "columns": twice, "file": "csv" }),
    );
    assert!(refusal.contains("Line"), "{refusal}");
    done(
        &mut s,
        "labels.columns",
        json!({ "columns": rows(&[("Text 1", "Line")]), "file": "csv", "delimiter": "semicolon" }),
    );
    assert_eq!(labels(&s).profile, "CSV with semicolons · Line");
    let csv = |set: &str| {
        labels(&s)
            .files
            .clone()
            .expect("the files")
            .into_iter()
            .find(|f| f.set == set)
            .expect("the file")
    };
    let (wires, cables) = (csv("Wire markers"), csv("Cable markers"));
    assert!(wires.name.ends_with(".csv") && wires.on, "{}", wires.name);
    assert!(!cables.on, "an unticked file stays unticked in another form");
    let cables = cables.name;
    let dir = tmp.0.join("labels");
    done(&mut s, "labels.write", json!({ "dir": dir.to_string_lossy() }));
    // Export, done, answered the dialog, which closed (doc 16a §6.12).
    assert!(s.dialog().is_none(), "{:?}", s.dialog());
    let written: Vec<String> = std::fs::read_dir(&dir)
        .expect("the folder")
        .map(|e| e.expect("an entry").file_name().to_string_lossy().into_owned())
        .collect();
    assert!(written.contains(&wires.name), "{written:?}");
    assert!(!written.contains(&cables), "{written:?}");
    // The one rule of an export's toast: Open beside Show in folder.
    let toast = s.notifications().newest_visible().cloned().expect("the toast");
    assert_eq!(toast.actions(), ["open", "show_folder"]);
    let text = std::fs::read_to_string(dir.join(&wires.name)).expect("the wire markers' file");
    assert!(text.starts_with("\u{feff}Line\r\n-101Q1:1\r\n"), "{text}");
    // Nothing ticked: Export is refused in words, and the dialog stays.
    done(&mut s, "labels.show", json!({}));
    for f in labels(&s).files.clone().expect("the files") {
        done(&mut s, "labels.tick", json!({ "file": f.name, "on": false }));
    }
    assert_eq!(
        refused(&mut s, "labels.write", json!({ "dir": "x" })),
        "reason-labels-none"
    );
    labels(&s);
    done(&mut s, "ui.dismiss", json!({}));
    // Workshop settings: the project's Properties at its Workshop rows, the label file's among them in a line.
    done(&mut s, "workshop.settings", json!({}));
    let d = s.describe();
    assert!(d.contains("Ferrules"), "{d}");
    assert!(d.contains("CSV with semicolons · Line"), "{d}");
    // Generic columns fills the form with the generic profile; Apply gives the project the generic one back.
    done(&mut s, "labels.columns", json!({}));
    done(&mut s, "labels.columns", json!({ "generic": true }));
    // Pressed again it changes nothing, and the form stays: Generic columns works inside it, it does not answer it
    // (doc 16a §6.12).
    done(&mut s, "labels.columns", json!({ "generic": true }));
    let form = common::form(&s);
    let file = form.fields.iter().find(|f| f.name == "file").expect("File");
    assert_eq!(file.value, "xlsx");
    let table = form.table.clone().expect("the columns' table");
    let rows: Vec<serde_json::Value> = table
        .rows
        .iter()
        .map(|r| {
            let values: serde_json::Map<String, serde_json::Value> = table
                .columns
                .iter()
                .zip(&r.cells)
                .map(|((c, _), v)| (c.clone(), json!(v)))
                .collect();
            json!({ "values": values })
        })
        .collect();
    done(
        &mut s,
        "labels.columns",
        json!({ "columns": rows, "file": "xlsx", "delimiter": "comma" }),
    );
    done(&mut s, "workshop.settings", json!({}));
    let d = s.describe();
    assert!(d.contains("Excel · Text 1, Text 2, Text 3, Copies, For"), "{d}");
}

/// A strip marker a person makes in Parts, in a stock without one: the strips' names do not fit the terminals' marker,
/// so Labels… and the check say so; his own, a part that marks strips, prints them, and both are silent.
#[test]
fn a_strip_marker_of_ones_own_prints_the_strips_names() {
    let tmp = Tmp::new("labels-strips");
    let mut s = tmp.sample_in(ew_viewmodel::shell::Mode::Gui, true, "101");
    let reported = |s: &mut ew_viewmodel::shell::ShellModel| {
        done(s, "messages.check", json!({}));
        done(s, "messages.show", json!({"on": true}));
        s.describe().contains("EW-MFG-024")
    };
    assert!(
        !reported(&mut s),
        "the generic strip marker holds the strips' names"
    );
    done(
        &mut s,
        "parts.stock",
        json!({"op": "remove", "part": "EW-GEN-MRK-6"}),
    );
    assert!(reported(&mut s));
    done(&mut s, "labels.show", json!({}));
    assert!(!labels(&s).misfits.is_empty());
    // Workshop stock… leads away from the dialog, to where the marker is chosen.
    done(&mut s, "parts.stock", json!({}));
    assert!(s.dialog().is_none(), "{:?}", s.dialog());
    done(&mut s, "parts.new", json!({}));
    done(&mut s, "parts.new", json!({"start": "marker"}));
    for (field, value) in [
        ("manufacturer", "Example"),
        ("part_number", "MY-STRIP-12"),
        ("sections.marker.marks", "strip"),
        ("sections.marker.lines", "1"),
        ("sections.marker.chars", "12"),
    ] {
        done(&mut s, "parts.field", json!({"field": field, "value": value}));
    }
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "parts.stock", json!({"op": "add"}));
    done(&mut s, "parts.back", json!({}));
    assert!(!reported(&mut s));
    done(&mut s, "labels.show", json!({}));
    let d = labels(&s);
    assert!(d.misfits.is_empty(), "{:?}", d.misfits);
    let files = d.files.clone().expect("the label files");
    let on = |set: &str| {
        let f = files.iter().find(|f| f.set == set).expect("the set's file");
        f.marker_part.clone()
    };
    assert_eq!(on("Strip markers"), "MY-STRIP-12");
    assert_ne!(on("Terminal markers"), "MY-STRIP-12");
}

/// Label file… keeps what this build does not know of the export profile (doc 13 §5.4): a delimiter and a form of a
/// newer format, which a project saved by a newer build holds, stay as they are when the person leaves them, and so do
/// the profile's unknown members and those of a column it keeps.
#[test]
fn label_file_columns_keep_what_this_build_does_not_know() {
    let tmp = Tmp::new("labels-newer");
    // The copy of the sample as a newer build saved it: its profile with a delimiter and members this build does not know.
    let copy = tmp.sample_copy();
    common::copy_dir(std::path::Path::new(common::SAMPLE), &copy);
    let file = copy.join("project.jsonl");
    let lines: Vec<String> = std::fs::read_to_string(&file)
        .expect("the project file")
        .lines()
        .map(|l| {
            let mut v: serde_json::Value = serde_json::from_str(l).expect("a record");
            if v["$k"] == "project" {
                v["settings"]["workshop"]["label_profile"] = json!({
                    "columns": [{"key": "text_1", "heading": "Line", "width": 12}],
                    "delimiter": "tab",
                    "file": "ods",
                    "printer": "label-2",
                });
            }
            v.to_string()
        })
        .collect();
    std::fs::write(
        &file,
        lines.join(
            "
",
        ) + "
",
    )
    .expect("written");
    let mut s = tmp.sample_in(ew_viewmodel::shell::Mode::Gui, true, "101");
    done(&mut s, "labels.columns", json!({}));
    let form = common::form(&s);
    let value = |name: &str| {
        form.fields
            .iter()
            .find(|f| f.name == name)
            .map(|f| f.value.clone())
            .expect("the field")
    };
    let (file, delimiter) = (value("file"), value("delimiter"));
    let table = form.table.expect("the columns' table");
    let rows: Vec<serde_json::Value> = table
        .rows
        .iter()
        .map(|r| {
            let (tick, heading, order) = match r.key.as_str() {
                "Text 1" => (ew_viewmodel::shell::TICKED, "Line", "1"),
                "For" => (ew_viewmodel::shell::TICKED, "For", "2"),
                _ => ("", "", ""),
            };
            json!({"values": {
                table.columns[0].0.clone(): tick,
                table.columns[1].0.clone(): heading,
                table.columns[2].0.clone(): order,
            }})
        })
        .collect();
    done(
        &mut s,
        "labels.columns",
        json!({ "columns": rows, "file": file, "delimiter": delimiter }),
    );
    done(&mut s, "file.save", json!({}));
    let (session, _) =
        ew_viewmodel::ew_api::Session::open_read_only(&tmp.sample_copy(), "test").expect("the saved copy");
    let stored =
        serde_json::to_value(&session.query().project().settings.workshop.label_profile).expect("JSON");
    assert_eq!(
        stored,
        json!({
            "columns": [{"key": "text_1", "heading": "Line", "width": 12}, {"key": "for", "heading": "For"}],
            "delimiter": "tab",
            "file": "ods",
            "printer": "label-2",
        })
    );
}

/// "Changed since V1.0" lists the labels it will print before a person prints them (doc 13-markers-labels §5.4): the
/// sample released as V1.0, then -102S1 tagged -102S7, lists the new device label by its device and the wire markers
/// that now name -102S7 by their wire and end, each as the label file holds it.
#[test]
fn changed_since_a_release_lists_the_labels_it_will_print() {
    let tmp = Tmp::new("labels-changed-since");
    let mut s = tmp.sample_in(ew_viewmodel::shell::Mode::Gui, true, "101");
    done(
        &mut s,
        "revision.set_author",
        json!({ "role": "author", "confirm": true }),
    );
    done(&mut s, "file.save", json!({}));
    done(
        &mut s,
        "revision.approve",
        json!({ "role": "customer", "typed": "V1.0" }),
    );
    done(
        &mut s,
        "revision.approve",
        json!({ "confirm": true, "date": "2026-11-20" }),
    );
    done(&mut s, "revision.release", json!({ "typed": "V1.0" }));
    done(
        &mut s,
        "revision.release",
        json!({ "confirm": true, "date": "2026-11-20" }),
    );
    done(&mut s, "select.set", json!({ "refs": ["tag:-102S1"] }));
    done(
        &mut s,
        "props.set",
        json!({ "row": "device/tag.counter", "value": "7" }),
    );
    done(&mut s, "labels.show", json!({ "since": "V1.0" }));
    let printed: Vec<(String, Vec<String>)> = labels(&s)
        .printed()
        .into_iter()
        .map(|(file, groups)| (file, groups.iter().flat_map(|(_, names)| names.clone()).collect()))
        .collect();
    let of = |file: &str| {
        printed
            .iter()
            .find(|(f, _)| f.contains(file))
            .map(|(_, n)| n.clone())
            .unwrap_or_else(|| panic!("no {file} file: {printed:?}"))
    };
    assert!(
        // Its For says where the label goes: the pushbutton's place in the door.
        of("Device labels")
            .iter()
            .any(|n| n.starts_with("+CAB-102S7 · Door, page 904 · ") && n.ends_with(" · -102S7")),
        "{printed:?}"
    );
    let wires = of("Wire markers");
    assert!(
        !wires.is_empty()
            && wires
                .iter()
                .all(|n| n.contains(" at ") && n.contains(" · ") && n.contains("-102S7")),
        "each by its wire and end, naming -102S7: {wires:?}"
    );
    s.shutdown();
}

/// Where "Changed since a release" cannot be chosen, its place says why: the sample has no released revision; a
/// project released whose archive is not beside it says that, as the rework list does.
#[test]
fn changed_since_a_release_says_why_it_cannot_be_chosen() {
    let tmp = Tmp::new("labels-no-release");
    let mut s = tmp.sample_in(ew_viewmodel::shell::Mode::Gui, true, "101");
    done(&mut s, "labels.show", json!({}));
    assert_eq!(
        labels(&s)
            .since_note
            .as_ref()
            .and_then(ew_viewmodel::strings::Kept::words)
            .as_deref(),
        Some("Changed since a release: none yet, the project has no released revision")
    );
    assert!(
        s.describe()
            .contains("  note \"Changed since a release: none yet, the project has no released revision\""),
        "the dialog's text says it"
    );
    s.shutdown();

    let dir = tmp.0.join("release-min");
    copy_dir(std::path::Path::new(ew_testdir::RELEASE_MIN), &dir);
    let mut s = tmp.empty_shell(ew_viewmodel::shell::Mode::Gui);
    done(&mut s, "file.open", json!({ "dir": dir.to_string_lossy() }));
    for (action, step) in [
        ("revision.approve", json!({ "typed": "V1.0" })),
        (
            "revision.approve",
            json!({ "confirm": true, "date": "2026-10-30" }),
        ),
        ("revision.release", json!({ "typed": "V1.0" })),
        (
            "revision.release",
            json!({ "confirm": true, "date": "2026-10-30" }),
        ),
    ] {
        done(&mut s, action, step);
    }
    std::fs::remove_dir_all(tmp.0.join("release-min.ew-archive")).expect("the archive moved away");
    done(&mut s, "labels.show", json!({}));
    let note = labels(&s)
        .since_note
        .as_ref()
        .and_then(ew_viewmodel::strings::Kept::words)
        .unwrap_or_default();
    assert!(
        note.starts_with("Changed since a release: V1.0 is released, but its archive, "),
        "{note}"
    );
    s.shutdown();
}
