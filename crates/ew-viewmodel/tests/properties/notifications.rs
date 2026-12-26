// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! JB6 (FR-UI-042): after a direct grid commit on 8 devices the toast's Undo still works
//! from the notifications log once the toast is gone, and is expired after another commit; toasts of one key replace
//! each other. The log's caps (three visible, 100 kept) are the unit tests of `ew_viewmodel::notifications`.

use crate::common;

use common::{Tmp, done, refused, state};
use ew_viewmodel::properties::{RowValue, find_row};
use ew_viewmodel::shell::{Mode, ShellModel};
use serde_json::json;

fn terminals() -> Vec<String> {
    (1..=8).map(|i| format!("tag:-X1021:{i}")).collect()
}

fn qty(shell: &ShellModel) -> String {
    let sheet = shell.property_grid().sheet().expect("a sheet");
    let (_, row) = find_row(sheet, "device/parts[0].qty").expect("the quantity row");
    match &row.value {
        RowValue::One { text, .. } => text.clone(),
        other => format!("{other:?}"),
    }
}

#[test]
fn a_toasts_undo_works_from_the_log_and_expires_after_another_commit() {
    let tmp = Tmp::new("jb6-grid");
    let mut s = tmp.sample_in(Mode::Headless, true, "102");
    done(&mut s, "select.set", json!({"refs": terminals()}));
    let before = qty(&s);
    done(
        &mut s,
        "props.set",
        json!({"row": "device/parts[0].qty", "value": "2"}),
    );
    assert_eq!(qty(&s), "2");
    let toast = s.toast().expect("the toast of a commit on 8 devices");
    assert_eq!(toast.text, "Set quantity on 8 devices.");
    assert!(s.describe().contains("toast \"Set quantity on 8 devices.\" undo"));
    assert_eq!(state(&s)["toast"]["undo"], true);
    // The toast goes (the window's 8 seconds, or Close); the log keeps it with its Undo.
    done(&mut s, "toast.dismiss", json!({}));
    assert!(s.toast().is_none());
    done(&mut s, "notifications.show", json!({}));
    let d = s.describe();
    assert!(
        d.contains("notifications 1\n  notification 1 \"Set quantity on 8 devices.\" undo"),
        "{d}"
    );
    done(&mut s, "notifications.run", json!({"entry": 1, "action": "undo"}));
    assert_eq!(qty(&s), before, "the log's Undo undid the step");
    assert!(
        s.describe()
            .contains("  notification 1 \"Set quantity on 8 devices.\" undo expired"),
        "spent once it ran"
    );
    // Two more commits: the newer toast replaces the older (one key), and the older one's Undo expires.
    done(
        &mut s,
        "props.set",
        json!({"row": "device/parts[0].qty", "value": "3"}),
    );
    done(
        &mut s,
        "props.set",
        json!({"row": "device/parts[0].qty", "value": "4"}),
    );
    assert_eq!(s.notifications().visible().len(), 1, "one key, one toast");
    let d = s.describe();
    assert!(
        d.contains("  notification 3 \"Set quantity on 8 devices.\" undo\n  notification 2 \"Set quantity on 8 devices.\" undo expired"),
        "{d}"
    );
    assert_eq!(
        refused(&mut s, "notifications.run", json!({"entry": 2, "action": "undo"})),
        "reason-action-undo-later"
    );
    assert_eq!(
        qty(&s),
        "4",
        "an expired Undo changes nothing, and says the later change is why"
    );
    // The newest one is valid, through the toast too.
    done(&mut s, "toast.undo", json!({}));
    assert_eq!(qty(&s), "3");
    assert!(s.describe().contains("status bar: "));
    assert!(
        state(&s)["status"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f == "Notifications 3"),
        "the status bar counts the log"
    );
    s.shutdown();
}

/// A toast whose language puts the changed field first ("aantal ingesteld op 8 apparaten") starts with a capital: the
/// field's label is in sentence case inside the sentence, and the sentence starts where it is made.
#[test]
fn a_toast_that_leads_with_the_field_starts_with_a_capital() {
    let tmp = Tmp::new("jb6-capital");
    let mut s = tmp.sample_in(Mode::Headless, true, "102");
    done(&mut s, "view.language", json!({"value": "nl"}));
    done(&mut s, "select.set", json!({"refs": terminals()}));
    done(
        &mut s,
        "props.set",
        json!({"row": "device/parts[0].qty", "value": "2"}),
    );
    let toast = s
        .toast()
        .expect("the toast of a commit on 8 devices")
        .text
        .clone();
    assert!(toast.contains(" ingesteld op 8 "), "{toast}");
    assert!(toast.starts_with(char::is_uppercase), "{toast}");
    done(&mut s, "view.language", json!({"value": "en"}));
    s.shutdown();
}

#[test]
fn the_toasts_of_a_closed_project_leave_the_screen_and_their_undo_expires() {
    let tmp = Tmp::new("jb6-close");
    let mut s = tmp.sample_in(Mode::Headless, true, "102");
    done(&mut s, "select.set", json!({"refs": terminals()}));
    done(
        &mut s,
        "props.set",
        json!({"row": "device/parts[0].qty", "value": "2"}),
    );
    done(&mut s, "file.close", json!({"discard": true}));
    assert!(s.toast().is_none());
    let entry = s.notifications().get(1).cloned().expect("the log keeps it");
    assert!(!s.notification_valid(&entry));
    assert_eq!(
        refused(&mut s, "notifications.run", json!({"entry": 1, "action": "undo"})),
        "reason-action-project-closed"
    );
    s.shutdown();
}

/// A toast for an act that changed nothing offers no Undo, so it can never remove the step committed before it.
#[test]
fn a_toast_for_a_no_change_act_offers_no_undo() {
    use ew_viewmodel::ew_api::output::{NavKind, NavRole};
    let tmp = Tmp::new("no-change-toast-undo");
    let mut s = tmp.sample_in(Mode::Headless, true, "102");
    let mark_only = |s: &mut ShellModel, tag: &str| {
        done(s, "navigator.show", json!({"kind": "devices"}));
        let marked: Vec<String> = (s.nav(NavKind::Devices).into_iter())
            .flat_map(|n| n.marked().iter().cloned().collect::<Vec<_>>())
            .collect();
        for key in marked {
            done(s, "navigator.mark", json!({"kind": "devices", "key": key}));
        }
        let key = common::row_key(s, NavKind::Devices, NavRole::Device, tag);
        done(s, "navigator.mark", json!({"kind": "devices", "key": key}));
    };
    // Put -102F1 in a new location +CAB9 first, then perform an unrelated edit (page 150).
    mark_only(&mut s, "-102F1");
    done(&mut s, "devices.set_location", json!({"new_location": "CAB9"}));
    done(&mut s, "page.new", json!({"folio": "150"}));
    assert!(s.page_labels().iter().any(|f| f == "150"));
    // Setting the same location again on the same device changes nothing: the toast must offer no Undo.
    mark_only(&mut s, "-102F1");
    let rev_before = s.revision();
    done(&mut s, "devices.set_location", json!({"location": "+CAB9"}));
    assert_eq!(s.revision(), rev_before, "nothing changed");
    let toast = s.toast().expect("the location toast");
    assert_eq!(
        toast.action(),
        None,
        "a no-change toast must offer no Undo: {toast:?}"
    );
    assert_eq!(state(&s)["toast"]["undo"], false);
    assert_eq!(refused(&mut s, "toast.undo", json!({})), "reason-no-toast-undo");
    assert!(
        s.page_labels().iter().any(|f| f == "150"),
        "the earlier step is untouched"
    );
    s.shutdown();
}
