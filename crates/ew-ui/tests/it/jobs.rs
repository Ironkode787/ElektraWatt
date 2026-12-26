// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! In the window: the save dialog's answer replaces an existing file through the export job;
//! a running export is a named progress indicator with Cancel and, after 200 ms, the status bar's job field;
//! the toasts stack and the notifications log opens from the status bar; the recovery dialog; each
//! followed by the accessible-name walker.

use crate::support;

use std::sync::{Arc, Mutex, mpsc};

use egui::Key;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use ew_ui::app::{App, Pick};
use ew_viewmodel::ew_api::ew_jobs::Gate;
use ew_viewmodel::shell::{AccessMode, Dialog, Mode, Outcome, Prompt, ShellModel};
use serde_json::{Value, json};
use support::{Scripted, Tmp, dispatch, edit_toast, harness, harness_with, settle};

/// Gives the shell a job waker that signals the returned channel, before a job starts: the window's own waker asks
/// for a repaint, which a test cannot block on.
fn job_wakes(h: &mut Harness<'_, App>) -> mpsc::Receiver<()> {
    let (tx, rx) = mpsc::channel();
    let tx = Mutex::new(tx);
    h.state_mut().shell_mut().set_job_waker(Some(Arc::new(move || {
        let _ = tx.lock().map(|tx| tx.send(()));
    })));
    rx
}

/// A frame (which takes a save dialog's answer and starts its job), then frames until no job runs, each after a job
/// woke the window: the frame takes the end, as the window's does.
fn run_until_jobs_end(h: &mut Harness<'_, App>, wakes: &mpsc::Receiver<()>) {
    h.run_ok();
    while h.state().shell().jobs().running() > 0 {
        wakes.recv().expect("a running job wakes the window");
        h.run_ok();
    }
    settle(h);
}

#[test]
fn the_save_dialogs_answer_replaces_an_existing_file_through_a_job() {
    let tmp = Tmp::new();
    let dir = tmp.sample("s.ew");
    let pdf = tmp.0.join("out.pdf");
    std::fs::write(&pdf, b"an older file").unwrap();
    let platform = Scripted::default();
    platform.answers.borrow_mut().push_back(Pick::Path(pdf.clone()));
    let mut h = harness(&tmp, platform.clone(), Some(dir));
    let wakes = job_wakes(&mut h);
    settle(&mut h);
    assert!(h.state().shell().has_project());
    // The save dialog asked about the existing file itself: its answer carries `replace`, nothing is refused.
    dispatch(&mut h, "file.export_pdf", Value::Null);
    // Export PDF asks which pages first; its Export… (the whole project) asks for the file.
    dispatch(&mut h, "file.export_pdf", Value::Null);
    run_until_jobs_end(&mut h, &wakes);
    assert_eq!(platform.asked.borrow().as_slice(), [Prompt::SavePdf]);
    let bytes = std::fs::read(&pdf).unwrap();
    assert!(bytes.starts_with(b"%PDF-"), "the file was replaced");
    let kib = bytes.len().div_ceil(1024);
    // The pages by kind: the sample's title page and its ten drawn pages, the dividers of its three sections, and
    // its generated pages, as many as its reports run to.
    let rows = h.state().shell().page_rows().to_vec();
    let reports = rows
        .iter()
        .filter(|r| ew_viewmodel::ew_api::output::page_kind_name(&r.kind) == "report")
        .count();
    let text = format!(
        "Earlier file of this name replaced. Exported out.pdf: 11 drawing pages, 3 section divider pages and {reports} \
         report pages, {kib} KiB, in {}.",
        tmp.0.display()
    );
    assert!(h.query_by_label(&text).is_some(), "the toast");
    assert!(
        h.query_by_label("Notifications 1").is_some(),
        "the status bar's field"
    );
    // The Jobs pane keeps the result with Open.
    dispatch(&mut h, "jobs.show", json!({}));
    settle(&mut h);
    assert!(
        h.query_by_label(&format!("{} pages, {kib} KiB", rows.len()))
            .is_some()
    );
    // Open PDF: the toast's and the pane's buttons each hand the written file, by its path, to the system's
    // file opener; no URL goes to the browser.
    let opens = h.get_all_by_label("Open").count();
    assert_eq!(opens, 2, "the toast's and the pane's");
    for i in 0..2 {
        h.get_all_by_label("Open").nth(i).unwrap().click();
        settle(&mut h);
    }
    let files = platform.opened_files.borrow().clone();
    assert_eq!(files, [pdf.clone(), pdf.clone()]);
    // Where the system has no program for the file's kind, the banner names the file and says so.
    *platform.open_fails.borrow_mut() = Some(ew_ui::app::OpenFailure::NoProgram);
    h.get_all_by_label("Open").next().unwrap().click();
    settle(&mut h);
    let banner = h.state().shell().banner().unwrap_or_default().to_owned();
    assert!(
        banner.starts_with(
            "out.pdf was not opened. No program on this computer is set to open files of this type."
        ),
        "{banner}"
    );
    *platform.open_fails.borrow_mut() = None;
    assert!(
        platform.opened.borrow().is_empty(),
        "{:?}",
        platform.opened.borrow()
    );
    h.state_mut().shell_mut().shutdown();
}

#[test]
fn a_running_export_is_a_named_progress_indicator_with_cancel_and_the_job_field() {
    let tmp = Tmp::new();
    let dir = tmp.sample("s.ew");
    let pdf = tmp.0.join("held.pdf");
    let mut shell = ShellModel::new(Mode::Gui, tmp.config());
    let gate = Gate::new();
    gate.hold("page");
    shell.set_job_gate_for_tests(Some(gate.clone()));
    let mut h = harness_with(shell, Scripted::default(), Some(dir));
    let wakes = job_wakes(&mut h);
    settle(&mut h);
    dispatch(&mut h, "jobs.show", json!({}));
    dispatch(
        &mut h,
        "file.export_pdf",
        json!({ "path": pdf.to_string_lossy() }),
    );
    gate.wait_reached("page");
    settle(&mut h);
    let bar = h
        .get_all_by_role(egui::Role::ProgressIndicator)
        .find(|n| n.accesskit_node().label().as_deref() == Some("PDF export held.pdf"))
        .expect("the running entry is a named progress indicator");
    assert_eq!(bar.accesskit_node().numeric_value(), Some(0.0));
    // The job field shows once the job is 200 ms old (a job that ends sooner shows none), measured on the frame clock:
    // 15 frames of 1/60 s, however long the machine takes for them.
    for _ in 0..15 {
        h.step();
    }
    settle(&mut h);
    assert!(h.query_by_label("PDF export 0 %").is_some(), "the job field");
    h.get_by_label("Cancel").click();
    settle(&mut h);
    gate.release();
    run_until_jobs_end(&mut h, &wakes);
    assert!(!pdf.exists());
    assert!(
        h.query_by_label("Export cancelled. No file was written.")
            .is_some()
    );
    assert!(
        h.query_by_label("cancelled. No file was written.").is_some(),
        "the pane's entry"
    );
    h.state_mut().shell_mut().shutdown();
}

#[test]
fn the_toasts_stack_and_the_log_opens_from_the_status_bar() {
    let tmp = Tmp::new();
    let dir = tmp.sample("s.ew");
    let mut h = harness(&tmp, Scripted::default(), Some(dir));
    settle(&mut h);
    edit_toast(&mut h);
    dispatch(
        &mut h,
        "file.export_pdf",
        json!({ "path": tmp.0.join("a.pdf").to_string_lossy() }),
    );
    support::wait_jobs_and_settle(&mut h);
    assert_eq!(
        h.state().shell().notifications().visible().len(),
        2,
        "two keys, two toasts"
    );
    assert!(h.query_by_label("Set function text on 2 devices.").is_some());
    assert!(h.query_by_label_contains("Exported a.pdf").is_some());
    h.get_by_label("Notifications 2").click();
    settle(&mut h);
    assert!(h.state().shell().notifications().popup_open());
    assert!(h.query_by_label("Notifications").is_some(), "the log's title");
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(
        !h.state().shell().notifications().popup_open(),
        "Escape closes it"
    );
    // A toast's Dismiss takes it off the screen; the log keeps it.
    let before = h.state().shell().notifications().visible().len();
    h.get_all_by_label("Dismiss")
        .next()
        .expect("a toast's Dismiss")
        .click();
    settle(&mut h);
    assert_eq!(h.state().shell().notifications().visible().len(), before - 1);
    assert_eq!(h.state().shell().notifications().len(), 2);
    h.state_mut().shell_mut().shutdown();
}

#[test]
fn the_recovery_dialog_offers_recover_open_read_only_and_discard() {
    let tmp = Tmp::new();
    let dir = tmp.sample("s.ew");
    {
        let mut crashed = ShellModel::new(Mode::Gui, tmp.config());
        assert_eq!(
            crashed.dispatch("file.open", &json!({ "dir": dir.to_string_lossy() })),
            Outcome::Done
        );
        assert_eq!(
            crashed.dispatch(
                "command.run",
                &json!({"cmd": "page.create", "params": {"number": 996}})
            ),
            Outcome::Done
        );
        // A dirty end without a clean close: the journal stays.
        crashed.shutdown();
    }
    let mut h = harness(&tmp, Scripted::default(), Some(dir));
    settle(&mut h);
    assert!(matches!(
        h.state().shell().dialog(),
        Some(Dialog::Recovery { .. })
    ));
    assert!(h.query_by_label("Recover unsaved changes?").is_some());
    assert!(
        h.query_by_label("ElektraWatt stopped before the last changes to s.ew were saved.")
            .is_some()
    );
    assert!(h.query_by_label("Unsaved changes: 1").is_some());
    // The elapsed time (the journal was written moments ago); the UTC stamp as a secondary line under
    // it, above the buttons (a hover tooltip covered them).
    let ago = h.get_by_label("Last change: just now").rect();
    let utc = h.get_by_label_contains(" UTC").rect();
    let recover = h.get_by_label("Recover").rect();
    assert!(
        ago.bottom() <= utc.top() && utc.bottom() <= recover.top(),
        "{ago:?} then {utc:?} then the buttons {recover:?}"
    );
    assert!(h.query_by_label("Open read-only").is_some());
    assert!(h.query_by_label("Discard…").is_some());
    h.get_by_label("Recover").click();
    settle(&mut h);
    let shell = h.state().shell();
    assert_eq!(shell.dialog(), None);
    assert_eq!(shell.access(), Some(AccessMode::Edit));
    assert!(shell.is_dirty());
    assert!(shell.page_labels().iter().any(|l| l == "996"));
    assert!(h.query_by_label("Recovered 1 change. Save to keep it.").is_some());
    h.state_mut()
        .shell_mut()
        .dispatch("file.close", &json!({"discard": true}));
    h.state_mut().shell_mut().shutdown();
}
