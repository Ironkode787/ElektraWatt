// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The session record (doc 16 §3.11): a session in the window, recorded through the window's own loop as
//! `--record-session` records it, replays with the visual runner to the same project, byte for byte, the same state and
//! the same command log. The project is opened through the file dialog, so the record names it by its name alone. Both
//! sides mint their new IDs from the system, as the product does: the replay's are the record's because its ids lines
//! give them back.

#![cfg(debug_assertions)]

use crate::support;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use egui_kittest::Harness;
use ew_ui::app::{App, Pick};
use ew_ui::headless::{HeadlessArgs, ScriptSource};
use ew_ui::session_record::SessionRecord;
use ew_ui::visual::{self, Driver, Geometry};
use ew_viewmodel::ew_api::library::LibraryTiers;
use ew_viewmodel::script::state_json;
use ew_viewmodel::shell::{Mode, ShellConfig, ShellModel};
use serde_json::{Value, json};
use support::{Scripted, Tmp, finish_jobs, harness_with};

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

/// A session in a window on the sample's copy `window/s.ew`, recorded into `window/session.ewui` from before its first
/// input: the project opened through the file dialog, then `session`. The window's state at the end.
fn record(tmp: &Tmp, session: impl FnOnce(&mut Harness<'_, App>)) -> String {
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
    let platform = Scripted::default();
    platform.answers.borrow_mut().push_back(Pick::Path(project));
    let mut h = harness_with(shell, platform, None);
    h.run_ok();
    let made = SessionRecord::create(&tmp.path("window/session.ewui"), "0.0.0-test").expect("the record");
    h.state_mut().record_session(made);
    send(&mut h, "file.open", json!({}));
    session(&mut h);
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
fn placed_selected_edited_and_deleted(h: &mut Harness<'_, App>) {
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
        text.lines().any(|l| l == r#"{"input":"pick","path":"s.ew"}"#),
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

/// A job the window saw end between two inputs gets a wait line before the second: the replay waits for the job there
/// and takes its end as the window did, so a second export after the first is done there too. Without the wait lines
/// the replay's first export still runs at the second, which is refused. The replay runs in the window's folder (its
/// project unchanged, its PDFs taken away), whose name the exports' toasts say.
#[test]
fn a_job_the_window_saw_end_is_waited_for_at_its_wait_line() {
    let tmp = Tmp::new();
    let _window = Cwd::at(&tmp.path("window"));
    let state = record(&tmp, |h| {
        send(h, "page.goto", json!({"folio": "101"}));
        for path in ["one.pdf", "two.pdf"] {
            send(h, "file.export_pdf", json!({"path": path, "range": "current"}));
        }
        send(h, "select.set", json!({"refs": ["tag:-101F1"]}));
    });
    let text = std::fs::read_to_string(tmp.path("window/session.ewui")).unwrap();
    let wait = r#"{"input":"wait","ms":100}"#;
    let second = r#"{"action":"file.export_pdf","params":{"path":"two.pdf","range":"current"}}"#;
    assert!(text.contains(&format!("{wait}\n{second}\n")), "{text}");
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
        .filter(|l| *l != wait)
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
/// clock runs only in its inputs' frames, ends with the toasts as the window did. Without those lines it keeps one.
#[test]
fn a_toast_the_window_let_expire_is_closed_at_its_line_in_the_replay() {
    let tmp = Tmp::new();
    let state = record(&tmp, |h| {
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
    let dismiss = r#"{"event":"toast_dismiss","serial":"#;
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

/// A replay whose line mints one ID more than its ids line holds (an engine that now draws one more for the same
/// action) mints that one from the system, goes on to the record's end, and says once at which line its IDs ran out.
#[test]
fn a_line_that_mints_one_id_more_than_the_record_holds_is_named_and_the_replay_goes_on() {
    let tmp = Tmp::new();
    record(&tmp, |h| {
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
