// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The property grid through the shell on temporary copies of the sample (acceptance checks PG3, PG4,
//! PG6, PG7, the view-model half of PG8, PG10's transcript and describe members, and the model half of PG11's exact
//! counts): `‹varies›`, one commit per edit and one undo step, the wire overrides with their chips, the terminals' part
//! in one command with the toast, the edit policy with the card and its stale rule, the editors' refusals and the
//! read-only rules.

use crate::common;
use ew_viewmodel::key;
use ew_viewmodel::shell::parts::dialogs::PartsDialog;

use common::{Tmp, done, failed, refused, state};
use ew_viewmodel::properties::{Provenance, RowValue, find_row};
use ew_viewmodel::shell::{Mode, Outcome, ShellModel};
use serde_json::{Value, json};

/// A 24 V control wire of folio 102, from -102F1 to the strip -X1021, by its ends.
const W29: &str = "wire:-102F1:2 -> -X1021:1/a";

/// A headless shell with a writable copy of the sample on `folio`.
fn writable(tmp: &Tmp, folio: &str) -> ShellModel {
    tmp.sample_in(Mode::Headless, true, folio)
}

/// The value text of row `key`.
fn text(shell: &ShellModel, key: &str) -> String {
    let sheet = shell.property_grid().sheet().expect("a sheet");
    let (_, row) = find_row(sheet, key).unwrap_or_else(|| panic!("no row {key}"));
    match &row.value {
        RowValue::One { text, .. } => text.clone(),
        RowValue::Absent => String::new(),
        other => format!("{other:?}"),
    }
}

fn provenance(shell: &ShellModel, key: &str) -> Provenance {
    let sheet = shell.property_grid().sheet().expect("a sheet");
    find_row(sheet, key)
        .unwrap_or_else(|| panic!("no row {key}"))
        .1
        .provenance
        .clone()
}

fn steps(shell: &ShellModel) -> usize {
    shell.recorded_commands().len()
}

#[test]
fn varies_one_commit_per_edit_and_escape_reverts() {
    let tmp = Tmp::new("props-pg3");
    let mut shell = writable(&tmp, "101");
    assert!(shell.properties_shown(), "the Schematic workspace has the grid");
    done(
        &mut shell,
        "select.set",
        json!({"refs": ["tag:-101F1", "tag:-102F1"]}),
    );
    let sheet = shell.property_grid().sheet().unwrap();
    assert_eq!(sheet.sections[0].kind, "device");
    assert_eq!(sheet.sections[0].targets.len(), 2);
    let (_, parts) = find_row(sheet, "device/parts").unwrap();
    assert!(
        matches!(parts.value, RowValue::Varies { count: 2, .. }),
        "{:?}",
        parts.value
    );
    let st = state(&shell);
    assert_eq!(st["properties"]["title"], "2 devices");
    assert_eq!(st["properties"]["kinds"]["device"], 2);
    // One device: typing commits nothing, Enter commits one fields.set, one undo step.
    done(&mut shell, "select.set", json!({"refs": ["tag:-101F1"]}));
    done(&mut shell, "props.focus", json!({}));
    let rev = shell.revision();
    let before = steps(&shell);
    let old = text(&shell, "device/function_text");
    done(&mut shell, "props.edit", json!({"row": "device/function_text"}));
    done(&mut shell, "props.input", json!({"text": "24 V distribution"}));
    assert_eq!(shell.revision(), rev, "keystrokes alone commit nothing");
    let st = state(&shell);
    assert_eq!(st["properties"]["editing"], "device/function_text");
    assert_eq!(st["properties"]["buffer"], "24 V distribution");
    // Escape reverts.
    done(&mut shell, "ui.dismiss", json!({}));
    assert!(shell.property_grid().edit().is_none());
    assert_eq!(text(&shell, "device/function_text"), old);
    assert_eq!(shell.revision(), rev);
    done(&mut shell, "props.edit", json!({"row": "device/function_text"}));
    done(&mut shell, "props.input", json!({"text": "24 V distribution"}));
    done(&mut shell, "props.commit", json!({}));
    assert_eq!(steps(&shell), before + 1);
    assert_eq!(shell.recorded_commands().last().unwrap().cmd, "fields.set");
    assert_eq!(text(&shell, "device/function_text"), "24 V distribution");
    assert!(shell.toast().is_none(), "one target: no toast");
    done(&mut shell, "edit.undo", json!({}));
    assert_eq!(text(&shell, "device/function_text"), old);
    shell.shutdown();
}

#[test]
fn a_wire_override_and_its_reset() {
    let tmp = Tmp::new("props-pg4");
    let mut shell = writable(&tmp, "102");
    done(&mut shell, "select.set", json!({"refs": [W29]}));
    assert_eq!(text(&shell, "connection/derived.csa"), "2.5 mm²");
    assert_eq!(
        ew_viewmodel::properties::chip_text(&provenance(&shell, "connection/derived.csa")),
        "computed · potential 24V/102F1:2 · protected by -102F1, rated 16 A · IEC 60204-1:2016 Table 6, method B2, \
         PVC-insulated copper, 40 °C"
    );
    let before = steps(&shell);
    done(
        &mut shell,
        "props.action",
        json!({"row": "connection/derived.csa", "action": "override"}),
    );
    assert_eq!(shell.property_grid().edit().unwrap().buffer, "2.5 mm²");
    done(&mut shell, "props.input", json!({"text": "1.0"}));
    done(&mut shell, "props.commit", json!({}));
    assert_eq!(steps(&shell), before + 1);
    assert_eq!(text(&shell, "connection/derived.csa"), "1 mm²");
    assert_eq!(
        ew_viewmodel::properties::chip_text(&provenance(&shell, "connection/derived.csa")),
        "overridden · override (CDP)"
    );
    done(
        &mut shell,
        "props.action",
        json!({"row": "connection/derived.csa", "action": "reset"}),
    );
    assert_eq!(steps(&shell), before + 2);
    assert_eq!(text(&shell, "connection/derived.csa"), "2.5 mm²");
    assert!(matches!(
        provenance(&shell, "connection/derived.csa"),
        Provenance::Derived { .. }
    ));
    done(&mut shell, "edit.undo", json!({}));
    assert_eq!(text(&shell, "connection/derived.csa"), "1 mm²");
    done(&mut shell, "edit.undo", json!({}));
    assert_eq!(text(&shell, "connection/derived.csa"), "2.5 mm²");
    shell.shutdown();
}

/// `props.set` on a plain wire's derived cross-section does what its Override does (FT-2138): the value becomes the
/// wire's override in one step, never a refusal in a cable's words.
#[test]
fn props_set_on_a_wires_derived_value_overrides_it() {
    let tmp = Tmp::new("props-set-derived");
    let mut shell = writable(&tmp, "102");
    done(&mut shell, "select.set", json!({"refs": [W29]}));
    let before = steps(&shell);
    done(
        &mut shell,
        "props.set",
        json!({"row": "connection/derived.csa", "value": "1.0"}),
    );
    assert_eq!(steps(&shell), before + 1);
    assert_eq!(text(&shell, "connection/derived.csa"), "1 mm²");
    assert_eq!(
        ew_viewmodel::properties::chip_text(&provenance(&shell, "connection/derived.csa")),
        "overridden · override (CDP)"
    );
    shell.shutdown();
}

/// The references of -X1021's 8 terminals (the sample's script numbers them 1 to 8).
fn terminals() -> Vec<String> {
    (1..=8).map(|i| format!("tag:-X1021:{i}")).collect()
}

#[test]
fn a_strips_terminals_get_a_part_in_one_command() {
    let tmp = Tmp::new("props-pg6");
    let mut shell = writable(&tmp, "102");
    done(&mut shell, "select.set", json!({"refs": terminals()}));
    let sheet = shell.property_grid().sheet().unwrap();
    assert_eq!(sheet.sections.len(), 1);
    assert_eq!(sheet.sections[0].targets.len(), 8);
    // Enter on the Part row opens the part dialog for the eight (doc 07 §5.11); the part is chosen there (a part number
    // of the project other than the terminals' own).
    let current = text(&shell, "device/parts[0].part");
    let other = if current.starts_with("EW-GEN-TRM-1") {
        "EW-GEN-TRM-2"
    } else {
        "EW-GEN-TRM-1"
    };
    let before = steps(&shell);
    done(&mut shell, "props.focus", json!({}));
    done(&mut shell, "props.edit", json!({"row": "device/parts[0].part"}));
    assert!(
        matches!(
            shell.dialog(),
            Some(ew_viewmodel::shell::Dialog::Parts(PartsDialog::PartChoose(_)))
        ),
        "the part dialog"
    );
    done(&mut shell, "part.pick", json!({ "part": other }));
    assert_eq!(steps(&shell), before + 1, "one part.assign");
    let step = shell.recorded_commands().last().unwrap();
    assert_eq!(step.cmd, "part.assign");
    assert_eq!(
        step.params["devices"].as_array().map(Vec::len),
        Some(8),
        "{}",
        step.params
    );
    assert!(text(&shell, "device/parts[0].part").starts_with(other));
    // One Undo takes the eight back.
    done(&mut shell, "edit.undo", json!({}));
    assert_eq!(text(&shell, "device/parts[0].part"), current);
    shell.shutdown();
}

/// G-PP triage row 10: a step that leaves a preview card open says so in its transcript line, with the card's own
/// summary; the step after Cancel carries none.
#[test]
fn a_step_that_leaves_a_card_names_it_in_pending() {
    let tmp = Tmp::new("props-pending");
    let mut shell = writable(&tmp, "102");
    done(
        &mut shell,
        "select.set",
        json!({"refs": ["tag:-101F1", "tag:-102F1"]}),
    );
    let run = |shell: &mut ShellModel, n: usize, action: &str, params: Value| -> Value {
        let step = ew_viewmodel::script::Step {
            line: n,
            action: action.to_owned(),
            params,
        };
        let r = ew_viewmodel::script::run_step(shell, &mut ew_viewmodel::script::NoExtension, n, &step);
        serde_json::from_str(&r.line).unwrap()
    };
    let line = run(
        &mut shell,
        1,
        "props.set",
        json!({"row": "device/tag.counter", "value": "9"}),
    );
    assert_eq!(line["outcome"], "done");
    let pending = line["pending"].as_str().expect("a pending card");
    assert!(pending.starts_with("2 devices · "), "{pending}");
    assert_eq!(
        ew_viewmodel::script::card_summary(&shell).as_deref(),
        Some(pending)
    );
    let line = run(&mut shell, 2, "preview.cancel", json!({}));
    assert_eq!(line["pending"], Value::Null);
    shell.shutdown();
}

#[test]
fn the_policy_card_and_its_stale_rule() {
    let tmp = Tmp::new("props-pg7");
    let mut shell = writable(&tmp, "102");
    // A tag-counter edit on two devices (on two pages): identifiers on several targets, the card.
    done(
        &mut shell,
        "select.set",
        json!({"refs": ["tag:-101F1", "tag:-102F1"]}),
    );
    let rev = shell.revision();
    done(
        &mut shell,
        "props.set",
        json!({"row": "device/tag.counter", "value": "9"}),
    );
    let card = shell.property_grid().card().expect("a card");
    assert_eq!(card.reason, key!("reason-identifiers"));
    assert_eq!(state(&shell)["card"]["state"], "ready");
    assert_eq!(state(&shell)["card"]["origin"], "properties");
    assert_eq!(state(&shell)["card"]["targets"], 2);
    assert_eq!(shell.revision(), rev, "nothing committed");
    // Cancel leaves the revision.
    done(&mut shell, "preview.cancel", json!({}));
    assert!(shell.property_grid().card().is_none());
    assert_eq!(shell.revision(), rev);
    // Again, and an edit of another member in between: the card is stale; Apply rebuilds it and needs a second Apply.
    done(
        &mut shell,
        "props.set",
        json!({"row": "device/tag.counter", "value": "9"}),
    );
    let before = steps(&shell);
    done(
        &mut shell,
        "command.run",
        json!({"cmd": "fields.set", "params": {"kind": "device", "targets": [{"ref": "tag:-102S1"}],
            "path": "function_text", "value": "x"}}),
    );
    assert_eq!(state(&shell)["card"]["state"], "stale");
    done(&mut shell, "preview.apply", json!({}));
    assert_eq!(steps(&shell), before + 1, "the stale card did not commit");
    assert_eq!(state(&shell)["card"]["state"], "ready", "a fresh card");
    let at = shell.revision();
    done(&mut shell, "preview.apply", json!({}));
    assert_eq!(steps(&shell), before + 2);
    assert_ne!(shell.revision(), at);
    assert!(shell.property_grid().card().is_none());
    assert_eq!(text(&shell, "device/tag.counter"), "9");
    // A card whose member changed meanwhile on a target is refused, the typed text kept.
    done(
        &mut shell,
        "props.set",
        json!({"row": "device/tag.counter", "value": "8"}),
    );
    assert!(shell.property_grid().card().is_some());
    done(
        &mut shell,
        "command.run",
        json!({"cmd": "fields.set", "params": {"kind": "device", "targets": [{"ref": "tag:-102F9"}],
            "path": "tag.counter", "value": 5}}),
    );
    assert_eq!(
        refused(&mut shell, "preview.apply", json!({})),
        "reason-changed-meanwhile"
    );
    assert!(shell.property_grid().card().is_none());
    let st = state(&shell);
    assert_eq!(st["properties"]["error"]["row"], "device/tag.counter");
    assert_eq!(st["properties"]["buffer"], "8");
    done(&mut shell, "props.cancel", json!({}));
    // project.settings.set, a bulk command, commits at once where the field is its whole effect.
    done(&mut shell, "select.set", json!({"ids": []}));
    done(&mut shell, "props.project", json!({}));
    let sheet = shell.property_grid().sheet().unwrap();
    assert_eq!(sheet.sections[0].kind, "project");
    let RowValue::One { json: colour, .. } = &find_row(sheet, "project/settings.colour_profile")
        .unwrap()
        .1
        .value
    else {
        panic!("the sample has a colour profile");
    };
    let colour = colour.clone();
    let mut renamed = colour.clone();
    renamed["name"] = json!({"en": "DBU/WH 24 V (renamed)"});
    done(
        &mut shell,
        "props.set",
        json!({"row": "project/settings.colour_profile", "value": renamed.to_string()}),
    );
    assert!(shell.property_grid().card().is_none());
    assert_eq!(
        shell.recorded_commands().last().unwrap().cmd,
        "project.settings.set"
    );
    assert_eq!(json_of(&shell, "project/settings.colour_profile"), renamed);
    done(&mut shell, "edit.undo", json!({}));
    assert_eq!(json_of(&shell, "project/settings.colour_profile"), colour);
    // A format whose names the check would refuse is refused here as in the wizard and `settings.set`, naming which of
    // the two formats it is and a tag it makes, as `settings.set` does.
    let before = steps(&shell);
    let strip = "{letter}{page}.{counter}";
    let why = failed(
        &mut shell,
        "project.numbering",
        json!({"device_format": "{page}{letter}{counter}", "strip_format": strip}),
    );
    let Some(ew_api::FormatIssue::NotDesignation { sample }) = ew_api::format_issue(strip) else {
        panic!("the check refuses the tags of {strip}");
    };
    let label = ew_viewmodel::strings::text(key!("wizard-field-strip-format"));
    assert!(
        why.contains(label) && why.contains(strip) && why.contains(&sample),
        "{why}"
    );
    assert_eq!(steps(&shell), before);
    // A numbering format that renames devices shows them on the card first.
    done(
        &mut shell,
        "project.numbering",
        json!({"device_format": "{page}-{letter}{counter}", "strip_format": "{letter}{page}{counter}"}),
    );
    let card = shell.property_grid().card().expect("the card");
    assert_eq!(card.reason, key!("wizard-step-numbering"));
    assert!(!shell.preview_pane().tags().is_empty());
    assert_eq!(steps(&shell), before, "nothing applied yet");
    done(&mut shell, "preview.apply", json!({}));
    assert_eq!(steps(&shell), before + 1);
    shell.shutdown();
}

#[test]
fn refusals_notes_and_read_only_rows() {
    let tmp = Tmp::new("props-pg8");
    let mut shell = writable(&tmp, "102");
    done(&mut shell, "select.set", json!({"refs": ["tag:-102S1"]}));
    // A counter collision (-102S2): the command's message names the next free counter.
    let out = shell.dispatch("props.set", &json!({"row": "device/tag.counter", "value": "2"}));
    let Outcome::Failed { message } = out else {
        panic!("{out:?}");
    };
    assert!(message.contains("next free counter"), "{message}");
    assert_eq!(state(&shell)["properties"]["error"]["row"], "device/tag.counter");
    // `1,500` gives two choices; choosing one commits it.
    done(&mut shell, "select.set", json!({"refs": [W29]}));
    done(
        &mut shell,
        "props.action",
        json!({"row": "connection/derived.csa", "action": "override"}),
    );
    done(&mut shell, "props.input", json!({"text": "1,500"}));
    done(&mut shell, "props.commit", json!({}));
    assert_eq!(state(&shell)["properties"]["choices"], 2);
    done(&mut shell, "props.choose", json!({"index": 0}));
    assert_eq!(text(&shell, "connection/derived.csa"), "1.5 mm²");
    // `BR` is refused with the suggestion BN.
    done(
        &mut shell,
        "props.action",
        json!({"row": "connection/derived.colour", "action": "override"}),
    );
    done(&mut shell, "props.input", json!({"text": "BR"}));
    let out = shell.dispatch("props.commit", &Value::Null);
    let Outcome::Failed { message } = out else {
        panic!("{out:?}");
    };
    assert!(message.contains("BN brown"), "{message}");
    done(&mut shell, "props.cancel", json!({}));
    // An identifier with a Cyrillic letter commits with the note.
    done(&mut shell, "select.set", json!({"refs": ["tag:-102F1"]}));
    done(
        &mut shell,
        "props.set",
        json!({"row": "device/process_tag", "value": "P\u{410}1"}),
    );
    assert!(
        shell.property_grid().notes().iter().any(|n| n.contains("U+0410")),
        "{:?}",
        shell.property_grid().notes()
    );
    // The ID row reads its read-only reason ("a row with a read-only reason reads that reason").
    assert_eq!(
        shell.dispatch("props.set", &json!({"row": "device/id", "value": "x"})),
        Outcome::Failed {
            message: "This row identifies the item, so it cannot be edited.".to_owned()
        }
    );
    done(&mut shell, "props.project", json!({}));
    assert_eq!(
        refused(
            &mut shell,
            "props.set",
            json!({"row": "project/settings.checks", "value": "{}"})
        ),
        "reason-human-only"
    );
    shell.shutdown();
}

#[test]
fn the_transcript_and_describe_members() {
    let tmp = Tmp::new("props-pg10");
    let mut shell = writable(&tmp, "101");
    done(&mut shell, "select.set", json!({"refs": ["tag:-101F1"]}));
    let st = state(&shell);
    let p = &st["properties"];
    assert_eq!(p["title"], "-101F1");
    assert_eq!(p["items"], 1);
    assert_eq!(p["sections"][0]["kind"], "device");
    assert_eq!(p["missing"], 0);
    assert_eq!(p["editing"], Value::Null);
    assert_eq!(st["card"], Value::Null);
    assert_eq!(st["toast"], Value::Null);
    let d = shell.describe();
    assert!(d.contains("properties \"-101F1\" items 1 kinds device 1"), "{d}");
    assert!(d.contains("  face device"), "{d}");
    // The rows only a rare case needs wait in More, closed.
    assert!(d.contains("  topic \"More\" closed"), "{d}");
    assert!(
        d.contains("    row \"device/derived.tag\" \"Tag\" \"-101F1\" derived \"numbering scheme “Page-based”\" actions edit freeze"),
        "{d}"
    );
    // No UUID in the new members and lines.
    let props_lines: Vec<&str> = d
        .lines()
        .filter(|l| {
            l.starts_with("properties")
                || l.starts_with("  ") && !l.starts_with("  tab")
                || l.starts_with("card")
        })
        .collect();
    for l in props_lines.iter().filter(|l| l.contains("row \"")) {
        assert!(!looks_like_uuid(l), "{l}");
    }
    assert!(!looks_like_uuid(&st["properties"].to_string()));
    // Open and close a topic: its rows come and go in the text, the state says open or closed. More (closed at first)
    // holds the kind row; the tag is a Key row and stays.
    done(&mut shell, "props.focus", json!({}));
    assert!(!shell.describe().contains("row \"device/kind\""));
    done(
        &mut shell,
        "props.category",
        json!({"category": "more", "expanded": true}),
    );
    let d = shell.describe();
    assert!(d.contains("  topic \"More\" open"), "{d}");
    assert!(d.contains("row \"device/kind\""), "{d}");
    done(
        &mut shell,
        "props.category",
        json!({"category": "more", "expanded": false}),
    );
    let d = shell.describe();
    assert!(d.contains("  topic \"More\" closed"), "{d}");
    assert!(!d.contains("row \"device/kind\""), "{d}");
    assert!(d.contains("row \"device/derived.tag\""), "{d}");
    assert!(d.contains("focus properties"), "{d}");
    // The pane closed: null member and no lines.
    done(&mut shell, "props.show", json!({"on": false}));
    assert_eq!(state(&shell)["properties"], Value::Null);
    assert!(!shell.describe().contains("\nproperties "));
    shell.shutdown();
}

/// Whether a text holds a hyphenated UUID.
fn looks_like_uuid(s: &str) -> bool {
    let b = s.as_bytes();
    (0..b.len().saturating_sub(35)).any(|i| {
        let w = &b[i..i + 36];
        w.iter().enumerate().all(|(k, c)| match k {
            8 | 13 | 18 | 23 => *c == b'-',
            _ => c.is_ascii_hexdigit(),
        })
    })
}

#[test]
fn exact_counts_of_the_grid() {
    let tmp = Tmp::new("props-pg11");
    let mut shell = writable(&tmp, "101");
    let calls = |s: &ShellModel| s.session_calls().property_sheet;
    let n = calls(&shell);
    // A selection change: one sheet.
    done(&mut shell, "select.set", json!({"refs": ["tag:-101F1"]}));
    assert_eq!(calls(&shell), n + 1);
    // Row moves, category toggles, typing, choices and popups: none.
    done(&mut shell, "props.focus", json!({}));
    done(&mut shell, "props.row", json!({"step": 2}));
    done(&mut shell, "props.row", json!({"to": "first"}));
    done(
        &mut shell,
        "props.category",
        json!({"category": "on_page", "expanded": false}),
    );
    done(
        &mut shell,
        "props.category",
        json!({"category": "on_page", "expanded": true}),
    );
    done(&mut shell, "props.edit", json!({"row": "device/function_text"}));
    done(&mut shell, "props.input", json!({"text": "a"}));
    done(&mut shell, "props.input", json!({"text": "ab"}));
    done(&mut shell, "props.cancel", json!({}));
    done(&mut shell, "props.row", json!({"to": "device/function_text"}));
    done(&mut shell, "props.row_menu", json!({}));
    done(&mut shell, "ui.dismiss", json!({}));
    assert_eq!(calls(&shell), n + 1, "no sheet for the grid's own state");
    // A commit: one preview, one run_script (headless), then one sheet.
    let before = shell.session_calls();
    done(
        &mut shell,
        "props.set",
        json!({"row": "device/function_text", "value": "abc"}),
    );
    let after = shell.session_calls();
    assert_eq!(after.preview_with, before.preview_with + 1);
    assert_eq!(after.run_script, before.run_script + 1);
    assert_eq!(after.commit, before.commit);
    assert_eq!(after.property_sheet, before.property_sheet + 1);
    // A focused-page change with an empty selection: one sheet (the page's).
    done(&mut shell, "select.set", json!({"ids": []}));
    let n = calls(&shell);
    done(&mut shell, "page.goto", json!({"folio": "102"}));
    assert_eq!(calls(&shell), n + 1);
    assert_eq!(shell.property_grid().sheet().unwrap().sections[0].kind, "page");
    // The pane closed: no sheet whatever happens.
    done(&mut shell, "props.show", json!({"on": false}));
    let n = calls(&shell);
    done(&mut shell, "page.goto", json!({"folio": "103"}));
    done(&mut shell, "select.set", json!({"refs": ["tag:-101F1"]}));
    assert_eq!(calls(&shell), n);
    shell.shutdown();
}

/// Window check, item 6: a page change leaves the shell's selection alone but the pane shows the page's own sheet, not
/// the header of the records selected on the page it left.
#[test]
fn a_page_change_shows_the_pages_sheet_not_the_old_selection() {
    let tmp = Tmp::new("props-page-change");
    let mut shell = writable(&tmp, "101");
    let ids: Vec<String> = shell
        .canvas()
        .unwrap()
        .page()
        .tables
        .reps
        .iter()
        .take(12)
        .map(|r| r.id.to_string())
        .collect();
    assert_eq!(ids.len(), 12);
    done(&mut shell, "select.set", json!({ "ids": ids }));
    assert_eq!(shell.property_grid().sheet().unwrap().header.items, 12);
    done(&mut shell, "page.goto", json!({"folio": "102"}));
    assert_eq!(shell.selection().items.len(), 12, "the selection survives");
    let sheet = shell.property_grid().sheet().expect("the page's sheet");
    assert_eq!(sheet.sections[0].kind, "page");
    assert_eq!(sheet.header.items, 1, "the page on show");
    shell.shutdown();
}

/// A selection moved to another page stands on it and the pane shows it there, as it shows a selection made there:
/// Move to page and Move to a new page show the page they moved to, with the moved symbol's sheet, not the page's.
#[test]
fn a_selection_moved_to_another_page_shows_there() {
    for to in ["103", "new"] {
        let tmp = Tmp::new("props-moved-selection");
        let mut shell = writable(&tmp, "102");
        let rep = shell
            .canvas()
            .unwrap()
            .page()
            .tables
            .reps
            .iter()
            .find(|r| r.device.is_some())
            .map(|r| r.id.to_string())
            .expect("a symbol of a device");
        done(&mut shell, "select.set", json!({ "ids": [rep] }));
        assert_ne!(shell.property_grid().sheet().unwrap().sections[0].kind, "page");
        done(&mut shell, "edit.move_to_page", json!({ "page": to }));
        done(&mut shell, "preview.apply", json!({}));
        assert_ne!(
            shell.canvas().unwrap().page().folio,
            "102",
            "{to}: the page moved to shows"
        );
        assert!(!shell.selection().items.is_empty(), "{to}");
        let sheet = shell.property_grid().sheet().expect("a sheet");
        assert_ne!(sheet.sections[0].kind, "page", "{to}: the moved symbol's sheet");
        shell.shutdown();
    }
}

/// The HUD's and the status bar's count and the pane name the same selection: the pane shows the selection exactly
/// where the page on show counts it (`canvas_selected`). `true` when it does.
fn counted_as_shown(shell: &ShellModel, how: &str) -> bool {
    let counted = shell.canvas_selected() > 0;
    let sheet = shell.property_grid().sheet().expect("a sheet");
    assert_eq!(
        counted,
        sheet.sections[0].kind != "page",
        "{how}: counted {} on {}, the pane shows {}",
        shell.canvas_selected(),
        shell.canvas().unwrap().page().folio,
        sheet.sections[0].kind
    );
    counted
}

/// For every kind a selection holds (a symbol, a device by its tag, a PLC card's device, a wire, a text, a structure
/// box), made on another page: on a page that draws it the count and the pane both name it, on one that does not
/// neither does (the pane shows the page); a strip and a cable by their tags are counted nowhere, and the pane agrees.
#[test]
fn the_count_and_the_pane_name_the_same_selection_of_every_kind() {
    let tmp = Tmp::new("props-count-agrees");
    let mut shell = writable(&tmp, "102");
    let tables = shell.canvas().unwrap().page().tables.clone();
    let rep = tables
        .reps
        .iter()
        .find(|r| r.device.is_some())
        .expect("a symbol")
        .id;
    let wire = tables.connections[0].id;
    let text = tables.items.first().expect("a text on 102").id;
    let page = tables.page.to_string();
    let outline = [
        (20_000_000, 40_000_000),
        (60_000_000, 40_000_000),
        (60_000_000, 70_000_000),
        (20_000_000, 70_000_000),
    ];
    done(
        &mut shell,
        "command.run",
        json!({"cmd": "box.structure", "params": {"page": page,
            "outline": outline.iter().map(|(x, y)| json!([x, y])).collect::<Vec<_>>(),
            "style": "dotted", "caption": "Counted", "assigns": {}}}),
    );
    let boxed = shell.canvas().unwrap().page().tables.structure_boxes[0].id;
    // A strip and a cable selected by their tags are records that draw nothing of their own (the strip's terminals and
    // the cable's cores are drawn): counted on no page, and the pane agrees.
    for (what, tag, page) in [("a strip", "tag:-X1021", "102"), ("a cable", "tag:-101W1", "101")] {
        done(&mut shell, "page.goto", json!({"folio": "201"}));
        done(&mut shell, "select.set", json!({"refs": [tag]}));
        done(&mut shell, "page.goto", json!({"folio": page}));
        assert!(!counted_as_shown(&shell, &format!("{what} by its tag on {page}")));
    }
    // (what, the selection, the page that draws it, one that does not).
    let kinds = [
        ("a symbol", json!({"ids": [rep.to_string()]}), "102", "103"),
        (
            "a device by its tag",
            json!({"refs": ["tag:-102Q1"]}),
            "103",
            "101",
        ),
        (
            "a PLC card's device",
            json!({"refs": ["tag:-104A1-A1"]}),
            "104",
            "103",
        ),
        ("a wire", json!({"ids": [wire.to_string()]}), "102", "103"),
        ("a text", json!({"ids": [text.to_string()]}), "102", "103"),
        (
            "a structure box",
            json!({"ids": [boxed.to_string()]}),
            "102",
            "103",
        ),
    ];
    for (what, selection, drawn, not) in kinds {
        done(&mut shell, "page.goto", json!({"folio": "201"}));
        done(&mut shell, "select.set", selection);
        done(&mut shell, "page.goto", json!({"folio": drawn}));
        assert!(
            counted_as_shown(&shell, &format!("{what} on {drawn}")),
            "{what}: counted on {drawn}"
        );
        done(&mut shell, "page.goto", json!({"folio": not}));
        assert!(
            !counted_as_shown(&shell, &format!("{what} on {not}")),
            "{what}: not counted on {not}"
        );
    }
    shell.shutdown();
}

/// The stored JSON of row `key`.
fn json_of(shell: &ShellModel, key: &str) -> Value {
    let sheet = shell.property_grid().sheet().expect("a sheet");
    match &find_row(sheet, key)
        .unwrap_or_else(|| panic!("no row {key}"))
        .1
        .value
    {
        RowValue::One { json, .. } => json.clone(),
        RowValue::Absent => Value::Null,
        other => panic!("{key}: {other:?}"),
    }
}

/// A flag set by hand is cleared back to not set: Shielded set on a wire, or on a potential, and cleared again leaves the
/// record as it was before the set, with no `false` and no empty flags.
#[test]
fn a_flag_set_and_cleared_leaves_the_record_as_it_was() {
    let tmp = Tmp::new("props-flag-clear");
    let mut shell = writable(&tmp, "102");
    done(&mut shell, "props.show_advanced", json!({"on": true}));
    for (record, group, flag) in [
        (
            json!({"refs": [W29]}),
            "connection/overrides",
            "connection/overrides.flags.shielded",
        ),
        // The protective earth's definition.
        (
            json!({"ids": ["019b76da-a85b-7000-8000-00000000005b"]}),
            "potential_def/props",
            "potential_def/props.flags.shielded",
        ),
    ] {
        done(&mut shell, "select.set", record);
        let before = json_of(&shell, group);
        done(&mut shell, "props.set", json!({"row": flag, "value": "yes"}));
        assert_eq!(json_of(&shell, flag), json!(true), "{flag}");
        done(
            &mut shell,
            "props.action",
            json!({"row": flag, "action": "clear"}),
        );
        assert_eq!(json_of(&shell, group), before, "{flag}");
    }
    shell.shutdown();
}

/// A party's address line set and cleared again leaves the parties as they were, no empty address behind; a project
/// that holds one already (`"address": {}`) opens with the address not there.
#[test]
fn an_address_line_set_and_cleared_leaves_no_empty_address() {
    let tmp = Tmp::new("props-address-clear");
    let mut shell = writable(&tmp, "101");
    done(&mut shell, "props.show_advanced", json!({"on": true}));
    done(&mut shell, "props.project", json!({}));
    let before = json_of(&shell, "project/parties");
    let city = "project/parties[0].address.city";
    done(&mut shell, "props.set", json!({"row": city, "value": "Delft"}));
    assert_eq!(json_of(&shell, city), json!("Delft"));
    done(
        &mut shell,
        "props.action",
        json!({"row": city, "action": "clear"}),
    );
    assert_eq!(json_of(&shell, "project/parties"), before);
    let project = shell.property_grid().sheet().expect("a sheet").sections[0].targets[0];
    let mut parties = before;
    parties[0]["address"] = json!({});
    done(
        &mut shell,
        "command.run",
        json!({"cmd": "fields.set", "params": {"kind": "project", "targets": [{"ref": format!("id:{project}")}],
            "path": "parties", "value": parties}}),
    );
    done(&mut shell, "file.save", json!({}));
    shell.shutdown();
    let mut shell = writable(&tmp, "101");
    done(&mut shell, "props.show_advanced", json!({"on": true}));
    done(&mut shell, "props.project", json!({}));
    assert_eq!(json_of(&shell, "project/parties")[0]["address"], json!({}));
    let sheet = shell.property_grid().sheet().expect("a sheet");
    let (_, address) = find_row(sheet, "project/parties[0].address").expect("its heading");
    assert_eq!(address.value, RowValue::Absent);
    shell.shutdown();
}

/// A drawn line without a stroke of its own shows its Width under Stroke, and setting it makes the stroke: a person sets
/// a line's width from Properties.
#[test]
fn a_drawn_lines_width_is_set_from_properties() {
    let tmp = Tmp::new("props-stroke");
    let mut shell = writable(&tmp, "102");
    let items = |s: &ShellModel| -> Vec<String> {
        let page = s.canvas().expect("102").page();
        page.tables.items.iter().map(|i| i.id.to_string()).collect()
    };
    let (page, held) = (
        shell.canvas().expect("102").page().tables.page.to_string(),
        items(&shell),
    );
    done(
        &mut shell,
        "command.run",
        json!({"cmd": "item.place", "params": {"page": page, "kind": {"graphic": {"shape": {"line": {
            "a": [10_000_000, 10_000_000], "b": [50_000_000, 10_000_000]
        }}}}}}),
    );
    done(&mut shell, "page.goto", json!({"folio": "102"}));
    let line = items(&shell)
        .into_iter()
        .find(|i| !held.contains(i))
        .expect("the line");
    done(&mut shell, "select.set", json!({ "ids": [line] }));
    let width = "page_item/kind.graphic.stroke.width";
    assert_eq!(json_of(&shell, "page_item/kind.graphic.stroke"), Value::Null);
    // Enter on the Stroke heading goes to its Width, which the face puts in the closed More.
    done(&mut shell, "props.show", json!({"on": true}));
    done(
        &mut shell,
        "props.row",
        json!({"to": "page_item/kind.graphic.stroke"}),
    );
    done(&mut shell, "props.edit", json!({}));
    assert_eq!(shell.properties_row().as_deref(), Some(width));
    done(&mut shell, "props.set", json!({"row": width, "value": "0.5"}));
    assert_eq!(
        json_of(&shell, "page_item/kind.graphic.stroke"),
        json!({"width": 500_000})
    );
    shell.shutdown();
}

/// A multi-language text edits its source language's text inside the object and keeps the other languages;
/// an untouched editor commits nothing (the display text `Hallo [+1]` is never written back).
#[test]
fn a_multilingual_text_keeps_its_other_languages() {
    let tmp = Tmp::new("props-ml");
    let mut shell = writable(&tmp, "101");
    done(
        &mut shell,
        "command.run",
        json!({"cmd": "fields.set", "params": {"kind": "device", "targets": [{"ref": "tag:-101F1"}],
            "path": "function_text", "value": {"de": "Verteilung", "en": "Distribution"}}}),
    );
    done(&mut shell, "select.set", json!({"refs": ["tag:-101F1"]}));
    assert_eq!(text(&shell, "device/function_text"), "Distribution [+1]");
    // The sample's project languages name English as the source.
    let before = steps(&shell);
    done(&mut shell, "props.edit", json!({"row": "device/function_text"}));
    assert_eq!(shell.property_grid().edit().unwrap().buffer, "Distribution");
    done(&mut shell, "props.commit", json!({}));
    assert_eq!(
        steps(&shell),
        before,
        "Enter on an untouched field writes nothing"
    );
    assert_eq!(
        json_of(&shell, "device/function_text"),
        json!({"de": "Verteilung", "en": "Distribution"})
    );
    done(&mut shell, "props.edit", json!({"row": "device/function_text"}));
    done(&mut shell, "props.input", json!({"text": "Distribution 24 V"}));
    done(&mut shell, "props.commit", json!({}));
    assert_eq!(steps(&shell), before + 1);
    assert_eq!(
        json_of(&shell, "device/function_text"),
        json!({"de": "Verteilung", "en": "Distribution 24 V"})
    );
    // An emptied source text removes that language only.
    done(
        &mut shell,
        "props.set",
        json!({"row": "device/function_text", "value": ""}),
    );
    assert_eq!(
        json_of(&shell, "device/function_text"),
        json!({"de": "Verteilung"})
    );
    shell.shutdown();
}

/// Enter on a part row opens the part dialog and Escape writes nothing; the choice editors list their options and
/// pick by the keyboard.
#[test]
fn choice_editors_list_options_and_untouched_rows_write_nothing() {
    let tmp = Tmp::new("props-options");
    let mut shell = writable(&tmp, "101");
    done(&mut shell, "select.set", json!({"refs": ["tag:-101F1"]}));
    let before = steps(&shell);
    done(&mut shell, "props.edit", json!({"row": "device/parts[0].part"}));
    assert!(shell.property_grid().edit().is_none(), "a part is not typed");
    done(&mut shell, "ui.dismiss", json!({}));
    assert_eq!(steps(&shell), before, "Escape in the part dialog commits nothing");
    // The state combo: its four words, Down twice and Enter picks the second.
    done(&mut shell, "props.edit", json!({"row": "device/state"}));
    let options: Vec<String> = shell
        .property_grid()
        .choices()
        .expect("the combo's options")
        .items
        .iter()
        .map(|(t, _)| t.clone())
        .collect();
    // The words, not the stored values.
    assert_eq!(options, ["Used", "Spare", "Reserved", "Not fitted"]);
    let calls = shell.session_calls().field_choices;
    assert!(calls >= 1, "the combo's options are one counted call");
    done(&mut shell, "props.choose", json!({"step": 1}));
    done(&mut shell, "props.choose", json!({"step": 1}));
    assert_eq!(state(&shell)["properties"]["highlight"], 1);
    assert!(
        shell.describe().contains("\"Not fitted\" selected 1"),
        "{}",
        shell.describe()
    );
    assert_eq!(
        shell.session_calls().field_choices,
        calls,
        "moving the highlight calls nothing"
    );
    done(&mut shell, "props.choose", json!({}));
    assert_eq!(text(&shell, "device/state"), "Spare");
    assert_eq!(steps(&shell), before + 1);
    // A slot picker filtered by the typed text, on the location's one row (the derived row stands for its member).
    done(
        &mut shell,
        "props.edit",
        json!({"row": "device/derived.structure.location"}),
    );
    let all = shell.property_grid().choices().expect("the nodes").items.len();
    assert!(all >= 1);
    let d = shell.describe();
    assert!(
        d.contains("  choices \"device/derived.structure.location\""),
        "{d}"
    );
    done(&mut shell, "props.cancel", json!({}));
    shell.shutdown();
}

/// A device's State stands among its Key rows (not hidden in More), and its help names the same values as the combo.
#[test]
fn device_state_stands_in_key_rows_and_help_names_its_values() {
    let tmp = Tmp::new("props-device-state-key");
    let mut shell = writable(&tmp, "101");
    done(&mut shell, "select.set", json!({"refs": ["tag:-101F1"]}));
    let keys = crate::common::topic_keys(&shell, None);
    assert!(
        keys.iter().any(|k| k == "device/state"),
        "device/state should be among the Key rows: {keys:?}"
    );
    let help = ew_viewmodel::strings::text(key!("field-help-device-state"));
    for word in ["Used", "Spare", "Reserved", "Not fitted"] {
        assert!(help.contains(word), "EN help missing {word:?}: {help}");
    }
    done(&mut shell, "view.language", json!({"value": "nl"}));
    let help_nl = ew_viewmodel::strings::text(key!("field-help-device-state"));
    for word in ["Gebruikt", "Reserve", "Gereserveerd", "Niet geplaatst"] {
        assert!(help_nl.contains(word), "NL help missing {word:?}: {help_nl}");
    }
    shell.shutdown();
}

/// A read-only project's rows offer no action; `props.set` is refused.
#[test]
fn a_read_only_project_offers_no_action() {
    let tmp = Tmp::new("props-ro");
    let mut shell = tmp.sample_shell("101");
    done(&mut shell, "select.set", json!({"refs": ["tag:-101F1"]}));
    let sheet = shell.property_grid().sheet().unwrap();
    assert!(sheet.read_only.is_some());
    assert!(
        sheet
            .sections
            .iter()
            .flat_map(|s| &s.rows)
            .all(|r| r.actions.is_empty()),
        "no row offers an action"
    );
    assert!(
        !shell.describe().contains(" actions "),
        "no actions in the describe text"
    );
    assert_eq!(
        refused(
            &mut shell,
            "props.set",
            json!({"row": "device/function_text", "value": "x"})
        ),
        "reason-read-only"
    );
    // "A read-only project keeps `reason-read-only`".
    assert_eq!(
        ew_viewmodel::strings::text(key!("reason-read-only")),
        "The project is open read-only"
    );
    shell.shutdown();
}

/// PG1's wizard-project case: a new project has the five project settings rows with absent values, and a size
/// profile set from the grid commits `project.settings.set` through the card.
#[test]
fn a_new_project_sets_its_size_profile_from_the_grid() {
    let tmp = Tmp::new("props-new");
    let mut shell = tmp.empty_shell(Mode::Headless);
    let dir = tmp.0.join("new.ew");
    done(&mut shell, "file.new", json!({ "dir": dir.to_string_lossy() }));
    done(&mut shell, "props.project", json!({}));
    let sheet = shell.property_grid().sheet().expect("a sheet");
    assert_eq!(sheet.sections[0].kind, "project");
    for member in [
        "numbering",
        "colour_profile",
        "size_profile",
        "xref_format",
        "checks",
    ] {
        let (_, row) = find_row(sheet, &format!("project/settings.{member}"))
            .unwrap_or_else(|| panic!("the row of settings.{member}"));
        if member == "size_profile" || member == "checks" {
            assert_eq!(row.value, RowValue::Absent, "{member}");
        }
    }
    // The sample's size profile, from its project file.
    let sample = std::fs::read_to_string(std::path::Path::new(common::SAMPLE).join("project.jsonl")).unwrap();
    let size = sample
        .lines()
        .map(|l| serde_json::from_str::<Value>(l).unwrap())
        .find(|r| r["$k"] == "project")
        .unwrap()["settings"]["size_profile"]
        .clone();
    done(
        &mut shell,
        "props.set",
        json!({"row": "project/settings.size_profile", "value": size.to_string()}),
    );
    assert!(
        shell.property_grid().card().is_none(),
        "the field is its whole effect"
    );
    assert_eq!(
        shell.recorded_commands().last().unwrap().cmd,
        "project.settings.set"
    );
    assert_eq!(json_of(&shell, "project/settings.size_profile"), size);
    shell.shutdown();
}

/// PG7's bulk rule through the shell: an edit of 501 targets opens the card (`reason-bulk`).
#[test]
fn an_edit_of_501_targets_opens_the_card() {
    use ew_api::{AnyCommand, Session, StoreOptions};
    let tmp = Tmp::new("props-501");
    // A copy of the sample with 501 devices more, made through the session (no hand-edited file).
    let (mut session, _) = Session::open_read_only(std::path::Path::new(common::SAMPLE), "test").unwrap();
    let mut ids: Vec<String> = Vec::new();
    for _ in 0..501 {
        let receipt = session
            .execute(&AnyCommand {
                name: "device.create".into(),
                params: json!({"letter": "K"}),
            })
            .unwrap();
        ids.extend(receipt.created.iter().map(|k| k.1.as_uuid().to_string()));
    }
    ids.truncate(501);
    let dir = tmp.0.join("bulk.ew");
    let mut fresh = Session::new(session.world().model.clone(), Default::default());
    fresh.create(&dir, StoreOptions::new("test")).unwrap();
    fresh.close();
    let mut shell = tmp.empty_shell(Mode::Headless);
    done(&mut shell, "file.open", json!({ "dir": dir.to_string_lossy() }));
    done(&mut shell, "select.set", json!({ "ids": ids }));
    assert_eq!(
        shell.property_grid().sheet().unwrap().sections[0].targets.len(),
        501
    );
    let rev = shell.revision();
    done(
        &mut shell,
        "props.set",
        json!({"row": "device/function_text", "value": "bulk"}),
    );
    let card = shell.property_grid().card().expect("the card");
    assert_eq!(card.reason, key!("reason-bulk"));
    assert_eq!(card.targets, 501);
    assert_eq!(shell.revision(), rev, "nothing committed before Apply");
    done(&mut shell, "preview.cancel", json!({}));
    shell.shutdown();
}

/// FR-UI-044 rule 2 by the settable member: a leaf below an identifier member (`plc_module.start.input` below
/// `plc_module.start`) on several targets opens the card.
#[test]
fn a_leaf_below_an_identifier_member_opens_the_card() {
    let tmp = Tmp::new("props-ident");
    let mut shell = writable(&tmp, "104");
    done(
        &mut shell,
        "select.set",
        json!({"refs": ["tag:-104A1-A1", "tag:-104A1-A2"]}),
    );
    let rev = shell.revision();
    done(
        &mut shell,
        "props.set",
        json!({"row": "device/plc_module.start.input", "value": "\"excluded\""}),
    );
    let card = shell.property_grid().card().expect("the card");
    assert_eq!(card.reason, key!("reason-identifiers"));
    assert_eq!(shell.revision(), rev);
    shell.shutdown();
}

#[test]
fn selected_page_item_properties_refresh_after_edit() {
    use ew_viewmodel::properties::{EditRoute, FieldReadOnly};
    let tmp = Tmp::new("props-page-item");
    let mut shell = writable(&tmp, "101");
    assert!(shell.properties_shown());
    let page = shell.canvas().unwrap().page().tables.page.to_string();
    done(
        &mut shell,
        "command.run",
        json!({"cmd": "item.place", "params": {
            "page": page, "kind": {"free_text": {"text": "40x60", "at": [100_000_000, 100_000_000]}}
        }}),
    );
    let id = shell
        .canvas()
        .unwrap()
        .page()
        .tables
        .items
        .iter()
        .find(|i| i.text.as_deref() == Some("40x60"))
        .unwrap()
        .id;
    let calls = shell.session_calls().property_sheet;
    done(&mut shell, "select.set", json!({"ids": [id.to_string()]}));
    assert_eq!(
        shell.session_calls().property_sheet,
        calls + 1,
        "one selection refresh"
    );
    let selection = shell.selection().clone();
    let sheet = shell.property_grid().sheet().unwrap();
    assert_eq!(sheet.header.items, 1);
    assert_eq!(sheet.missing, 0);
    assert_eq!(sheet.sections.len(), 1);
    assert_eq!(sheet.sections[0].kind, "page_item");
    assert_eq!(sheet.sections[0].targets, [id]);
    assert!(!sheet.sections[0].rows.is_empty());
    for path in ["page", "kind"] {
        assert!(matches!(
            find_row(sheet, &format!("page_item/{path}")).unwrap().1.route,
            EditRoute::ReadOnly(FieldReadOnly::Narrowed { .. })
        ));
    }
    // The narrowed row reads its read-only reason; `kind` is a group header (its members are editable), whose
    // row offers no action of its own.
    let set = |shell: &mut ShellModel, path: &str| {
        shell.dispatch(
            "props.set",
            &json!({"row": format!("page_item/{path}"), "value": "x"}),
        )
    };
    assert_eq!(
        set(&mut shell, "page"),
        Outcome::Failed {
            message: NARROWED.to_owned()
        }
    );
    assert_eq!(
        set(&mut shell, "kind"),
        Outcome::refused(key!("reason-edit-heading"))
    );
    assert_eq!(
        shell.session_calls().property_sheet,
        calls + 1,
        "read-only edits make no query"
    );
    let rev = shell.revision();
    let before = steps(&shell);
    let before_calls = shell.session_calls();
    done(
        &mut shell,
        "props.set",
        json!({"row": "page_item/kind.free_text.text", "value": "Updated"}),
    );
    assert_eq!(shell.revision(), rev.map(|r| r + 1));
    assert_eq!(steps(&shell), before + 1);
    let command = shell.recorded_commands().last().unwrap();
    assert_eq!(command.cmd, "fields.set");
    assert_eq!(command.params["kind"], "page_item");
    assert_eq!(command.params["targets"], json!([id.to_string()]));
    assert_eq!(command.params["path"], "kind.free_text.text");
    assert_eq!(command.params["value"], "Updated");
    let after_calls = shell.session_calls();
    assert_eq!(after_calls.preview_with, before_calls.preview_with + 1);
    assert_eq!(after_calls.run_script, before_calls.run_script + 1);
    assert_eq!(after_calls.commit, before_calls.commit);
    assert_eq!(after_calls.property_sheet, calls + 2, "one revision refresh");
    assert_eq!(text(&shell, "page_item/kind.free_text.text"), "Updated");
    assert_eq!(
        shell
            .canvas()
            .unwrap()
            .page()
            .tables
            .items
            .iter()
            .find(|i| i.id == id)
            .unwrap()
            .text
            .as_deref(),
        Some("Updated")
    );
    assert_eq!(shell.selection(), &selection);
    done(&mut shell, "edit.undo", json!({}));
    assert_eq!(text(&shell, "page_item/kind.free_text.text"), "40x60");
    assert_eq!(
        shell
            .canvas()
            .unwrap()
            .page()
            .tables
            .items
            .iter()
            .find(|i| i.id == id)
            .unwrap()
            .text
            .as_deref(),
        Some("40x60")
    );
    assert_eq!(shell.property_grid().sheet().unwrap().sections[0].targets, [id]);
    assert_eq!(shell.property_grid().sheet().unwrap().missing, 0);
    assert_eq!(shell.session_calls().property_sheet, calls + 3);
    assert_eq!(shell.selection(), &selection);
    shell.shutdown();
}

/// A selected terminal lists its connection points under Properties ▸ Connection points, editable for one
/// device (showing the pin designation) and merged read-only labels over several devices.
#[test]
fn a_terminal_lists_its_connection_point_labels() {
    let tmp = Tmp::new("props-ft512");
    let mut shell = writable(&tmp, "101");
    done(&mut shell, "select.set", json!({"refs": ["tag:-X1011:L1"]}));
    assert_eq!(text(&shell, "device/derived.cp[0]"), "1");
    assert_eq!(text(&shell, "device/derived.cp[1]"), "2");
    assert_eq!(
        ew_viewmodel::properties::chip_text(&provenance(&shell, "device/derived.cp[0]")),
        "computed · function definition"
    );
    let d = shell.describe();
    // A device picked in a navigator: its own points, under Connection points, closed at first.
    assert!(
        d.contains("  topic \"Connection points\" closed \"1 · 2\""),
        "{d}"
    );
    done(
        &mut shell,
        "props.category",
        json!({"category": "connection_points", "expanded": true}),
    );
    let d = shell.describe();
    assert!(
        d.contains("    row \"device/derived.cp[0]\" \"Pin 1\" \"1\" derived \"function definition\""),
        "{d}"
    );
    // Editable for one device: Edit action is offered.
    let sheet = shell.property_grid().sheet().unwrap();
    let (_, row) = find_row(sheet, "device/derived.cp[1]").unwrap();
    assert!(row.actions.contains(&ew_viewmodel::properties::RowAction::Edit));
    // Two terminals: the n-th rows merge read-only.
    done(
        &mut shell,
        "select.set",
        json!({"refs": ["tag:-X1011:L1", "tag:-X1011:L2"]}),
    );
    let sheet = shell.property_grid().sheet().unwrap();
    let (_, row) = find_row(sheet, "device/derived.cp[0]").unwrap();
    assert!(row.actions.is_empty());
    assert!(
        matches!(&row.value, RowValue::Varies { count: 2, texts } if texts == &["-X1011:L1/a", "-X1011:L2/a"]),
        "{:?}",
        row.value
    );
    // A breaker's CPs.
    done(&mut shell, "select.set", json!({"refs": ["tag:-101F1"]}));
    let sheet = shell.property_grid().sheet().unwrap();
    let labels: Vec<String> = sheet.sections[0]
        .rows
        .iter()
        .filter(|r| r.key.starts_with("device/derived.cp["))
        .map(|r| match &r.value {
            RowValue::One { text, .. } => text.clone(),
            other => format!("{other:?}"),
        })
        .collect();
    assert!(!labels.is_empty());
    assert!(labels.iter().all(|l| !l.is_empty()), "{labels:?}");
    shell.shutdown();
}

/// In a Dutch window a placed device's connection points are labelled in Dutch ("Aansluitpunt 1"),
/// never the English "Pin 1".
#[test]
fn a_dutch_window_labels_the_connection_points_in_dutch() {
    let tmp = Tmp::new("props-ft1531");
    let mut shell = writable(&tmp, "101");
    done(&mut shell, "view.language", json!({"value": "nl"}));
    done(&mut shell, "select.set", json!({"refs": ["tag:-101F1"]}));
    done(
        &mut shell,
        "props.category",
        json!({"category": "connection_points", "expanded": true}),
    );
    let label = |shell: &ShellModel| {
        let d = shell.describe();
        let line = d
            .lines()
            .find(|l| l.trim_start().starts_with("row \"device/derived.cp[0]\" "))
            .unwrap_or_else(|| {
                panic!(
                    "no first connection point row:
{d}"
                )
            })
            .trim_start()
            .to_owned();
        line.split('"').nth(3).unwrap_or_default().to_owned()
    };
    assert_eq!(label(&shell), "Aansluitpunt 1");
    assert!(!shell.describe().contains("Pin 1"));
    done(&mut shell, "view.language", json!({"value": "en"}));
    assert_eq!(label(&shell), "Pin 1");
    shell.shutdown();
}

/// `select.set` takes a bare tag as the page prints it, a terminal as `TAG:pin` included, and selects the
/// same record as `tag:<tag>`; a tag no device prints fails with a sentence that lists the reference forms.
#[test]
fn select_set_takes_a_bare_tag() {
    let tmp = Tmp::new("props-ft544");
    let mut shell = writable(&tmp, "101");
    done(&mut shell, "select.set", json!({"refs": ["-101F1", "-X1021:5"]}));
    let bare = shell.property_grid().sheet().unwrap().sections.len();
    let st = state(&shell);
    done(
        &mut shell,
        "select.set",
        json!({"refs": ["tag:-101F1", "tag:-X1021:5"]}),
    );
    assert_eq!(state(&shell)["properties"], st["properties"]);
    assert!(bare >= 1);
    match shell.dispatch("select.set", &json!({"refs": ["-999Z9"]})) {
        Outcome::Failed { message } => {
            assert!(message.contains("no device has this tag"), "{message}");
        }
        other => panic!("{other:?}"),
    }
}

/// A wire's Key rows hold "Wire annotation" (`overrides.show_marker`) right after the cross-section and the
/// colour; switching the marker mode to explicit reports how many wires have an annotation.
#[test]
fn wire_marker_beside_colour_and_the_mode_switch_counts_markers() {
    let tmp = Tmp::new("props-ft554");
    let mut shell = writable(&tmp, "102");
    done(&mut shell, "select.set", json!({"refs": [W29]}));
    let keys = crate::common::topic_keys(&shell, None);
    let colour = keys
        .iter()
        .position(|k| *k == "connection/derived.colour")
        .unwrap();
    assert_eq!(keys[colour - 1], "connection/derived.csa", "{keys:?}");
    assert_eq!(keys[colour + 1], "connection/overrides.show_marker", "{keys:?}");
    assert_eq!(
        ew_viewmodel::strings::field_label("connection", "overrides.show_marker"),
        "Wire annotation"
    );
    // The explicit mode marks the connections with an explicit cross-section or colour, and says how many.
    done(&mut shell, "project.marker_mode", json!({"mode": "explicit"}));
    let explicit = shell.toast().unwrap().text.clone();
    assert!(
        explicit.ends_with(" wires have an annotation.") || explicit == "1 wire has an annotation.",
        "{explicit}"
    );
    // The same mode again commits nothing and still reports the count.
    let rev = shell.revision();
    done(&mut shell, "project.marker_mode", json!({"mode": "explicit"}));
    assert_eq!(shell.revision(), rev);
    assert_eq!(shell.toast().unwrap().text, explicit);
    // No markers: says so, in the plural.
    done(&mut shell, "project.marker_mode", json!({"mode": "none"}));
    assert_eq!(shell.toast().unwrap().text, "0 wires have an annotation.");
    // Every wire: a count above one, in the plural.
    done(&mut shell, "project.marker_mode", json!({"mode": "all"}));
    let all = shell.toast().unwrap().text.clone();
    assert!(
        all.ends_with(" wires have an annotation.") && !all.starts_with("0 "),
        "{all}"
    );
}

/// Insert, Delete and Alt+Up or Alt+Down stand on every row of the grid: on a row that is no list they say so in words,
/// and on a list another place sets (the project's parties, set in the title block's fields) they name that place
/// (FT-2527); neither says only that the action does not apply.
#[test]
fn insert_on_a_row_says_why_it_adds_no_item() {
    let tmp = Tmp::new("props-list-insert");
    let mut shell = writable(&tmp, "102");
    done(&mut shell, "select.set", json!({"refs": ["tag:-102F1"]}));
    let insert =
        |shell: &mut ShellModel, row: &str| shell.dispatch("props.list", &json!({"row": row, "op": "add"}));
    assert_eq!(
        insert(&mut shell, "device/function_text"),
        Outcome::refused(key!("reason-not-a-list"))
    );
    done(&mut shell, "props.project", json!({}));
    let Outcome::Failed { message } = insert(&mut shell, "project/parties") else {
        panic!("the parties are set elsewhere")
    };
    assert!(message.contains("Title block fields"), "{message}");
}

/// "in an editable project, for a row refused an action: a derived row (`is_derived`) reads
/// `reason-row-computed`; a row with a read-only reason reads that reason: identity, narrowed, command, human-only,
/// no command, generated; an editable row that does not offer the action reads a new key". Each text whole.
#[test]
fn a_refused_row_action_names_why_the_row_refuses_it() {
    let tmp = Tmp::new("props-refusal-reasons");
    let mut shell = writable(&tmp, "102");
    let failed = |message: &str| Outcome::Failed {
        message: message.to_owned(),
    };
    let action = |shell: &mut ShellModel, row: &str, action: &str| {
        shell.dispatch("props.action", &json!({"row": row, "action": action}))
    };
    done(&mut shell, "select.set", json!({"refs": ["tag:-102F1"]}));
    // An editable row that does not offer Reset or Override says why in its own words (FT-2527).
    assert_eq!(
        action(&mut shell, "device/function_text", "reset"),
        Outcome::refused(key!("reason-reset-no-override"))
    );
    assert_eq!(
        ew_viewmodel::strings::text(key!("reason-reset-no-override")),
        "This value has no override to reset"
    );
    assert_eq!(
        action(&mut shell, "device/function_text", "override"),
        Outcome::refused(key!("reason-override-not-derived"))
    );
    // The identity row reads its read-only reason.
    assert_eq!(
        action(&mut shell, "device/id", "edit"),
        failed("This row identifies the item, so it cannot be edited.")
    );
    // A derived row is computed.
    done(&mut shell, "select.set", json!({"refs": [W29]}));
    assert_eq!(
        action(&mut shell, "connection/derived.potential", "edit"),
        Outcome::refused(key!("reason-row-computed"))
    );
    assert_eq!(
        ew_viewmodel::strings::text(key!("reason-row-computed")),
        "This value is computed from the drawing. It cannot be edited here."
    );
    // A row a command of its own changes reads that reason.
    assert_eq!(
        action(&mut shell, "connection/a", "edit"),
        failed("This row is changed with the canvas.")
    );
    shell.shutdown();
}

/// Each key typed on a row that cannot be edited is refused again; the window says why once, under the row (a toast
/// apiece stood fourteen deep for one Label), and the line goes when the cursor leaves the row. A script still gets
/// the refusal.
#[test]
fn keys_typed_on_a_computed_row_are_refused_once_under_the_row() {
    let tmp = Tmp::new("props-typed-computed");
    let mut shell = writable(&tmp, "102");
    done(&mut shell, "select.set", json!({"refs": [W29]}));
    done(&mut shell, "props.focus", json!({}));
    let row = "connection/derived.potential";
    done(&mut shell, "props.row", json!({"to": row}));
    for key in ["n", "o", "t", "e"] {
        let out = shell.run_said(
            Some("props.input"),
            |s| s.dispatch("props.input", &json!({"text": key})),
            |r| r == row,
        );
        assert_eq!(out, Outcome::refused(key!("reason-row-computed")));
    }
    assert!(
        shell.notifications().visible().is_empty(),
        "no toast: the refusal stands under the row"
    );
    let (under, why) = shell.property_grid().error().expect("the reason under the row");
    assert_eq!(under, row);
    assert_eq!(why, ew_viewmodel::strings::text(key!("reason-row-computed")));
    done(&mut shell, "props.row", json!({"step": -1}));
    assert_eq!(shell.property_grid().error(), None, "it goes with the cursor");
    shell.shutdown();
}

/// A script's `step` near `i64::MAX` with the cursor past row 0 stops at the last row (no
/// overflow).
#[test]
fn a_huge_properties_step_stops_at_the_last_row() {
    let tmp = Tmp::new("props-ft1347");
    let mut shell = writable(&tmp, "101");
    done(&mut shell, "select.set", json!({"refs": ["tag:-101F1"]}));
    done(&mut shell, "props.focus", json!({}));
    done(&mut shell, "props.row", json!({"to": "last"}));
    let last = shell.properties_row();
    assert!(last.is_some());
    done(&mut shell, "props.row", json!({"to": "first"}));
    done(&mut shell, "props.row", json!({"step": 1}));
    assert_ne!(shell.properties_row(), last, "the cursor is on row 1");
    done(&mut shell, "props.row", json!({"step": i64::MAX}));
    assert_eq!(shell.properties_row(), last);
    shell.shutdown();
}

/// A representation's position reads in millimetres with its grid cell, never in nanometres;
/// with one decimal and the project's decimal separator.
#[test]
fn a_representations_position_reads_in_millimetres_with_its_cell() {
    let tmp = Tmp::new("props-ft1043");
    let mut shell = writable(&tmp, "102");
    let rep = shell
        .canvas()
        .unwrap()
        .page()
        .tables
        .reps
        .iter()
        .find(|r| r.symbol_key == "ew.iec.mcb-1p@qet10")
        .expect("-102F1's MCB")
        .id;
    done(&mut shell, "select.set", json!({"ids": [rep.to_string()]}));
    let sheet = shell.property_grid().sheet().expect("a sheet");
    let (_, row) = find_row(sheet, "representation/pos").expect("the position row");
    assert_eq!(
        ew_viewmodel::properties::value_text(row),
        "102-B1 · x 29.1 y 26.5 mm"
    );
    shell.shutdown();
    // The project's decimal comma (no command sets it: the company-standard wizard writes it).
    let file = tmp.sample_copy().join("project.jsonl");
    let jsonl = std::fs::read_to_string(&file).unwrap();
    assert!(jsonl.contains("\"decimal_separator\":\"point\""));
    std::fs::write(
        &file,
        jsonl.replace(
            "\"decimal_separator\":\"point\"",
            "\"decimal_separator\":\"comma\"",
        ),
    )
    .unwrap();
    let mut shell = writable(&tmp, "102");
    done(&mut shell, "select.set", json!({"ids": [rep.to_string()]}));
    assert_eq!(text(&shell, "representation/pos"), "102-B1 · x 29,1 y 26,5 mm");

    shell.shutdown();
}

/// The refusal of a page item's narrowed row, whole.
const NARROWED: &str = "This row cannot be edited: it cannot be moved to another page, so delete it and place it on the other page.";

/// The project's Control voltage is a row to type in, not one answering "No command edits this row yet". It takes a
/// voltage now (and Rated consumption a current), another unit and a
/// text without one refused in words.
#[test]
fn the_projects_control_voltage_takes_a_voltage() {
    let tmp = Tmp::new("pf7-voltage");
    let mut shell = writable(&tmp, "101");
    done(&mut shell, "props.project", json!({}));
    done(
        &mut shell,
        "props.set",
        json!({"row": "project/control_voltage", "value": "24 V"}),
    );
    assert_eq!(text(&shell, "project/control_voltage"), "24 V");
    done(
        &mut shell,
        "props.set",
        json!({"row": "project/rated_consumption", "value": "16 A"}),
    );
    assert_eq!(text(&shell, "project/rated_consumption"), "16 A");
    for typed in ["20 A", "24 V DC"] {
        let out = shell.dispatch(
            "props.set",
            &json!({"row": "project/control_voltage", "value": typed}),
        );
        assert!(matches!(out, Outcome::Failed { .. }), "{typed}: {out:?}");
        assert_eq!(text(&shell, "project/control_voltage"), "24 V", "{typed}");
    }
    let message = |shell: &mut ShellModel, typed: &str| match shell.dispatch(
        "props.set",
        &json!({"row": "project/control_voltage", "value": typed}),
    ) {
        Outcome::Failed { message } => message,
        other => panic!("{typed}: {other:?}"),
    };
    assert_eq!(
        message(&mut shell, "20 A"),
        "a control voltage is in volts. Enter it as 24 V."
    );
    // As a panel builder writes it: the DC is no part of the value, and the refusal says so.
    assert!(
        message(&mut shell, "24 V DC").contains("type only the number and the unit, such as 24 V"),
        "{}",
        message(&mut shell, "24 V DC")
    );
    shell.shutdown();
}

/// The same run: no row of Properties may answer that no command edits it. Every record of the sample, a few of each
/// kind, and the project: a row offered for editing has a command, and a row typed into without one says what its
/// value is.
#[test]
fn no_row_of_properties_answers_that_no_command_edits_it() {
    fn records(dir: &std::path::Path, out: &mut Vec<(String, String)>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                records(&path, out);
            } else if path.extension().is_some_and(|x| x == "jsonl") {
                for line in std::fs::read_to_string(&path).unwrap().lines() {
                    let Ok(v) = serde_json::from_str::<Value>(line) else {
                        continue;
                    };
                    if let (Some(kind), Some(id)) = (v["$k"].as_str(), v["id"].as_str()) {
                        out.push((kind.to_owned(), id.to_owned()));
                    }
                }
            }
        }
    }
    let tmp = Tmp::new("pf7-rows");
    let mut shell = writable(&tmp, "101");
    let mut all = Vec::new();
    records(&tmp.sample_copy(), &mut all);
    let mut per_kind: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    let mut problems = std::collections::BTreeSet::new();
    let mut walk = |shell: &ShellModel| {
        let Some(sheet) = shell.property_grid().sheet() else {
            return;
        };
        for section in &sheet.sections {
            for row in &section.rows {
                let offered = row.actions.contains(&ew_viewmodel::properties::RowAction::Edit);
                if offered && !row.route.is_editable() {
                    problems.insert(format!("{}: offered for typing without a command", row.key));
                }
                let refusal = ew_viewmodel::properties::refusal_text(sheet, section, row);
                if refusal.is_some_and(|r| r.contains("No command edits")) {
                    problems.insert(format!("{}: answers that no command edits it", row.key));
                }
            }
        }
    };
    done(&mut shell, "props.project", json!({}));
    walk(&shell);
    for (kind, id) in all {
        let seen = per_kind.entry(kind).or_default();
        *seen += 1;
        if *seen > 12 || shell.dispatch("select.set", &json!({"ids": [id]})) != Outcome::Done {
            continue;
        }
        walk(&shell);
    }
    assert!(problems.is_empty(), "{problems:#?}");
    shell.shutdown();
}

/// A new Rail fixing that puts a moved hole of Rail 1 elsewhere opens the card of `project.settings.set`, which lists
/// the reset choice before Apply (doc 12 §10.3); Apply resets it in the same step.
#[test]
fn a_changed_fixing_lists_the_reset_holes_on_its_card_before_apply() {
    let tmp = Tmp::new("props-fixing");
    let mut shell = writable(&tmp, "902");
    let rail = shell
        .panel_tables()
        .expect("902's panel tables")
        .carriers
        .iter()
        .find(|c| c.label.english() == "Rail 1")
        .expect("Rail 1")
        .id;
    // Rail 1's second fixing hole (235 mm along its 470 mm) moved by 5 mm.
    done(
        &mut shell,
        "command.run",
        json!({"cmd": "layout.hole_choice", "params": {"carrier": rail.to_string(), "index": 1,
            "offset": [5_000_000, 0]}}),
    );
    let steps_before = steps(&shell);
    done(&mut shell, "props.project", json!({}));
    done(
        &mut shell,
        "props.set",
        json!({"row": "project/settings.workshop.rail_fixing.pitch", "value": "200"}),
    );
    assert_eq!(
        shell.property_grid().card().expect("the card").reason,
        key!("reason-bulk-command")
    );
    let notices = shell.preview_pane().notice_words();
    assert!(
        notices
            .iter()
            .any(|n| n.starts_with("1 moved or omitted hole on rail 1 is reset")),
        "{notices:?}"
    );
    assert_eq!(steps(&shell), steps_before, "nothing applied yet");
    done(&mut shell, "preview.apply", json!({}));
    assert_eq!(steps(&shell), steps_before + 1, "one step");
    assert_eq!(
        text(&shell, "project/settings.workshop.rail_fixing.pitch"),
        "200 mm"
    );
    shell.shutdown();
}

/// A rail or duct fixing pitch below 1 mm is refused in words where the value enters, while 1 mm is accepted.
#[test]
fn a_fixing_pitch_below_one_millimetre_is_refused() {
    let tmp = Tmp::new("props-fixing-pitch-min");
    let mut shell = writable(&tmp, "101");
    done(&mut shell, "props.project", json!({}));
    for row in [
        "project/settings.workshop.rail_fixing.pitch",
        "project/settings.workshop.duct_fixing.pitch",
    ] {
        for bad in ["0.5", "0.001"] {
            let Outcome::Failed { message } = shell.dispatch("props.set", &json!({"row": row, "value": bad}))
            else {
                panic!("{row}: {bad} mm must be refused");
            };
            assert_eq!(
                message,
                format!("{bad} mm is not a valid distance between fixing holes. Enter at least 1 mm."),
                "{row}: unexpected English refusal"
            );
        }
        done(&mut shell, "view.language", json!({"value": "nl"}));
        let Outcome::Failed { message } = shell.dispatch("props.set", &json!({"row": row, "value": "0.5"}))
        else {
            panic!("{row}: 0.5 mm must be refused in Dutch");
        };
        assert_eq!(
            message,
            "0.5 mm is geen geldige afstand tussen bevestigingsgaten. Voer minstens 1 mm in."
        );
        done(&mut shell, "view.language", json!({"value": "en"}));
        done(&mut shell, "props.set", json!({"row": row, "value": "1"}));
        assert_eq!(text(&shell, row), "1 mm");
    }
    shell.shutdown();
}

/// The company's notice edited in Properties is one edit: it commits at once and Ctrl+Z takes it back, as the panel
/// builder's name beside it (it opened a card that needed a second Apply).
#[test]
fn the_notice_commits_at_once_as_every_row() {
    let tmp = Tmp::new("props-notice");
    let mut shell = writable(&tmp, "101");
    done(&mut shell, "props.project", json!({}));
    let old = text(&shell, "project/[ew.company].notice");
    let before = steps(&shell);
    done(
        &mut shell,
        "props.set",
        json!({"row": "project/[ew.company].notice", "value": "Property of the workshop"}),
    );
    assert!(shell.property_grid().card().is_none());
    assert_eq!(steps(&shell), before + 1);
    assert_eq!(
        text(&shell, "project/[ew.company].notice"),
        "Property of the workshop"
    );
    done(&mut shell, "edit.undo", json!({}));
    assert_eq!(text(&shell, "project/[ew.company].notice"), old);
    shell.shutdown();
}

/// A card that another selection takes away says in a toast that nothing was changed (it went without a word).
#[test]
fn a_card_left_without_apply_says_nothing_was_changed() {
    let tmp = Tmp::new("props-card-left");
    let mut shell = writable(&tmp, "902");
    let rail = shell
        .panel_tables()
        .expect("902's panel tables")
        .carriers
        .iter()
        .find(|c| c.label.english() == "Rail 1")
        .expect("Rail 1")
        .id;
    done(
        &mut shell,
        "command.run",
        json!({"cmd": "layout.hole_choice", "params": {"carrier": rail.to_string(), "index": 1,
            "offset": [5_000_000, 0]}}),
    );
    done(&mut shell, "props.project", json!({}));
    let before = steps(&shell);
    done(
        &mut shell,
        "props.set",
        json!({"row": "project/settings.workshop.rail_fixing.pitch", "value": "200"}),
    );
    assert!(shell.property_grid().card().is_some());
    done(&mut shell, "select.set", json!({"refs": ["tag:-101F1"]}));
    assert!(shell.property_grid().card().is_none());
    assert_eq!(steps(&shell), before);
    assert!(
        shell
            .notifications()
            .entries()
            .any(|e| e.text.ends_with("was closed without Apply. Nothing was changed.")),
        "the toast says so"
    );
    shell.shutdown();
}

/// Every thing a page offers to Select has its sheet: on each page of the sample, one entity of each kind the page
/// draws (a symbol, a wire, a placement, a rail, a hole by hand, a gland, a legend, …), clicked alone, shows its rows,
/// never "Object no longer exists".
#[test]
fn every_thing_a_page_offers_to_select_has_its_sheet() {
    let tmp = Tmp::new("sheet-of-every-pick");
    let mut s = tmp.sample_in(Mode::Headless, false, "101");
    let folios: Vec<String> = s.page_rows().iter().map(|r| r.folio.clone()).collect();
    let mut gone = Vec::new();
    for folio in folios {
        done(&mut s, "page.goto", json!({ "folio": folio }));
        let Some(c) = s.canvas() else { continue };
        let page = c.page();
        let mut kinds = Vec::new();
        let picks: Vec<_> = common::entity_points(c)
            .into_iter()
            .filter_map(|(e, p)| {
                let kind = ew_viewmodel::tools::page_entity_kind(page, e);
                (!kinds.contains(&kind)).then(|| {
                    kinds.push(kind);
                    (kind, p)
                })
            })
            .collect();
        for (kind, p) in picks {
            done(&mut s, "select.set", json!({"ids": []}));
            common::click(&mut s, p, json!({}));
            if s.selection().items.is_empty() {
                continue;
            }
            let sheet = s.property_grid().sheet().expect("a sheet");
            if sheet.missing > 0 {
                gone.push(format!("{folio}: {kind:?}"));
            }
        }
    }
    assert!(gone.is_empty(), "selected without a sheet: {gone:?}");
    s.shutdown();
}

/// Renaming an auxiliary contact's connection points (`1` -> `1.1` via `function/derived.cp[0]` and `2` ->
/// `1-1` via `cp.rename`) updates `Function.cp_overrides`, preserves `unused`, clears duplicate pin notes, resets cleanly
/// via `RowAction::Reset`, and undoes in one step.
#[test]
fn aux_contact_cp_rename_updates_overrides_preserves_unused_and_undoes() {
    use ew_viewmodel::properties::{Provenance, RowAction};
    let tmp = Tmp::new("props-gap2-cp-rename");
    let mut shell = writable(&tmp, "101");
    done(
        &mut shell,
        "page.new",
        json!({"folio": "199", "title": "Contacts"}),
    );
    done(&mut shell, "page.goto", json!({"folio": "199"}));
    done(
        &mut shell,
        "place.pick",
        json!({"symbol": "ew.iec.contact-no@qet10", "letter": "K"}),
    );
    let p1 = {
        let sn = &shell.canvas().unwrap().page().snapper;
        sn.page_to_sheet((sn.page_of_index(10), sn.page_of_index(10)))
    };
    let at1 = common::at(p1, json!({"alt": true}));
    done(&mut shell, "canvas.press", at1.clone());
    done(&mut shell, "canvas.release", at1);
    done(&mut shell, "ui.dismiss", json!({}));
    let rep1 = shell.canvas().unwrap().page().tables.reps[0].clone();
    let tag = shell
        .canvas()
        .unwrap()
        .page()
        .tables
        .cps
        .iter()
        .find(|c| c.rep == rep1.id)
        .unwrap()
        .label
        .rsplit_once(':')
        .unwrap()
        .0
        .to_owned();
    done(
        &mut shell,
        "place.pick",
        json!({"symbol": "ew.iec.contact-no@qet10", "device": tag}),
    );
    let p2 = {
        let sn = &shell.canvas().unwrap().page().snapper;
        sn.page_to_sheet((sn.page_of_index(16), sn.page_of_index(10)))
    };
    let at2 = common::at(p2, json!({"alt": true}));
    done(&mut shell, "canvas.press", at2.clone());
    done(&mut shell, "canvas.release", at2);
    done(&mut shell, "ui.dismiss", json!({}));
    let rep2 = shell
        .canvas()
        .unwrap()
        .page()
        .tables
        .reps
        .iter()
        .find(|r| r.id != rep1.id)
        .unwrap()
        .clone();
    let fn2 = rep2.functions[0];
    done(&mut shell, "select.set", json!({"ids": [rep2.id.to_string()]}));
    // It came in with free pins; the first contact's are typed on it.
    for (idx, pin) in [(0, "13"), (1, "14")] {
        done(
            &mut shell,
            "cp.rename",
            json!({"function": fn2.to_string(), "idx": idx, "designation": pin}),
        );
    }
    let sheet = shell.property_grid().sheet().expect("contact sheet");
    let (_, row0) = find_row(sheet, "function/derived.cp[0]").expect("cp[0]");
    assert!(row0.note.is_some(), "duplicate pin note before rename");
    let orig0 = text(&shell, "function/derived.cp[0]");

    done(
        &mut shell,
        "cp.unused",
        json!({"function": fn2.to_string(), "idx": 0, "unused": true}),
    );
    assert!(shell.cp_unused(fn2, 0));

    // Rename pin 0 -> "1.1" via properties row edit; unused must stay true.
    done(
        &mut shell,
        "props.set",
        json!({"row": "function/derived.cp[0]", "value": "1.1"}),
    );
    assert!(shell.cp_unused(fn2, 0), "unused must survive designation rename");
    assert!(matches!(
        provenance(&shell, "function/derived.cp[0]"),
        Provenance::Overridden { .. }
    ));
    assert!(text(&shell, "function/derived.cp[0]").starts_with("1.1"));

    // Rename pin 1 -> "1-1" via cp.rename command; duplicate notes clear on both pins.
    done(
        &mut shell,
        "cp.rename",
        json!({"function": fn2.to_string(), "idx": 1, "designation": "1-1"}),
    );
    let sheet = shell.property_grid().sheet().expect("updated contact sheet");
    let (_, r0) = find_row(sheet, "function/derived.cp[0]").unwrap();
    let (_, r1) = find_row(sheet, "function/derived.cp[1]").unwrap();
    assert!(
        r0.note.is_none() && r1.note.is_none(),
        "duplicate notes should clear: {:?} {:?}",
        r0.note,
        r1.note
    );
    assert!(matches!(r1.provenance, Provenance::Overridden { .. }));
    assert_eq!(text(&shell, "function/derived.cp[1]"), "1-1");

    // Reset cp[0] via RowAction::Reset: clears override designation cleanly while preserving unused, and undoes in 1 step.
    assert!(r0.actions.contains(&RowAction::Reset));
    let rev_before_reset = shell.revision();
    done(
        &mut shell,
        "props.action",
        json!({"row": "function/derived.cp[0]", "action": "reset"}),
    );
    assert_eq!(
        shell.revision(),
        rev_before_reset.map(|r| r + 1),
        "reset is 1 step"
    );
    assert!(shell.cp_unused(fn2, 0), "unused survives reset of designation");
    assert!(text(&shell, "function/derived.cp[0]").starts_with(&orig0));
    done(&mut shell, "edit.undo", json!({}));
    assert_eq!(shell.revision(), rev_before_reset.map(|r| r + 2));
    assert!(shell.cp_unused(fn2, 0));
    assert!(text(&shell, "function/derived.cp[0]").starts_with("1.1"));
    shell.shutdown();
}

/// A colour's choices name each colour under its code in the window's language ("BK" over "black", over "zwart" in
/// Dutch), as its refusal does ("BN brown"): a code alone is not a colour a person reads.
#[test]
fn a_colours_choices_name_each_colour_under_its_code() {
    let tmp = Tmp::new("props-colour-names");
    let mut shell = writable(&tmp, "102");
    done(&mut shell, "select.set", json!({"refs": [W29]}));
    let named = |s: &ShellModel| -> Vec<String> {
        let c = s.property_grid().choices().expect("the colours");
        (c.items.iter().zip(&c.details))
            .map(|((code, _), name)| format!("{code} {name}"))
            .collect()
    };
    done(
        &mut shell,
        "props.action",
        json!({"row": "connection/derived.colour", "action": "override"}),
    );
    assert!(
        named(&shell).contains(&"BK black".to_owned()),
        "{:?}",
        named(&shell)
    );
    done(&mut shell, "props.cancel", json!({}));
    done(&mut shell, "view.language", json!({"value": "nl"}));
    done(
        &mut shell,
        "props.action",
        json!({"row": "connection/derived.colour", "action": "override"}),
    );
    assert!(
        named(&shell).contains(&"BK zwart".to_owned()),
        "{:?}",
        named(&shell)
    );
    shell.shutdown();
}

/// A refusal under a row follows a switch of the language, as the row's words do: it is not dropped, leaving the
/// typed value without its reason, nor left in the language the window left.
#[test]
fn a_refusal_under_a_row_follows_the_language() {
    let tmp = Tmp::new("props-error-language");
    let mut shell = writable(&tmp, "102");
    done(&mut shell, "select.set", json!({"refs": [W29]}));
    done(
        &mut shell,
        "props.action",
        json!({"row": "connection/derived.colour", "action": "override"}),
    );
    done(&mut shell, "props.input", json!({"text": "pinkish"}));
    let out = shell.dispatch("props.commit", &Value::Null);
    assert!(matches!(out, Outcome::Failed { .. }), "{out:?}");
    let error = |s: &ShellModel| s.property_grid().error().map(|(_, m)| m);
    let english = error(&shell).expect("the refusal under the row");
    done(&mut shell, "view.language", json!({"value": "nl"}));
    let dutch = error(&shell).expect("the refusal under the row after the switch");
    assert_ne!(dutch, english);
    done(&mut shell, "view.language", json!({"value": "en"}));
    assert_eq!(error(&shell), Some(english));
    shell.shutdown();
}
