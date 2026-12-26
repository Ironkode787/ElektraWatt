// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The session record (doc 16 §3.11): a session in the window, recorded through the window's own loop as
//! `--record-session` records it, replays with the visual runner to the same project, byte for byte, the same state and
//! the same command log. The project is opened through the file dialog, so the record names it by its name alone. Both
//! sides mint their new IDs from the system, as the product does: the replay's are the record's because its ids lines
//! give them back.

#![cfg(debug_assertions)]

use crate::support;
use ew_viewmodel::shell::start::dialogs::StartDialog;

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::Sender;

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ew_ui::app::{App, OpenFailure, Pick, PickReply, Platform};
use ew_ui::headless::{HeadlessArgs, ScriptSource};
use ew_ui::session_record::SessionRecord;
use ew_ui::visual::{self, Driver, Geometry};
use ew_viewmodel::ew_api::ew_jobs::Gate;
use ew_viewmodel::ew_api::library::LibraryTiers;
use ew_viewmodel::script::state_json;
use ew_viewmodel::shell::{Mode, Prompt, ShellConfig, ShellModel};
use serde_json::{Value, json};
use support::{Tmp, finish_jobs};

/// Every file under `dir` by its path inside it, with its bytes.
fn files(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut found = BTreeMap::new();
    let mut open = vec![dir.to_path_buf()];
    while let Some(at) = open.pop() {
        for entry in std::fs::read_dir(&at).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                open.push(path);
            } else {
                let bytes = std::fs::read(&path).unwrap();
                found.insert(path.strip_prefix(dir).unwrap().to_path_buf(), bytes);
            }
        }
    }
    found
}

/// The library tiers of one side's person under `tmp/<side>-libraries`: his own folder, where My parts is made.
fn libraries(tmp: &Tmp, side: &str) -> LibraryTiers {
    let at = tmp.path(&format!("{side}-libraries"));
    LibraryTiers::under(&at.join("data"), &at.join("cache"), vec![], vec![])
}

/// Dispatches `action` as the window's gesture does, and waits for the jobs it started.
fn send(h: &mut Harness<'_, App>, action: &'static str, params: Value) {
    h.state_mut().dispatch_from_window(action, &params);
    finish_jobs(h);
}

/// The file dialogs of the window, each on a thread of its own as the program's are: open, the window painting
/// meanwhile, until the test answers it ([`Dialogs::answer`]).
#[derive(Clone, Default)]
struct Dialogs(Rc<RefCell<Option<Sender<Pick>>>>);

impl Platform for Dialogs {
    fn pick(&mut self, _: Prompt, _: Option<String>) -> Pick {
        unreachable!("the window starts its file dialogs with start_pick")
    }

    fn start_pick(&mut self, _: Prompt, _: Option<String>, _: &egui::Context) -> PickReply {
        let (answer, reply) = std::sync::mpsc::channel();
        *self.0.borrow_mut() = Some(answer);
        PickReply::Later(reply)
    }

    /// The system opens a written file in its program.
    fn open_file(&mut self, _: &Path) -> Result<(), OpenFailure> {
        Ok(())
    }
}

impl Dialogs {
    /// Answers the open file dialog with `pick`; the window's next frame takes the answer.
    fn answer(&self, h: &mut Harness<'_, App>, pick: Pick) {
        let open = self.0.borrow_mut().take().expect("an open file dialog");
        open.send(pick).expect("the window waits for the answer");
        h.run_ok();
    }
}

/// A session in a window on the sample's copy `window/s.ew`, recorded into `window/session.ewui` from before its first
/// input: the project opened through the file dialog, then `session` with the window's file dialogs. The window's state
/// at the end.
fn record(tmp: &Tmp, session: impl FnOnce(&mut Harness<'_, App>, &Dialogs)) -> String {
    let project = tmp.sample("window/s.ew");
    tmp.sample("replay/s.ew");
    let config = tmp.config().with_libraries(Some(libraries(tmp, "window")));
    let mut shell = ShellModel::new(Mode::Gui, config);
    // The canvas the visual runner draws with, which the state names (its settings are its own, not the record's).
    support::done(
        &mut shell,
        "settings.set",
        json!({"key": "canvas_backend", "value": "cpu"}),
    );
    let dialogs = Dialogs::default();
    let app = App::new(shell, Box::new(dialogs.clone()), None, support::CLOCK);
    let mut h = Harness::builder()
        .with_size(support::MAIN)
        .with_context_setup(ew_ui::app::setup)
        .build_ui_state(|ui, app: &mut App| app.ui(ui), app);
    h.run_ok();
    let made = SessionRecord::create(&tmp.path("window/session.ewui"), "0.0.0-test").expect("the record");
    h.state_mut().record_session(made);
    send(&mut h, "file.open", json!({}));
    dialogs.answer(&mut h, Pick::Path(project));
    finish_jobs(&mut h);
    session(&mut h, &dialogs);
    let shell = h.state_mut().shell_mut();
    assert!(!shell.is_dirty(), "the window saved its work");
    let state = state_json(shell);
    shell.shutdown();
    state
}

/// `text`, a record, replayed by the visual runner in `folder` (which holds the sample's copy `s.ew`) as doc 16 §3.11
/// says, as `session.ewui` there, its command log written to `replay.ewcmd`: the exit code, the transcript and the
/// state.
fn replay(tmp: &Tmp, folder: &str, text: &str) -> (i32, String, String) {
    let replay = tmp.path(folder);
    let script = replay.join("session.ewui");
    std::fs::write(&script, text).unwrap();
    let config = ShellConfig::in_dir(&tmp.path("replay-config"), "0.0.0-test")
        .with_libraries(Some(libraries(tmp, "replay")));
    let mut driver = Driver::in_folder(config, None, replay.clone()).expect("the visual driver");
    let args = HeadlessArgs {
        script: ScriptSource::File(script),
        record: Some(replay.join("replay.ewcmd")),
        config_dir: None,
        keep_going: true,
        visual: true,
        frames: None,
        no_frames: true,
        geometry: Geometry::DEFAULT,
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = visual::run_driver(&mut driver, &args, &mut std::io::empty(), &mut out, &mut err);
    let state = state_json(driver.shell_mut());
    driver.shell_mut().shutdown();
    let out = String::from_utf8_lossy(&out).into_owned();
    (code, format!("{out}{}", String::from_utf8_lossy(&err)), state)
}

/// The representations on the open page, by ID.
fn reps(h: &Harness<'_, App>) -> Vec<String> {
    let page = h.state().shell().canvas().expect("a page").page();
    page.tables.reps.iter().map(|r| r.id.to_string()).collect()
}

/// A station drawn over two pages, and on a new page a push-button and a terminal placed by a click, each selected by
/// its new ID as the window selects, its function text edited; the push-button deleted and the deletion undone; a part
/// of his own with its number typed, kept in the project and in My parts, which the session makes, and a symbol of his
/// own drawn and saved into My parts; saved.
fn placed_selected_edited_and_deleted(h: &mut Harness<'_, App>, _: &Dialogs) {
    for (action, params) in [
        ("page.goto", json!({"folio": "104"})),
        ("plc.new_station", json!({})),
        ("plc.rack_set", json!({"head": "EW-GEN-CPU-1"})),
        ("plc.rack_create", json!({})),
        ("plc.rack_add", json!({"part": "EW-GEN-DI-1"})),
        ("plc.rack_add", json!({"part": "EW-GEN-DO-1"})),
        ("plc.rack_next", json!({"step": "draw"})),
        (
            "page.new",
            json!({"folio": "150", "type": "multi_line", "title": "Spare 1"}),
        ),
        ("page.goto", json!({"folio": "150"})),
    ] {
        send(h, action, params);
    }
    let pick = [
        json!({"part": "EW-GEN-PB-1", "template": 0}),
        json!({"symbol": "ew.iec.terminal@qet10", "strip": "-X1031", "designation": "30"}),
    ];
    for (pick, y_mm) in pick.into_iter().zip([40.0, 120.0]) {
        let at = json!({"x_mm": 40.0, "y_mm": y_mm});
        send(h, "place.pick", pick);
        send(h, "canvas.press", at.clone());
        send(h, "canvas.release", at);
        send(h, "ui.dismiss", json!({}));
        send(h, "ui.dismiss", json!({}));
    }
    let placed = reps(h);
    assert_eq!(placed.len(), 2, "a push-button and a terminal on the new page");
    for rep in &placed {
        send(h, "select.set", json!({ "ids": [rep] }));
        send(
            h,
            "props.set",
            json!({"row": "device/function_text", "value": "Spare"}),
        );
    }
    send(h, "select.set", json!({ "ids": [placed[0]] }));
    send(h, "edit.delete_selection", json!({}));
    assert_eq!(reps(h).len(), 1, "the push-button deleted");
    send(h, "edit.undo", json!({}));
    assert_eq!(reps(h), placed, "the deletion undone");
    send(h, "parts.open", json!({}));
    send(h, "parts.new", json!({"start": "device"}));
    for (field, value) in [("manufacturer", "Example"), ("part_number", "MY-1")] {
        send(h, "parts.field", json!({"field": field, "value": value}));
    }
    send(h, "parts.save", json!({}));
    send(h, "parts.new_symbol", json!({ "discard": true }));
    send(
        h,
        "parts.field",
        json!({"field": "symbol.name", "value": "Lamp of my own"}),
    );
    send(
        h,
        "symbol.draw",
        json!({"tool": "line", "x": 0, "y": 0, "x2": 0, "y2": 4}),
    );
    send(h, "symbol.cp", json!({"x": 0, "y": 0, "designation": "1"}));
    send(h, "parts.save", json!({}));
    let stored = h.state().shell().symbol_editor().is_some_and(|e| e.stored());
    assert!(stored, "the symbol saved into My parts");
    send(h, "parts.back", json!({}));
    send(h, "parts.back", json!({}));
    send(h, "file.save", json!({}));
}

#[test]
fn a_session_in_the_window_replays_to_the_same_project_with_the_same_ids() {
    let tmp = Tmp::new();
    let state = record(&tmp, placed_selected_edited_and_deleted);
    let text = std::fs::read_to_string(tmp.path("window/session.ewui")).unwrap();
    // The dialog's answer is the file's name: the record names no folder of the machine it was made on.
    assert!(
        text.lines()
            .any(|l| l == r#"{"input":"pick","for":"file.open","path":"s.ew"}"#),
        "{text}"
    );
    assert!(
        !text.contains(&*tmp.0.to_string_lossy()),
        "no folder in the record: {text}"
    );
    assert!(
        !text.contains("# refused") && !text.contains("# failed"),
        "every input of the window was done: {text}"
    );
    let (code, transcript, replayed) = replay(&tmp, "replay", &text);
    assert_eq!(
        code, 0,
        "every line of the record ran: {transcript}\nthe record:\n{text}"
    );
    assert!(
        !transcript.contains(r#"{"ids":"#),
        "every line minted the IDs its ids lines hold: {transcript}"
    );
    assert_eq!(replayed, state, "the same state");
    assert_eq!(
        std::fs::read_to_string(tmp.path("replay/replay.ewcmd")).unwrap(),
        std::fs::read_to_string(tmp.path("window/session.ewcmd")).unwrap(),
        "the same command log"
    );
    // The project folder, its libraries and manifest with it, and My parts, which the session made.
    for (made, replayed) in [
        ("window/s.ew", "replay/s.ew"),
        ("window-libraries/data", "replay-libraries/data"),
    ] {
        let (made, replayed) = (files(&tmp.path(made)), files(&tmp.path(replayed)));
        assert_eq!(
            made.keys().collect::<Vec<_>>(),
            replayed.keys().collect::<Vec<_>>(),
            "the same files"
        );
        for (name, bytes) in &made {
            assert!(
                *bytes == replayed[name],
                "{} differs after the replay",
                name.display()
            );
        }
    }
}

/// The process's working directory at a folder until the guard drops: a relative export target is the working
/// directory's, as a replay's is the folder it runs in. Nextest runs each test in a process of its own.
struct Cwd(PathBuf);

impl Cwd {
    fn at(dir: &Path) -> Cwd {
        let back = std::env::current_dir().unwrap();
        std::fs::create_dir_all(dir).unwrap();
        std::env::set_current_dir(dir).unwrap();
        Cwd(back)
    }
}

impl Drop for Cwd {
    fn drop(&mut self) {
        let _ = std::env::set_current_dir(&self.0);
    }
}

/// `state` without the page's view (the canvas's zoom and visible area, the status bar's zoom): a line that runs frames
/// in the replay (a wait, a pick) lays the canvas out in the replay's own window, which a harness's is not (doc 16
/// §3.11).
fn without_view(state: &str) -> Value {
    let mut state: Value = serde_json::from_str(state).unwrap();
    if let Some(canvas) = state["canvas"].as_object_mut() {
        canvas.remove("zoom");
        canvas.remove("view_nm");
    }
    if let Some(status) = state["status"].as_array_mut() {
        status.retain(|field| !field.as_str().is_some_and(|f| f.ends_with(" %")));
    }
    state
}

/// `state` [`without_view`], the folder `dir` its newest toast names written `<dir>`: the window's exports and the
/// replay's go to folders of their own, which their toasts say.
fn exported_in(state: &str, dir: &Path) -> Value {
    let mut state = without_view(state);
    if let Some(Value::String(text)) = state.pointer_mut("/toast/text") {
        *text = text.replace(&*dir.to_string_lossy(), "<dir>");
    }
    state
}

/// Whether `line` is a wait line.
fn is_wait(line: &str) -> bool {
    line.starts_with(r#"{"input":"wait""#)
}

/// A job the window saw end between two inputs gets a wait line before the second: the replay waits for the job there
/// and takes its end as the window did, so a second export after the first is done there too. Without the wait lines
/// the replay's first export still runs at the second, which is refused. The replay runs in the window's folder (its
/// project unchanged, its PDFs taken away), whose name the exports' toasts say.
#[test]
fn a_job_the_window_saw_end_is_waited_for_at_its_wait_line() {
    let tmp = Tmp::new();
    let _window = Cwd::at(&tmp.path("window"));
    let state = record(&tmp, |h, _| {
        send(h, "page.goto", json!({"folio": "101"}));
        for path in ["one.pdf", "two.pdf"] {
            send(h, "file.export_pdf", json!({"path": path, "range": "current"}));
        }
        send(h, "select.set", json!({"refs": ["tag:-101F1"]}));
    });
    let text = std::fs::read_to_string(tmp.path("window/session.ewui")).unwrap();
    let second = r#"{"action":"file.export_pdf","params":{"path":"two.pdf","range":"current"}}"#;
    let lines: Vec<&str> = text.lines().collect();
    let at = lines
        .iter()
        .position(|l| *l == second)
        .expect("the second export's line");
    // The line before names the one job whose end the window took: the first export's.
    let wait: Value = serde_json::from_str(lines[at - 1]).expect("a line of JSON");
    assert_eq!(wait["input"], "wait", "{text}");
    assert_eq!(wait["jobs"].as_array().map(Vec::len), Some(1), "{text}");
    let exported = || {
        for pdf in ["one.pdf", "two.pdf"] {
            std::fs::remove_file(tmp.path("window").join(pdf)).expect("the PDF");
        }
    };
    exported();
    let (code, transcript, replayed) = replay(&tmp, "window", &text);
    assert_eq!(code, 0, "{transcript}");
    assert_eq!(without_view(&replayed), without_view(&state), "the same state");
    exported();
    let without: String = text
        .lines()
        .filter(|l| !is_wait(l))
        .map(|l| format!("{l}\n"))
        .collect();
    let (code, transcript, _) = replay(&tmp, "window", &without);
    assert_eq!(code, 1, "{transcript}");
    assert!(
        transcript.contains(r#""reason":"reason-export-running""#),
        "the second export refused while the first runs: {transcript}"
    );
}

/// A toast the window let expire after its 8 seconds is closed by the line a person's Close writes: the replay, whose
/// clock closes no toast, ends with the toasts as the window did. Without those lines it keeps one.
#[test]
fn a_toast_the_window_let_expire_is_closed_at_its_line_in_the_replay() {
    let tmp = Tmp::new();
    let state = record(&tmp, |h, _| {
        send(h, "page.goto", json!({"folio": "101"}));
        // An edit of two devices, which a toast reports.
        send(h, "select.set", json!({"refs": ["tag:-101F1", "tag:-102F1"]}));
        send(
            h,
            "props.set",
            json!({"row": "device/function_text", "value": "Spare"}),
        );
        send(h, "file.save", json!({}));
        assert!(
            !h.state().shell().notifications().visible().is_empty(),
            "the edit's toast"
        );
        // The window's frames without an input, until their clock took every toast away.
        for _ in 0..200 {
            if h.state().shell().notifications().visible().is_empty() {
                break;
            }
            h.step();
        }
        assert!(
            h.state().shell().notifications().visible().is_empty(),
            "the toasts expired"
        );
    });
    assert!(state.contains(r#""toast":null"#), "{state}");
    let text = std::fs::read_to_string(tmp.path("window/session.ewui")).unwrap();
    // No person closed a toast here: every dismissal line is the clock's.
    let dismiss = r#"{"event":"toast_dismiss","toast":"#;
    assert!(text.contains(dismiss), "the expiry's line: {text}");
    let (code, transcript, replayed) = replay(&tmp, "replay", &text);
    assert_eq!(code, 0, "{transcript}");
    assert_eq!(replayed, state, "the same state");
    std::fs::remove_dir_all(tmp.path("replay/s.ew")).unwrap();
    tmp.sample("replay/s.ew");
    let without: String = text
        .lines()
        .filter(|l| !l.starts_with(dismiss))
        .map(|l| format!("{l}\n"))
        .collect();
    let (code, transcript, replayed) = replay(&tmp, "replay", &without);
    assert_eq!(code, 0, "{transcript}");
    assert!(!replayed.contains(r#""toast":null"#), "a toast stays: {replayed}");
}

/// An export through its file dialog, cancelled in the window while it ran: the replay cancels it at the same line, so
/// Cancel is done, no file is written and the cancelled toast is the window's. Without the replay's own clock taking
/// the job's end in the dialog's frames, the export was written there and Cancel was refused.
#[test]
fn an_export_cancelled_in_the_window_is_cancelled_in_the_replay_and_writes_no_file() {
    let tmp = Tmp::new();
    // The window's export waits before it writes its file until Cancel has been clicked.
    let gate = Gate::new();
    gate.hold("rename");
    let state = record(&tmp, |h, dialogs| {
        h.state_mut()
            .shell_mut()
            .set_job_gate_for_tests(Some(gate.clone()));
        send(h, "page.goto", json!({"folio": "101"}));
        send(h, "file.export_pdf", json!({"range": "current"}));
        dialogs.answer(h, Pick::Path(tmp.path("window/cancelled.pdf")));
        gate.wait_reached("rename");
        h.state_mut().dispatch_from_window("jobs.cancel", &json!({}));
        gate.release();
        finish_jobs(h);
        send(h, "select.set", json!({"refs": ["tag:-101F1"]}));
    });
    assert!(!tmp.path("window/cancelled.pdf").exists());
    assert!(
        state.contains("Export cancelled. No file was written."),
        "{state}"
    );
    let text = std::fs::read_to_string(tmp.path("window/session.ewui")).unwrap();
    assert!(
        text.contains(
            "{\"action\":\"jobs.cancel\",\"params\":{}}\n# done\n{\"input\":\"wait\",\"ms\":100,\"jobs\":["
        ),
        "{text}"
    );
    let (code, transcript, replayed) = replay(&tmp, "replay", &text);
    assert_eq!(code, 0, "{transcript}");
    assert!(!transcript.contains("reason-no-running-job"), "{transcript}");
    assert_eq!(without_view(&replayed), without_view(&state), "the same state");
    assert!(!tmp.path("replay/cancelled.pdf").exists(), "no file written");
}

/// Starts the export `action` with `params` in the window, held before it writes its file by a gate of its own, and
/// returns its job's number: each export ends when its own gate lets it go, in the order a test chooses.
fn held_export(h: &mut Harness<'_, App>, gate: &Gate, action: &'static str, params: Value) -> u64 {
    gate.hold("rename");
    h.state_mut()
        .shell_mut()
        .set_job_gate_for_tests(Some(gate.clone()));
    h.state_mut().dispatch_from_window(action, &params);
    h.state_mut().shell_mut().set_job_gate_for_tests(None);
    gate.wait_reached("rename");
    let newest = h.state().shell().jobs().entries().last().map(|e| e.number);
    newest.expect("the export's job")
}

/// The jobs each wait line of `text` names, in order.
fn waited_for(text: &str) -> Vec<Vec<String>> {
    text.lines()
        .filter(|l| is_wait(l))
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .map(|l| {
            l["jobs"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .collect()
}

/// Two exports run; the window takes the package's end while the PDF still runs, then the PDF is cancelled. Each wait
/// line names the one job whose end the window took, so the replay lets the package go at the first and the cancelled
/// PDF at the second: Cancel is done there too, no PDF is written, and the replay ends as the window did. A wait line
/// that let every held job go wrote the PDF at the first and refused Cancel.
#[test]
fn a_wait_line_lets_go_only_the_jobs_it_names() {
    let tmp = Tmp::new();
    let (pdf, package) = (Gate::new(), Gate::new());
    let state = record(&tmp, |h, _| {
        send(h, "page.goto", json!({"folio": "101"}));
        let target = |name: &str| tmp.path("window").join(name);
        held_export(
            h,
            &pdf,
            "file.export_pdf",
            json!({"path": target("one.pdf"), "range": "current"}),
        );
        held_export(
            h,
            &package,
            "package.export",
            json!({"path": target("one.zip"), "wait": false}),
        );
        package.release();
        h.state_mut().shell_mut().take_job_ends(&["package"]);
        h.state_mut().dispatch_from_window("jobs.cancel", &json!({}));
        h.run_ok();
        pdf.release();
        finish_jobs(h);
        send(h, "select.set", json!({"refs": ["tag:-101F1"]}));
    });
    assert!(!tmp.path("window/one.pdf").exists() && tmp.path("window/one.zip").exists());
    assert!(
        state.contains("Export cancelled. No file was written."),
        "{state}"
    );
    let text = std::fs::read_to_string(tmp.path("window/session.ewui")).unwrap();
    assert_eq!(waited_for(&text), [["package"], ["pdf"]], "{text}");
    let (code, transcript, replayed) = replay(&tmp, "replay", &text);
    assert_eq!(code, 0, "{transcript}");
    assert!(
        !transcript.contains("reason-no-running-job") && !transcript.contains(r#"{"lacks":"#),
        "{transcript}"
    );
    assert!(!tmp.path("replay/one.pdf").exists(), "no PDF written");
    assert!(tmp.path("replay/one.zip").exists(), "the package written");
    assert_eq!(
        exported_in(&replayed, &tmp.path("replay")),
        exported_in(&state, &tmp.path("window")),
        "the same state"
    );
}

/// Three exports end in another order than they started (the package started last ends first, then the DXF set
/// started first, then the PDF): each wait line names the job whose end the window took, and the replay takes them in
/// that order, the newest toast after each wait line naming that job's file. A wait line that let every held job go
/// took all three ends at the first.
#[test]
fn jobs_that_end_in_another_order_than_they_started_end_in_that_order_in_the_replay() {
    let tmp = Tmp::new();
    let gates = [Gate::new(), Gate::new(), Gate::new()];
    let kinds = ["dxf", "pdf", "package"];
    let state = record(&tmp, |h, _| {
        send(h, "page.goto", json!({"folio": "101"}));
        let target = |name: &str| tmp.path("window").join(name);
        for (gate, (action, params)) in gates.iter().zip([
            ("file.export_dxf", json!({"dir": target("ends-second")})),
            (
                "file.export_pdf",
                json!({"path": target("ends-third.pdf"), "range": "current"}),
            ),
            (
                "package.export",
                json!({"path": target("ends-first.zip"), "wait": false}),
            ),
        ]) {
            held_export(h, gate, action, params);
        }
        // Each end, then an input of the person's, before which the record writes its wait line.
        for (at, refs) in [
            (2, json!(["tag:-101F1"])),
            (0, json!([])),
            (1, json!(["tag:-102F1"])),
        ] {
            gates[at].release();
            h.state_mut().shell_mut().take_job_ends(&[kinds[at]]);
            h.state_mut()
                .dispatch_from_window("select.set", &json!({ "refs": refs }));
            h.run_ok();
        }
    });
    let text = std::fs::read_to_string(tmp.path("window/session.ewui")).unwrap();
    assert_eq!(waited_for(&text), [[kinds[2]], [kinds[0]], [kinds[1]]], "{text}");
    let (code, transcript, replayed) = replay(&tmp, "replay", &text);
    assert_eq!(code, 0, "{transcript}");
    assert!(!transcript.contains(r#"{"lacks":"#), "{transcript}");
    let toasts: Vec<String> = transcript
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .filter(|step| step["input"]["jobs"].is_array())
        .map(|step| step["state"]["toast"].to_string())
        .collect();
    assert_eq!(toasts.len(), 3, "{transcript}");
    for (toast, name) in toasts
        .iter()
        .zip(["ends-first.zip", "ends-second", "ends-third.pdf"])
    {
        assert!(toast.contains(name), "{name} in {toast}: {transcript}");
    }
    assert_eq!(
        exported_in(&replayed, &tmp.path("replay")),
        exported_in(&state, &tmp.path("window")),
        "the same state"
    );
}

/// The window's frames, without an input, until one of them took the end of the running export of `kind`.
fn frames_until_the_end_of(h: &mut Harness<'_, App>, kind: &str) {
    for _ in 0..500 {
        h.step();
        let runs = h
            .state()
            .shell()
            .jobs()
            .entries()
            .any(|e| e.is_running() && e.kind.word() == kind);
        if !runs {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("the {kind} export ran on");
}

/// Two exports end in frames of the window before the person's next input: the package, started second, in one frame,
/// the PDF in a later one. The wait line names them in the order the frames took them, and the replay takes them so,
/// the PDF's toast on top as in the window. Named in the order they started, as the next input finds the ends a frame
/// took when no frame said them, the package's toast was the replay's last.
#[test]
fn ends_the_frames_took_one_after_another_are_named_in_that_order() {
    let tmp = Tmp::new();
    let (pdf, package) = (Gate::new(), Gate::new());
    let state = record(&tmp, |h, _| {
        send(h, "page.goto", json!({"folio": "101"}));
        let target = |name: &str| tmp.path("window").join(name);
        held_export(
            h,
            &pdf,
            "file.export_pdf",
            json!({"path": target("ends-last.pdf"), "range": "current"}),
        );
        held_export(
            h,
            &package,
            "package.export",
            json!({"path": target("ends-first.zip"), "wait": false}),
        );
        for (gate, kind) in [(&package, "package"), (&pdf, "pdf")] {
            gate.release();
            frames_until_the_end_of(h, kind);
        }
        send(h, "select.set", json!({"refs": ["tag:-101F1"]}));
    });
    assert!(state.contains("Exported ends-last.pdf"), "{state}");
    let text = std::fs::read_to_string(tmp.path("window/session.ewui")).unwrap();
    assert_eq!(waited_for(&text).concat(), ["package", "pdf"], "{text}");
    let (code, transcript, replayed) = replay(&tmp, "replay", &text);
    assert_eq!(code, 0, "{transcript}");
    assert_eq!(
        exported_in(&replayed, &tmp.path("replay")),
        exported_in(&state, &tmp.path("window")),
        "the same state"
    );
}

/// A file dialog that stands open longer than a toast's life: the edit's toast expires meanwhile, and its line stands
/// before the dialog's answer. The replay closes toasts at their lines only: run on for longer than a toast's life
/// after the export's toast showed (two waits of 4.5 seconds put in), it still ends with the window's toasts.
#[test]
fn a_toast_stays_in_the_replay_until_its_line_however_long_the_replay_runs() {
    let tmp = Tmp::new();
    let state = record(&tmp, |h, dialogs| {
        send(h, "page.goto", json!({"folio": "101"}));
        send(h, "select.set", json!({"refs": ["tag:-101F1", "tag:-102F1"]}));
        send(
            h,
            "props.set",
            json!({"row": "device/function_text", "value": "Spare"}),
        );
        send(h, "file.export_pdf", json!({"range": "current"}));
        // The window paints on while the dialog stands open, until the edit's toast has gone.
        for _ in 0..200 {
            if h.state().shell().notifications().visible().is_empty() {
                break;
            }
            h.step();
        }
        assert!(
            h.state().shell().notifications().visible().is_empty(),
            "the edit's toast expired while the dialog stood open"
        );
        dialogs.answer(h, Pick::Path(tmp.path("window/spare.pdf")));
        finish_jobs(h);
        send(h, "file.save", json!({}));
    });
    let text = std::fs::read_to_string(tmp.path("window/session.ewui")).unwrap();
    let expired = text
        .find(r#"{"event":"toast_dismiss","toast":"#)
        .expect("the expiry's line");
    let picked = text
        .find(r#"{"input":"pick","for":"file.export_pdf","path":"spare.pdf"}"#)
        .expect("the answer's line");
    assert!(expired < picked, "{text}");
    let save = r#"{"action":"file.save","params":{}}"#;
    let wait = r#"{"input":"wait","ms":4500}"#;
    let longer = text.replace(save, &format!("{wait}\n{wait}\n{save}"));
    let (code, transcript, replayed) = replay(&tmp, "replay", &longer);
    assert_eq!(code, 0, "{transcript}");
    assert!(state.contains("Exported spare.pdf"), "{state}");
    assert_eq!(
        exported_in(&replayed, &tmp.path("replay")),
        exported_in(&state, &tmp.path("window")),
        "the same toasts"
    );
}

/// An export that ends while New page…'s form is open, between two choices of its Type: the record's wait line stands
/// between their lines, and the replay takes the end there, not in the file dialog's frames before the form opened, and
/// ends as the window did.
#[test]
fn a_job_that_ends_while_a_form_is_open_ends_at_its_wait_line_in_the_replay() {
    let tmp = Tmp::new();
    let gate = Gate::new();
    gate.hold("rename");
    let choose = |h: &mut Harness<'_, App>, choice: &str| {
        support::combos(h)
            .into_iter()
            .next()
            .expect("the Type list")
            .click();
        h.run_ok();
        h.get_by_role_and_label(egui::Role::Button, choice).click();
        h.run_ok();
    };
    let state = record(&tmp, |h, dialogs| {
        h.state_mut()
            .shell_mut()
            .set_job_gate_for_tests(Some(gate.clone()));
        send(h, "page.goto", json!({"folio": "101"}));
        send(h, "file.export_pdf", json!({"range": "current"}));
        dialogs.answer(h, Pick::Path(tmp.path("window/form.pdf")));
        gate.wait_reached("rename");
        h.state_mut().dispatch_from_window("page.new", &json!({}));
        h.run_ok();
        choose(h, "Single-line");
        gate.release();
        finish_jobs(h);
        assert!(h.state().shell().dialog().is_some(), "the form stays open");
        choose(h, "Multi-line");
        // Ctrl+Enter submits the form from any focus.
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Enter);
        finish_jobs(h);
        assert!(h.state().shell().dialog().is_none(), "the form was taken");
        send(h, "file.save", json!({}));
    });
    let text = std::fs::read_to_string(tmp.path("window/session.ewui")).unwrap();
    let single = r#"{"event":"form_field","form":"page.new","field":"type","text":"single_line"}"#;
    assert!(
        text.contains(&format!("{single}\n{{\"input\":\"wait\",\"ms\":100,\"jobs\":[")),
        "the wait line after the first choice: {text}"
    );
    let single: Value = serde_json::from_str(single).unwrap();
    let (code, transcript, replayed) = replay(&tmp, "replay", &text);
    assert_eq!(code, 0, "{transcript}");
    // The steps of the first choice and of the wait line after it, with the newest toast after each.
    let steps: Vec<Value> = transcript
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect();
    let chosen = steps
        .iter()
        .position(|l| l.get("event") == Some(&single))
        .unwrap_or_else(|| panic!("{transcript}"));
    let toast = |at: usize| steps[at]["state"]["toast"].to_string();
    assert!(
        !toast(chosen).contains("form.pdf"),
        "the export had not ended at the first choice: {transcript}"
    );
    assert!(
        toast(chosen + 1).contains("Exported form.pdf"),
        "the export ended at the wait line: {transcript}"
    );
    assert_eq!(
        exported_in(&replayed, &tmp.path("replay")),
        exported_in(&state, &tmp.path("window")),
        "the same state"
    );
}

/// A banner's close names its banner by what it is, not by how many banners the session showed. A QElectroTech import
/// shows "Importing…" in the window while it reads, which a replay, whose import ends at its line, never shows; its
/// card closed, Go to with a folio no page has fails in a banner, and Dismiss closes it. The replay closes that banner
/// at that line and ends as the window did. Named by its count among the banners shown, it was the window's second
/// and the replay's first, and stayed.
#[test]
fn a_banner_is_closed_at_its_line_whatever_banners_each_side_showed_before() {
    use ew_viewmodel::shell::Dialog;
    let tmp = Tmp::new();
    for side in ["window", "replay"] {
        std::fs::create_dir_all(tmp.path(side)).unwrap();
        std::fs::copy(
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../docs/book/src/tutorials/files/lamp-circuit.qet"
            ),
            tmp.path(side).join("lamp-circuit.qet"),
        )
        .unwrap();
    }
    let state = record(&tmp, |h, dialogs| {
        send(h, "page.goto", json!({"folio": "101"}));
        h.state_mut().dispatch_from_window("file.import", &json!({}));
        h.run_ok();
        dialogs.answer(h, Pick::Path(tmp.path("window/lamp-circuit.qet")));
        // The folder's answer and one frame, which takes it and starts the import.
        let folder = dialogs.0.borrow_mut().take().expect("the folder dialog");
        folder.send(Pick::Path(tmp.path("window/lamp.ew"))).unwrap();
        h.step();
        assert!(
            h.state().shell().banner().is_some(),
            "the window says that it imports"
        );
        assert!(h.state_mut().shell_mut().wait_jobs().is_empty());
        h.run_ok();
        let card = matches!(
            h.state().shell().dialog(),
            Some(Dialog::Start(StartDialog::ImportQet { .. }))
        );
        assert!(card, "the import card: {:?}", h.state().shell().dialog());
        send(h, "ui.dismiss", json!({}));
        h.state_mut()
            .dispatch_from_window("page.goto", &json!({"folio": "no such folio"}));
        h.run_ok();
        assert!(h.state().shell().banner().is_some(), "the failure's banner");
        h.get_by_label("Dismiss").click();
        h.run_ok();
        assert!(h.state().shell().banner().is_none(), "Dismiss closed it");
        send(h, "select.set", json!({"refs": ["tag:-101F1"]}));
    });
    let text = std::fs::read_to_string(tmp.path("window/session.ewui")).unwrap();
    // An action's failure keeps no key: its banner is named by its kind.
    assert!(
        text.lines()
            .any(|l| l == r#"{"event":"banner_dismiss","banner":"failed"}"#),
        "{text}"
    );
    let (code, transcript, replayed) = replay(&tmp, "replay", &text);
    // 1: the line that failed in the window fails in the replay.
    assert_eq!(code, 1, "{transcript}");
    assert!(!transcript.contains(r#"{"lacks":"#), "{transcript}");
    assert_eq!(without_view(&replayed), without_view(&state), "the same state");
    // A close that names another banner than the replay shows (the window's "Importing…", closed while the import
    // ran) closes nothing and says so once.
    let other = text.replace(r#""banner":"failed""#, r#""banner":"banner-importing""#);
    let (_, transcript, replayed) = replay(&tmp, "replay", &other);
    let lacks = r#"{"lacks":{"banner":"banner-importing"},"#;
    assert_eq!(transcript.matches(lacks).count(), 1, "{transcript}");
    let replayed: Value = serde_json::from_str(&replayed).unwrap();
    assert!(
        replayed["banner"].is_string(),
        "the banner stays: {}",
        replayed["banner"]
    );
}

/// Print… and its Print on the current page: a harness has no printer, so the platform's print ends at once, in a
/// frame of the window, where it takes a job's number and shows its toast. A replay hands its print over in the frames
/// of a later line.
fn printed(h: &mut Harness<'_, App>) {
    send(h, "file.print", json!({"range": "current"}));
    send(h, "print.send", json!({}));
}

/// A job is named by its kind, not by its number in the session. The platform's print takes a number in a frame of the
/// window; the export after it is the window's second job and the replay's first, whose print has not run yet. The Jobs
/// pane's Cancel, which sends the job's number, and the wait line both name the export `pdf`: the replay cancels it
/// and takes its end, and writes no file. Named by its number, Cancel found no such job there, the wait line took no
/// end and the replay wrote the PDF. A line that names a job the replay does not have says so once and does nothing.
#[test]
fn a_job_is_named_by_its_kind_whatever_number_each_side_gave_it() {
    let tmp = Tmp::new();
    let gate = Gate::new();
    record(&tmp, |h, _| {
        send(h, "page.goto", json!({"folio": "101"}));
        printed(h);
        let number = held_export(
            h,
            &gate,
            "file.export_pdf",
            json!({"path": tmp.path("window/numbered.pdf"), "range": "current"}),
        );
        assert!(number > 1, "the print took a job's number");
        h.state_mut()
            .dispatch_from_window("jobs.cancel", &json!({ "job": number }));
        gate.release();
        finish_jobs(h);
        send(h, "select.set", json!({"refs": ["tag:-101F1"]}));
    });
    assert!(!tmp.path("window/numbered.pdf").exists());
    let text = std::fs::read_to_string(tmp.path("window/session.ewui")).unwrap();
    assert!(
        text.lines()
            .any(|l| l == r#"{"action":"jobs.cancel","params":{"job":"pdf"}}"#),
        "{text}"
    );
    assert_eq!(waited_for(&text).last(), Some(&vec!["pdf".to_owned()]), "{text}");
    let (code, transcript, _) = replay(&tmp, "replay", &text);
    assert_eq!(code, 0, "{transcript}");
    assert!(!transcript.contains(r#"{"lacks":"#), "{transcript}");
    assert!(!tmp.path("replay/numbered.pdf").exists(), "no PDF written");
    // Without the export, the replay has no job of that kind: it did not reproduce the session, though no line of it
    // was refused.
    let without: String = text
        .lines()
        .filter(|l| !l.starts_with(r#"{"action":"file.export_pdf""#))
        .map(|l| format!("{l}\n"))
        .collect();
    let (code, transcript, _) = replay(&tmp, "replay", &without);
    for lacks in [r#"{"lacks":{"job":"pdf"},"#, r#"{"lacks":{"jobs":["pdf"]},"#] {
        assert_eq!(transcript.matches(lacks).count(), 1, "{lacks} once: {transcript}");
    }
    assert!(!transcript.contains(r#""outcome":"refused""#), "{transcript}");
    assert_eq!(code, 1, "{transcript}");
}

/// A toast's close names its toast by its key, not by its serial. The print's toast is the window's first and the
/// export's its second; the replay, whose print runs in the frames of the export's wait line, shows them the other way
/// round. The print's toast expires in the window: its line closes the print's toast in the replay, which ends with
/// the export's toast as the window did. Named by its serial, the line closed the export's toast there.
#[test]
fn a_toast_is_closed_by_its_key_whatever_serial_each_side_gave_it() {
    let tmp = Tmp::new();
    let shows = |h: &Harness<'_, App>, key: &str| {
        let toasts = h.state().shell().notifications().visible();
        toasts.iter().any(|n| n.key == key)
    };
    let state = record(&tmp, |h, _| {
        send(h, "page.goto", json!({"folio": "101"}));
        printed(h);
        assert!(shows(h, "print"), "the print's toast");
        send(
            h,
            "file.export_pdf",
            json!({"path": tmp.path("window/kept.pdf"), "range": "current"}),
        );
        // The window's frames without an input, until their clock took the older toast, the print's, away.
        for _ in 0..1000 {
            if !shows(h, "print") {
                break;
            }
            h.step();
        }
        assert!(
            !shows(h, "print") && shows(h, "export"),
            "the print's toast expired, the export's shows"
        );
    });
    let text = std::fs::read_to_string(tmp.path("window/session.ewui")).unwrap();
    assert!(
        text.lines()
            .any(|l| l == r#"{"event":"toast_dismiss","toast":"print"}"#),
        "{text}"
    );
    let (code, transcript, replayed) = replay(&tmp, "replay", &text);
    assert_eq!(code, 0, "{transcript}");
    assert!(!transcript.contains(r#"{"lacks":"#), "{transcript}");
    assert!(state.contains("Exported kept.pdf"), "{state}");
    assert_eq!(
        exported_in(&replayed, &tmp.path("replay")),
        exported_in(&state, &tmp.path("window")),
        "the same toast"
    );
}

/// An export that fails before it would write its file (a folder stands where its hidden sibling goes) ends on its own
/// in a replay too, before the hold of a replay's exports. The window took its end in a frame, so the record's wait
/// line names it; the replay takes that end at that line, however long it ran before (a wait of 4.5 seconds put in),
/// and ends as the window did. A frame's poll that took the end first left the wait line a job that ran nowhere, which
/// the transcript said the replay lacked.
#[test]
fn an_export_that_fails_before_it_writes_ends_at_its_wait_line_in_the_replay() {
    let tmp = Tmp::new();
    for side in ["window", "replay"] {
        std::fs::create_dir_all(tmp.path(side).join(".early.pdf.ew-part")).unwrap();
    }
    let state = record(&tmp, |h, _| {
        send(h, "page.goto", json!({"folio": "101"}));
        send(
            h,
            "file.export_pdf",
            json!({"path": tmp.path("window/early.pdf"), "range": "current"}),
        );
        send(h, "select.set", json!({"refs": ["tag:-101F1"]}));
    });
    assert!(!tmp.path("window/early.pdf").exists(), "the export failed");
    let text = std::fs::read_to_string(tmp.path("window/session.ewui")).unwrap();
    let wait = r#"{"input":"wait","ms":100,"jobs":["pdf"]}"#;
    assert!(text.lines().any(|l| l == wait), "{text}");
    let longer = text.replace(wait, &format!("{{\"input\":\"wait\",\"ms\":4500}}\n{wait}"));
    let (code, transcript, replayed) = replay(&tmp, "replay", &longer);
    assert_eq!(code, 0, "{transcript}");
    assert!(!transcript.contains(r#"{"lacks":"#), "{transcript}");
    assert_eq!(without_view(&replayed), without_view(&state), "the same state");
}

/// A paste of a text that is no fragment of the program's (a word copied in another program): the shell refuses it, and
/// the record holds the paste with as many empty lines as the text had, never the text. The replay refuses it the same
/// way and ends as the window did, its clipboard counting the same lines. Written before its outcome, the line held the
/// clipboard's text whole.
#[test]
fn a_refused_paste_is_written_without_the_clipboards_text() {
    let copied = "a word copied in another program";
    let tmp = Tmp::new();
    let state = record(&tmp, |h, _| {
        send(h, "page.goto", json!({"folio": "101"}));
        h.state_mut().dispatch_from_window("edit.paste_clip", &json!({}));
        h.step();
        h.event(egui::Event::Paste(copied.to_owned()));
        h.run_ok();
    });
    let text = std::fs::read_to_string(tmp.path("window/session.ewui")).unwrap();
    assert!(!text.contains(copied), "{text}");
    let paste =
        "{\"action\":\"edit.paste_clip\",\"params\":{\"text\":\"\\n\"}}\n# refused reason-not-a-fragment\n";
    assert!(text.contains(paste), "{text}");
    let (code, transcript, replayed) = replay(&tmp, "replay", &text);
    // 1: the line the window saw refused is refused in the replay.
    assert_eq!(code, 1, "{transcript}");
    assert!(
        transcript.contains(r#""reason":"reason-not-a-fragment""#),
        "{transcript}"
    );
    assert_eq!(without_view(&replayed), without_view(&state), "the same state");
}

/// A record cut short while an export ran (the window closed before it took the export's end, so no wait line names
/// it): the replay ends holding the export, lets it go to its end as a run's end does, and says so in one line that
/// names its kind. Before, it wrote the export at its end without a word.
#[test]
fn a_record_cut_short_while_an_export_ran_says_so_at_the_replays_end() {
    let tmp = Tmp::new();
    record(&tmp, |h, _| {
        send(h, "page.goto", json!({"folio": "101"}));
        send(
            h,
            "file.export_pdf",
            json!({"path": tmp.path("window/cut.pdf"), "range": "current"}),
        );
        send(h, "select.set", json!({"refs": ["tag:-101F1"]}));
    });
    let text = std::fs::read_to_string(tmp.path("window/session.ewui")).unwrap();
    let cut: String = text
        .lines()
        .take_while(|l| !is_wait(l))
        .map(|l| format!("{l}\n"))
        .collect();
    assert!(cut.contains(r#"{"action":"file.export_pdf""#), "{cut}");
    let (_, transcript, _) = replay(&tmp, "replay", &cut);
    let held: Vec<&str> = transcript
        .lines()
        .filter(|l| l.starts_with(r#"{"held":"#))
        .collect();
    assert_eq!(held, [r#"{"held":{"jobs":["pdf"]}}"#], "{transcript}");
}

/// Open on a written file (the Jobs pane's Open): the window's system opens it. A record's replay answers the open as
/// done too, in the frames of the next line that runs them (a later export's wait line), so no step of the replay shows
/// a banner the window never showed, and it ends as the window did. Answered as a run without an opener, the replay
/// said from that wait line on that the system could not open the file.
#[test]
fn a_written_file_opened_in_the_window_is_opened_in_the_replay_without_a_banner() {
    let tmp = Tmp::new();
    let state = record(&tmp, |h, _| {
        send(h, "page.goto", json!({"folio": "101"}));
        send(
            h,
            "file.export_pdf",
            json!({"path": tmp.path("window/opened.pdf"), "range": "current"}),
        );
        let job = h.state().shell().jobs().entries().last().map(|e| e.number);
        send(h, "jobs.open_result", json!({ "job": job }));
        assert!(h.state().shell().banner().is_none(), "the window opened it");
        send(
            h,
            "package.export",
            json!({"path": tmp.path("window/later.zip"), "wait": false}),
        );
        send(h, "select.set", json!({"refs": ["tag:-101F1"]}));
    });
    let text = std::fs::read_to_string(tmp.path("window/session.ewui")).unwrap();
    let (code, transcript, replayed) = replay(&tmp, "replay", &text);
    assert_eq!(code, 0, "{transcript}");
    let banners: Vec<Value> = transcript
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .filter(|step| step["step"].is_number() && !step["state"]["banner"].is_null())
        .collect();
    assert!(banners.is_empty(), "{banners:?}");
    assert_eq!(
        exported_in(&replayed, &tmp.path("replay")),
        exported_in(&state, &tmp.path("window")),
        "the same state"
    );
}

/// A replay whose line mints one ID more than its ids line holds (an engine that now draws one more for the same
/// action) mints that one from the system, goes on to the record's end, and says once at which line its IDs ran out.
#[test]
fn a_line_that_mints_one_id_more_than_the_record_holds_is_named_and_the_replay_goes_on() {
    let tmp = Tmp::new();
    record(&tmp, |h, _| {
        send(h, "page.goto", json!({"folio": "101"}));
        send(
            h,
            "page.new",
            json!({"folio": "150", "type": "multi_line", "title": "Spare 1"}),
        );
        send(h, "file.save", json!({}));
    });
    let text = std::fs::read_to_string(tmp.path("window/session.ewui")).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    let made = lines
        .iter()
        .position(|l| l.starts_with(r#"{"action":"page.new""#))
        .expect("the new page's line");
    let ids = made + 1;
    let mut held: Value = serde_json::from_str(lines[ids]).expect("its ids line");
    let held_ids = held["ids"].as_array_mut().expect("the IDs it minted");
    assert!(!held_ids.is_empty(), "{text}");
    held_ids.pop();
    let fewer: Vec<String> = lines
        .iter()
        .enumerate()
        .map(|(n, l)| {
            if n == ids {
                held.to_string()
            } else {
                (*l).to_owned()
            }
        })
        .collect();
    // Exit 0: every line ran, the record's save too (a project left unsaved ends the run with 1).
    let (code, transcript, _) = replay(&tmp, "replay", &fewer.join("\n"));
    assert_eq!(code, 0, "the replay went on: {transcript}");
    let notes: Vec<&str> = transcript
        .lines()
        .filter(|l| l.starts_with(r#"{"ids":"#))
        .collect();
    assert_eq!(
        notes,
        [format!(r#"{{"ids":"ran out","line":{},"minted":1}}"#, made + 1)],
        "{transcript}"
    );
}

/// Types `text` key by key into the text field labelled `label`, each key in a frame of its own as a person types it,
/// over what the field held (Ctrl+A first).
fn type_into(h: &mut Harness<'_, App>, label: &str, text: &str) {
    use egui_kittest::kittest::NodeT as _;
    h.get_all_by_role(egui::Role::TextInput)
        .find(|n| n.accesskit_node().label().as_deref() == Some(label))
        .unwrap_or_else(|| panic!("no field {label}"))
        .focus();
    h.run_ok();
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    for key in text.chars() {
        h.event(egui::Event::Text(key.to_string()));
        h.run_ok();
    }
}

/// The names of the folders under `dir` that hold a project or a template (its `manifest.json`), in order.
fn made_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = files(dir)
        .into_keys()
        .filter(|f| f.file_name().is_some_and(|n| n == "manifest.json"))
        .filter_map(|f| Some(f.parent()?.file_name()?.to_string_lossy().into_owned()))
        .collect();
    names.sort();
    names
}

/// A folder under the person's own (as `C:\Users\somebody\Documents\cabinet`) typed key by key into each field that
/// holds a path: New project's Folder, the wizard's logo file and its Folder, Save as template's Folder. Each key sets
/// the field again in the window; the record writes each path once, by its last part, when the person moves on, and
/// never the folders above it, and the replay finds those parts in its own folder and makes what the window made.
#[test]
fn a_path_typed_key_by_key_is_written_once_by_its_last_part() {
    use ew_viewmodel::wizard::Step;
    let tmp = Tmp::new();
    let cabinet = tmp
        .path("window")
        .join("somebody")
        .join("Documents")
        .join("cabinet");
    let logo = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 10"><rect width="40" height="10"/></svg>"#;
    std::fs::create_dir_all(&cabinet).unwrap();
    std::fs::write(cabinet.join("logo.svg"), logo).unwrap();
    std::fs::create_dir_all(tmp.path("replay")).unwrap();
    std::fs::write(tmp.path("replay/logo.svg"), logo).unwrap();
    let typed = cabinet.to_string_lossy().into_owned();
    record(&tmp, |h, _| {
        send(h, "file.new", json!({}));
        type_into(h, "Folder", &typed);
        send(h, "new_project.set", json!({"name": "Cabinet one"}));
        h.get_by_label("Create").click();
        h.run_ok();
        finish_jobs(h);
        send(h, "project.save_as_template", json!({}));
        type_into(h, "Folder", &typed);
        // The form's Primary (the command bar has a button of that name too).
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Enter);
        h.run_ok();
        send(h, "tools.company_standard", json!({}));
        send(
            h,
            "wizard.set",
            json!({"field": "company_name", "value": "Example Panels"}),
        );
        let logo = cabinet.join("logo.svg");
        type_into(
            h,
            "Logo file (SVG; PNG or JPEG print rasterised)",
            &logo.to_string_lossy(),
        );
        // The field left: the logo goes.
        h.get_by_label("Company name").focus();
        h.run_ok();
        send(h, "wizard.goto", json!({"step": Step::Review.index()}));
        type_into(h, "Folder", &typed);
        h.get_by_label("Create the company standard").click();
        h.run_ok();
        finish_jobs(h);
        send(h, "wizard.cancel", json!({}));
    });
    let text = std::fs::read_to_string(tmp.path("window/session.ewui")).unwrap();
    for folder in ["somebody", "Documents"] {
        assert!(
            !text.lines().any(|l| l.contains(folder)),
            "no line names {folder}: {text}"
        );
    }
    for line in [
        r#"{"action":"new_project.set","params":{"folder":"cabinet"}}"#,
        r#"{"event":"form_field","form":"project.save_as_template","field":"folder","text":"cabinet"}"#,
        r#"{"action":"wizard.logo","params":{"path":"logo.svg"}}"#,
        r#"{"action":"wizard.folder","params":{"folder":"cabinet"}}"#,
    ] {
        assert_eq!(
            text.lines().filter(|l| *l == line).count(),
            1,
            "{line} once: {text}"
        );
    }
    let (code, transcript, _) = replay(&tmp, "replay", &text);
    assert_eq!(code, 0, "{transcript}\nthe record:\n{text}");
    let made = made_in(&tmp.path("window"));
    assert_eq!(
        made.len(),
        4,
        "the sample's copy, a project and two templates: {made:?}"
    );
    assert_eq!(made_in(&tmp.path("replay")), made, "{transcript}");
}

/// A title typed key by key and given by a column made wider, its row scrolled away, and a style's height typed as it was:
/// the record holds each text as it stood, once, and how it went, and the replay's project has the title (doc 16 §4.9.4).
#[test]
fn a_text_typed_in_a_field_replays_as_it_was_held_dropped_and_given() {
    use crate::support::settle;
    use crate::typed_text_walk::{click, focused, retype, wheel};
    use egui_kittest::kittest::NodeT as _;
    let tmp = Tmp::new();
    let state = record(&tmp, |h, _| {
        h.set_size(egui::Vec2::new(1920.0, 640.0));
        settle(h);
        send(h, "navigator.show", json!({"kind": "pages"}));
        send(h, "navigator.table", json!({"kind": "pages", "on": true}));
        settle(h);
        let row = crate::field_gives_text::page_101(h).0;
        send(
            h,
            "table.edit",
            json!({"kind": "pages", "row": row, "column": "title"}),
        );
        settle(h);
        retype(h, "Hall 2");
        let at = focused(h).expect("the field").1.center();
        wheel(h, at, -4000.0);
        // The edge between the left column and the page, right of the table.
        let table = |n: &egui_kittest::Node<'_>| n.accesskit_node().label().as_deref() == Some("Pages table");
        let edge = h
            .root()
            .children_recursive()
            .find(table)
            .expect("the table")
            .rect()
            .right() as i32;
        let layout = h.state().shell().layout().clone();
        for x in edge..edge + 12 {
            if *h.state().shell().layout() == layout {
                let from = egui::pos2(x as f32, 400.0);
                crate::navigators::drag(h, from, from + egui::vec2(60.0, 0.0));
                settle(h);
            }
        }
        assert_ne!(*h.state().shell().layout(), layout, "the column is wider");
        settle(h);
        send(h, "text_styles.open", json!({"style": "marker"}));
        settle(h);
        let height = |n: &egui_kittest::Node<'_>| {
            let n = n.accesskit_node();
            let label = "Height: ";
            n.role() == egui::Role::TextInput && n.label().is_some_and(|l| l.starts_with(label))
        };
        h.root()
            .children_recursive()
            .find(height)
            .expect("the height")
            .focus();
        settle(h);
        let before = focused(h).expect("the height").0;
        retype(h, &before);
        click(h, egui::Pos2::new(960.0, 8.0));
        settle(h);
        send(h, "ui.dismiss", json!({}));
        crate::field_gives_text::save(h);
    });
    let text = std::fs::read_to_string(tmp.path("window/session.ewui")).unwrap();
    for (what, times) in [
        (r#"{"event":"typed_dropped""#, 1),
        (r#"{"event":"typed_given"}"#, 1),
        (r#""text":"Hall 2""#, 1),
    ] {
        assert_eq!(text.matches(what).count(), times, "{what}: {text}");
    }
    let (code, transcript, replayed) = replay(&tmp, "replay", &text);
    assert_eq!(code, 0, "{transcript}\nthe record:\n{text}");
    assert_eq!(without_view(&replayed), without_view(&state), "the same state");
    let title = "Hall 2".as_bytes();
    let made = files(&tmp.path("replay/s.ew"));
    let holds = |bytes: &Vec<u8>| bytes.windows(title.len()).any(|w| w == title);
    assert!(made.values().any(holds), "the title is in the replay's project");
}
