// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The start page's model (doc 16 §3.7): a recent project says the day it was last opened, a project whose folder is
//! gone is named in the Not found line and comes back with its folder, a row's actions touch nothing on the disk, the
//! card says what new projects start from, and the transcript holds no folder and no day.

use crate::common::{self, Tmp, done, make_project};
use ew_viewmodel::ew_api::catalog::Date;
use ew_viewmodel::shell::{LastOpened, Mode, ShellModel, StartsFrom};
use serde_json::json;

fn names(s: &ShellModel) -> Vec<String> {
    s.start_page().recent.into_iter().map(|r| r.name).collect()
}

/// Makes the project `name` in the test's folder and closes it again: a recent project.
fn made(s: &mut ShellModel, tmp: &Tmp, name: &str) {
    make_project(s, &tmp.join(name), &[]);
    done(s, "file.close", json!({}));
}

#[test]
fn a_recent_project_says_the_day_it_was_last_opened() {
    let tmp = Tmp::new("start-day");
    let mut s = tmp.empty_shell(Mode::Headless);
    s.set_today("2026-11-28".to_owned());
    made(&mut s, &tmp, "a.ew");
    let opened = |s: &ShellModel| s.start_page().recent[0].opened;
    assert_eq!(opened(&s), LastOpened::Today);
    assert_eq!(opened(&s).words().as_deref(), Some("Today"));
    s.set_today("2026-11-29".to_owned());
    assert_eq!(opened(&s), LastOpened::Yesterday);
    s.set_today("2026-12-01".to_owned());
    assert_eq!(opened(&s), LastOpened::Day(Date::new(2026, 11, 28).unwrap()));
    assert_eq!(opened(&s).words().as_deref(), Some("28-11-2026"));
    // With the clock set back the day opened lies ahead: it reads as its date, never as Today.
    s.set_today("2026-11-27".to_owned());
    assert_eq!(opened(&s), LastOpened::Day(Date::new(2026, 11, 28).unwrap()));
    // LastOpened again, it is today's.
    done(&mut s, "file.open_recent", json!({"index": 0}));
    done(&mut s, "file.close", json!({}));
    assert_eq!(opened(&s), LastOpened::Today);
    s.shutdown();
}

#[test]
fn a_recent_project_whose_folder_is_gone_is_not_listed_and_comes_back_with_it() {
    let tmp = Tmp::new("start-gone");
    let mut s = tmp.empty_shell(Mode::Headless);
    for name in ["a.ew", "b.ew", "c.ew"] {
        made(&mut s, &tmp, name);
    }
    let (b, away) = (tmp.join("b.ew"), tmp.join("away"));
    std::fs::rename(&b, &away).unwrap();
    s.look_for_recent();
    assert_eq!(names(&s), ["c.ew", "a.ew"]);
    assert_eq!(s.start_page().missing_names(), ["b.ew"]);
    // The page keeps the whole path, for the Not found line's tooltip.
    let page = s.start_page();
    assert_eq!(page.missing.len(), 1);
    assert!(page.missing[0].ends_with("b.ew"), "{:?}", page.missing);
    assert!(page.missing[0].is_absolute(), "{:?}", page.missing);
    assert_eq!(page.missing_tip(), Some(page.missing[0].display().to_string()));
    // A row's index is its place in the kept list: the one left out shifts no other.
    let a = s.start_page().recent[1].index;
    done(&mut s, "file.open_recent", json!({"index": a}));
    assert_eq!(s.project_name(), Some("a.ew"));
    done(&mut s, "file.close", json!({}));
    // The folder back: listed again after the next look.
    std::fs::rename(&away, &b).unwrap();
    s.look_for_recent();
    assert!(s.start_page().missing.is_empty());
    assert_eq!(names(&s), ["a.ew", "c.ew", "b.ew"]);
    // Gone again: Remove from the list takes exactly the ones not found out of the kept list.
    std::fs::rename(&b, &away).unwrap();
    s.look_for_recent();
    done(&mut s, "file.recent_forget", json!({}));
    assert_eq!(
        common::toast(&s),
        "Removed from the list: b.ew. Use Open… to add a project again."
    );
    assert!(s.start_page().missing.is_empty());
    assert_eq!(names(&s), ["a.ew", "c.ew"]);
    assert_eq!(s.settings().recent.len(), 2);
    assert_eq!(
        common::refused(&mut s, "file.recent_forget", json!({})),
        "reason-no-missing-recent"
    );
    s.shutdown();
}

/// The Not found line names the projects not found through the list form, in the order of the list.
#[test]
fn the_not_found_line_lists_the_names() {
    let tmp = Tmp::new("start-not-found");
    let mut s = tmp.empty_shell(Mode::Headless);
    for name in ["a.ew", "b.ew", "c.ew"] {
        made(&mut s, &tmp, name);
    }
    assert_eq!(s.start_page().missing_line(), None);
    std::fs::remove_dir_all(tmp.join("a.ew")).unwrap();
    std::fs::remove_dir_all(tmp.join("c.ew")).unwrap();
    s.look_for_recent();
    assert_eq!(
        s.start_page().missing_line().as_deref(),
        Some("Not found: c.ew, a.ew")
    );
    s.shutdown();
}

/// A start without a window shows no start page: it does not look for the recent folders, and an opening that knows
/// no day keeps the day the entry had.
#[test]
fn a_headless_start_neither_looks_for_the_folders_nor_loses_a_day() {
    let tmp = Tmp::new("start-headless");
    let mut s = tmp.empty_shell(Mode::Headless);
    s.set_today("2026-11-28".to_owned());
    made(&mut s, &tmp, "a.ew");
    made(&mut s, &tmp, "b.ew");
    std::fs::rename(tmp.join("b.ew"), tmp.join("away")).unwrap();
    s.shutdown();
    // A later headless run, which knows no date of today.
    let mut s = tmp.empty_shell(Mode::Headless);
    s.start_up();
    assert!(s.start_page().missing.is_empty(), "no look ran");
    done(&mut s, "file.open_recent", json!({"index": 1}));
    done(&mut s, "file.close", json!({}));
    s.set_today("2026-11-28".to_owned());
    assert_eq!(s.start_page().recent[0].name, "a.ew");
    assert_eq!(s.start_page().recent[0].opened, LastOpened::Today);
    s.shutdown();
}

#[test]
fn removing_a_recent_project_leaves_its_folder_on_the_disk() {
    let tmp = Tmp::new("start-remove");
    let mut s = tmp.empty_shell(Mode::Headless);
    made(&mut s, &tmp, "keep.ew");
    done(&mut s, "file.recent_remove", json!({"index": 0}));
    assert!(s.settings().recent.is_empty());
    assert!(
        tmp.join("keep.ew").join("manifest.json").is_file(),
        "the folder stays"
    );
    assert_eq!(
        common::toast(&s),
        "keep.ew is no longer in the list. The folder stays on the disk. Use Open… to add it again."
    );
    assert!(matches!(
        s.dispatch("file.recent_remove", &json!({"index": 0})),
        ew_viewmodel::shell::Outcome::Failed { .. }
    ));
    s.shutdown();
}

#[test]
fn the_card_says_what_new_projects_start_from_in_its_four_states() {
    let tmp = Tmp::new("start-from");
    let mut s = tmp.empty_shell(Mode::Headless);
    assert_eq!(s.start_page().starts_from, StartsFrom::NoneYet);
    made(&mut s, &tmp, "standard.ew");
    let dir = tmp.join("standard.ew");
    done(&mut s, "templates.add", json!({"dir": dir.to_string_lossy()}));
    assert_eq!(s.start_page().starts_from, StartsFrom::NoneChosen);
    done(&mut s, "templates.use", json!({"index": 1}));
    assert_eq!(
        s.start_page().starts_from,
        StartsFrom::Template {
            index: 1,
            name: "standard.ew".to_owned()
        }
    );
    std::fs::rename(&dir, tmp.join("away")).unwrap();
    s.look_for_recent();
    assert_eq!(
        s.start_page().starts_from,
        StartsFrom::Missing {
            name: "standard.ew".to_owned()
        }
    );
    s.shutdown();
}

/// The transcript of the start page is the same on every machine and day: no folder (a marker in a project's parent
/// folder is nowhere in it) and no day.
#[test]
fn the_transcript_of_the_start_page_holds_no_folder_and_no_day() {
    let tmp = Tmp::new("start-describe");
    let mut s = tmp.empty_shell(Mode::Headless);
    s.set_today("2026-11-28".to_owned());
    let parent = tmp.join("marker-folder-zq");
    std::fs::create_dir_all(&parent).unwrap();
    make_project(&mut s, &parent.join("job.ew"), &[]);
    done(&mut s, "file.close", json!({}));
    let text = s.describe();
    assert!(text.contains("\n  recent 1 \"job.ew\"\n"), "{text}");
    assert!(!text.contains("marker-folder-zq"), "{text}");
    assert!(!text.contains("Today") && !text.contains("2026"), "{text}");
    s.shutdown();
}
