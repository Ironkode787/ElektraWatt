// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! An open card follows a language switch (doc 16-cards, "The rule"): each statement a card keeps is a keyed text,
//! worded where the card is drawn, so the card reads in the language the window has now, not the one it opened in.
//! A card of each kind that keeps statements is opened in English, the language is switched to Dutch with
//! `view.language`, every statement of the open card reads in Dutch (it differs from its English), and back in English it
//! reads as it did. The Route and Arrange cards are in `wiring.rs`; the macro, Update library and Part cards in
//! `macros_libraries.rs`, where their scenes are.

use crate::common;
use ew_viewmodel::shell::pages::dialogs::PagesCardOrigin;
use ew_viewmodel::shell::parts::dialogs::PartsCardOrigin;

use common::{Tmp, done, select_ids};
use ew_viewmodel::ew_api::Text;
use ew_viewmodel::navigator::RowKind;
use ew_viewmodel::navigators::table::GestureCellText;
use ew_viewmodel::shell::CardOrigin;
use ew_viewmodel::shell::cabinet::dialogs::CabinetOrigin;
use ew_viewmodel::shell::fluid::dialogs::FluidCardOrigin;
use ew_viewmodel::shell::{Mode, ShellModel};
use ew_viewmodel::strings;
use serde_json::json;

/// What the open card says, worded now: its summary line, the notices of the Preview tab, and each statement its kind
/// keeps beyond them. Every kind of `CardOrigin` is named here, so a kind added later does not compile until it says what
/// its statements are.
fn said(shell: &ShellModel) -> Vec<String> {
    let card = shell.property_grid().card().expect("an open card");
    let mut out = vec![ew_viewmodel::script::card_summary(shell).expect("the card's line")];
    out.extend(shell.preview_pane().notices().iter().map(|n| n.text()));
    let words = |texts: &[Text]| texts.iter().map(strings::render).collect::<Vec<_>>();
    match &card.origin {
        // These hold no sentence: a query, a rule's code, a clipboard text, the gesture or the file read; their lines
        // are made from counts and names where they are drawn.
        CardOrigin::Properties(_)
        | CardOrigin::Find { .. }
        | CardOrigin::QuickFix { .. }
        | CardOrigin::PasteUpdate { .. }
        | CardOrigin::TableImport(_)
        | CardOrigin::PasteVersions(_) => {}
        // Each cell's column heading and the reason it cannot be set are keyed texts the card keeps.
        CardOrigin::Table { gesture } => {
            for cell in &gesture.cells {
                out.push(cell.column_words());
                out.extend(cell.reason());
            }
        }
        // The notices and the rows are in the lines above.
        CardOrigin::Reorder { .. } | CardOrigin::Bulk { .. } => {}
        CardOrigin::Parts(PartsCardOrigin::Macro(m)) => out.extend(m.conflict_lines()),
        CardOrigin::Cabinet(CabinetOrigin::Part(p)) => {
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
        CardOrigin::Cabinet(CabinetOrigin::Arrange(a)) => {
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
        CardOrigin::Cabinet(CabinetOrigin::Route(c)) => out.push(strings::render(&c.lead)),
        CardOrigin::Wires(w) => {
            out.extend(w.lead.iter().map(strings::render));
            out.extend(words(&w.lines));
        }
        CardOrigin::Pages(PagesCardOrigin::PageCopy { lead, rows, .. }) => {
            out.push(strings::render(lead));
            out.extend(words(rows));
        }
        // Why a position cannot drive, why Exhaust throttles and Next position are greyed.
        CardOrigin::Fluid(FluidCardOrigin::Drive(d)) => {
            out.extend(
                d.positions
                    .iter()
                    .filter_map(|p| p.reason.as_ref())
                    .map(strings::render),
            );
            out.extend(d.throttles.iter().map(strings::render));
            out.extend(d.next.as_ref().err().map(strings::render));
        }
    }
    // The heading over the devices a delete of pages leaves drawn nowhere, and the tick that takes them.
    if let Some(delete) = &card.page_delete {
        for group in delete.columns().groups() {
            out.push(group.heading.clone());
            out.extend(group.tick.as_ref().map(|t| t.words.clone()));
            out.extend(delete.stays.iter().map(strings::render));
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

/// The table card keeps each invalid cell's reason and its column's heading by key: pasted into the Terminal strips table,
/// the cells that cannot be set read in Dutch after the switch, as the card's title does.
#[test]
fn a_table_card_follows_the_language() {
    let (_tmp, mut s) = sample("cards-nl-table", "102");
    done(&mut s, "navigator.show", json!({"kind": "strips"}));
    done(&mut s, "navigator.table", json!({"kind": "strips", "on": true}));
    done(
        &mut s,
        "navigator.filter",
        json!({"kind": "strips", "text": "x1021 kind:terminal"}),
    );
    done(
        &mut s,
        "table.paste",
        json!({"text": "\"a\tb\"\r\n\"line\nbreak\"\r\nX\r\nY\r\nZ\r\nA\r\nB\r\nC\r\nD\r\nE\r\n"}),
    );
    assert!(
        matches!(
            s.property_grid().card().map(|c| &c.origin),
            Some(CardOrigin::Table { .. })
        ),
        "the table card"
    );
    follows_the_language(&mut s, 3);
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
    let Some(CardOrigin::Bulk { lead: Some(_), .. }) = s.property_grid().card().map(|c| &c.origin) else {
        panic!(
            "Move to page's card: {:?}",
            s.property_grid().card().map(|c| &c.origin)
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
        s.property_grid().card().map(|c| &c.origin),
        Some(CardOrigin::Pages(PagesCardOrigin::PageCopy { .. }))
    ));
    follows_the_language(&mut s, 1);
}

#[test]
fn a_delete_of_pages_card_follows_the_language() {
    let (_tmp, mut s) = sample("cards-nl-delete", "101");
    done(&mut s, "navigator.show", json!({"kind": "pages"}));
    let rows = s.page_rows();
    let row = (s.navigator_rows().into_iter())
        .find(|r| matches!(r.kind, RowKind::Page(i) if rows[i].folio == "102"))
        .expect("the row of 102");
    done(&mut s, "pages.row", json!({"key": row.key}));
    done(&mut s, "navigator.delete", json!({"kind": "pages"}));
    assert!(s.property_grid().card().is_some_and(|c| c.page_delete.is_some()));
    follows_the_language(&mut s, 2);
}

#[test]
fn a_cabinet_route_card_follows_the_language() {
    let (_tmp, mut s) = sample("cards-nl-cabinet", "902");
    done(&mut s, "layout.route", json!({}));
    assert!(matches!(
        s.property_grid().card().map(|c| &c.origin),
        Some(CardOrigin::Cabinet(CabinetOrigin::Route(_)))
    ));
    follows_the_language(&mut s, 1);
}

/// A Find card: Replace all keeps the query and the number of hits; the pane's line is worded where it is drawn.
#[test]
fn a_find_card_follows_the_language() {
    let (_tmp, mut s) = sample("cards-nl-find", "201");
    crate::common::type_spare(&mut s);
    done(&mut s, "find.open_replace", json!({}));
    done(&mut s, "find.text", json!({"text": "Spare"}));
    done(&mut s, "find.replacement", json!({"text": "Reserve"}));
    done(&mut s, "find.fields", json!({"fields": ["function_text"]}));
    done(&mut s, "find.folios", json!({"folios": ["201"]}));
    done(&mut s, "find.run", json!({}));
    done(&mut s, "find.replace_all", json!({}));
    assert!(
        matches!(
            s.property_grid().card().map(|c| &c.origin),
            Some(CardOrigin::Find { .. })
        ),
        "the Find card"
    );
    follows_the_language(&mut s, 0);
}

/// A quick-fix card: Fix of a finding keeps its rule's code; its line is worded where it is drawn.
#[test]
fn a_quick_fix_card_follows_the_language() {
    let (_tmp, mut s) = sample("cards-nl-fix", "102");
    let page = common::page_id(&s, "102");
    done(
        &mut s,
        "command.run",
        json!({"cmd": "fields.set", "params": {"kind": "page", "targets": [page], "path": "description_override",
            "value": "Overridden"}}),
    );
    done(&mut s, "messages.show", json!({"on": true}));
    let key = s
        .nav(ew_viewmodel::navigators::NavKind::Messages)
        .and_then(|n| n.table())
        .and_then(|t| {
            t.nodes
                .iter()
                .find(|n| n.role == ew_viewmodel::navigators::NavRole::Finding && n.cells[1] == "EW-CORE-023")
                .map(|n| n.key.clone())
        })
        .expect("EW-CORE-023 on 102");
    done(&mut s, "messages.fix", json!({"key": key}));
    assert!(
        matches!(
            s.property_grid().card().map(|c| &c.origin),
            Some(CardOrigin::QuickFix { .. })
        ),
        "the quick-fix card"
    );
    follows_the_language(&mut s, 0);
}

/// A Properties card: an edit of a row of two devices (a tag counter, which previews its tags) stays open across a
/// language switch, reads in the new language, and still applies after it: a pending edit is not thrown away by a change
/// of language.
#[test]
fn a_properties_card_stays_open_across_a_language_switch_and_still_applies() {
    let (_tmp, mut s) = sample("cards-nl-props", "102");
    done(
        &mut s,
        "select.set",
        json!({"refs": ["tag:-101F1", "tag:-102F1"]}),
    );
    done(
        &mut s,
        "props.set",
        json!({"row": "device/tag.counter", "value": "9"}),
    );
    assert!(
        matches!(
            s.property_grid().card().map(|c| &c.origin),
            Some(CardOrigin::Properties(_))
        ),
        "the Properties card: {:?}",
        s.property_grid().card().map(|c| &c.origin)
    );
    follows_the_language(&mut s, 0);
    // Still pending after the switch and back, on the same revision: Apply commits it.
    let rev = s.revision();
    assert_eq!(
        s.property_grid().card().map(|c| c.preview.status(rev.unwrap())),
        Some(ew_viewmodel::tools::PreviewStatus::Ready)
    );
    done(&mut s, "preview.apply", json!({}));
    assert_eq!(s.revision(), rev.map(|r| r + 1), "the edit applied in one step");
    assert!(s.property_grid().card().is_none());
}
