// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Through the text interface: two copies of the sample, P1 holding
//! FX-MCB-1PN 1.0.0 on -101F1 and P2 holding 1.0.1 (a description change, a patch), each in its own shell over one user
//! library "Fixture parts". The library is written by the parts import into a library (`catalog::import_into_library`),
//! the second version by the same import bumped, so the viewmodel's tests name no schema type. -101F1 copied in P1 and
//! pasted in P2 opens the paste choice card (`reason-paste-versions`): Use the project's copy is one `edit.paste` with
//! `adapt` and one undo step, Update the project's copy is disabled. Pasted the other way, Update the project's copy
//! opens `library.update`'s card and its Apply arms the paste again: two commands, two undo steps.

use crate::common;

use std::path::{Path, PathBuf};

use common::{Tmp, at, done, refused};
use ew_api::catalog::{self, ColumnMap, Limits};
use ew_api::library::{LibraryTiers, Registry};
use ew_viewmodel::shell::CardOrigin;
use ew_viewmodel::shell::{Mode, Outcome, ShellConfig, ShellModel};
use serde_json::json;

fn tiers(root: &Path) -> LibraryTiers {
    LibraryTiers {
        system: Vec::new(),
        community: root.join("data").join("packs"),
        company: Vec::new(),
        user: root.join("data").join("libraries"),
        cache: root.join("cache"),
    }
}

/// The fixture's parts table: FX-MCB-1PN by the manufacturer Fixture, with `description`.
fn table(root: &Path, description: &str) -> PathBuf {
    let path = root.join("fixture-parts.csv");
    std::fs::write(
        &path,
        format!("Maker,Order code,Text,Category\nFixture,FX-MCB-1PN,{description},device\n"),
    )
    .unwrap();
    path
}

fn map() -> ColumnMap {
    ColumnMap::new(
        None,
        [
            ("manufacturer", "Maker"),
            ("part_number", "Order code"),
            ("description", "Text"),
            ("kind", "Category"),
        ],
    )
    .unwrap()
}

/// Writes FX-MCB-1PN into the user library "Fixture parts" (created on the first call): `bump` writes a changed
/// description as the next patch version.
fn publish(t: &LibraryTiers, root: &Path, description: &str, bump: bool) {
    let mut reg = Registry::open(t).unwrap();
    let lib = match reg.libraries().into_iter().find(|l| l.key == "fixture") {
        Some(l) => l.id,
        None => reg
            .create(
                &t.user.join("fixture.ewlib"),
                "fixture",
                "Fixture parts",
                "CC0-1.0",
            )
            .unwrap(),
    };
    let input = catalog::read_input(&table(root, description), &Limits::default()).unwrap();
    catalog::import_into_library(
        &mut reg,
        lib,
        &input,
        &map(),
        "2026-10-31".parse().ok(),
        bump,
        false,
    )
    .unwrap();
}

/// A headless shell with the tiers `t` and a writable copy of the sample named `copy`, on folio 101.
fn shell_with(tmp: &Tmp, copy: &str, t: &LibraryTiers) -> ShellModel {
    let dir = tmp.0.join(copy);
    common::copy_dir(Path::new(common::SAMPLE), &dir);
    let config = ShellConfig::in_dir(&tmp.0.join(format!("config-{copy}")), "0.0.0-test")
        .with_libraries(Some(t.clone()));
    let mut shell = ShellModel::new(Mode::Headless, config);
    done(
        &mut shell,
        "file.open",
        json!({"dir": dir.to_string_lossy(), "read_only": false}),
    );
    done(&mut shell, "page.goto", json!({"folio": "101"}));
    shell
}

/// A shell whose -101F1 uses FX-MCB-1PN as the library holds it now (its first use replaced through the part dialog).
fn holding(tmp: &Tmp, copy: &str, t: &LibraryTiers) -> ShellModel {
    let mut s = shell_with(tmp, copy, t);
    done(&mut s, "select.set", json!({"refs": ["tag:-101F1"]}));
    done(&mut s, "part.choose", json!({"use": 0}));
    done(&mut s, "part.pick", json!({"part": "FX-MCB-1PN (Fixture)"}));
    s
}

/// -101F1's representation on the page shown, selected; its page position.
fn select_f55(s: &mut ShellModel) -> (i64, i64) {
    done(s, "select.set", json!({"refs": ["tag:-101F1"]}));
    let dev = s.selection().items[0].0;
    let rep = s
        .canvas()
        .unwrap()
        .page()
        .tables
        .reps
        .iter()
        .find(|r| r.device == Some(dev))
        .expect("-101F1 is drawn on 101")
        .clone();
    done(s, "select.set", json!({"ids": [rep.id.to_string()]}));
    rep.pos
}

/// -101F1 copied in `from`: the clipboard text and -101F1's position.
fn copy_f55(from: &mut ShellModel) -> (String, (i64, i64)) {
    let pos = select_f55(from);
    done(from, "edit.copy", json!({}));
    (from.clipboard().text().unwrap().to_owned(), pos)
}

/// The QET grid step in nm (rounded): a sheet offset that moves the snapped anchor by one step.
const STEP: i64 = 2_645_833;

/// Places the armed paste tool six grid steps below `pos` and commits.
fn place(s: &mut ShellModel, pos: (i64, i64)) {
    assert_eq!(s.tool().name(), "paste");
    let p = s.canvas().unwrap().page().snapper.page_to_sheet(pos);
    let target = (p.0, p.1 + 6 * STEP);
    done(s, "canvas.pointer", at(target, json!({})));
    done(s, "canvas.press", at(target, json!({})));
}

fn card_lines(s: &ShellModel) -> Vec<String> {
    s.describe()
        .lines()
        .map(str::trim_start)
        .filter(|l| l.starts_with("card ") || l.starts_with("conflict ") || l.starts_with("choice "))
        .map(str::to_owned)
        .collect()
}

/// A paste (or Apply on the card) that waits for the choice: refused with `reason-paste-versions`; the reason as given.
#[track_caller]
fn waits_for_the_choice(outcome: Outcome) -> ew_api::Text {
    match outcome {
        Outcome::Refused { reason } if reason.key() == "reason-paste-versions" => reason,
        other => panic!("a paste that waits for the choice: {other:?}"),
    }
}

fn commands(s: &ShellModel) -> Vec<String> {
    s.recorded_commands().iter().map(|c| c.cmd.clone()).collect()
}

/// The held FX-MCB-1PN as a copy of -101F1 carries it (the `$lib` line of its part): its copy ID and version. Copies -101F1
/// (the clipboard and the selection change).
fn held_mcb(s: &mut ShellModel) -> (String, String) {
    let (text, _) = copy_f55(s);
    text.lines()
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
        .filter_map(|v| v.get("$lib").cloned())
        .find(|d| d["part_number"] == "FX-MCB-1PN")
        .map(|d| {
            (
                d["id"].as_str().unwrap().to_owned(),
                d["version"].as_str().unwrap().to_owned(),
            )
        })
        .expect("-101F1's fragment carries FX-MCB-1PN")
}

fn held_version(s: &mut ShellModel) -> String {
    held_mcb(s).1
}

#[test]
fn the_paste_choice_in_the_shell() {
    let tmp = Tmp::new("paste-choice");
    let t = tiers(&tmp.0);
    publish(&t, &tmp.0, "MCB 1P+N C10", false);
    let mut p1 = holding(&tmp, "p1", &t);
    publish(&t, &tmp.0, "MCB 1P+N C10 new text", true);
    let mut p2 = holding(&tmp, "p2", &t);
    assert_eq!(held_version(&mut p1), "1.0.0");
    assert_eq!(held_version(&mut p2), "1.0.1");
    let copy = held_mcb(&mut p2).0;

    // P1 → P2: the choice card; the pasted version is older.
    let (text, pos) = copy_f55(&mut p1);
    let steps = commands(&p2).len();
    waits_for_the_choice(p2.dispatch("edit.paste_clip", &json!({ "text": text })));
    assert_ne!(p2.tool().name(), "paste", "no paste tool before the choice");
    // The prompt is short, since the card holds the choice; the HUD shows the same text.
    let prompt = "Another version of FX-MCB-1PN (Fixture) is in the project. Choose in the card below";
    assert_eq!(p2.status_fields(false)[0], prompt);
    assert_eq!(ew_viewmodel::command_bar::hud(&p2).prompt, prompt);
    let card = p2.property_grid().card().expect("the choice card");
    assert!(matches!(card.origin, CardOrigin::PasteVersions(_)));
    let lines = card_lines(&p2);
    assert!(lines[0].starts_with("card failed \"edit.paste\" "), "{lines:?}");
    assert!(lines[0].ends_with(" paste"), "{lines:?}");
    assert_eq!(
        lines[1..],
        [
            "conflict \"FX-MCB-1PN (Fixture)\" project \"1.0.1\" fragment \"1.0.0\" patch",
            "choice adapt enabled",
            "choice update disabled: \"The pasted version is not newer than the project's\"",
        ]
    );
    // The card's row says the change size in words; the describe line keeps the class word.
    let CardOrigin::PasteVersions(choice) = &p2.property_grid().card().unwrap().origin else {
        unreachable!()
    };
    assert_eq!(
        ew_viewmodel::properties::PasteChoice::conflict_text(&choice.conflicts[0]),
        "FX-MCB-1PN (Fixture): this project 1.0.1, pasted 1.0.0, a data change"
    );
    // Apply is not a choice; Update is disabled with its reason.
    assert_eq!(
        refused(&mut p2, "preview.apply", json!({})),
        "reason-paste-versions"
    );
    assert_eq!(
        refused(&mut p2, "paste.resolve", json!({"choice": "update"})),
        "reason-paste-update-older"
    );
    // Use the project's copy: one edit.paste with adapt, one undo step.
    assert!(p2.preview_shown(), "the choice card opens the Preview tab");
    done(&mut p2, "paste.resolve", json!({"choice": "adapt"}));
    assert!(p2.property_grid().card().is_none(), "the card closes");
    // The tab the card opened closes with it.
    assert!(!p2.preview_shown(), "the Preview tab closes with the card");
    place(&mut p2, pos);
    assert_eq!(commands(&p2).len(), steps + 1, "one command");
    let last = p2.recorded_commands().last().unwrap().clone();
    assert_eq!(last.cmd, "edit.paste");
    assert_eq!(last.params["adapt"], json!([copy]));
    assert_eq!(held_version(&mut p2), "1.0.1", "the project's copy stays");
    let reps = p2.canvas().unwrap().page().tables.reps.len();
    done(&mut p2, "edit.undo", json!({}));
    assert_eq!(
        p2.canvas().unwrap().page().tables.reps.len(),
        reps - 1,
        "one undo step removes the paste"
    );

    // P2 → P1: the pasted version is newer; Update the project's copy, then the paste.
    let (text, pos) = copy_f55(&mut p2);
    let steps = commands(&p1).len();
    waits_for_the_choice(p1.dispatch("edit.paste_clip", &json!({ "text": text })));
    let lines = card_lines(&p1);
    assert_eq!(
        lines[1..],
        [
            "conflict \"FX-MCB-1PN (Fixture)\" project \"1.0.0\" fragment \"1.0.1\" patch",
            "choice adapt enabled",
            "choice update enabled",
        ]
    );
    done(&mut p1, "paste.resolve", json!({"choice": "update"}));
    let card = p1.property_grid().card().expect("the update card");
    assert!(matches!(card.origin, CardOrigin::PasteUpdate { .. }));
    assert_eq!(card.preview.name, "library.update");
    assert_eq!(commands(&p1).len(), steps, "nothing committed before Apply");
    // The HUD's prompt follows the card: the update card's own, not the choice's.
    assert_eq!(
        ew_viewmodel::command_bar::hud(&p1).prompt,
        "Apply the update in the card below. Pasting then continues"
    );
    done(&mut p1, "preview.apply", json!({}));
    assert_eq!(held_version(&mut p1), "1.0.1");
    assert!(
        !p1.preview_shown(),
        "the tab the choice card opened closes after the update card's Apply"
    );
    assert!(
        !ew_viewmodel::command_bar::hud(&p1).prompt.contains("card below"),
        "the paste tool's own prompt after Apply"
    );
    place(&mut p1, pos);
    assert_eq!(
        commands(&p1)[steps..],
        ["library.update", "edit.paste"],
        "two commands"
    );
    assert!(
        p1.recorded_commands()
            .last()
            .unwrap()
            .params
            .get("adapt")
            .is_none()
    );
    done(&mut p1, "edit.undo", json!({}));
    assert_eq!(held_version(&mut p1), "1.0.1", "the paste is its own undo step");
    done(&mut p1, "edit.undo", json!({}));
    assert_eq!(held_version(&mut p1), "1.0.0", "two undo steps");
    // Cancel on the update card closes the tab the choice card opened and ends its prompt.
    waits_for_the_choice(p1.dispatch("edit.paste_clip", &json!({ "text": text })));
    done(&mut p1, "paste.resolve", json!({"choice": "update"}));
    assert!(p1.preview_shown());
    done(&mut p1, "preview.cancel", json!({}));
    assert!(p1.property_grid().card().is_none());
    assert!(!p1.preview_shown(), "Cancel closes the tab");
    assert!(!ew_viewmodel::command_bar::hud(&p1).prompt.contains("card below"));
    // Without a choice card, paste.resolve is refused.
    assert_eq!(
        refused(&mut p1, "paste.resolve", json!({"choice": "adapt"})),
        "reason-no-paste-choice"
    );
    p1.shutdown();
    p2.shutdown();
}

/// What the open paste card says, worded now: its summary line, the notices of the Preview tab, and the choice card's
/// rows and the reasons of the choices it disables.
fn paste_card_said(p: &ShellModel) -> Vec<String> {
    use ew_viewmodel::properties::PasteChoice;
    let mut out = vec![ew_viewmodel::script::card_summary(p).expect("the card's line")];
    out.extend(p.preview_pane().notices().iter().map(|n| n.text()));
    if let CardOrigin::PasteVersions(c) = &p.property_grid().card().expect("a card").origin {
        out.extend(c.conflicts.iter().map(PasteChoice::conflict_text));
        out.extend(
            [c.adapt, c.update]
                .into_iter()
                .flatten()
                .map(|k| ew_viewmodel::strings::text(k).to_owned()),
        );
    }
    out
}

/// The paste choice card (a pasted copy of another version) and the Update card its Update the project's copy opens
/// read in Dutch after a language switch, and in English again after the switch back; the paste's refusal names the
/// copy in both languages.
#[test]
fn the_paste_choice_and_update_cards_follow_the_language() {
    let tmp = Tmp::new("paste-choice-nl");
    let t = tiers(&tmp.0);
    publish(&t, &tmp.0, "MCB 1P+N C10", false);
    let mut p1 = holding(&tmp, "p1", &t);
    publish(&t, &tmp.0, "MCB 1P+N C10 new text", true);
    let mut p2 = holding(&tmp, "p2", &t);
    let (text, _) = copy_f55(&mut p2);
    let reason = waits_for_the_choice(p1.dispatch("edit.paste_clip", &json!({ "text": text })));
    // The status line of the paste and the refusal of Apply name the copy, in either language: no placeholder is left.
    let apply = waits_for_the_choice(p1.dispatch("preview.apply", &json!({})));
    assert_eq!(apply, reason, "Apply says what the paste said");
    for language in ["en", "nl"] {
        done(&mut p1, "view.language", json!({"value": language}));
        let words = ew_viewmodel::strings::render(&reason);
        assert!(
            words.contains("FX-MCB-1PN (Fixture)") && !words.contains(['{', '}']),
            "{language}: {words}"
        );
    }
    done(&mut p1, "view.language", json!({"value": "en"}));
    let reads_in_dutch = |p: &mut ShellModel| {
        let english = paste_card_said(p);
        done(p, "view.language", json!({"value": "nl"}));
        let dutch = paste_card_said(p);
        done(p, "view.language", json!({"value": "en"}));
        assert_eq!(paste_card_said(p), english);
        assert_eq!(dutch.len(), english.len());
        for (en, nl) in english.iter().zip(&dutch) {
            assert_ne!(en, nl, "a line left in English: {english:?} {dutch:?}");
        }
    };
    assert!(matches!(
        p1.property_grid().card().map(|c| &c.origin),
        Some(CardOrigin::PasteVersions(_))
    ));
    reads_in_dutch(&mut p1);
    done(&mut p1, "paste.resolve", json!({"choice": "update"}));
    assert!(matches!(
        p1.property_grid().card().map(|c| &c.origin),
        Some(CardOrigin::PasteUpdate { .. })
    ));
    reads_in_dutch(&mut p1);
}
