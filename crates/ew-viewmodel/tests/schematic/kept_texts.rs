// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The texts of a page stay where they stand while a person works on it (doc 06a §5.5), through the shell on a
//! temporary copy of the sample: a drag of a text moves no other, a text that steps aside for another symbol is said
//! in a toast and Put the text back gives it back, and an imported project holds its texts as any other.

use std::collections::BTreeMap;
use std::path::Path;

use crate::common;

use common::{Tmp, at, done, tables};
use ew_api::Session;
use ew_api::output::Uuid;
use ew_units::Rect;
use ew_viewmodel::command_bar::{MenuSpot, canvas_menu};
use ew_viewmodel::script::{self, Step};
use ew_viewmodel::shell::{Mode, ShellModel};
use serde_json::{Value, json};

const MM: i64 = 1_000_000;

/// What a persona task's `file` (its prelude or its reference solution) does, the steps after the drawing (an export,
/// the end) left out, with every directory it names inside `tmp`.
fn steps(tmp: &Tmp, task: &str, file: &str) -> Vec<Step> {
    let path = format!(
        "{}/../../tools/blind/tasks/{task}/{file}",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(path).expect("the task's script");
    let mut steps = script::parse(&text).expect("the script parses");
    steps.retain(|s| !matches!(s.action.as_str(), "file.export_pdf" | "app.quit"));
    for step in &mut steps {
        if let Some(Value::String(dir)) = step.params.get_mut("dir") {
            *dir = tmp.0.join(dir.as_str()).to_string_lossy().into_owned();
        }
    }
    steps
}

/// The texts of the pages of the project, which it saves in `dir`, that cannot be read: those a wire runs through, those on another text and
/// those on a symbol, as `ew layout` names them.
fn unreadable(shell: &mut ShellModel, dir: &Path) -> Vec<String> {
    done(shell, "file.save", json!({}));
    let (session, _) = Session::open_read_only(dir, "test").expect("the saved project");
    let pages = session.layout_report(None).expect("the layout");
    (pages.iter())
        .flat_map(|p| {
            let through = p
                .through_texts
                .iter()
                .map(|t| format!("{}: {} through {}", p.folio, t.connection, t.symbol));
            let on = p.texts_on_texts.iter().chain(&p.texts_on_symbols);
            through
                .chain(on.map(|t| format!("{}: {} on {}", p.folio, t.text, t.other)))
                .collect::<Vec<_>>()
        })
        .collect()
}

type Boxes = BTreeMap<(Uuid, u16), Rect>;

/// Every symbol's text of the page shown, where it prints (a cable's tag is no symbol's: it may move).
fn texts(shell: &ShellModel) -> Boxes {
    let page = shell.canvas().expect("a page").page();
    (page.texts.iter())
        .filter(|t| page.tables.reps.iter().any(|r| r.id == t.rep))
        .map(|t| ((t.rep, t.slot), t.rect))
        .collect()
}

/// The texts that stand elsewhere after, by more than a place in ticks is rounded by in nm.
fn moved(before: &Boxes, after: &Boxes) -> Vec<(Uuid, u16)> {
    let same = |a: Rect, b: Rect| {
        let near = |p: ew_units::Pt2, q: ew_units::Pt2| (p.x.0 - q.x.0).abs().max((p.y.0 - q.y.0).abs()) <= 2;
        near(a.min(), b.min()) && near(a.max(), b.max())
    };
    (before.iter())
        .filter(|(id, r)| !after.get(id).is_some_and(|a| same(*a, **r)))
        .map(|(id, _)| *id)
        .collect()
}

/// The interruption point `name` of the page shown.
fn point(shell: &ShellModel, name: &str) -> Uuid {
    let page = shell.canvas().expect("a page").page();
    (page.tables.reps.iter())
        .find(|r| r.ip.as_ref().is_some_and(|ip| ip.name == name))
        .expect("the interruption point")
        .id
}

/// Drags from the page point `from` by `by` with the pointer.
fn drag(shell: &mut ShellModel, from: (i64, i64), by: (i64, i64)) {
    let grab = shell.canvas().expect("a page").page().snapper.page_to_sheet(from);
    let to = (grab.0 + by.0, grab.1 + by.1);
    done(shell, "canvas.press", at(grab, json!({})));
    done(shell, "canvas.pointer", at(to, json!({})));
    done(shell, "canvas.release", at(to, json!({})));
}

fn middle(r: Rect) -> (i64, i64) {
    ((r.min().x.0 + r.max().x.0) / 2, (r.min().y.0 + r.max().y.0) / 2)
}

/// The toast about texts that stepped aside, where one shows.
fn said(shell: &ShellModel) -> Option<String> {
    (shell.notifications().visible().iter())
        .map(|n| n.text.clone())
        .find(|t| t.starts_with("Moved the texts of"))
}

/// The symbol of the page shown whose device reads `tag`.
fn symbol(shell: &mut ShellModel, tag: &str) -> Uuid {
    done(shell, "select.set", json!({"refs": [format!("tag:{tag}")]}));
    let id = shell.selection().primary.expect("the symbol").0;
    done(shell, "select.set", json!({"ids": []}));
    let page = shell.canvas().expect("a page").page();
    (page.tables.reps.iter())
        .find(|r| r.device == Some(id) || r.id == id)
        .expect("on the page")
        .id
}

/// The case that asked for it: a sensor set down on a full page and wired through three new terminals. The one text of
/// an untouched symbol that moves is the tag the sensor covers, with its block, and that is said; every other stands
/// where it stood, step by step (rules 2, 5 and 9). The job leaves no more texts that cannot be read than it did when
/// every text was placed anew. Then each text of the sensor is dragged up: it alone moves (rule 7).
#[test]
fn a_sensor_wired_on_a_full_page_moves_no_text() {
    let tmp = Tmp::new("kept-texts-sensor");
    let mut shell = tmp.sample_in(Mode::Headless, true, "201");
    let mut job = steps(&tmp, "brief-fl1-cylinder-sensors", "solution.uiscript");
    // (What follows is the panel page's.)
    let opens = |job: &[Step], folio: &str| {
        let at = job
            .iter()
            .position(|s| s.action == "page.goto" && s.params["folio"] == folio);
        at.expect("the step that opens the page")
    };
    job.truncate(opens(&job, "902"));
    let drawn = opens(&job, "104");
    for step in job.drain(..=drawn) {
        done(&mut shell, &step.action, step.params);
    }
    let contact = tables(&shell)
        .cps
        .iter()
        .find(|c| c.label.ends_with("-104B1:13"))
        .expect("the contact")
        .rep;
    let before = texts(&shell);
    let mut after = before.clone();
    for step in job {
        done(&mut shell, &step.action, step.params.clone());
        let now = texts(&shell);
        let elsewhere: Vec<_> = (moved(&after, &now).into_iter())
            .filter(|id| id.0 != contact && before.contains_key(id))
            .collect();
        assert_eq!(elsewhere, [], "{} {}", step.action, step.params);
        if moved(&after, &now).iter().any(|id| id.0 == contact) {
            assert_eq!(
                said(&shell).as_deref(),
                Some(
                    "Moved the texts of +FLD-104B1 to another place: something now stands where they stood."
                )
            );
        }
        after = now;
    }
    assert!(moved(&before, &after).iter().any(|id| id.0 == contact));
    let unread = unreadable(&mut shell, &tmp.sample_copy());
    assert!(unread.len() <= 7, "{unread:#?}");
    let on_page: Vec<_> = unread
        .iter()
        .filter(|t| t.starts_with("104: ") && t.contains(" on "))
        .collect();
    // (The cable's tag -104W1, which is placed after every symbol's text, has a terminal under it.)
    assert!(on_page.iter().all(|t| t.contains("-104W1")), "{on_page:#?}");
    let sensor = symbol(&mut shell, "-201B5");
    let page = shell.canvas().expect("a page").page().clone();
    let pins = |t: &(Uuid, u16)| (page.texts.iter()).any(|x| (x.rep, x.slot) == *t && x.pin);
    let own: Vec<_> = after
        .iter()
        .filter(|(id, _)| id.0 == sensor && !pins(id))
        .collect();
    let mut dragged = 0;
    for (id, rect) in own {
        let rev = shell.revision();
        drag(&mut shell, middle(*rect), (0, -25 * MM));
        let now = texts(&shell);
        // (A text under a wire's handle is not the one the pointer takes.)
        if moved(&after, &now).contains(id) {
            dragged += 1;
            assert_eq!(moved(&after, &now), [*id]);
        }
        if shell.revision() != rev {
            done(&mut shell, "edit.undo", json!({}));
        }
        assert_eq!(texts(&shell), after);
        done(&mut shell, "select.set", json!({"ids": []}));
    }
    assert!(dragged > 2, "{dragged}");
    shell.shutdown();
}

/// Rules 5, 7 and 9: a symbol moved up to another pushes that one's text away, which a toast says; Put the
/// text back is offered for it, since the program keeps that place, and gives it back to the program.
#[test]
fn a_text_that_steps_aside_is_said_and_can_be_put_back() {
    let tmp = Tmp::new("kept-texts-said");
    let mut shell = tmp.sample_in(Mode::Headless, true, "101");
    let (moving, beside) = (point(&shell, "24V"), point(&shell, "0V"));
    let kept = |shell: &ShellModel| {
        (shell.canvas().expect("a page").page().texts.iter())
            .filter(|t| t.rep == beside && t.kept)
            .count()
    };
    let nudge = |rep: Uuid, steps: [i64; 2]| json!({"cmd": "rep.move", "params": {"reps": [rep.to_string()], "steps": steps}});
    // The other way round the texts are the edit's own: nothing is said.
    done(&mut shell, "command.run", nudge(beside, [0, 2]));
    assert_eq!(said(&shell), None);
    done(&mut shell, "edit.undo", json!({}));
    done(&mut shell, "command.run", nudge(moving, [0, -2]));
    assert_eq!(
        said(&shell).as_deref(),
        Some(
            "Moved the texts of interruption point 0V to another place: something now stands where they stood."
        )
    );
    assert!(kept(&shell) > 0);
    done(&mut shell, "select.set", json!({"ids": [beside.to_string()]}));
    let page = shell.canvas().expect("a page").page().clone();
    let text = page
        .texts
        .iter()
        .find(|t| t.rep == beside && t.kept)
        .expect("a kept text");
    done(
        &mut shell,
        "canvas.pointer",
        at(page.snapper.page_to_sheet(middle(text.rect)), json!({})),
    );
    let back = (canvas_menu(&shell, MenuSpot::Object, None).into_iter())
        .find(|i| i.id == "rep.reset_texts")
        .expect("Put the text back");
    assert!(back.enabled, "{:?}", back.reason);
    done(&mut shell, "rep.reset_texts", json!({}));
    assert_eq!(kept(&shell), 0);
    shell.shutdown();
}

/// Rule 5 for a cable's tag: on this page the tag of a new cable has no clear place but the one the switch's tag stands
/// at. The switch's texts step aside for it where the program placed them; a tag the person dragged stays, and so do the
/// lines beside it.
#[test]
fn a_new_cables_tag_sends_no_text_aside_that_a_person_set() {
    let tmp = Tmp::new("kept-texts-cable");
    let mut shell = tmp.sample_in(Mode::Headless, true, "104");
    let switch = symbol(&mut shell, "-104B1");
    done(&mut shell, "select.set", json!({"refs": ["tag:-104W1"]}));
    let cable = shell.selection().primary.expect("the cable").0.to_string();
    let delete = json!({"cmd": "cable.delete", "params": {"cable": cable}});
    done(&mut shell, "command.run", delete);
    done(&mut shell, "select.set", json!({"ids": [switch.to_string()]}));
    done(&mut shell, "rep.reset_texts", json!({}));
    let make = |shell: &mut ShellModel| {
        let wires = json!({"refs": ["wire:-X1041:1/b -> -104B1:13", "wire:-104B1:14 -> -X1041:2/b"]});
        done(shell, "select.set", wires);
        let cable = json!({"tag": "-104W1", "type": "4G0.75", "cores": "BN BK"});
        done(shell, "cable.from_wires", cable);
        texts(shell)
    };
    let free = texts(&shell);
    let gone = moved(&free, &make(&mut shell));
    assert!(
        gone.contains(&(switch, 0)) && gone.iter().all(|id| id.0 == switch),
        "{gone:?}"
    );
    done(&mut shell, "edit.undo", json!({}));
    assert_eq!(texts(&shell), free);
    done(&mut shell, "select.set", json!({"ids": []}));
    drag(&mut shell, middle(free[&(switch, 0)]), (-MM, 0));
    let set = texts(&shell);
    assert_eq!(moved(&free, &set), [(switch, 0)]);
    assert_eq!(moved(&set, &make(&mut shell)), []);
    shell.shutdown();
}

/// Drawing a PLC with its cards and wires from an empty project leaves no more texts that cannot be read than it did
/// when every text was placed anew: a tag the wires run through steps aside, though no place is clear (rule 5).
#[test]
fn a_plc_drawn_from_nothing_is_read_as_before() {
    let tmp = Tmp::new("kept-texts-plc");
    let mut shell = tmp.empty_shell(Mode::Headless);
    for file in ["prelude.uiscript", "solution.uiscript"] {
        for step in steps(&tmp, "brief-plc-io", file) {
            done(&mut shell, &step.action, step.params);
        }
    }
    let unread = unreadable(&mut shell, &tmp.0.join("project"));
    assert!(unread.len() <= 3, "{unread:#?}");
    shell.shutdown();
}

/// Doc 06a §6.1 rule 7: a card moved to a page that has no room for it. The preview names the faults the page gets, and
/// after Apply the toast leads with the same line, before the texts that stepped aside, in both languages.
#[test]
fn a_page_a_move_leaves_worse_is_said_in_the_preview_and_after_apply() {
    let tmp = Tmp::new("kept-texts-worse");
    let mut shell = tmp.sample_in(Mode::Headless, true, "104");
    let card = symbol(&mut shell, "-104A1-A1");
    for (language, starts, ends) in [
        (
            "en",
            "Page 102 gets ",
            " in what it draws; Check project names them",
        ),
        (
            "nl",
            "Pagina 102 krijgt ",
            " in wat erop getekend is; Project controleren noemt ze",
        ),
    ] {
        done(&mut shell, "view.language", json!({"value": language}));
        done(&mut shell, "page.goto", json!({"folio": "104"}));
        done(&mut shell, "select.set", json!({"ids": [card.to_string()]}));
        done(&mut shell, "edit.move_to_page", json!({"page": "102"}));
        let lines = shell.preview_pane().notice_words();
        let line = (lines.iter())
            .find(|l| l.starts_with(starts) && l.ends_with(ends))
            .unwrap_or_else(|| panic!("{language}: {lines:#?}"));
        done(&mut shell, "preview.apply", json!({}));
        let toasts: Vec<String> = (shell.notifications().visible().iter())
            .map(|n| n.text.clone())
            .collect();
        assert!(
            (toasts.iter()).any(|t| t.starts_with(&format!("{line}. ")) && t.contains("0V")),
            "{language}: {toasts:#?}"
        );
        done(&mut shell, "edit.undo", json!({}));
    }
    shell.shutdown();
}
