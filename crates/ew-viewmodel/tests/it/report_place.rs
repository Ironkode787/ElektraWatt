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
                        "A divider page goes with its section: switch off Divider in the section's Properties"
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
            assert!(delete.label.ends_with("” (901–901.1)"), "{}", delete.label);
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
    for folio in ["960", "901.1", "2.1"] {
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
    for folio in ["901", "901.1"] {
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
        Some("A divider page goes with its section: switch off Divider in the section's Properties")
    );
    // The place alone marked: its own name.
    let (delete, _) = menu_of_marking(&mut s, &["960"], "960");
    assert_eq!(delete.label, "Delete report block “Safety I/O list” (960)");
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
                    .find(|c| c.value.as_deref().is_some_and(|v| v.contains(&format!("{{{path}"))))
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
    done(
        &mut s,
        "lists.export",
        json!({ "path": file.to_string_lossy() }),
    );
    let text = std::fs::read_to_string(&file).expect("the list's file");
    let lines: Vec<&str> = text.trim_start_matches('\u{feff}').lines().collect();
    assert_eq!(lines.len(), 1, "the headings alone: {lines:?}");
}

/// Each kind of Report block… says as its hint what gives a list of the kind its rows, which holds whether the project
/// has such rows or not: the sample's wires give a wire list rows.
#[test]
fn a_kinds_hint_says_what_gives_a_list_of_it_rows() {
    let tmp = Tmp::new("report-place-hint");
    let mut s = sample_with_a_place(&tmp);
    done(&mut s, "report_block.new", json!({}));
    let form = common::form(&s);
    assert_eq!(
        s.form_choice_tip(&form, "kind", "wire_list").as_deref(),
        Some("A wire gives this list its rows.")
    );
}

/// A reorder, a copy or Save as macro… of a page the program makes says why by what the page is: a report page takes
/// its number from its report block, a divider page stands at its section's first folio, and Save as macro… takes drawn
/// pages.
#[test]
fn a_page_the_program_makes_is_refused_by_what_it_is() {
    let tmp = Tmp::new("report-place-refusals");
    let mut s = sample_with_a_place(&tmp);
    let divider = "A divider page stands at the first folio of its section; Edit section… on the section's row moves it.";
    let report = "A report page takes its number from its report block: change First folio in the block's properties.";
    let reorder = |folio: &str| json!({"pages": [folio], "end": true});
    assert_eq!(common::failed(&mut s, "pages.reorder", reorder("100")), divider);
    assert_eq!(common::failed(&mut s, "pages.reorder", reorder("960")), report);
    assert_eq!(
        common::failed(&mut s, "pages.copy", json!({"pages": ["100"], "offset": 1})),
        divider
    );
    for folio in ["960", "100"] {
        assert_eq!(
            common::failed(&mut s, "macros.save", json!({"kind": "page", "pages": [folio]})),
            "Save as macro… takes drawn pages: a report page and a divider page are made by the program.",
            "{folio}"
        );
    }
}

/// F2 on a generated page renames its report block: the editor opens with the stored title, `{n}` included, and the
/// typed title keeps it.
#[test]
fn rename_on_a_generated_page_renames_its_block_and_keeps_n() {
    let tmp = Tmp::new("report-place-rename");
    let mut s = sample_with_a_place(&tmp);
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
    let titles: Vec<String> = s
        .page_rows()
        .iter()
        .filter(|r| r.folio.starts_with("901"))
        .map(|r| r.title.clone())
        .collect();
    assert_eq!(titles[0], "Bill of parts 1");
    assert!(titles[1].starts_with("Bill of parts 2"), "{titles:?}");
}
