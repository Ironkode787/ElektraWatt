// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Find and replace through the shell on temporary copies of the sample (acceptance checks FR3 to FR6
//! and PG7's stale replace card): "Spare" is typed as the function text of the sample's two spare valves on folio 201, so it is
//! 2 results there and none on 101; the replace previews 2 changes in the card and commits one `fields.set_many` (one
//! undo step); the regular expression `(Spare)` → `$1 (unused)`; an identifier technical value; a library part number
//! found but not replaced; freeze on three devices of folio 102 through the card; a stale replace card that runs the
//! search again; the transcript and describe members with the 14 words; the exact counts; the jump and the Escape
//! chain.

use crate::common;
use ew_viewmodel::{key, strings};

use common::{Tmp, done, refused, state};
use ew_viewmodel::properties::{Provenance, RowValue, find_row};
use ew_viewmodel::shell::{Focus, Mode, Outcome, ShellModel};
use serde_json::{Value, json};

/// A headless shell with a writable copy of the sample on `folio`, the function text "Spare" typed on its two spare
/// valves.
fn writable(tmp: &Tmp, folio: &str) -> ShellModel {
    let mut s = tmp.sample_in(Mode::Headless, true, folio);
    common::type_spare(&mut s);
    s
}

/// Opens find and replace for "Spare" in the function texts of `folios` with `replacement`, and runs it.
fn spare(shell: &mut ShellModel, folios: &[&str], replacement: &str) {
    done(shell, "find.open_replace", json!({}));
    done(shell, "find.text", json!({"text": "Spare"}));
    done(shell, "find.replacement", json!({"text": replacement}));
    done(shell, "find.fields", json!({"fields": ["function_text"]}));
    done(shell, "find.folios", json!({ "folios": folios }));
    done(shell, "find.run", json!({}));
}

/// A writable copy on folio 201 with "Spare" on 201 searched for replacement by "Reserve".
fn spare_on_201(tmp: &Tmp) -> ShellModel {
    let mut shell = writable(tmp, "201");
    spare(&mut shell, &["201"], "Reserve");
    shell
}

fn results(shell: &ShellModel) -> usize {
    shell.find_state().results().map_or(0, |r| r.hits.len())
}

/// FR3: 2 results on 101 and 201, none on 101 alone; the replace previews 2 changes in the card, commits one
/// `fields.set_many` (one undo step) and undo restores both.
#[test]
fn spare_is_two_results_and_one_previewed_replace() {
    let tmp = Tmp::new("find-fr3");
    let mut shell = writable(&tmp, "201");
    spare(&mut shell, &["101"], "Reserve");
    assert_eq!(results(&shell), 0);
    done(&mut shell, "find.folios", json!({"folios": ["101", "201"]}));
    let calls = shell.session_calls();
    done(&mut shell, "find.run", json!({}));
    assert_eq!(
        shell.session_calls().find,
        calls.find + 1,
        "find.run is one find call"
    );
    assert_eq!(results(&shell), 2);
    let st = state(&shell);
    assert_eq!(
        st["find"],
        json!({"text": "Spare", "replace": "Reserve", "regex": false, "match_case": false, "whole_word": false,
            "in_selection": false, "fields": ["function_text"], "folios": ["101", "201"], "results": 2,
            "truncated": false, "error": null, "row": 1, "stale": false, "note": null})
    );
    assert_eq!(st["focus"], "find");
    // The replace: the results are current, so no second search; one preview; always the card.
    let before = shell.session_calls();
    let steps = shell.recorded_commands().len();
    let rev = shell.revision();
    done(&mut shell, "find.replace_all", json!({}));
    let after = shell.session_calls();
    assert_eq!(after.find, before.find, "the results were current");
    assert_eq!(after.preview_with, before.preview_with + 1);
    assert_eq!(shell.revision(), rev, "the card waits for Apply");
    let card = &state(&shell)["card"];
    assert_eq!(card["command"], "fields.set_many");
    assert_eq!(card["state"], "ready");
    assert_eq!(card["changes"], 2);
    assert_eq!(card["targets"], 2);
    assert_eq!(card["origin"], "find");
    done(&mut shell, "preview.apply", json!({}));
    assert_eq!(
        shell.session_calls().run_script,
        after.run_script + 1,
        "one commit"
    );
    assert_eq!(shell.recorded_commands().len(), steps + 1, "one undo step");
    assert_eq!(shell.recorded_commands().last().unwrap().cmd, "fields.set_many");
    let st = state(&shell);
    assert_eq!(st["card"], Value::Null);
    assert_eq!(st["find"]["note"], "Replaced 2. Search again to refresh.");
    assert_eq!(st["find"]["stale"], true, "the results are not re-run");
    assert_eq!(st["find"]["results"], 2);
    done(&mut shell, "find.run", json!({}));
    assert_eq!(results(&shell), 0);
    done(&mut shell, "find.text", json!({"text": "Reserve"}));
    done(&mut shell, "find.run", json!({}));
    assert_eq!(results(&shell), 2);
    done(&mut shell, "edit.undo", json!({}));
    done(&mut shell, "find.text", json!({"text": "Spare"}));
    done(&mut shell, "find.run", json!({}));
    assert_eq!(results(&shell), 2, "undo restores both");
    shell.shutdown();
}

/// FR4: the regular expression `(Spare)` → `$1 (unused)` on the 2 spare valves, an identifier technical value of a
/// device (added with `fields.set` first) replaced in its list, each one previewed transaction; "Generic" is found as
/// the manufacturer of the starter part EW-GEN-PSU-1 and not replaced.
#[test]
fn regex_technical_value_and_library_copy() {
    let tmp = Tmp::new("find-fr4");
    let mut shell = writable(&tmp, "201");
    spare(&mut shell, &["201"], "$1 (unused)");
    done(&mut shell, "find.text", json!({"text": "(Spare)"}));
    done(&mut shell, "find.option", json!({"option": "regex", "on": true}));
    done(&mut shell, "find.replace_all", json!({}));
    assert_eq!(state(&shell)["card"]["changes"], 2);
    done(&mut shell, "preview.apply", json!({}));
    done(&mut shell, "find.option", json!({"option": "regex", "on": false}));
    done(&mut shell, "find.text", json!({"text": "Spare (unused)"}));
    done(&mut shell, "find.run", json!({}));
    assert_eq!(results(&shell), 2);
    assert!(
        shell
            .find_state()
            .results()
            .unwrap()
            .hits
            .iter()
            .all(|h| h.before == "Spare (unused)")
    );

    // An identifier technical value on -101F1: set the data, select the device, replace in its value.
    done(&mut shell, "select.set", json!({"refs": ["tag:-101F1"]}));
    done(
        &mut shell,
        "command.run",
        json!({"cmd": "fields.set", "params": {"kind": "device", "targets": [{"ref": "tag:-101F1"}],
            "path": "tech_data", "value": [{"key": "curve", "value": "C"}]}}),
    );
    done(&mut shell, "find.text", json!({"text": "C"}));
    done(&mut shell, "find.replacement", json!({"text": "B"}));
    done(&mut shell, "find.fields", json!({"fields": ["property"]}));
    done(&mut shell, "find.folios", json!({"folios": []}));
    done(
        &mut shell,
        "find.option",
        json!({"option": "match_case", "on": true}),
    );
    done(
        &mut shell,
        "find.option",
        json!({"option": "in_selection", "on": true}),
    );
    done(&mut shell, "find.run", json!({}));
    assert_eq!(results(&shell), 1);
    let hit = &shell.find_state().results().unwrap().hits[0];
    assert_eq!(hit.before, "curve=C");
    assert_eq!(hit.after.as_deref(), Some("curve=B"));
    done(&mut shell, "find.replace_all", json!({}));
    done(&mut shell, "preview.apply", json!({}));
    let sheet = shell.property_grid().sheet().unwrap();
    let (_, row) = find_row(sheet, "device/derived.tech.curve").expect("the datum's value row");
    assert!(
        matches!(&row.value, RowValue::One { json, .. } if json == "B"),
        "{:?}",
        row.value
    );

    // A library copy's part number: found, never replaced.
    done(
        &mut shell,
        "find.option",
        json!({"option": "in_selection", "on": false}),
    );
    done(
        &mut shell,
        "find.option",
        json!({"option": "match_case", "on": false}),
    );
    done(&mut shell, "find.fields", json!({"fields": ["part_number"]}));
    done(&mut shell, "find.text", json!({"text": "Generic"}));
    done(&mut shell, "find.replacement", json!({"text": "Other"}));
    done(&mut shell, "find.run", json!({}));
    let r = shell.find_state().results().unwrap();
    let psu = r
        .hits
        .iter()
        .find(|h| h.before == "EW-GEN-PSU-1 (Generic)")
        .expect("EW-GEN-PSU-1");
    assert_eq!(
        psu.replaceable
            .clone()
            .map_err(|t| ew_viewmodel::strings::render(&t)),
        Err("this is a copy of a library part. Update it from the library.".into())
    );
    let d = shell.describe();
    assert!(
        d.contains(
            "\"Part number\" \"EW-GEN-PSU-1 (Generic)\" read-only \"this is a copy of a library part. Update it from the library.\""
        ),
        "{d}"
    );
    // The reason is worded when it is shown: in Dutch after a switch, the results unchanged.
    done(&mut shell, "view.language", json!({"value": "nl"}));
    assert!(
        shell.describe().contains(
            "read-only \"dit is een kopie van een bibliotheekartikel. Werk deze bij vanuit de bibliotheek.\""
        ),
        "{}",
        shell.describe()
    );
    done(&mut shell, "view.language", json!({"value": "en"}));
    assert_eq!(
        refused(&mut shell, "find.replace_all", json!({})),
        "reason-find-nothing"
    );
    shell.shutdown();
}

/// FR5: Freeze on three devices of folio 102 is one `fields.set_many` through the card (rule 2); each tag then
/// reads Frozen with its own text.
#[test]
fn freeze_on_three_devices_is_one_set_many_through_the_card() {
    let tmp = Tmp::new("find-fr5");
    let mut shell = writable(&tmp, "102");
    let refs = ["tag:-102F1", "tag:-102S1", "tag:-102S2"];
    // Each device's displayed tag before, from its own sheet.
    let mut before = Vec::new();
    for r in refs {
        done(&mut shell, "select.set", json!({ "refs": [r] }));
        let sheet = shell.property_grid().sheet().unwrap();
        let (_, tag) = find_row(sheet, "device/derived.tag").unwrap();
        assert!(matches!(tag.provenance, Provenance::Derived { .. }), "{r}");
        before.push(match &tag.value {
            RowValue::One { text, .. } => text.clone(),
            other => panic!("{other:?}"),
        });
    }
    done(&mut shell, "select.set", json!({ "refs": refs }));
    let steps = shell.recorded_commands().len();
    let rev = shell.revision();
    done(
        &mut shell,
        "props.action",
        json!({"row": "device/derived.tag", "action": "freeze"}),
    );
    assert_eq!(shell.revision(), rev, "rule 2: the card first");
    let card = &state(&shell)["card"];
    assert_eq!(card["command"], "fields.set_many");
    assert_eq!(card["origin"], "properties");
    assert_eq!(card["state"], "ready");
    done(&mut shell, "preview.apply", json!({}));
    assert_eq!(shell.recorded_commands().len(), steps + 1, "one undo step");
    let log = shell.recorded_commands().last().unwrap();
    assert_eq!(log.cmd, "fields.set_many");
    assert_eq!(log.params["edits"].as_array().unwrap().len(), 3);
    for (r, text) in refs.iter().zip(&before) {
        done(&mut shell, "select.set", json!({ "refs": [r] }));
        let sheet = shell.property_grid().sheet().unwrap();
        let (_, tag) = find_row(sheet, "device/derived.tag").unwrap();
        assert!(
            matches!(tag.provenance, Provenance::Frozen { .. }),
            "{r}: {:?}",
            tag.provenance
        );
        assert!(
            matches!(&tag.value, RowValue::One { text: t, .. } if t == text),
            "{r}"
        );
    }
    // Find, not find and replace: Replace all is refused.
    done(&mut shell, "find.open", json!({}));
    assert_eq!(
        refused(&mut shell, "find.replace_all", json!({})),
        "reason-find-no-replace"
    );
    shell.shutdown();
}

/// PG7: a stale replace card runs the search again with the same query, rebuilds the command and shows a fresh
/// card that needs a second Apply, saying how many hits changed.
#[test]
fn a_stale_replace_card_runs_the_search_again() {
    let tmp = Tmp::new("find-pg7");
    let mut shell = spare_on_201(&tmp);
    done(&mut shell, "find.replace_all", json!({}));
    // Another commit in between: one of the 2 texts changes.
    let first = shell.find_state().results().unwrap().hits[0].record.to_string();
    done(
        &mut shell,
        "command.run",
        json!({"cmd": "fields.set", "params": {"kind": "device", "targets": [first], "path": "function_text",
            "value": "Other"}}),
    );
    assert_eq!(state(&shell)["card"]["state"], "stale");
    let calls = shell.session_calls();
    let rev = shell.revision();
    done(&mut shell, "preview.apply", json!({}));
    assert_eq!(shell.revision(), rev, "never the old parameters");
    assert_eq!(
        shell.session_calls().find,
        calls.find + 1,
        "the search runs again"
    );
    assert_eq!(shell.session_calls().preview_with, calls.preview_with + 1);
    let st = state(&shell);
    assert_eq!(st["card"]["state"], "ready");
    assert_eq!(st["card"]["changes"], 1);
    assert_eq!(st["find"]["note"], "Preview updated: 1 fewer result");
    done(&mut shell, "preview.apply", json!({}));
    assert_ne!(shell.revision(), rev);
    shell.shutdown();
}

/// Typing and toggles make no `Session` call, `find.run` exactly one find call; the cursor moves
/// without calls; the jump selects the record and shows its page with the pane keeping the focus; Escape closes the
/// card first, then gives the focus back to the canvas; errors show in the pane.
#[test]
fn exact_counts_the_jump_the_escape_chain_and_errors() {
    let tmp = Tmp::new("find-counts");
    let mut shell = tmp.sample_shell("101");
    assert!(!shell.find_shown());
    assert_eq!(state(&shell)["find"], Value::Null);
    done(&mut shell, "find.open", json!({}));
    assert!(shell.find_shown());
    assert_eq!(shell.focus(), Some(Focus::Find));
    let calls = shell.session_calls();
    done(&mut shell, "find.text", json!({"text": "201"}));
    done(&mut shell, "find.text", json!({"text": "201K1"}));
    done(&mut shell, "find.option", json!({"option": "whole_word"}));
    done(
        &mut shell,
        "find.fields",
        json!({"fields": ["function_text", "tag"]}),
    );
    done(&mut shell, "find.folios", json!({"folios": ["201", " 101 ", ""]}));
    assert_eq!(shell.session_calls(), calls, "typing makes no call");
    assert_eq!(state(&shell)["find"]["folios"], json!(["201", "101"]));
    done(&mut shell, "find.run", json!({}));
    let after = shell.session_calls();
    assert_eq!(after.find, calls.find + 1);
    assert_eq!(after.property_sheet, calls.property_sheet);
    let n = results(&shell);
    assert!(n > 2, "the valve terminal and its valves: {n}");
    done(&mut shell, "find.row", json!({"step": 1}));
    done(&mut shell, "find.row", json!({"to": 2}));
    done(&mut shell, "find.row", json!({"step": 5}));
    assert_eq!(state(&shell)["find"]["row"], n, "clamped");
    // A step near `i64::MAX` past row 0 stops at the last row (no overflow).
    done(&mut shell, "find.row", json!({"to": 1}));
    done(&mut shell, "find.row", json!({"step": i64::MAX}));
    assert_eq!(state(&shell)["find"]["row"], n, "clamped");
    done(&mut shell, "find.row", json!({"to": 1}));
    assert_eq!(shell.session_calls().find, after.find, "moves make no call");
    // A read-only project: Replace all is refused.
    assert_eq!(
        refused(&mut shell, "find.replace_all", json!({})),
        "reason-read-only"
    );
    // The jump.
    let hit = shell.find_state().results().unwrap().hits[0].clone();
    done(&mut shell, "find.jump", json!({}));
    assert_eq!(shell.current_folio(), hit.folio.as_deref());
    assert_eq!(
        state(&shell)["canvas"]["selection"],
        json!([hit.record.to_string()])
    );
    assert_eq!(shell.focus(), Some(Focus::Find), "the pane keeps the focus");
    assert_eq!(state(&shell)["properties"]["title"], hit.subject);
    // Escape: the focus goes back to the canvas.
    done(&mut shell, "ui.dismiss", json!({}));
    assert!(matches!(shell.focus(), Some(Focus::Canvas(_))));
    // Errors.
    done(&mut shell, "ui.focus", json!({"area": "find"}));
    done(&mut shell, "find.option", json!({"option": "regex", "on": true}));
    done(&mut shell, "find.text", json!({"text": "(Spare"}));
    done(&mut shell, "find.run", json!({}));
    let st = state(&shell);
    // In words, never the parser's own text.
    assert_eq!(
        st["find"]["error"],
        "The regular expression cannot be used. Check the brackets, repeats and escapes, or make it simpler."
    );
    assert!(shell.describe().contains("find error \""), "{}", shell.describe());
    // The same error in the Dutch window, whole.
    assert!(strings::set_locale("nl"));
    done(&mut shell, "find.run", json!({}));
    let dutch = state(&shell)["find"]["error"].clone();
    assert!(strings::set_locale("en"));
    assert_eq!(
        dutch,
        "De reguliere expressie is niet bruikbaar. Controleer de haakjes, herhalingen en escapetekens, of maak de expressie eenvoudiger."
    );
    done(&mut shell, "find.option", json!({"option": "regex", "on": false}));
    done(&mut shell, "find.folios", json!({"folios": ["999"]}));
    done(&mut shell, "find.run", json!({}));
    // Find's sentence is the page jump's: one key, the typed folio quoted.
    assert_eq!(state(&shell)["find"]["error"], "No page has the folio “999”.");
    assert!(strings::set_locale("nl"));
    done(&mut shell, "find.run", json!({}));
    let dutch = state(&shell)["find"]["error"].clone();
    assert!(strings::set_locale("en"));
    assert_eq!(dutch, "Geen pagina heeft het folio “999”.");
    // In selection with nothing selected.
    done(&mut shell, "select.set", json!({"ids": []}));
    done(
        &mut shell,
        "find.option",
        json!({"option": "in_selection", "on": true}),
    );
    assert_eq!(
        refused(&mut shell, "find.run", json!({})),
        "reason-find-no-selection"
    );
    // Close.
    done(&mut shell, "find.close", json!({}));
    assert!(!shell.find_shown());
    assert_eq!(state(&shell)["find"], Value::Null);
    assert_eq!(
        shell.dispatch("find.run", &json!({})),
        Outcome::refused(key!("reason-no-find"))
    );
    shell.shutdown();
}

/// FR6: the describe lines of the find pane; Escape on a replace card closes it.
#[test]
fn the_describe_lines_of_find() {
    let tmp = Tmp::new("find-fr6");
    let mut shell = spare_on_201(&tmp);
    let d = shell.describe();
    assert!(
        d.contains(
            "find \"Spare\" replace \"Reserve\" regex off case off word off scope function_text folios \"201\" results 2"
        ),
        "{d}"
    );
    let hit = &shell.find_state().results().unwrap().hits[0];
    let line = format!(
        "  result 1 folio \"{}\" cell \"{}\" \"{}\" \"Function text\" \"Spare\" -> \"Reserve\"",
        hit.folio.as_deref().unwrap(),
        hit.cell.as_deref().unwrap(),
        hit.subject
    );
    assert!(d.contains(&line), "{line}\n{d}");
    assert!(d.contains("  focus result 1"), "{d}");
    done(&mut shell, "find.replace_all", json!({}));
    let with_card = shell.describe();
    assert!(
        with_card.contains("card ready \"fields.set_many\" targets 2 changes 2"),
        "{with_card}"
    );
    // A selection change keeps the replace card (it is the find pane's, not the grid's).
    done(&mut shell, "select.set", json!({"refs": ["tag:-101F1"]}));
    assert_eq!(state(&shell)["card"]["origin"], "find");
    done(&mut shell, "ui.focus", json!({"area": "find"}));
    // Escape on the replace card closes it; the next gives the focus back.
    done(&mut shell, "ui.dismiss", json!({}));
    assert_eq!(state(&shell)["card"], Value::Null);
    assert_eq!(shell.focus(), Some(Focus::Find));
    done(
        &mut shell,
        "find.option",
        json!({"option": "in_selection", "on": true}),
    );
    done(&mut shell, "select.set", json!({"refs": ["tag:-101F1"]}));
    done(&mut shell, "find.fields", json!({"fields": []}));
    done(&mut shell, "find.run", json!({}));
    let all = shell.describe();
    assert!(
        all.contains("selection on scope function_text tag property text part_number"),
        "{all}"
    );
    shell.shutdown();
}

/// Closing the pane, and resetting the workspace (the schematic layout has no find pane), drop the pane's replace card:
/// no pane draws it, so `preview.apply` (Ctrl+Enter in the property grid) must not be able to apply a replace the user
/// cannot see.
#[test]
fn closing_the_find_pane_or_resetting_the_workspace_drops_its_replace_card() {
    for action in ["find.close", "view.workspace_reset"] {
        let tmp = Tmp::new("find-close-card");
        let mut shell = spare_on_201(&tmp);
        done(&mut shell, "find.replace_all", json!({}));
        assert_eq!(state(&shell)["card"]["origin"], "find", "{action}");
        let rev = shell.revision();
        done(&mut shell, action, json!({}));
        assert!(!shell.find_shown(), "{action}");
        assert_eq!(state(&shell)["card"], Value::Null, "{action}");
        // Nothing is left for the grid's Apply to commit.
        let _ = shell.dispatch("preview.apply", &json!({}));
        assert_eq!(shell.revision(), rev, "{action}: no replace is applied unseen");
        shell.shutdown();
    }
}

/// The card's `changes` counts the hits a replace changes, not every hit with a replacement: the lamp -102E1 is given
/// the function text "Spare" too, and after 102's text is "Reserve", the regular expression `^(Spare|Reserve)` finds
/// it as well, and the card counts only the Spare ones of 201.
#[test]
fn the_card_counts_only_the_hits_that_change() {
    let tmp = Tmp::new("find-card-changes");
    let mut shell = writable(&tmp, "102");
    done(
        &mut shell,
        "command.run",
        json!({"cmd": "fields.set", "params": {"kind": "device", "targets": [{"ref": "tag:-102E1"}],
            "path": "function_text", "value": "Spare"}}),
    );
    spare(&mut shell, &["102"], "Reserve");
    let first = results(&shell);
    assert!(first > 0);
    done(&mut shell, "find.replace_all", json!({}));
    done(&mut shell, "preview.apply", json!({}));
    done(&mut shell, "find.option", json!({"option": "regex", "on": true}));
    done(
        &mut shell,
        "find.option",
        json!({"option": "match_case", "on": true}),
    );
    done(&mut shell, "find.text", json!({"text": "^(Spare|Reserve)"}));
    done(&mut shell, "find.folios", json!({"folios": ["102", "201"]}));
    done(&mut shell, "find.run", json!({}));
    let all = results(&shell);
    assert!(all > first, "the Reserve text of 102 is found as well: {all}");

    done(&mut shell, "find.replace_all", json!({}));
    assert_eq!(state(&shell)["card"]["changes"], all - first);
    shell.shutdown();
}

/// The card's records are those its preview changes: a lamp whose function text and technical value are both replaced
/// is two results on one record, not on two (the command has one entry per field).
#[test]
fn the_card_counts_the_records_not_the_entries() {
    let tmp = Tmp::new("find-card-records");
    let mut shell = writable(&tmp, "102");
    done(&mut shell, "select.set", json!({"refs": ["tag:-102E1"]}));
    for (path, value) in [
        ("function_text", json!("Spare")),
        ("tech_data", json!([{"key": "curve", "value": "Spare"}])),
    ] {
        done(
            &mut shell,
            "command.run",
            json!({"cmd": "fields.set", "params": {"kind": "device", "targets": [{"ref": "tag:-102E1"}],
                "path": path, "value": value}}),
        );
    }
    done(&mut shell, "find.open_replace", json!({}));
    done(&mut shell, "find.text", json!({"text": "Spare"}));
    done(&mut shell, "find.replacement", json!({"text": "Reserve"}));
    done(
        &mut shell,
        "find.fields",
        json!({"fields": ["function_text", "property"]}),
    );
    done(&mut shell, "find.folios", json!({"folios": []}));
    done(
        &mut shell,
        "find.option",
        json!({"option": "in_selection", "on": true}),
    );
    done(&mut shell, "find.run", json!({}));
    assert_eq!(results(&shell), 2);
    done(&mut shell, "find.replace_all", json!({}));
    let card = &state(&shell)["card"];
    assert_eq!(card["changes"], 2, "the results");
    assert_eq!(card["targets"], 1, "the records");
    // One item is said in the singular, as the window shows the line.
    let line = ew_viewmodel::script::card_summary(&shell).expect("the card's line");
    assert!(line.starts_with("2 results on 1 item · "), "{line}");
    shell.shutdown();
}
