// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Pages and sections in one list (doc 03 §6): Alt+Up and Alt+Down cross a section's edge into the neighbouring
//! section, a section header moves its section one place, a page's Section row moves the page, each through the card
//! first; after Apply the moved rows stay marked and a toast says what moved, with Undo.

use crate::common::{self, Tmp, done, lines_with, refused, state, toast};

use std::path::Path;

use ew_viewmodel::navigator::RowKind;
use ew_viewmodel::navigators::NavKind;
use ew_viewmodel::shell::{Mode, ShellModel};
use serde_json::json;

/// A headless shell with a copy of the sample open, writable.
fn open(tmp: &Tmp) -> ShellModel {
    let dir = tmp.sample_copy();
    common::copy_dir(Path::new(common::SAMPLE), &dir);
    let mut shell = tmp.empty_shell(Mode::Headless);
    done(
        &mut shell,
        "file.open",
        json!({"dir": dir.to_string_lossy(), "read_only": false}),
    );
    shell
}

/// The folio, section number and title of every page row, in page order.
fn folios(shell: &ShellModel) -> Vec<(String, Option<u32>, String)> {
    shell
        .page_rows()
        .iter()
        .map(|r| {
            (
                r.folio.clone(),
                r.section.as_ref().map(|(n, _)| *n),
                r.title.clone(),
            )
        })
        .collect()
}

/// The page records (drawn pages) of the section numbered `n` (`None`: the front matter), by folio.
fn records(shell: &ShellModel, n: Option<u32>) -> Vec<String> {
    shell
        .page_rows()
        .iter()
        .filter(|r| !r.generated && r.kind != ew_api::PageType::SectionDivider)
        .filter(|r| r.section.as_ref().map(|(m, _)| *m) == n)
        .map(|r| r.folio.clone())
        .collect()
}

/// The key of the Pages row of folio `folio` in the current view.
fn page_key(shell: &ShellModel, folio: &str) -> String {
    let rows = shell.page_rows();
    shell
        .navigator_rows()
        .into_iter()
        .find(|r| matches!(r.kind, RowKind::Page(i) if rows[i].folio == folio))
        .map(|r| r.key)
        .unwrap_or_else(|| panic!("no Pages row {folio}"))
}

/// The card's describe line of `command`, with its moves.
fn card_line(shell: &ShellModel, command: &str) -> String {
    lines_with(shell, &format!("card ready \"{command}\""))
        .into_iter()
        .next()
        .unwrap_or_default()
}

/// Alt+Up on a section's first page previews its move to the end of the section above (here the front matter), Alt+Down
/// on a section's last page its move to the start of the section below; Apply moves it, keeps its row marked under its
/// new place and says so in a toast with Undo; one undo restores every folio.
#[test]
fn alt_up_and_down_cross_a_sections_edge_card_first() {
    let tmp = Tmp::new("section-order");
    let mut shell = open(&tmp);
    let before = folios(&shell);
    let first = records(&shell, Some(1))[0].clone();
    let key = page_key(&shell, &first);
    done(
        &mut shell,
        "navigator.select",
        json!({"kind": "pages", "keys": [key]}),
    );
    done(&mut shell, "pages.move_up", json!({}));
    let line = card_line(&shell, "page.reorder");
    assert!(
        line.contains(&format!(" reorder \"{first} moves to the front matter as ")),
        "{line}"
    );
    assert_eq!(folios(&shell), before, "nothing moves before Apply");
    done(&mut shell, "navigator.apply", json!({}));
    let moved = records(&shell, None);
    let now = moved.last().expect("the page in the front matter").clone();
    assert_eq!(
        shell.navigator().marked().iter().cloned().collect::<Vec<_>>(),
        [page_key(&shell, &now)],
        "the moved row stays marked under its new place"
    );
    assert_eq!(toast(&shell), "Moved 1 page; 1 page has a new number.");
    done(&mut shell, "edit.undo", json!({}));
    assert_eq!(folios(&shell), before, "one undo restores every folio");

    // Alt+Down on the front matter's last page: into section 1, before its first page.
    let last = records(&shell, None).last().expect("a front matter page").clone();
    let key = page_key(&shell, &last);
    done(
        &mut shell,
        "navigator.select",
        json!({"kind": "pages", "keys": [key]}),
    );
    done(&mut shell, "pages.move_down", json!({}));
    let line = card_line(&shell, "page.reorder");
    assert!(
        line.contains(&format!(" reorder \"{last} moves to section 1 as ")),
        "{line}"
    );
    done(&mut shell, "preview.cancel", json!({}));
    shell.shutdown();
}

/// A section header's Move up moves its section to the place of the section above, which takes its place; the card
/// is titled "Move sections" and names each section's new place; at the first section it is refused in words.
#[test]
fn a_section_header_moves_its_section_one_place() {
    let tmp = Tmp::new("section-order");
    let mut shell = open(&tmp);
    let mut numbers: Vec<u32> = shell
        .page_rows()
        .iter()
        .filter_map(|r| r.section.as_ref().map(|(n, _)| *n))
        .collect();
    numbers.dedup();
    let (a, b) = (numbers[0], numbers[1]);
    assert_eq!(
        refused(&mut shell, "pages.move_up", json!({"section": a.to_string()})),
        "reason-section-at-start"
    );
    done(&mut shell, "pages.move_up", json!({"section": b.to_string()}));
    assert_eq!(state(&shell)["card"]["command"], "section.reorder");
    let line = card_line(&shell, "section.reorder");
    assert!(line.contains(&format!(" reorder \"Section {b} ")), "{line}");
    assert!(line.contains(&format!(" → {a} (")), "{line}");
    let before = folios(&shell);
    done(&mut shell, "navigator.apply", json!({}));
    assert_eq!(
        shell.navigator().marked().iter().cloned().collect::<Vec<_>>(),
        [format!("s:{a}")],
        "the moved section's header stays marked under its new number"
    );
    assert!(
        toast(&shell).starts_with("Moved 1 section; "),
        "{}",
        toast(&shell)
    );
    done(&mut shell, "edit.undo", json!({}));
    assert_eq!(folios(&shell), before);
    shell.shutdown();
}

/// A page's Section row is a choice of the front matter (first) and the sections; choosing one opens the card of the
/// page's move to the end of that section, and Apply moves it.
#[test]
fn the_section_row_moves_the_page_through_its_card() {
    let tmp = Tmp::new("section-order");
    let mut shell = open(&tmp);
    let page = records(&shell, Some(1))[0].clone();
    done(&mut shell, "page.goto", json!({"folio": page}));
    done(&mut shell, "props.edit", json!({"row": "page/folio.section"}));
    done(&mut shell, "props.choose", json!({"index": 0}));
    let line = card_line(&shell, "page.reorder");
    assert!(
        line.contains(&format!(" reorder \"{page} moves to the front matter as ")),
        "{line}"
    );
    done(&mut shell, "navigator.apply", json!({}));
    assert!(
        records(&shell, None).len() > 1,
        "the page stands in the front matter"
    );
    shell.shutdown();
}

/// Choosing the section a page is in on its Section row is no move: no card, no failure, no step to undo, and the
/// pages keep their folios, on the section's first page as on its last.
#[test]
fn the_section_row_of_the_pages_own_section_does_nothing() {
    let tmp = Tmp::new("section-order");
    let mut shell = open(&tmp);
    let before = folios(&shell);
    let own = records(&shell, Some(1));
    for page in [own.first(), own.last()].into_iter().flatten() {
        done(&mut shell, "page.goto", json!({"folio": page}));
        done(&mut shell, "props.edit", json!({"row": "page/folio.section"}));
        // The front matter first, then section 1.
        done(&mut shell, "props.choose", json!({"index": 1}));
        assert!(card_line(&shell, "page.reorder").is_empty(), "no card on {page}");
        assert_eq!(folios(&shell), before, "{page} keeps its folio");
    }
    refused(&mut shell, "edit.undo", json!({}));
    shell.shutdown();
}

/// The numbers of the first two sections of the sample, in page order.
fn first_two_sections(shell: &ShellModel) -> (u32, u32) {
    let mut numbers: Vec<u32> = shell
        .page_rows()
        .iter()
        .filter_map(|r| r.section.as_ref().map(|(n, _)| *n))
        .collect();
    numbers.dedup();
    (numbers[0], numbers[1])
}

/// The marked keys of the Pages navigator.
fn marked(shell: &ShellModel) -> Vec<String> {
    shell.navigator().marked().iter().cloned().collect()
}

/// A marked section header follows its section when an Undo gives the section its number back: the mark names the
/// section that was moved, not the one that holds its number now.
#[test]
fn a_marked_header_follows_its_section_through_an_undo() {
    let tmp = Tmp::new("section-order");
    let mut shell = open(&tmp);
    let (a, b) = first_two_sections(&shell);
    done(&mut shell, "pages.move_up", json!({"section": b.to_string()}));
    done(&mut shell, "navigator.apply", json!({}));
    assert_eq!(marked(&shell), [format!("s:{a}")]);
    done(&mut shell, "edit.undo", json!({}));
    assert_eq!(
        marked(&shell),
        [format!("s:{b}")],
        "the mark follows its section back to its number"
    );
    shell.shutdown();
}

/// A folded section header stays folded on its section through its move, the Undo and the Redo; the section that
/// takes its old number stays unfolded.
#[test]
fn a_folded_header_follows_its_section_through_a_move() {
    let tmp = Tmp::new("section-order");
    let mut shell = open(&tmp);
    let (a, b) = first_two_sections(&shell);
    let folded = |shell: &ShellModel| -> Vec<bool> {
        [a, b]
            .iter()
            .map(|n| !shell.navigator().is_expanded(&format!("s:{n}")))
            .collect()
    };
    done(&mut shell, "pages.toggle", json!({"key": format!("s:{b}")}));
    assert_eq!(folded(&shell), [false, true]);
    done(&mut shell, "pages.move_up", json!({"section": b.to_string()}));
    done(&mut shell, "navigator.apply", json!({}));
    assert_eq!(
        folded(&shell),
        [true, false],
        "the moved section, now {a}, stays folded"
    );
    done(&mut shell, "edit.undo", json!({}));
    assert_eq!(folded(&shell), [false, true], "back to {b} with its fold");
    done(&mut shell, "edit.redo", json!({}));
    assert_eq!(folded(&shell), [true, false], "and on to {a} again");
    shell.shutdown();
}

/// Move up acts on the kind of row the Pages cursor stands on (doc 16 §5, "Order"): with a section header marked and
/// the cursor on a page, marked with Space or not, the page moves; with the cursor back on the header, the section.
#[test]
fn the_row_the_cursor_stands_on_decides_what_moves() {
    let tmp = Tmp::new("section-order");
    let mut shell = open(&tmp);
    let (_, b) = first_two_sections(&shell);
    let header = format!("s:{b}");
    let page = page_key(&shell, &records(&shell, Some(b))[0]);
    done(
        &mut shell,
        "navigator.select",
        json!({"kind": "pages", "keys": [header]}),
    );
    done(&mut shell, "navigator.row", json!({"kind": "pages", "key": page}));
    done(&mut shell, "pages.move_up", json!({}));
    assert_eq!(
        state(&shell)["card"]["command"],
        "page.reorder",
        "the cursor's page"
    );
    done(&mut shell, "preview.cancel", json!({}));
    done(&mut shell, "navigator.mark", json!({"kind": "pages"}));
    done(&mut shell, "pages.move_up", json!({}));
    assert_eq!(
        state(&shell)["card"]["command"],
        "page.reorder",
        "the marked page"
    );
    done(&mut shell, "preview.cancel", json!({}));
    done(
        &mut shell,
        "navigator.row",
        json!({"kind": "pages", "key": header}),
    );
    done(&mut shell, "pages.move_up", json!({}));
    assert_eq!(
        state(&shell)["card"]["command"],
        "section.reorder",
        "the header's section"
    );
    done(&mut shell, "preview.cancel", json!({}));
    shell.shutdown();
}

/// After Apply the Pages cursor stands on the first moved row, so that the list scrolls it into view: the moved
/// section's header, the moved page.
#[test]
fn after_apply_the_cursor_stands_on_the_moved_row() {
    let tmp = Tmp::new("section-order");
    let mut shell = open(&tmp);
    let (a, b) = first_two_sections(&shell);
    done(&mut shell, "pages.move_up", json!({"section": b.to_string()}));
    done(&mut shell, "navigator.apply", json!({}));
    assert_eq!(shell.nav_cursor(NavKind::Pages), Some(format!("s:{a}")));
    done(&mut shell, "edit.undo", json!({}));
    let first = records(&shell, Some(a))[0].clone();
    done(
        &mut shell,
        "pages.reorder",
        json!({"pages": [first], "section": b.to_string()}),
    );
    done(&mut shell, "navigator.apply", json!({}));
    let moved = records(&shell, Some(b)).last().expect("the moved page").clone();
    assert_eq!(shell.nav_cursor(NavKind::Pages), Some(page_key(&shell, &moved)));
    shell.shutdown();
}

/// A section cannot go before the front matter (its header's drop target): refused in words.
#[test]
fn a_section_before_the_front_matter_is_refused_in_words() {
    let tmp = Tmp::new("section-order");
    let mut shell = open(&tmp);
    let (_, b) = first_two_sections(&shell);
    assert_eq!(
        refused(
            &mut shell,
            "sections.reorder",
            json!({"sections": [b.to_string()], "before": "front"})
        ),
        "reason-section-before-front"
    );
    shell.shutdown();
}

/// A page dropped where it stands (its section's last page on its own section's header, a page on the page after
/// it) is no move: no card, no failure, nothing to undo.
#[test]
fn a_page_dropped_where_it_stands_does_nothing() {
    let tmp = Tmp::new("section-order");
    let mut shell = open(&tmp);
    let (a, _) = first_two_sections(&shell);
    let own = records(&shell, Some(a));
    let last = own.last().expect("a page").clone();
    done(
        &mut shell,
        "pages.reorder",
        json!({"pages": [last], "section": a.to_string()}),
    );
    assert!(card_line(&shell, "page.reorder").is_empty(), "no card at the end");
    done(
        &mut shell,
        "pages.reorder",
        json!({"pages": [own[0]], "before": own[1]}),
    );
    assert!(
        card_line(&shell, "page.reorder").is_empty(),
        "no card before the next"
    );
    refused(&mut shell, "edit.undo", json!({}));
    shell.shutdown();
}
