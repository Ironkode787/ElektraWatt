// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The strip follow-ups, headless: a terminal chosen with no strip goes on a new strip made for it,
//! the PE terminal asks for its strip, the page description lists a strip's bridges,
//! Add accessory lands where its Where says, and Enter on an unplaced terminal row
//! arms the Place tool with its function.

use crate::common;

use common::{
    Tmp, done, failed, new_project, refused, state, strip_at, strip_cursor, strip_row, strip_texts, toast,
};
use ew_viewmodel::navigators::NavKind;
use ew_viewmodel::shell::{Mode, Outcome, ShellModel};
use ew_viewmodel::tools::PickerMode;
use serde_json::json;

/// Opens the device browser filtered to `filter` and chooses its first row.
fn choose(s: &mut ShellModel, filter: &str) {
    done(s, "tool.place_part", json!({}));
    done(s, "picker.filter", json!({ "text": filter }));
    done(s, "picker.choose", json!({}));
}

// ---------------------------------------------------------------------------------------------------------------

/// A terminal chosen in the picker of a project without strips goes on a new strip, made for it: Place is armed with
/// the terminal on it (no empty strip chooser stands between Place and the page).
/// With a strip in the project the chooser lists it. A direct `place.pick` still refuses with the sentence that names
/// Insert ▸ Terminal strip.
#[test]
fn the_picker_puts_a_terminal_on_a_new_strip_when_the_project_has_none() {
    let tmp = Tmp::new("s207p2-605");
    let mut s = new_project(&tmp);
    assert_eq!(
        refused(&mut s, "place.pick", json!({"symbol": "ew.iec.terminal@qet10"})),
        "reason-no-strip"
    );
    choose(&mut s, "EW-GEN-TRM-1");
    assert!(s.picker().is_none(), "no strip chooser");
    assert_eq!(s.tool().name(), "place");
    // After what made the strip said, in one toast.
    assert!(
        toast(&s).ends_with("The terminal goes on a new terminal strip: click where it is to stand."),
        "{}",
        toast(&s)
    );
    let ghost = &state(&s)["canvas"]["ghost"];
    assert_eq!(ghost["target"], "terminal", "{ghost}");
    done(&mut s, "ui.dismiss", json!({}));
    choose(&mut s, "EW-GEN-TRM-1");
    let p = s.picker().expect("the strip chooser");
    assert_eq!(p.mode, PickerMode::Strip);
    assert_eq!(p.rows.len(), 1, "the strip made for the first terminal");
    done(&mut s, "picker.choose", json!({}));
    assert_eq!(s.tool().name(), "place");
    assert!(s.picker().is_none());
}

// ---------------------------------------------------------------------------------------------------------------

/// The PE terminal's symbol asks for its strip as the feed-through terminal does: picked without a strip it opens
/// the strip chooser, and the chosen strip's terminal is armed.
#[test]
fn the_pe_terminal_opens_the_strip_chooser() {
    let tmp = Tmp::new("s207p2-618");
    let mut s = new_project(&tmp);
    done(&mut s, "strip.new", json!({}));
    done(
        &mut s,
        "place.pick",
        json!({"symbol": "ew.iec.terminal-pe@qet10"}),
    );
    let p = s.picker().expect("the strip chooser");
    assert_eq!(p.mode, PickerMode::Strip);
    assert_eq!(p.rows.len(), 1);
    done(&mut s, "picker.choose", json!({ "designation": "PE" }));
    assert_eq!(s.tool().name(), "place");
    let ghost = &state(&s)["canvas"]["ghost"];
    assert_eq!(ghost["target"], "terminal", "{ghost}");
}

// ---------------------------------------------------------------------------------------------------------------

fn page_text(s: &mut ShellModel, folio: &str) -> String {
    done(s, "page.describe", json!({ "folio": folio }));
    s.take_page_text().expect("page.describe leaves its text")
}

/// The page description lists the bridges of the strips it draws, one `bridge` line per group with its terminals;
/// a page without a bridged strip lists none, and a new bridge shows on the next description.
#[test]
fn the_page_description_lists_a_strips_bridges() {
    let tmp = Tmp::new("s207p2-621");
    let mut s = tmp.sample_in(Mode::Headless, true, "102");
    let text = page_text(&mut s, "102");
    let bridges: Vec<&str> = text.lines().filter(|l| l.starts_with("  bridge ")).collect();
    assert!(
        bridges.contains(&"  bridge \"BR1\" \"-X1021:1\" \"-X1021:2\" \"-X1021:3\" \"-X1021:4\""),
        "{bridges:?}"
    );
    // Folio 102 draws -X1021 with the two groups the sample's script bridges (BR1 and BR2).
    assert_eq!(bridges.len(), 2, "{bridges:?}");
    assert!(
        bridges[1].starts_with("  bridge \"BR2\" \"-X1021:5\""),
        "{bridges:?}"
    );
    assert!(!page_text(&mut s, "101").contains("\n  bridge "));
    // Bridging two terminals of -X1011 shows on folio 101's description.
    done(
        &mut s,
        "select.set",
        json!({"refs": ["tag:-X1011:L1", "tag:-X1011:L2"]}),
    );
    done(&mut s, "strip.bridge", json!({}));
    let text = page_text(&mut s, "101");
    let line = text
        .lines()
        .find(|l| l.starts_with("  bridge "))
        .unwrap_or_else(|| panic!("{text}"));
    assert!(line.ends_with("\"-X1011:L1\" \"-X1011:L2\""), "{line}");
    s.shutdown();
}

/// A writable copy of the sample, headless, with its accessory parts ([`common::ACCESSORY_PARTS`]) and the strip editor
/// open on `strip` (table mode, filtered).
fn editor(tmp: &Tmp, strip: &str) -> ShellModel {
    let mut s = tmp.sample_in(Mode::Headless, true, "102");
    common::import_parts(&mut s, tmp, common::ACCESSORY_PARTS);
    done(&mut s, "strip.edit", json!({ "strip": strip }));
    s
}

// ---------------------------------------------------------------------------------------------------------------

/// Add accessory's Where: "start" adds the accessory at `after_seq` 0 (Pos 0.1) whatever row is selected, a
/// terminal's designation after that terminal (and the accessories already there), "end" after the last terminal;
/// one undo step each. Without Where it goes after the row as built. A Where that names no terminal is refused in
/// words.
#[test]
fn add_accessory_lands_where_its_where_says() {
    let tmp = Tmp::new("s207p2-600");
    let mut s = editor(&tmp, "-X1021");
    let k5 = strip_row(&s, "Terminal", "5");
    strip_at(&mut s, &k5);
    let steps = s.recorded_commands().len();
    done(&mut s, "strip.add_accessory", json!({"after": "start"}));
    assert_eq!(s.recorded_commands().len(), steps + 1, "one command");
    assert!(
        toast(&s).starts_with("Added end plate EW-GEN-EP-1 at the start of -X1021. "),
        "{}",
        toast(&s)
    );
    assert_eq!(strip_texts(&s, "Pos")[..2], ["0.1", "1"]);
    assert_eq!(strip_cursor(&s), strip_row(&s, "Pos", "0.1"));
    // After terminal 4, named by its designation.
    done(&mut s, "strip.add_accessory", json!({"after": "4"}));
    let pos = strip_texts(&s, "Pos");
    let i = pos.iter().position(|p| p == "4.1").expect("4.1");
    assert_eq!(pos[i - 1..=i + 1], ["4", "4.1", "5"]);
    // An undo removes the last one only.
    done(&mut s, "edit.undo", json!({}));
    assert!(!strip_texts(&s, "Pos").contains(&"4.1".to_owned()));
    assert_eq!(strip_texts(&s, "Pos")[0], "0.1");
    // At the end: after terminal 8.
    done(&mut s, "strip.add_accessory", json!({"after": "end"}));
    assert_eq!(
        said(&s),
        "Added end plate EW-GEN-EP-1 after terminal 8 of -X1021."
    );
    // Without Where, after the selected terminal, named in words.
    strip_at(&mut s, &k5);
    done(&mut s, "strip.add_accessory", json!({}));
    assert_eq!(
        said(&s),
        "Added end plate EW-GEN-EP-1 after terminal 5 of -X1021."
    );
    // A designation the strip does not hold.
    let n = s.recorded_commands().len();
    let message = failed(&mut s, "strip.add_accessory", json!({"after": "99"}));
    assert!(message.contains("99"), "{message}");
    assert_eq!(s.recorded_commands().len(), n, "nothing committed");
    s.shutdown();
}

/// The toast names where the accessory landed in words, whichever row was picked: a row the terminals' parts bring
/// at the end of the strip (its end plate, its second end bracket) is that row's terminal place, the last terminal,
/// not the start; an accessory row names the terminal it follows.
#[test]
fn add_accessory_toast_names_its_place_on_any_row() {
    let tmp = Tmp::new("exit-easy-accessory");
    let mut s = editor(&tmp, "-X1011");
    let last = strip_texts(&s, "Terminal").last().cloned().expect("a terminal");
    let derived = s
        .shown_rows(NavKind::Strips)
        .iter()
        .rfind(|r| r.key.contains("/derived:"))
        .map(|r| r.key.clone())
        .expect("a row the terminals' parts bring");
    strip_at(&mut s, &derived);
    done(&mut s, "strip.add_accessory", json!({}));
    let first = format!("Added end plate EW-GEN-EP-1 after terminal {last} of -X1011. ");
    assert!(toast(&s).starts_with(&first), "{}", toast(&s));
    // One made after terminal L2 (Pos 2.1), then one on its row: after L2 too.
    let l2 = strip_row(&s, "Terminal", "L2");
    strip_at(&mut s, &l2);
    done(&mut s, "strip.add_accessory", json!({}));
    let at_l2 = strip_row(&s, "Pos", "2.1");
    strip_at(&mut s, &at_l2);
    done(&mut s, "strip.add_accessory", json!({}));
    assert_eq!(
        said(&s),
        "Added end plate EW-GEN-EP-1 after terminal L2 of -X1011."
    );
    s.shutdown();
}

// ---------------------------------------------------------------------------------------------------------------
// A designation the command reader refuses

/// A designation the reader of `terminal.insert` refuses (a leading space, typed in a script or the palette) is
/// refused in words by the commit; the shell reads the command back before it commits and must not stop there.
#[test]
fn a_designation_the_reader_refuses_is_refused_in_words() {
    let tmp = Tmp::new("s207p2-69");
    let mut s = tmp.sample_in(Mode::Headless, true, "101");
    done(&mut s, "strip.edit", json!({"strip": "-X1011"}));
    let last = strip_row(&s, "Terminal", "PE");
    strip_at(&mut s, &last);
    let (terminals, steps) = (strip_texts(&s, "Terminal"), s.recorded_commands().len());
    let out = s.dispatch("strip.insert", &json!({"designation": " 9"}));
    assert!(
        matches!(&out, Outcome::Failed { message } if !message.is_empty()),
        "{out:?}"
    );
    // Nothing inserted, nothing committed.
    assert_eq!(strip_texts(&s, "Terminal"), terminals);
    assert_eq!(s.recorded_commands().len(), steps);
    s.shutdown();
}

// ---------------------------------------------------------------------------------------------------------------
// Enter on an unplaced terminal row

/// A terminal row whose terminal has no representation on a strip without strip segments carries the `unplaced` badge
/// and is a drag source naming its terminal; Enter (`navigator.open`) on it arms the Place tool with the terminal's
/// main function on the page shown, and a click places it, so the badge goes. Terminals drawn by a strip segment
/// (-X1021) are not unplaced.
#[test]
fn enter_on_an_unplaced_terminal_row_arms_place_with_its_function() {
    let tmp = Tmp::new("s207p2-68");
    let mut s = tmp.sample_in(Mode::Headless, true, "101");
    done(&mut s, "view.zoom_actual", json!({}));
    done(&mut s, "strip.edit", json!({"strip": "-X1011"}));
    // A new terminal at the end of -X1011 (it has no strip segment): unplaced.
    let last = strip_row(&s, "Terminal", "PE");
    strip_at(&mut s, &last);
    done(&mut s, "strip.insert", json!({"designation": "9"}));
    let new = strip_row(&s, "Terminal", "9");
    let rows = s.shown_rows(NavKind::Strips);
    let r = rows.iter().find(|r| r.key == new).expect("the new row");
    assert!(r.badges.iter().any(|b| b == "not drawn"), "{:?}", r.badges);
    assert!(matches!(
        &r.drag,
        Some(ew_viewmodel::shell::DragSource::Function(_))
    ));
    let placed = strip_row(&s, "Terminal", "L1");
    let r1 = rows.iter().find(|r| r.key == placed).unwrap();
    assert!(!r1.badges.iter().any(|b| b == "not drawn"));
    // Enter on the row (in the tree view) arms Place with the terminal's function.
    done(&mut s, "navigator.table", json!({"kind": "strips", "on": false}));
    done(&mut s, "navigator.open", json!({"kind": "strips", "key": new}));
    assert_eq!(s.tool().name(), "place");
    let ghost = &state(&s)["canvas"]["ghost"];
    assert_eq!(ghost["target"], "function", "{ghost}");
    // A click places it: the row loses the badge.
    let p = common::empty_point(s.canvas().unwrap());
    common::click(&mut s, p, json!({}));
    let rows = s.shown_rows(NavKind::Strips);
    let r = rows.iter().find(|r| r.key == new).expect("the row");
    assert!(!r.badges.iter().any(|b| b == "not drawn"), "{:?}", r.badges);
    // -X1021's terminals are drawn by its strip segments.
    done(
        &mut s,
        "navigator.filter",
        json!({"kind": "strips", "text": "strip:-x1021"}),
    );
    let rows = s.shown_rows(NavKind::Strips);
    assert!(rows.iter().all(|r| !r.badges.iter().any(|b| b == "not drawn")));
    s.shutdown();
}

/// The toast's first sentence: what the step did; what the longer strip then pushes along its rail follows it.
fn said(s: &ShellModel) -> String {
    let t = toast(s);
    t.split_once(". ")
        .map_or(t.clone(), |(first, _)| format!("{first}."))
}
