// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! At shell level: Output ▸ Parts list.

use crate::common;
use ew_viewmodel::key;
use ew_viewmodel::strings::Key;

use common::{Tmp, done};
use ew_viewmodel::actions;
use ew_viewmodel::shell::{Mode, ShellModel};
use ew_viewmodel::strings;
use serde_json::json;

/// On the sample, Parts list opens the first page of the parts list (the `parts_summary` block at folio 901)
/// in the focused group.
#[test]
fn parts_list_opens_the_first_page_of_the_bom_block() {
    let tmp = Tmp::new("h40-parts");
    let mut shell = tmp.sample_shell("102");
    let meta = actions::find("lists.parts").expect("registered");
    assert_eq!(strings::text(Key::run_time(&meta.label_key())), "Open parts list");
    assert_eq!(strings::text(key!("bar-lists-parts")), "Parts list");
    assert_eq!((meta.enabled)(&shell), Ok(()));
    let folio = shell.parts_list_folio().expect("The sample has a parts list");
    assert_eq!(folio, "901");
    done(&mut shell, "lists.parts", json!({}));
    let row = shell
        .current_page()
        .and_then(|p| shell.row_index(p))
        .map(|i| shell.page_rows()[i].clone())
        .expect("a page is shown");
    assert_eq!(row.folio, "901");
    assert!(row.generated, "the parts list is a generated report page");
}

/// The Lists group's rule (doc 16a-layout §5.3): a project without a parts list is not greyed out of Parts list; in a
/// window it leads straight to making one (Report block… on the parts list), headless it says in words where one is
/// made. A part a person made himself is listed as the starter's are, so no part of the project is needed for the way.
#[test]
fn parts_list_without_a_bom_block_leads_to_making_one() {
    let tmp = Tmp::new("h40-noparts");
    let mut shell = tmp.empty_shell(Mode::Gui);
    let meta = actions::find("lists.parts").expect("registered");
    assert_eq!((meta.enabled)(&shell), Err(key!("reason-no-project").into()));
    crate::common::make_project(&mut shell, &tmp.0.join("new.ew"), &[]);
    assert_eq!(shell.parts_list_folio(), None);
    assert_eq!((meta.enabled)(&shell), Ok(()));
    done(&mut shell, "lists.parts", json!({}));
    let f = common::form(&shell);
    assert_eq!(f.action, "report_block.new");
    assert_eq!(f.fields[0].value, "parts_list");

    let tmp = Tmp::new("h40-noparts-headless");
    let mut shell = tmp.empty_shell(Mode::Headless);
    crate::common::make_project(&mut shell, &tmp.0.join("new.ew"), &[]);
    let ew_viewmodel::shell::Outcome::Refused { reason } = shell.dispatch("lists.parts", &json!({})) else {
        panic!("headless, there is no form to lead to")
    };
    assert_eq!(
        strings::render(&reason),
        "The project has no parts list yet. Use Report… on the Output tab to create one."
    );
}

/// Every button of the Output tab's Lists group is on show and pressable in a new project that has none of its lists
/// yet: none is greyed because its list does not exist.
#[test]
fn the_lists_buttons_are_pressable_before_their_lists_exist() {
    let tmp = Tmp::new("lists-pressable");
    let mut shell = tmp.empty_shell(Mode::Gui);
    crate::common::make_project(&mut shell, &tmp.0.join("new.ew"), &[]);
    let lists: Vec<_> = actions::ACTIONS
        .iter()
        .filter(|m| {
            m.placement
                .is_some_and(|p| p.group == ew_viewmodel::command_bar::Group::Lists)
        })
        .collect();
    assert!(
        lists.iter().any(|m| m.id == "report_block.wire_standard"),
        "Wire colours and sizes is a button of Lists"
    );
    for meta in lists {
        assert_eq!((meta.enabled)(&shell), Ok(()), "{}", meta.id);
    }
}

/// In a project open read-only no button of Lists or Workshop opens a form whose Create would be refused: a button
/// that makes a list the project lacks says at once that the project is read-only, as Wire colours and sizes… does,
/// and a form any other button opens is one the project takes.
#[test]
fn the_lists_and_workshop_buttons_make_nothing_in_a_read_only_project() {
    let tmp = Tmp::new("lists-read-only");
    let mut shell = tmp.empty_shell(Mode::Gui);
    let dir = tmp.0.join("new.ew");
    crate::common::make_project(&mut shell, &dir, &[]);
    done(&mut shell, "file.close", json!({}));
    done(
        &mut shell,
        "file.open",
        json!({"dir": dir.to_string_lossy(), "read_only": true}),
    );
    let read_only = strings::text(key!("reason-read-only"));
    let buttons = actions::ACTIONS.iter().filter(|m| {
        m.placement.is_some_and(|p| {
            matches!(
                p.group,
                ew_viewmodel::command_bar::Group::Lists | ew_viewmodel::command_bar::Group::Workshop
            )
        })
    });
    let mut refused = Vec::new();
    for meta in buttons {
        // A greyed button says its own reason in its tooltip.
        if (meta.enabled)(&shell).is_err() {
            continue;
        }
        let out = shell.dispatch(meta.id, &json!({}));
        if let Some(ew_viewmodel::shell::Dialog::Form(f)) = shell.dialog() {
            let action = f.action;
            let form = actions::find(action).expect("registered");
            assert_eq!((form.enabled)(&shell), Ok(()), "{} opened {action}", meta.id);
            done(&mut shell, "ui.dismiss", json!({}));
        }
        if let ew_viewmodel::shell::Outcome::Refused { reason } = out {
            assert_eq!(strings::render(&reason), read_only, "{}", meta.id);
            refused.push(meta.id);
        }
    }
    assert!(refused.contains(&"lists.parts"), "{refused:?}");
}

/// "the command ends with the BOM's first page fitted in the canvas and its row selected in the page
/// tree", and "dismiss the earlier export toast". After a PDF export on 102, zoomed in, Parts list shows 901 at the
/// fit zoom, marks its row (the row cursor on it) and leaves no export toast on screen.
#[test]
fn parts_list_fits_the_page_selects_its_row_and_dismisses_the_export_toast() {
    let tmp = Tmp::new("h40-ft1028");
    let mut shell = tmp.sample_shell("102");
    done(&mut shell, "view.zoom_in", json!({}));
    let path = tmp.0.join("set.pdf");
    done(
        &mut shell,
        "file.export_pdf",
        json!({"path": path.to_string_lossy()}),
    );
    let toasts =
        |s: &ShellModel| -> Vec<&'static str> { s.notifications().visible().iter().map(|n| n.key).collect() };
    assert_eq!(toasts(&shell), ["export"]);
    done(&mut shell, "lists.parts", json!({}));
    assert_eq!(shell.current_folio(), Some("901"));
    let c = shell.canvas().expect("a canvas");
    assert_eq!(c.zoom(), c.fit_zoom(), "fitted");
    let rows = shell.page_rows();
    let marked: Vec<String> = shell
        .navigator_rows()
        .iter()
        .filter(|r| shell.navigator().is_marked(&r.key))
        .filter_map(|r| match r.kind {
            ew_viewmodel::navigator::RowKind::Page(i) => Some(rows[i].folio.clone()),
            ew_viewmodel::navigator::RowKind::Node { .. } => None,
        })
        .collect();
    assert_eq!(marked, ["901"]);
    // The export's toast is gone, and the one toast says the set's list was opened (`parts_list_again`); every device
    // of the sample has a part, so no toast says one is unlisted (`parts_unlisted`).
    assert_eq!(toasts(&shell), ["edit"]);
}

/// FT-3098: right-clicking the cover page does not offer Wire colours and sizes, while the Output tab of the
/// command bar (Lists group) and the Output menu keep it.
#[test]
fn cover_page_menu_omits_wire_standard_and_bar_and_menu_keep_it() {
    use ew_viewmodel::actions::{Menu, MenuEntry, menu_model};
    use ew_viewmodel::command_bar::{Group, MenuSpot, Tab, canvas_menu, command_bar_of};

    let tmp = Tmp::new("ft3098-cover-menu");
    let shell = tmp.sample_shell("1");
    assert_eq!(
        shell.page_rows().get(shell.page_index()).map(|p| &p.kind),
        Some(&ew_api::PageType::TitlePage),
        "folio 1 is the cover page"
    );
    let bar = command_bar_of(&shell, Tab::Output);
    assert!(
        bar.groups
            .iter()
            .filter(|g| g.group == Group::Lists)
            .flat_map(|g| g.buttons.iter())
            .any(|b| b.id == "report_block.wire_standard"),
        "Wire colours and sizes stays on Output ▸ Lists in the command bar"
    );
    let menu = menu_model(&shell);
    let output = menu.iter().find(|m| m.menu == Menu::Output).expect("Output menu");
    let has_in_entries = |entries: &[MenuEntry]| -> bool {
        fn find(entries: &[MenuEntry]) -> bool {
            entries.iter().any(|e| match e {
                MenuEntry::Item(i) => i.id == "report_block.wire_standard",
                MenuEntry::Submenu { items, .. } => {
                    items.iter().any(|i| i.id == "report_block.wire_standard")
                }
                MenuEntry::Group { entries, .. } => find(entries),
                MenuEntry::Separator => false,
            })
        }
        find(entries)
    };
    assert!(
        has_in_entries(&output.entries),
        "Wire colours and sizes stays in the Output menu"
    );
    let cover_menu = canvas_menu(&shell, MenuSpot::Sheet, None);
    assert!(
        !cover_menu.iter().any(|i| i.id == "report_block.wire_standard"),
        "cover page context menu must not offer report_block.wire_standard: {cover_menu:?}"
    );
}
