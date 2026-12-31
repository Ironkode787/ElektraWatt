// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Report… for a kind of list the set already has as a page:
//! the form says where it is under its Report field, and after Create the toast
//! names that page with Go to page beside Undo. The sample's cable overview from 906.

use crate::common;

use common::{Tmp, done, toast};
use ew_viewmodel::shell::{Dialog, Mode};
use serde_json::json;

#[test]
fn a_list_the_set_has_is_named_with_its_page() {
    let tmp = Tmp::new("report-kind-had");
    let mut s = tmp.sample_in(Mode::Gui, true, "101");
    done(
        &mut s,
        "report_block.new",
        json!({"kind": "cable_overview_diagrams"}),
    );
    let Some(Dialog::Form(form)) = s.dialog().cloned() else {
        panic!("the Report form: {:?}", s.dialog())
    };
    let note = s.form_note(&form, "kind").unwrap_or_default();
    assert!(
        note.contains("already has Cable overview and diagrams on page 906"),
        "{note}"
    );
    // The way to that page is one the form has: Cancel, then the page in Pages (it named a Go to page the form has not).
    assert!(
        note.contains("choose Cancel and click page 906 in Pages."),
        "{note}"
    );
    let _ = s.dispatch("ui.dismiss", &json!({}));
    done(
        &mut s,
        "report_block.new",
        json!({"kind": "cable_overview_diagrams", "folio": "960"}),
    );
    assert!(
        toast(&s).contains("The set already had one on page 906"),
        "{}",
        toast(&s)
    );
    let entry = s.notifications().entries().next().expect("the toast").clone();
    assert!(entry.actions().contains(&"undo"), "{:?}", entry.actions());
    done(
        &mut s,
        "notifications.run",
        json!({"entry": entry.serial, "action": "go_to"}),
    );
    assert_eq!(common::state(&s)["page"], "906");
}

/// Open consumables on a set without that list opens the form that makes it, and the form says why nothing was opened.
#[test]
fn open_a_list_the_set_has_not_says_so_in_the_form() {
    let tmp = Tmp::new("report-kind-none");
    let mut s = tmp.empty_shell(Mode::Gui);
    common::make_project(&mut s, &tmp.0.join("new.ew"), &[]);
    done(&mut s, "lists.consumables", json!({}));
    let Some(Dialog::Form(form)) = s.dialog().cloned() else {
        panic!("the Report form: {:?}", s.dialog())
    };
    let note = s.form_note(&form, "kind").unwrap_or_default();
    assert_eq!(
        note,
        "The set has no consumables yet. Use Create to add the pages."
    );
}

/// The parts list is a list of two kinds, the list device by device and the summary (the BOM): a set that has either has
/// its parts list. The form for Parts list names the one the set has and its page (the sample's Parts summary on 901)
/// before Create, where a second list was made without a word; the toast after stays for a list of the same kind.
#[test]
fn a_set_with_the_parts_summary_has_its_parts_list() {
    let tmp = Tmp::new("report-kind-had-parts");
    let mut s = tmp.sample_in(Mode::Gui, true, "101");
    done(&mut s, "report_block.new", json!({"kind": "parts_list"}));
    let Some(Dialog::Form(form)) = s.dialog().cloned() else {
        panic!("the Report form: {:?}", s.dialog())
    };
    let note = s.form_note(&form, "kind").unwrap_or_default();
    assert!(note.contains("already has Parts summary on page 901"), "{note}");
}

/// Creating a report block whose page has rows (such as Consumables) switches the window to the new page so Export
/// list exports that list instead of the page that was open before.
#[test]
fn creating_a_report_block_with_rows_shows_its_new_page() {
    let tmp = Tmp::new("report-kind-shows-new");
    let mut s = tmp.sample_in(Mode::Gui, true, "101");
    done(
        &mut s,
        "report_block.new",
        json!({"kind": "consumables", "folio": "960"}),
    );
    assert_eq!(common::state(&s)["page"], "960");
    // Creating a second list of a kind the set already has also opens the new page; the toast's Go to page still goes
    // to the earlier one.
    done(
        &mut s,
        "report_block.new",
        json!({"kind": "cable_overview_diagrams", "folio": "970"}),
    );
    assert_eq!(common::state(&s)["page"], "970");
    let entry = s.notifications().entries().next().expect("the toast").clone();
    done(
        &mut s,
        "notifications.run",
        json!({"entry": entry.serial, "action": "go_to"}),
    );
    assert_eq!(common::state(&s)["page"], "906");
}

/// Wire colours and sizes made as a page of its own shows that page, as every new list does.
#[test]
fn the_wire_colour_table_on_its_own_page_is_shown() {
    let tmp = Tmp::new("wire-colours-shown");
    let mut s = tmp.empty_shell(Mode::Gui);
    common::make_project(&mut s, &tmp.0.join("new.ew"), &[]);
    let colours: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../content/profiles/colour/company.dbu-wh-24v.json"
    ))
    .unwrap();
    done(
        &mut s,
        "command.run",
        json!({"cmd": "project.settings.set", "params": {"member": "colour_profile", "value": colours}}),
    );
    done(
        &mut s,
        "report_block.wire_standard",
        json!({"place": "page", "folio": "961"}),
    );
    assert_eq!(common::state(&s)["page"], "961");
}
