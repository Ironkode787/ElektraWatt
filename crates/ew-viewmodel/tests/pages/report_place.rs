// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A report block with nothing to show keeps a place in the Pages list, which no output prints; Delete on a generated
//! page deletes its report block, F2 renames the block, and a section's divider page says why it cannot be deleted
//! (doc 09 §3.1, doc 16 §5.2).

use crate::common;

use common::{Tmp, done};
use ew_viewmodel::command_bar::pages_tree_menu;
use ew_viewmodel::navigator::RowKind;
use ew_viewmodel::navigators::NavKind;
use ew_viewmodel::shell::{Mode, Outcome, ShellModel};
use serde_json::json;

/// The Pages tree's key of the row of `folio`.
fn key_of(s: &ShellModel, folio: &str) -> String {
    let rows = s.page_rows();
    s.navigator_rows()
        .into_iter()
        .find(|r| matches!(r.kind, RowKind::Page(i) if rows[i].folio == folio))
        .map(|r| r.key)
        .unwrap_or_else(|| panic!("no row {folio}"))
}

/// Opens the page of `folio` and puts the Pages cursor on its row, as a right-click on the row does.
fn right_click(s: &mut ShellModel, folio: &str) -> String {
    done(s, "page.goto", json!({ "folio": folio }));
    let key = key_of(s, folio);
    done(s, "pages.row", json!({ "key": key }));
    key
}

/// The context menu of the row of `folio`, as a right-click on it shows it.
fn menu_of(s: &mut ShellModel, folio: &str) -> Vec<ew_viewmodel::actions::ActionItem> {
    let key = right_click(s, folio);
    let row = s
        .shown_rows(NavKind::Pages)
        .into_iter()
        .find(|r| r.key == key)
        .expect("the row on show");
    pages_tree_menu(s, &row)
}

/// The sample, its Pages list shown, with an empty safety I/O list at 960 (the sample has no safety channel).
fn sample_with_a_place(tmp: &Tmp) -> ShellModel {
    let mut s = tmp.sample_in(Mode::Gui, true, "103");
    done(
        &mut s,
        "report_block.new",
        json!({"kind": "safety_io_list", "folio": "960"}),
    );
    done(&mut s, "navigator.show", json!({"kind": "pages"}));
    s
}

/// The folios of the pages of the report block that the page `folio` is of, in page order.
fn block_folios(s: &ShellModel, folio: &str) -> Vec<String> {
    let rows = s.page_rows();
    let block = rows
        .iter()
        .find(|r| r.folio == folio)
        .and_then(|r| r.block)
        .unwrap_or_else(|| panic!("{folio} is a page of a report block"));
    rows.iter()
        .filter(|r| r.block == Some(block))
        .map(|r| r.folio.clone())
        .collect()
}

/// The report blocks the Pages list shows a page or a place of.
fn blocks(s: &ShellModel) -> usize {
    s.page_rows()
        .iter()
        .filter_map(|r| r.block)
        .collect::<std::collections::BTreeSet<_>>()
        .len()
}

/// On a drawn page, a page of a list with rows, a block's place and a section's divider page, every enabled entry of
/// the row's menu runs on that row without a refusal; a generated row offers Delete report block with its folios and
/// no Copy pages, and the divider's Delete is greyed with the reason.
#[test]
fn every_enabled_entry_of_a_page_row_runs_on_every_kind_of_row() {
    let tmp = Tmp::new("report-place-menu");
    let mut s = sample_with_a_place(&tmp);
    let row = |s: &ShellModel, f: &str| {
        s.page_rows()
            .iter()
            .find(|r| r.folio == f)
            .cloned()
            .expect("a row")
    };
    assert!(
        !row(&s, "960").printed && row(&s, "960").generated,
        "960 is a place"
    );
    assert!(row(&s, "901").printed, "901 lists rows");

    for folio in ["103", "901", "960", "100"] {
        let menu = menu_of(&mut s, folio);
        let delete = menu
            .iter()
            .find(|i| i.id == "navigator.delete")
            .unwrap_or_else(|| panic!("Delete on {folio}"));
        match folio {
            "103" => assert!(menu.iter().any(|i| i.id == "pages.copy"), "Copy pages on 103"),
            "100" => {
                assert!(!delete.enabled, "a divider's Delete is greyed");
                assert_eq!(
                    delete.reason.as_deref(),
                    Some(
                        "A divider page belongs to its section. Switch off Divider in the section's Properties."
                    )
                );
            }
            _ => {
                assert!(
                    !menu.iter().any(|i| i.id == "pages.copy"),
                    "no Copy pages on {folio}"
                );
                assert!(
                    delete.label.starts_with("Delete report block “"),
                    "{}",
                    delete.label
                );
            }
        }
        if folio == "960" {
            assert_eq!(delete.label, "Delete report block “Safety I/O list” (960)");
        }
        if folio == "901" {
            // The list's first and last folio.
            let folios = block_folios(&s, "901");
            let span = format!("{}–{}", folios[0], folios[folios.len() - 1]);
            assert!(folios.len() > 1, "{folios:?}");
            assert!(delete.label.ends_with(&format!("” ({span})")), "{}", delete.label);
        }
        for item in menu.iter().filter(|i| i.enabled) {
            right_click(&mut s, folio);
            let out = s.dispatch(item.id, &item.params);
            assert!(
                !matches!(out, Outcome::Refused { .. } | Outcome::Failed { .. }),
                "{} on {folio}: {out:?}",
                item.label
            );
            // A generated page's title block has no field of the page's own (its title), as a drawn page has.
            if item.id == "page.title_block" && folio != "100" {
                let names: Vec<String> = common::form(&s)
                    .fields
                    .iter()
                    .map(|f| f.name.to_string())
                    .collect();
                let own = names
                    .iter()
                    .any(|n| n == "page.title" || n.starts_with("page.prop."));
                assert_eq!(own, folio == "103", "{folio}: {names:?}");
            }
            // What an entry opened is closed again: a dialog, the delete's card.
            if s.dialog().is_some() {
                done(&mut s, "ui.dismiss", json!({}));
            }
            if item.id == "navigator.delete" {
                done(&mut s, "preview.cancel", json!({}));
            }
        }
    }
}

/// Delete on a block's place, on a page of a list with rows and on a contents page deletes the block, on the host
/// card; one undo brings back the block and its pages.
#[test]
fn delete_on_a_generated_page_deletes_its_report_block_and_one_undo_restores_it() {
    let tmp = Tmp::new("report-place-delete");
    let mut s = sample_with_a_place(&tmp);
    // The last page of the parts list and of the contents.
    let last = |s: &ShellModel, first: &str| block_folios(s, first).last().cloned().expect("a page");
    let (parts, contents) = (last(&s, "901"), last(&s, "2"));
    for folio in ["960", parts.as_str(), contents.as_str()] {
        let had = blocks(&s);
        let labels = s.page_labels().to_vec();
        let key = key_of(&s, folio);
        done(&mut s, "pages.row", json!({ "key": key }));
        done(&mut s, "navigator.delete", json!({"kind": "pages"}));
        done(&mut s, "preview.apply", json!({}));
        assert_eq!(blocks(&s), had - 1, "Delete on {folio} deletes its block");
        assert!(!s.page_labels().iter().any(|l| l == folio), "{folio} is gone");
        done(&mut s, "edit.undo", json!({}));
        assert_eq!(blocks(&s), had, "undo brings the block back");
        assert_eq!(s.page_labels(), labels, "and its pages");
    }
}

/// Two marked pages of one list delete it once; a drawn page marked with a generated one go in one step, which one
/// undo takes back.
#[test]
fn marked_pages_of_one_block_delete_it_once_and_a_mixed_marking_is_one_step() {
    let tmp = Tmp::new("report-place-marked");
    let mut s = sample_with_a_place(&tmp);
    let had = blocks(&s);
    let labels = s.page_labels().to_vec();
    let parts = block_folios(&s, "901");
    assert!(parts.len() > 1, "the parts list has two pages: {parts:?}");
    for folio in &parts[..2] {
        let key = key_of(&s, folio);
        done(&mut s, "pages.row", json!({ "key": key }));
        done(&mut s, "navigator.mark", json!({"kind": "pages"}));
    }
    done(&mut s, "navigator.delete", json!({"kind": "pages"}));
    done(&mut s, "preview.apply", json!({}));
    assert_eq!(blocks(&s), had - 1, "the parts list goes once");
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(s.page_labels(), labels);
    s.shutdown();

    let tmp = Tmp::new("report-place-mixed");
    let mut s = sample_with_a_place(&tmp);
    for folio in ["103", "960"] {
        let key = key_of(&s, folio);
        done(&mut s, "pages.row", json!({ "key": key }));
        done(&mut s, "navigator.mark", json!({"kind": "pages"}));
    }
    done(&mut s, "navigator.delete", json!({"kind": "pages"}));
    done(&mut s, "preview.apply", json!({}));
    assert!(!s.page_labels().iter().any(|l| l == "103" || l == "960"));
    assert_eq!(blocks(&s), had - 1);
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(
        s.page_labels(),
        labels,
        "one undo brings back the page and the block"
    );
    assert_eq!(blocks(&s), had);
}

/// The menu of a row of a marking of several rows names what the marking deletes, by how many pages and report blocks
/// go, and offers Copy pages… only while every marked row is a page record; with a divider page marked, Delete is greyed
/// with its reason. The block's name stands only where the row is the whole marking.
#[test]
fn the_menu_of_a_marked_row_says_what_the_marking_deletes() {
    let tmp = Tmp::new("report-place-marking-menu");
    let mut s = sample_with_a_place(&tmp);
    // The marking of the rows of `folios`, and the Delete and Copy pages… of the menu of the row of `at`.
    let menu_of_marking = |s: &mut ShellModel, folios: &[&str], at: &str| {
        done(s, "navigator.select", json!({"kind": "pages", "keys": []}));
        for folio in folios {
            let key = key_of(s, folio);
            done(s, "pages.row", json!({ "key": key }));
            done(s, "navigator.mark", json!({"kind": "pages"}));
        }
        let key = key_of(s, at);
        let row = s
            .shown_rows(NavKind::Pages)
            .into_iter()
            .find(|r| r.key == key)
            .expect("the row on show");
        let menu = pages_tree_menu(s, &row);
        let delete = menu
            .iter()
            .find(|i| i.id == "navigator.delete")
            .cloned()
            .expect("Delete");
        (delete, menu.iter().any(|i| i.id == "pages.copy"))
    };
    let (delete, copy) = menu_of_marking(&mut s, &["103", "960"], "960");
    assert_eq!(
        (delete.label.as_str(), delete.enabled, copy),
        ("Delete 1 page and 1 report block", true, false)
    );
    let (delete, _) = menu_of_marking(&mut s, &["901", "960"], "901");
    assert_eq!(delete.label, "Delete 2 report blocks");
    let (delete, copy) = menu_of_marking(&mut s, &["102", "103"], "103");
    assert_eq!((delete.label.as_str(), copy), ("Delete 2 pages", true));
    let (delete, _) = menu_of_marking(&mut s, &["100", "960"], "960");
    assert!(!delete.enabled, "a marked divider page greys Delete");
    assert_eq!(
        delete.reason.as_deref(),
        Some("A divider page belongs to its section. Switch off Divider in the section's Properties.")
    );
    // The place alone marked: its own name.
    let (delete, _) = menu_of_marking(&mut s, &["960"], "960");
    assert_eq!(delete.label, "Delete report block “Safety I/O list” (960)");

    // A block is named as its row of the Report blocks list reads it, in a Dutch window too.
    done(&mut s, "navigator.show", json!({"kind": "blocks"}));
    let listed: Vec<String> = s
        .shown_rows(NavKind::Blocks)
        .into_iter()
        .map(|r| r.label)
        .collect();
    done(&mut s, "view.language", json!({ "value": "nl" }));
    let (delete, _) = menu_of_marking(&mut s, &["901"], "901");
    done(&mut s, "view.language", json!({ "value": "en" }));
    let name = delete
        .label
        .strip_prefix("Rapportblok “")
        .and_then(|l| l.split('”').next())
        .unwrap_or_else(|| panic!("{}", delete.label));
    assert!(listed.iter().any(|l| l == name), "{name} among {listed:?}");
}

/// Report block…'s preview of a kind that has rows neither in the project nor in the sample shows the list's place, as
/// the new list will stand: no project is open and the sample has no safety channel.
#[test]
fn the_report_forms_preview_shows_the_place_of_a_kind_without_rows() {
    let tmp = Tmp::new("report-place-preview");
    let mut config = tmp.config();
    config.resources.sample_dir = Some(std::path::PathBuf::from(common::SAMPLE));
    let s = ShellModel::new(Mode::Gui, config);
    let (_, folio, pages) = s.report_preview_for("safety_io_list", false);
    let pages = pages.as_ref().as_ref().map(|p| p.pages.len());
    assert_eq!((folio.as_str(), pages), ("99999", Ok(1)));
}

/// A block's place is a page of its list at the window: its title block prints its folio and title, and the function
/// and location a printed list page of its section prints; List columns… and Rows of your own… open their forms on it,
/// and Export list… writes the empty list: its headings and no row.
#[test]
fn a_place_prints_its_title_block_and_takes_the_list_commands() {
    let tmp = Tmp::new("report-place-window");
    let mut s = sample_with_a_place(&tmp);
    // What the title block of the page of `folio` prints in the cell of each path.
    let title_block = |s: &mut ShellModel, folio: &str| -> Vec<String> {
        done(s, "page.goto", json!({ "folio": folio }));
        let facts = s.frame_facts().expect("the frame of the page on show");
        ["page.folio", "page.title", "page.function", "page.location"]
            .iter()
            .map(|path| {
                facts
                    .cells
                    .iter()
                    .find(|c| {
                        c.value
                            .as_deref()
                            .is_some_and(|v| v.contains(&format!("{{{path}")))
                    })
                    .map(|c| c.printed.clone())
                    .unwrap_or_else(|| panic!("a cell of {path}"))
            })
            .collect()
    };
    let place = title_block(&mut s, "960");
    // The parts list of the same section, which prints.
    let printed = title_block(&mut s, "901");
    assert!(place[0].contains("960"), "{place:?}");
    assert!(place[1].contains("Safety I/O list"), "{place:?}");
    assert!(printed[3].contains('+'), "the section's location: {printed:?}");
    assert_eq!(place[2..], printed[2..], "function and location");

    done(&mut s, "page.goto", json!({ "folio": "960" }));
    for action in ["report_block.columns", "report_block.rows"] {
        done(&mut s, action, json!({}));
        assert!(s.dialog().is_some(), "{action} opens its form on the place");
        done(&mut s, "ui.dismiss", json!({}));
    }
    let file = tmp.path("safety.csv");
    done(&mut s, "lists.export", json!({ "path": file.to_string_lossy() }));
    let text = std::fs::read_to_string(&file).expect("the list's file");
    let lines: Vec<&str> = text.trim_start_matches('\u{feff}').lines().collect();
    assert_eq!(lines.len(), 1, "the headings alone: {lines:?}");
}

/// A reorder, a copy or Save as macro… of a page the program makes says why by what the page is: a report page takes
/// its number from its report block, a divider page stands at its section's first folio, and Save as macro… takes drawn
/// pages.
#[test]
fn a_page_the_program_makes_is_refused_by_what_it_is() {
    let tmp = Tmp::new("report-place-refusals");
    let mut s = sample_with_a_place(&tmp);
    let divider = "A divider page is always the first page of its section. To move it, use Edit section… on the row of the section.";
    let report = "The number of a report page comes from its report block. Change First page in the properties of the block.";
    let reorder = |folio: &str| json!({"pages": [folio], "section": ""});
    assert_eq!(common::failed(&mut s, "pages.reorder", reorder("100")), divider);
    assert_eq!(common::failed(&mut s, "pages.reorder", reorder("960")), report);
    assert_eq!(
        common::failed(&mut s, "pages.copy", json!({"pages": ["100"], "offset": 1})),
        divider
    );
    for folio in ["960", "100"] {
        assert_eq!(
            common::failed(&mut s, "macros.save", json!({"kind": "page", "pages": [folio]})),
            "Save as macro… only works on drawn pages, not on a report page or a divider page.",
            "{folio}"
        );
    }
}

/// Print… and Export PDF on a block's place: the current page is no choice while the page on show does not print, and a
/// Pages text that names the place says that it is not printed, before anything is built.
#[test]
fn the_page_choice_says_that_a_place_does_not_print() {
    let tmp = Tmp::new("report-place-print");
    let mut s = sample_with_a_place(&tmp);
    done(&mut s, "page.goto", json!({ "folio": "960" }));
    assert_eq!(
        common::refused(&mut s, "file.print", json!({"range": "current"})),
        "reason-print-no-current"
    );
    done(&mut s, "ui.dismiss", json!({}));
    done(
        &mut s,
        "file.print",
        json!({"range": "pages", "pages": "103, 960"}),
    );
    let choice = &s.print_dialog().expect("the print dialog").choice;
    assert!(
        !choice
            .ranges()
            .contains(&ew_viewmodel::shell::outputs::print::PrintRange::Current),
        "{:?}",
        choice.ranges()
    );
    assert_eq!(
        (
            choice
                .pages_error
                .as_ref()
                .and_then(ew_viewmodel::strings::Kept::words)
                .as_deref(),
            choice.selection()
        ),
        (
            Some("960 is not printed because the report has no rows yet."),
            None
        )
    );
    done(&mut s, "ui.dismiss", json!({}));
}

/// Report block… and the lists of the Output tab see a list without rows by its place: the form says the kind is a list
/// of the set already, at the place's folio.
#[test]
fn the_report_form_sees_a_list_without_rows_by_its_place() {
    let tmp = Tmp::new("report-place-had");
    let mut s = sample_with_a_place(&tmp);
    done(&mut s, "report_block.new", json!({}));
    s.set_form_field("kind", "safety_io_list");
    let form = common::form(&s);
    let note = s.form_note(&form, "kind").unwrap_or_default();
    assert!(note.contains("960"), "{note}");
}

/// F2 on a generated page renames its report block: the editor opens with the stored title, `{n}` included, and the
/// typed title keeps it; a title in several languages opens on its text, without the sheet's mark of the others.
#[test]
fn rename_on_a_generated_page_renames_its_block_and_keeps_n() {
    let tmp = Tmp::new("report-place-rename");
    let mut s = sample_with_a_place(&tmp);
    // The place's block, titled in every shipped language by Report block….
    let key = key_of(&s, "960");
    done(&mut s, "pages.row", json!({ "key": key }));
    done(&mut s, "navigator.rename", json!({"kind": "pages"}));
    assert_eq!(s.nav_rename().map(|r| r.text.as_str()), Some("Safety I/O list"));
    done(
        &mut s,
        "navigator.rename",
        json!({"kind": "pages", "cancel": true}),
    );
    let key = key_of(&s, "901");
    done(&mut s, "pages.row", json!({ "key": key }));
    done(&mut s, "navigator.rename", json!({"kind": "pages"}));
    let opened = s.nav_rename().map(|r| r.text.clone()).unwrap_or_default();
    assert!(opened.contains("{n}"), "the stored title: {opened}");
    done(
        &mut s,
        "navigator.rename",
        json!({"kind": "pages", "text": "Bill of parts {n}"}),
    );
    // Each page of the list is titled with its own number.
    let folios = block_folios(&s, "901");
    assert!(folios.len() > 1, "{folios:?}");
    for (n, folio) in (1..).zip(&folios) {
        let title = s
            .page_rows()
            .iter()
            .find(|r| r.folio == *folio)
            .map(|r| r.title.clone())
            .unwrap_or_default();
        assert!(
            title.starts_with(&format!("Bill of parts {n}")),
            "{folio}: {title}"
        );
    }
}

/// The stored title of the report block that the page `folio` is of, read from the saved project.
fn stored_block_title(s: &mut ShellModel, folio: &str) -> serde_json::Value {
    let block = s
        .page_rows()
        .iter()
        .find(|r| r.folio == folio)
        .and_then(|r| r.block)
        .unwrap_or_else(|| panic!("{folio} is a page of a report block"));
    done(s, "file.save", json!({}));
    let folder = s.project_folder().expect("a project").to_owned();
    let (session, _) = ew_api::Session::open_read_only(&folder, "test").expect("the saved project");
    session
        .stored_field_json("report_block", block, "title")
        .expect("a title")
}

/// FT-2515: a block the window titled in every shipped language keeps its other languages when a person types a new
/// title through a field of one language, F2 in Pages and the Title row of Properties alike: the typed text writes the
/// language the field opened on (the project's source language, English in the sample), and the Dutch title stays.
#[test]
fn a_rename_writes_the_language_it_opened_on_and_keeps_the_others() {
    let tmp = Tmp::new("report-place-languages");
    let mut s = sample_with_a_place(&tmp);
    let before = stored_block_title(&mut s, "960");
    let dutch = before.get("nl-NL").cloned().expect("a Dutch title");
    let key = key_of(&s, "960");
    done(&mut s, "pages.row", json!({ "key": key }));
    done(&mut s, "navigator.rename", json!({"kind": "pages"}));
    assert_eq!(s.nav_rename().map(|r| r.text.as_str()), Some("Safety I/O list"));
    done(
        &mut s,
        "navigator.rename",
        json!({"kind": "pages", "text": "Safety channels"}),
    );
    let after = stored_block_title(&mut s, "960");
    assert_eq!(
        (after.get("en-GB"), after.get("nl-NL")),
        (Some(&json!("Safety channels")), Some(&dutch)),
        "{after}"
    );
    // The Title row of the block's Properties, the block selected as Report blocks selects it.
    let block = s
        .page_rows()
        .iter()
        .find(|r| r.folio == "960")
        .and_then(|r| r.block)
        .expect("960's block");
    done(&mut s, "select.set", json!({ "ids": [block.to_string()] }));
    done(&mut s, "props.edit", json!({"row": "report_block/title"}));
    done(&mut s, "props.input", json!({"text": "Safety I/O"}));
    done(&mut s, "props.commit", json!({}));
    let after = stored_block_title(&mut s, "960");
    assert_eq!(
        (after.get("en-GB"), after.get("nl-NL")),
        (Some(&json!("Safety I/O")), Some(&dutch)),
        "{after}"
    );
}

/// A project that names no language shows and prints its texts in English, in a Dutch window too (doc 09 §4.7), so a
/// block's title typed anew there opens on and writes English, the language the window shows it in: the exported page
/// prints the typed title, the Dutch title stays, and an English window shows the typed title where it showed the
/// English one.
#[test]
fn a_title_typed_in_a_dutch_window_of_a_project_without_languages_prints_as_typed() {
    let tmp = Tmp::new("report-title-no-languages");
    let mut s = common::new_project(&tmp);
    done(&mut s, "view.language", json!({ "value": "nl" }));
    done(&mut s, "report_block.new", json!({"kind": "toc", "folio": "960"}));
    done(&mut s, "navigator.show", json!({"kind": "pages"}));
    let title = |s: &ShellModel| {
        s.page_rows()
            .iter()
            .find(|r| r.folio == "960")
            .map(|r| r.title.clone())
    };
    let shown = title(&s);
    let key = key_of(&s, "960");
    done(&mut s, "pages.row", json!({ "key": key }));
    done(&mut s, "navigator.rename", json!({"kind": "pages"}));
    assert_eq!(
        s.nav_rename().map(|r| r.text.clone()),
        shown,
        "it opens on what the window shows"
    );
    done(
        &mut s,
        "navigator.rename",
        json!({"kind": "pages", "text": "Overzicht van de bladen"}),
    );
    let stored = stored_block_title(&mut s, "960");
    done(&mut s, "view.language", json!({ "value": "en" }));
    let english = title(&s);
    let folder = s.project_folder().expect("a project").to_owned();
    s.shutdown();
    assert_eq!(english.as_deref(), Some("Overzicht van de bladen"), "{stored}");
    assert_eq!(stored.get("nl-NL"), Some(&json!("Inhoudsopgave")), "{stored}");
    let (session, _) = ew_api::Session::open_read_only(&folder, "test").expect("the saved project");
    let svg = session
        .export_svg(&ew_api::output::ExportOptions {
            pages: ew_api::output::PageSelection::Folios(vec!["960".to_owned()]),
            ..ew_api::output::ExportOptions::default()
        })
        .expect("the page exports");
    assert!(
        svg.files
            .iter()
            .any(|f| f.text.contains("Overzicht van de bladen")),
        "the exported page prints the typed title"
    );
}
