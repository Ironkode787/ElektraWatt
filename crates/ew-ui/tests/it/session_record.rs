// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The session record (doc 16 §3.11): a station drawn over two pages in the window, recorded through the window's own
//! loop as `--record-session` records it, replays with the visual runner to the same project, byte for byte, the same
//! state and the same command log. The project is opened through the file dialog, so the record names it by its name
//! alone.

#![cfg(debug_assertions)]

use crate::support;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use ew_ui::app::Pick;
use ew_ui::headless::{HeadlessArgs, ScriptSource};
use ew_ui::session_record::SessionRecord;
use ew_ui::visual::{self, Driver, Geometry};
use ew_viewmodel::ew_api::{EntropyError, IdSource, UnixTime};
use ew_viewmodel::script::state_json;
use ew_viewmodel::shell::{Mode, ShellConfig, ShellModel};
use serde_json::json;
use support::{Scripted, Tmp, finish_jobs, harness_with};

/// New record IDs from a counter, the same in the window and in the replay (the product's come from the clock and the
/// system's entropy and differ: doc 16 §3.11 says what a replay then does not reproduce). The clock counts from the
/// epoch, before every ID of the sample.
struct Counting {
    millis: u64,
    n: u64,
}

impl IdSource for Counting {
    fn now(&mut self) -> UnixTime {
        self.millis += 1;
        UnixTime {
            millis: self.millis,
            sub_ms_nanos: 0,
        }
    }

    fn fill(&mut self, buf: &mut [u8]) -> Result<(), EntropyError> {
        self.n += 1;
        let bytes = self.n.to_be_bytes();
        for (i, b) in buf.iter_mut().enumerate() {
            *b = bytes[i % 8];
        }
        Ok(())
    }
}

fn counting() -> Box<dyn IdSource + Send> {
    Box::new(Counting { millis: 0, n: 0 })
}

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

#[test]
fn a_station_drawn_over_two_pages_in_the_window_replays_to_the_same_project() {
    let tmp = Tmp::new();
    let window = tmp.0.join("window");
    let replay = tmp.0.join("replay");
    let project = tmp.sample("window/s.ew");
    tmp.sample("replay/s.ew");
    // The window: the file dialog answers with the project, and the record starts before the first input.
    let mut shell = ShellModel::new(Mode::Gui, tmp.config());
    shell.set_id_source_for_tests(Some(counting));
    // The canvas the visual runner draws with, which the state names (its settings are its own, not the record's).
    support::done(
        &mut shell,
        "settings.set",
        json!({"key": "canvas_backend", "value": "cpu"}),
    );
    let platform = Scripted::default();
    platform
        .answers
        .borrow_mut()
        .push_back(Pick::Path(project.clone()));
    let mut h = harness_with(shell, platform, None);
    h.run_ok();
    let record = window.join("session.ewui");
    let made = SessionRecord::create(&record, "0.0.0-test").expect("the record");
    h.state_mut().record_session(made);
    for (action, params) in [
        ("file.open", json!({})),
        ("page.goto", json!({"folio": "104"})),
        ("plc.new_station", json!({})),
        ("plc.rack_set", json!({"head": "EW-GEN-CPU-1"})),
        ("plc.rack_create", json!({})),
        ("plc.rack_add", json!({"part": "EW-GEN-DI-1"})),
        ("plc.rack_add", json!({"part": "EW-GEN-DO-1"})),
        ("plc.rack_next", json!({"step": "draw"})),
        ("file.save", json!({})),
    ] {
        h.state_mut().dispatch_from_window(action, &params);
        finish_jobs(&mut h);
    }
    let shell = h.state_mut().shell_mut();
    assert!(!shell.is_dirty(), "the window saved its work");
    let state = state_json(shell);
    shell.shutdown();
    let text = std::fs::read_to_string(&record).unwrap();
    // The dialog's answer is the file's name: the record names no folder of the machine it was made on.
    assert!(
        text.lines().any(|l| l == r#"{"input":"pick","path":"s.ew"}"#),
        "{text}"
    );
    assert!(
        !text.contains(&*tmp.0.to_string_lossy()),
        "no folder in the record: {text}"
    );
    // The replay: the record in a folder that holds the project, run as doc 16 §3.11 says.
    let script = replay.join("session.ewui");
    std::fs::copy(&record, &script).unwrap();
    let config = ShellConfig::in_dir(&tmp.0.join("replay-config"), "0.0.0-test");
    let mut driver = Driver::in_folder(config, None, replay.clone()).expect("the visual driver");
    driver.shell_mut().set_id_source_for_tests(Some(counting));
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
    assert_eq!(
        code,
        0,
        "every line of the record ran: {}\n{}\nthe record:\n{text}",
        String::from_utf8_lossy(&err),
        String::from_utf8_lossy(&out)
    );
    assert_eq!(state_json(driver.shell_mut()), state, "the same state");
    driver.shell_mut().shutdown();
    assert_eq!(
        std::fs::read_to_string(replay.join("replay.ewcmd")).unwrap(),
        std::fs::read_to_string(window.join("session.ewcmd")).unwrap(),
        "the same command log"
    );
    let (made, replayed) = (files(&project), files(&replay.join("s.ew")));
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
