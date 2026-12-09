// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! An open card follows a language switch (doc 16-cards, "The rule"): each statement a card keeps is a keyed text,
//! worded where the card is drawn, so the card reads in the language the window has now, not the one it opened in.
//! A card of each kind that keeps statements is opened in English, the language is switched to Dutch with
//! `view.language`, every statement of the open card reads in Dutch (it differs from its English), and back in English it
//! reads as it did. The Route and Arrange cards are in `wiring.rs` and the macro card in `macros_libraries.rs`, where
//! their scenes are; the Part card's statements are made as its builders make them.

use crate::common;

use common::{Tmp, done, select_ids};
use ew_viewmodel::ew_api::Text;
use ew_viewmodel::key;
use ew_viewmodel::properties::CardOrigin;
use ew_viewmodel::shell::{Mode, ShellModel};
use ew_viewmodel::strings;
use serde_json::json;

/// What the open card says, worded now: its summary line, the notices of the Preview tab, and each statement its kind
/// keeps beyond them. Every kind of `CardOrigin` is named here, so a kind added later does not compile until it says what
/// its statements are.
fn said(shell: &ShellModel) -> Vec<String> {
    let card = shell.properties().card().expect("an open card");
    let mut out = vec![ew_viewmodel::script::card_summary(shell).expect("the card's line")];
    out.extend(shell.preview_pane().notices().iter().map(|n| n.text()));
    let words = |texts: &[Text]| texts.iter().map(strings::render).collect::<Vec<_>>();
    match &card.origin {
        // These hold no sentence: a query, a rule's code, a clipboard text, the gesture or the file read; their lines
        // are made from counts and names where they are drawn.
        CardOrigin::Properties
        | CardOrigin::Find { .. }
        | CardOrigin::QuickFix { .. }
        | CardOrigin::PasteUpdate { .. }
        | CardOrigin::Table { .. }
        | CardOrigin::TableImport(_)
        | CardOrigin::PasteVersions(_) => {}
        // The notices and the rows are in the lines above.
        CardOrigin::Reorder { .. } | CardOrigin::Bulk { .. } => {}
        CardOrigin::Macro(m) => out.extend(m.conflict_lines()),
        CardOrigin::Part(p) => {
            out.push(strings::render(&p.title));
            out.extend(p.fields.iter().map(|(member, ..)| strings::render(member)));
            out.extend(p.pins.iter().map(|(_, line)| strings::render(line)));
            out.extend(words(&p.removed));
            out.extend(words(&p.added));
            out.extend(words(&p.changed));
            out.extend(words(&p.drawn));
            out.extend(words(&p.boxes));
        }
        CardOrigin::Route { lead, rows, .. } => {
            out.push(strings::render(lead));
            out.extend(words(rows));
        }
        CardOrigin::Arrange(a) => {
            out.extend(words(&[a.lead.clone(), a.now.clone(), a.then.clone()]));
            out.extend(
                a.parts
                    .iter()
                    .chain(&a.wires)
                    .chain(&a.left)
                    .map(|r| strings::render(&r.words)),
            );
            out.extend(words(&a.ways));
        }
        CardOrigin::Cabinet(c) => out.push(strings::render(&c.lead)),
        CardOrigin::Wires(w) => {
            out.extend(w.lead.iter().map(strings::render));
            out.extend(words(&w.lines));
        }
        CardOrigin::PageCopy { lead, rows, .. } => {
            out.push(strings::render(lead));
            out.extend(words(rows));
        }
    }
    out
}

/// The card `shell` has open reads in Dutch after the switch, as it did in English before it and again after the
/// switch back; the statements of a kind that keeps some are at least `kept` in number.
fn follows_the_language(shell: &mut ShellModel, kept: usize) {
    let english = said(shell);
    assert!(english.len() > kept, "the card says its statements: {english:?}");
    done(shell, "view.language", json!({"value": "nl"}));
    let dutch = said(shell);
    done(shell, "view.language", json!({"value": "en"}));
    assert_eq!(said(shell), english, "back in English it reads as it did");
    assert_eq!(dutch.len(), english.len(), "{english:?} {dutch:?}");
    for (en, nl) in english.iter().zip(&dutch) {
        // A line with words in it reads otherwise in Dutch; one of numbers and names alone ("106 → 104") reads alike.
        if en.chars().any(char::is_lowercase) {
            assert_ne!(en, nl, "a statement the card kept in English: {english:?}");
        }
    }
}

/// A shell on the sample's folio `folio`.
fn sample(tag: &str, folio: &str) -> (Tmp, ShellModel) {
    let tmp = Tmp::new(tag);
    let shell = tmp.sample_in(Mode::Headless, true, folio);
    (tmp, shell)
}

#[test]
fn a_reorder_card_follows_the_language() {
    let (_tmp, mut s) = sample("cards-nl-reorder", "101");
    done(
        &mut s,
        "pages.reorder",
        json!({"pages": ["104"], "before": "103"}),
    );
    assert!(matches!(
        s.properties().card().map(|c| &c.origin),
        Some(CardOrigin::Reorder { .. })
    ));
    follows_the_language(&mut s, 0);
}

#[test]
fn a_plain_bulk_card_follows_the_language() {
    let (_tmp, mut s) = sample("cards-nl-bulk", "101");
    done(&mut s, "pages.renumber", json!({"start": 110, "step": 1}));
    assert!(matches!(
        s.properties().card().map(|c| &c.origin),
        Some(CardOrigin::Bulk { lead: None, .. })
    ));
    follows_the_language(&mut s, 0);
}

/// Move to page's card keeps its lead and what the move leaves on the page as keyed texts.
#[test]
fn a_move_to_page_card_follows_the_language() {
    let (_tmp, mut s) = sample("cards-nl-move", "101");
    let rep = s
        .canvas()
        .expect("a page")
        .page()
        .tables
        .reps
        .iter()
        .find(|r| r.device.is_some())
        .map(|r| r.id.to_string())
        .expect("a symbol of a device");
    select_ids(&mut s, &[rep]);
    done(&mut s, "edit.move_to_page", json!({"page": "103"}));
    let Some(CardOrigin::Bulk { lead: Some(_), .. }) = s.properties().card().map(|c| &c.origin) else {
        panic!(
            "Move to page's card: {:?}",
            s.properties().card().map(|c| &c.origin)
        );
    };
    follows_the_language(&mut s, 0);
}

#[test]
fn a_renumber_wires_card_follows_the_language() {
    let (_tmp, mut s) = sample("cards-nl-wires", "102");
    done(&mut s, "wires.renumber", json!({}));
    follows_the_language(&mut s, 1);
}

#[test]
fn a_copy_of_pages_card_follows_the_language() {
    let (_tmp, mut s) = sample("cards-nl-copy", "101");
    done(&mut s, "pages.copy", json!({"pages": ["102"], "offset": 20}));
    assert!(matches!(
        s.properties().card().map(|c| &c.origin),
        Some(CardOrigin::PageCopy { .. })
    ));
    follows_the_language(&mut s, 1);
}

#[test]
fn a_cabinet_route_card_follows_the_language() {
    let (_tmp, mut s) = sample("cards-nl-cabinet", "902");
    done(&mut s, "layout.route", json!({}));
    assert!(matches!(
        s.properties().card().map(|c| &c.origin),
        Some(CardOrigin::Cabinet(_))
    ));
    follows_the_language(&mut s, 1);
}

/// A Part card (another cabinet for an enclosure, or Save's question for a part) is opened through the part dialog,
/// which no sample page offers cheaply, so its statements are made as the builders make them: keyed texts with the
/// device's tag and the page's folio as arguments, and they follow the language of the window.
#[test]
fn a_part_cards_statements_read_in_the_language_of_the_window() {
    let boxes = strings::keyed(key!("part-card-box"), vec!["-201A3".into(), "105".into()]);
    let pins = strings::counted(
        ew_viewmodel::count_key!("save-part-pins"),
        2,
        vec![
            "-103Q1".into(),
            strings::and_list_arg(&["103".to_owned(), "104".to_owned()]),
            "".into(),
        ],
    );
    let said = || [&boxes, &pins].map(strings::render);
    let english = said();
    assert!(strings::set_locale("nl"));
    let dutch = said();
    assert!(strings::set_locale("en"));
    assert_eq!(said(), english);
    assert!(
        english.iter().zip(&dutch).all(|(en, nl)| en != nl),
        "{english:?} {dutch:?}"
    );
}
