// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A symbol's text moved on its own on a schematic page (doc 06 §2.5), through the shell on a temporary copy of the
//! sample: with the symbol
//! selected its tag drags alone on the fine grid, the Rotate key turns it while it is dragged, Undo takes the move
//! back, its menu hides a text, and Put the text back puts the texts back.

use crate::common;

use common::{Tmp, at, done};
use ew_api::output::{SlotTextBox, Uuid};
use ew_viewmodel::command_bar::{MenuSpot, canvas_menu};
use ew_viewmodel::properties::{Place, place_of};
use ew_viewmodel::shell::{Mode, Outcome, ShellModel};
use ew_viewmodel::tools::OverlayItem;
use serde_json::json;

const MM: i64 = 1_000_000;

/// The texts of the one selected symbol where the page prints them.
fn texts(shell: &ShellModel) -> Vec<SlotTextBox> {
    shell.selected_rep_texts().expect("one symbol selected").1
}

/// The sheet point of the middle of `t`'s box.
fn middle(shell: &ShellModel, t: &SlotTextBox) -> (i64, i64) {
    let r = t.rect;
    shell
        .canvas()
        .unwrap()
        .page()
        .snapper
        .page_to_sheet(((r.min().x.0 + r.max().x.0) / 2, (r.min().y.0 + r.max().y.0) / 2))
}

/// The selected symbol's text of slot `slot`.
fn slot(shell: &ShellModel, slot: u16) -> Option<SlotTextBox> {
    texts(shell).into_iter().find(|t| t.slot == slot)
}

#[test]
fn a_selected_symbols_text_drags_alone_turns_hides_and_goes_back() {
    let tmp = Tmp::new("symbol-text-drag");
    let mut shell = tmp.sample_in(Mode::Headless, true, "101");
    // A symbol of a device that prints texts, selected by a click on its body.
    let page = shell.canvas().unwrap().page().clone();
    let rep = page
        .tables
        .reps
        .iter()
        .find(|r| r.device.is_some() && r.black_box.is_none() && page.texts.iter().any(|t| t.rep == r.id))
        .expect("a symbol with texts")
        .clone();
    let body = page
        .snapper
        .page_to_sheet(((rep.body[0] + rep.body[2]) / 2, (rep.body[1] + rep.body[3]) / 2));
    done(&mut shell, "canvas.press", at(body, json!({})));
    done(&mut shell, "canvas.release", at(body, json!({})));
    let before = texts(&shell);
    let tag = *before.first().expect("the symbol prints a text");
    let grab = middle(&shell, &tag);
    // The drag: 10 mm right and 5 mm down, the Rotate key once on the way.
    let to = (grab.0 + 10 * MM, grab.1 + 5 * MM);
    done(&mut shell, "canvas.press", at(grab, json!({})));
    done(&mut shell, "canvas.pointer", at(to, json!({})));
    assert_eq!(shell.tool().state(), "dragging");
    done(&mut shell, "tool.rotate_cw", json!({}));
    done(&mut shell, "canvas.release", at(to, json!({})));
    let moved = slot(&shell, tag.slot).expect("the text still prints");
    assert!(moved.moved, "an override moves it");
    assert!(
        moved.at.x.0 > tag.at.x.0 + 8 * MM,
        "{:?} → {:?}",
        tag.at,
        moved.at
    );
    assert_ne!(moved.angle, tag.angle, "the Rotate key turned it");
    // Its anchor lies on the fine grid of the page (a QET grid page: 793 750 / 3 nm, each point rounded to the nm).
    let off = (i128::from(moved.at.x.0) * 3).rem_euclid(793_750);
    assert!(off <= 3 || off >= 793_750 - 3, "{:?}", moved.at);
    // The symbol stays where it was: its other texts did not move.
    for t in before.iter().filter(|t| t.slot != tag.slot) {
        assert_eq!(slot(&shell, t.slot).map(|n| n.at), Some(t.at), "slot {}", t.slot);
    }
    // Undo takes it back as one step.
    done(&mut shell, "edit.undo", json!({}));
    assert_eq!(
        slot(&shell, tag.slot).map(|t| (t.at, t.moved)),
        Some((tag.at, false))
    );
    done(&mut shell, "edit.redo", json!({}));
    // The menu over the text hides it; Put the text back puts the moved one back.
    let over = middle(&shell, &slot(&shell, tag.slot).unwrap());
    let menu = canvas_menu(&shell, MenuSpot::Object, Some(over));
    let hide = menu
        .iter()
        .find(|i| i.id == "rep.hide_text")
        .expect("Hide text over the text");
    assert_eq!(hide.params, json!({"slot": tag.slot}));
    assert!(
        menu.iter().any(|i| i.id == "rep.reset_texts"),
        "Put the text back"
    );
    done(&mut shell, "rep.reset_texts", json!({}));
    assert_eq!(
        slot(&shell, tag.slot).map(|t| (t.at, t.moved)),
        Some((tag.at, false))
    );
    // A script's slot past a symbol's slots is the engine's to refuse, in its words; nothing is hidden.
    let out = shell.dispatch("rep.hide_text", &json!({"slot": 70_000}));
    let words = "Move a symbol's text: Slot: the whole number “70000” cannot stand here: it takes a whole number from 0 to 65535";
    assert_eq!(
        out,
        Outcome::Failed {
            message: words.into()
        }
    );
    assert!(slot(&shell, tag.slot).is_some());
    done(&mut shell, "rep.hide_text", json!({"slot": tag.slot}));
    assert!(slot(&shell, tag.slot).is_none(), "the hidden text prints no more");
    shell.shutdown();
}

/// A rack run: dragging at a tag of a symbol that was not selected grabbed the symbol under it, and the menu
/// over a text offered only Hide text. The tag under the pointer wins over a symbol's body: it drags alone, its symbol
/// stays; a click on it selects its symbol, whose menu over the text offers Put the text back, greyed with its reason
/// while the texts stand where the symbol puts them.
#[test]
fn a_tag_drags_alone_without_its_symbol_selected_and_its_menu_puts_it_back() {
    let tmp = Tmp::new("symbol-text-drag-unselected");
    let mut shell = tmp.sample_in(Mode::Headless, true, "101");
    let page = shell.canvas().unwrap().page().clone();
    // A symbol's tag: the text at its tag's anchor.
    let is_tag = |r: &ew_api::output::TableRep, t: &SlotTextBox| {
        t.rep == r.id && r.tag_at.is_some_and(|a| a.0 == t.at.x.0)
    };
    let rep = page
        .tables
        .reps
        .iter()
        .find(|r| r.device.is_some() && r.black_box.is_none() && page.texts.iter().any(|t| is_tag(r, t)))
        .expect("a symbol with a tag")
        .clone();
    let tag = *page.texts.iter().find(|t| is_tag(&rep, t)).unwrap();
    let r = tag.rect;
    let grab = page
        .snapper
        .page_to_sheet(((r.min().x.0 + r.max().x.0) / 2, (r.min().y.0 + r.max().y.0) / 2));
    // A click on the tag selects its symbol; its menu over the tag offers Put the text back, greyed.
    done(&mut shell, "canvas.press", at(grab, json!({})));
    done(&mut shell, "canvas.release", at(grab, json!({})));
    assert_eq!(shell.selected_rep_texts().map(|(r, _)| r), Some(rep.id));
    let back = canvas_menu(&shell, MenuSpot::Object, Some(grab))
        .into_iter()
        .find(|i| i.id == "rep.reset_texts")
        .expect("Put the text back over the text");
    assert!(!back.enabled);
    assert_eq!(
        back.reason.as_deref(),
        Some("The program places this symbol's texts; none has a place of its own to give back")
    );
    // Nothing selected: a drag at the tag moves the tag alone.
    done(&mut shell, "select.set", json!({"ids": []}));
    let to = (grab.0 + 10 * MM, grab.1 + 5 * MM);
    done(&mut shell, "canvas.press", at(grab, json!({})));
    done(&mut shell, "canvas.pointer", at(to, json!({})));
    assert_eq!(shell.tool().state(), "dragging");
    done(&mut shell, "canvas.release", at(to, json!({})));
    let now = shell.canvas().unwrap().page().clone();
    let moved = now
        .texts
        .iter()
        .find(|t| t.rep == rep.id && t.slot == tag.slot)
        .expect("the text still prints");
    assert!(
        moved.moved && moved.at.x.0 > tag.at.x.0 + 8 * MM,
        "the text moved alone"
    );
    let after = now.tables.reps.iter().find(|r| r.id == rep.id).unwrap();
    assert_eq!(after.pos, rep.pos, "its symbol stayed");
    shell.shutdown();
}

/// A bus symbol holds its texts in their places inside its body (doc 10 §2.7): a drag at its tag moves the symbol,
/// selected or not. The tag was grabbed as a text of its own, and the drop was refused ("the symbol has no text 0").
#[test]
fn a_drag_at_a_bus_symbols_tag_moves_the_symbol() {
    let tmp = Tmp::new("bus-symbol-tag-drag");
    let mut shell = tmp.sample_in(Mode::Headless, true, "105");
    for selected in [true, false] {
        let page = shell.canvas().unwrap().page().clone();
        let rep = (page.tables.reps.iter())
            .find(|r| r.device.is_some() && r.tag_at.is_some())
            .expect("a bus symbol with a tag")
            .clone();
        assert!(page.texts.iter().all(|t| t.rep != rep.id), "it holds its texts");
        let ids = if selected {
            vec![rep.id.to_string()]
        } else {
            Vec::new()
        };
        done(&mut shell, "select.set", json!({ "ids": ids }));
        let grab = page.snapper.page_to_sheet(rep.tag_at.unwrap());
        let to = (grab.0, grab.1 + 20 * MM);
        done(&mut shell, "canvas.press", at(grab, json!({})));
        done(&mut shell, "canvas.pointer", at(to, json!({})));
        done(&mut shell, "canvas.release", at(to, json!({})));
        let now = shell.canvas().unwrap().page().clone();
        let after = now.tables.reps.iter().find(|r| r.id == rep.id).unwrap();
        assert!(
            after.pos.1 > rep.pos.1 + 15 * MM,
            "{:?} → {:?}",
            rep.pos,
            after.pos
        );
        done(&mut shell, "edit.undo", json!({}));
    }
    shell.shutdown();
}

/// The tag of a symbol turned a quarter is placed anew round its body, with another alignment than its slot's own, which
/// a stored position prints with: dropped, it lands where its ghost showed it, and stays there.
#[test]
fn a_tag_of_a_turned_symbol_lands_where_its_ghost_showed_it() {
    let tmp = Tmp::new("symbol-text-drag-turned");
    let mut shell = tmp.sample_in(Mode::Headless, true, "101");
    let page = shell.canvas().unwrap().page().clone();
    let rep = page
        .tables
        .reps
        .iter()
        .find(|r| {
            r.device.is_some()
                && r.ip.is_none()
                && r.black_box.is_none()
                && r.tag_at.is_some()
                && r.orient == 0
        })
        .expect("an upright symbol with a tag")
        .clone();
    done(&mut shell, "select.set", json!({ "ids": [rep.id.to_string()] }));
    done(&mut shell, "tool.rotate_cw", json!({}));
    done(&mut shell, "select.set", json!({"ids": []}));
    let page = shell.canvas().unwrap().page().clone();
    let turned = page.tables.reps.iter().find(|r| r.id == rep.id).unwrap();
    assert_eq!(turned.orient % 2, 1, "turned a quarter");
    let tag = *page
        .texts
        .iter()
        .find(|t| t.rep == rep.id && turned.tag_at.is_some_and(|a| a.0 == t.at.x.0))
        .expect("its tag");
    let grab = middle(&shell, &tag);
    done(&mut shell, "canvas.press", at(grab, json!({})));
    done(
        &mut shell,
        "canvas.pointer",
        at((grab.0 + 10 * MM, grab.1 + 5 * MM), json!({})),
    );
    let ghost = match shell.tool_overlay().items.first() {
        Some(OverlayItem::Ghost { rects, .. }) => rects[0],
        other => panic!("the text's ghost: {other:?}"),
    };
    done(
        &mut shell,
        "canvas.release",
        at((grab.0 + 10 * MM, grab.1 + 5 * MM), json!({})),
    );
    let now = shell.canvas().unwrap().page().clone();
    let dropped = now
        .texts
        .iter()
        .find(|t| t.rep == rep.id && t.slot == tag.slot)
        .expect("the text still prints");
    assert!(dropped.moved, "an override moves it");
    let sheet = |x: i64, y: i64| now.snapper.page_to_sheet((x, y));
    let r = dropped.rect;
    assert_eq!(
        (sheet(r.min().x.0, r.min().y.0), sheet(r.max().x.0, r.max().y.0)),
        (
            (ghost.min().x.0, ghost.min().y.0),
            (ghost.max().x.0, ghost.max().y.0)
        ),
        "the dropped tag's box against its ghost's"
    );
    shell.shutdown();
}

/// A tag turned by the Rotate key while it is dragged prints with the alignment of its new angle, not its slot's stored
/// one: dropped after one, two or three turns, it lands where its ghost showed it.
#[test]
fn a_tag_turned_while_it_is_dragged_lands_where_its_ghost_showed_it() {
    let tmp = Tmp::new("symbol-text-drag-turning");
    let mut shell = tmp.sample_in(Mode::Headless, true, "101");
    let page = shell.canvas().unwrap().page().clone();
    let rep = page
        .tables
        .reps
        .iter()
        .find(|r| r.device.is_some() && r.ip.is_none() && r.black_box.is_none() && r.tag_at.is_some())
        .expect("a symbol with a tag")
        .clone();
    let tag = *page
        .texts
        .iter()
        .find(|t| t.rep == rep.id && rep.tag_at.is_some_and(|a| a.0 == t.at.x.0))
        .expect("its tag");
    for turns in 1..=3 {
        // The Rotate key turns a text of the selected symbol.
        done(&mut shell, "select.set", json!({ "ids": [rep.id.to_string()] }));
        let grab = middle(&shell, &tag);
        let to = (grab.0 + 10 * MM, grab.1 + 5 * MM);
        done(&mut shell, "canvas.press", at(grab, json!({})));
        done(&mut shell, "canvas.pointer", at(to, json!({})));
        for _ in 0..turns {
            done(&mut shell, "tool.rotate_cw", json!({}));
        }
        let ghost = match shell.tool_overlay().items.first() {
            Some(OverlayItem::Ghost { rects, .. }) => rects[0],
            other => panic!("the text's ghost: {other:?}"),
        };
        done(&mut shell, "canvas.release", at(to, json!({})));
        let now = shell.canvas().unwrap().page().clone();
        let dropped = now
            .texts
            .iter()
            .find(|t| t.rep == rep.id && t.slot == tag.slot)
            .expect("the text still prints");
        assert!(dropped.moved, "{turns} turns: an override moves it");
        let sheet = |x: i64, y: i64| now.snapper.page_to_sheet((x, y));
        let r = dropped.rect;
        assert_eq!(
            (sheet(r.min().x.0, r.min().y.0), sheet(r.max().x.0, r.max().y.0)),
            (
                (ghost.min().x.0, ghost.min().y.0),
                (ghost.max().x.0, ghost.max().y.0)
            ),
            "{turns} turns: the dropped tag's box against its ghost's"
        );
        done(&mut shell, "edit.undo", json!({}));
    }
    shell.shutdown();
}

/// Dragging a symbol's rating, a text beside its body, moved the whole symbol and wired it, while its tag beside it moved
/// alone: every text outside its symbol's body drags alone.
#[test]
fn every_text_beside_a_symbol_drags_alone() {
    let tmp = Tmp::new("symbol-text-drag-beside");
    let mut shell = tmp.sample_in(Mode::Headless, true, "101");
    let beside = |shell: &ShellModel, reference: bool| {
        let page = shell.canvas().unwrap().page().clone();
        page.texts.iter().find_map(|t| {
            let rep = page.tables.reps.iter().find(|r| r.id == t.rep)?;
            let (x, y) = (
                (t.rect.min().x.0 + t.rect.max().x.0) / 2,
                (t.rect.min().y.0 + t.rect.max().y.0) / 2,
            );
            let [x0, y0, x1, y1] = rep.body;
            let inside = (x0..=x1).contains(&x) && (y0..=y1).contains(&y);
            let tag = rep.tag_at.is_some_and(|a| a.0 == t.at.x.0);
            let link = (page.links.iter()).any(|l| {
                let p = page.snapper.page_to_sheet((x, y));
                (l.rect.min().x.0..=l.rect.max().x.0).contains(&p.0)
                    && (l.rect.min().y.0..=l.rect.max().y.0).contains(&p.1)
            });
            let plain = rep.device.is_some() && rep.black_box.is_none() && !rep.terminal;
            // A contact's cross-reference stands under its tag, at the same x.
            (plain && !inside && (link || !tag) && !t.pin && link == reference).then(|| (rep.clone(), *t))
        })
    };
    for reference in [false, true] {
        let (rep, text) = ["101", "102", "103", "104", "105", "201"]
            .into_iter()
            .find_map(|folio| {
                done(&mut shell, "page.goto", json!({ "folio": folio }));
                beside(&shell, reference)
            })
            .unwrap_or_else(|| panic!("a symbol with a text beside it, a cross-reference: {reference}"));
        done(&mut shell, "select.set", json!({"ids": []}));
        let grab = middle(&shell, &text);
        let to = (grab.0 + 10 * MM, grab.1 + 5 * MM);
        done(&mut shell, "canvas.press", at(grab, json!({})));
        done(&mut shell, "canvas.pointer", at(to, json!({})));
        done(&mut shell, "canvas.release", at(to, json!({})));
        let now = shell.canvas().unwrap().page().clone();
        let after = now.tables.reps.iter().find(|r| r.id == rep.id).unwrap();
        assert_eq!(after.pos, rep.pos, "its symbol stayed");
        let moved = *(now.texts.iter())
            .find(|t| t.rep == rep.id && t.slot == text.slot)
            .expect("the text still prints");
        assert!(moved.at.x.0 > text.at.x.0 + 8 * MM, "the text moved");
        if reference {
            // A click on it still follows it.
            done(&mut shell, "select.set", json!({"ids": []}));
            let on = middle(&shell, &moved);
            done(&mut shell, "canvas.press", at(on, json!({})));
            done(&mut shell, "canvas.release", at(on, json!({})));
            let shown = shell.selected_rep_texts().map(|(r, _)| r);
            assert_ne!(shown, Some(rep.id), "followed, not selected");
        }
    }
    shell.shutdown();
}

/// Hide text over a line of a row hides it at every symbol of the row in one undo step, else the next one printed it. A
/// text that does not print is a row of Properties with the way to show it, and Put the text back takes that back.
#[test]
fn a_row_hides_a_text_as_one_and_properties_shows_it_again() {
    let tmp = Tmp::new("symbol-text-row");
    let mut shell = tmp.sample_in(Mode::Headless, true, "103");
    // The three poles of the contactor on 103.
    let page = shell.canvas().unwrap().page().clone();
    let poles: Vec<_> = (page.tables.reps.iter())
        .map(|r| {
            let row = page
                .tables
                .reps
                .iter()
                .filter(|o| o.device.is_some() && o.device == r.device && o.symbol == r.symbol);
            row.map(|o| o.id).collect::<Vec<_>>()
        })
        .find(|row| row.len() == 3)
        .expect("three poles of one device");
    let first = (poles.iter())
        .find(|p| page.texts.iter().any(|t| t.rep == **p && !t.pin))
        .copied()
        .expect("the pole that carries the name");
    let other = *poles.iter().find(|p| **p != first).unwrap();
    let select = |shell: &mut ShellModel, id: Uuid| {
        done(shell, "select.set", json!({"ids": [id.to_string()]}));
    };
    // (The rows of the one symbol selected.)
    let quiet = |shell: &ShellModel| -> Vec<serde_json::Value> {
        let sheet = shell.property_grid().sheet().expect("a sheet");
        (sheet.sections.iter().flat_map(|s| &s.rows))
            .filter_map(|r| r.link.as_ref())
            .flat_map(|l| &l.actions)
            .filter(|(action, _)| *action == "rep.show_text")
            .map(|(_, p)| p.clone())
            .collect()
    };
    select(&mut shell, first);
    let name = *texts(&shell).iter().find(|t| !t.pin).expect("its tag");
    assert!(quiet(&shell).is_empty());
    let show = json!({"slot": name.slot});
    select(&mut shell, other);
    assert!(
        quiet(&shell).contains(&show),
        "the tag, which the first pole prints"
    );
    let sheet = shell.property_grid().sheet().expect("a sheet");
    let row = format!("representation/derived.quiet_text[{}]", name.slot);
    assert_eq!(
        place_of(sheet, &row),
        Some(Place::Topic("device/on_page".into())),
        "under On page"
    );
    done(&mut shell, "rep.hide_text", json!({"slot": name.slot}));
    for pole in &poles {
        select(&mut shell, *pole);
        assert!(slot(&shell, name.slot).is_none(), "no pole prints it");
        assert!(quiet(&shell).contains(&show), "each can show it");
    }
    done(&mut shell, "edit.undo", json!({}));
    select(&mut shell, first);
    assert!(slot(&shell, name.slot).is_some(), "one step back");
    // Shown at another pole it is that one's, and the row's.
    select(&mut shell, other);
    done(&mut shell, "rep.show_text", show.clone());
    assert!(slot(&shell, name.slot).is_some());
    select(&mut shell, first);
    assert!(slot(&shell, name.slot).is_none(), "the row says it once");
    select(&mut shell, other);
    done(&mut shell, "rep.reset_texts", json!({}));
    assert!(slot(&shell, name.slot).is_none(), "back to the first pole");
    shell.shutdown();
}

/// Hide text takes a text away where it was clicked and where the program places it; a text a person showed or placed at
/// another symbol of the row stays and is hidden by its own click (doc 06a §5.6 rules 2 and 7). Hide text and Show it here
/// are steps of their own names.
#[test]
fn hiding_a_text_of_a_row_leaves_the_ones_a_person_set() {
    let tmp = Tmp::new("symbol-text-row-set");
    let mut shell = tmp.sample_in(Mode::Headless, true, "103");
    let page = shell.canvas().unwrap().page().clone();
    let [first, second, third] = (page.tables.reps.iter())
        .find_map(|r| {
            let mut row: Vec<_> = (page.tables.reps.iter())
                .filter(|o| o.device.is_some() && o.device == r.device && o.symbol == r.symbol)
                .collect();
            row.sort_by_key(|o| o.pos.0);
            <[Uuid; 3]>::try_from(row.iter().map(|o| o.id).collect::<Vec<_>>()).ok()
        })
        .expect("three poles of one device");
    let select =
        |shell: &mut ShellModel, id: Uuid| done(shell, "select.set", json!({"ids": [id.to_string()]}));
    select(&mut shell, first);
    let tag = texts(&shell).iter().find(|t| !t.pin).expect("its tag").slot;
    let prints = |shell: &mut ShellModel| {
        [first, second, third].map(|pole| {
            select(shell, pole);
            slot(shell, tag).is_some()
        })
    };
    let undo = |shell: &mut ShellModel, step: &str| {
        done(shell, "edit.undo", json!({}));
        let said = common::toast(shell);
        assert!(said.starts_with(&format!("Undone: {step}")), "{said}");
    };
    // Shown by hand at the second and the third pole.
    for pole in [second, third] {
        select(&mut shell, pole);
        done(&mut shell, "rep.show_text", json!({"slot": tag}));
    }
    assert_eq!(prints(&mut shell), [false, true, true]);
    select(&mut shell, second);
    done(&mut shell, "rep.hide_text", json!({"slot": tag}));
    assert_eq!(
        prints(&mut shell),
        [false, false, true],
        "the third keeps its own"
    );
    undo(&mut shell, "Hide text");
    assert_eq!(prints(&mut shell), [false, true, true], "one step back");
    undo(&mut shell, "Show text");
    undo(&mut shell, "Show text");
    // As an import places them: each at a place of its own.
    let at = json!([-6 * MM, -2 * MM]);
    for pole in [first, second, third] {
        done(
            &mut shell,
            "command.run",
            json!({"cmd": "rep.text_set", "params": {"rep": pole.to_string(), "slot": tag, "pos": at}}),
        );
    }
    assert_eq!(prints(&mut shell), [true; 3]);
    select(&mut shell, second);
    done(&mut shell, "rep.hide_text", json!({"slot": tag}));
    assert_eq!(
        prints(&mut shell),
        [true, false, true],
        "one double name hidden alone"
    );
    shell.shutdown();
}
