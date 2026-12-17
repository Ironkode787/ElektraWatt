// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Undo of a drawing setting names the setting, that of a field the field.
//! On the sample.

use crate::common;

use common::{Tmp, done, toast};
use ew_viewmodel::shell::Mode;
use serde_json::json;

#[test]
fn undo_of_print_wire_numbers_names_it() {
    let tmp = Tmp::new("undo-names-setting");
    let mut s = tmp.sample_in(Mode::Headless, true, "101");
    // A project that prints no wire numbers: the sample, which prints them, with them switched off.
    done(&mut s, "project.wire_numbers", json!({"on": false}));
    done(&mut s, "project.wire_numbers", json!({"on": true}));
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(toast(&s), "Undone: Show wire numbers on the pages");
}

/// The Undo of a field set names the field, not the command's "Set property".
#[test]
fn undo_of_a_field_names_it() {
    let tmp = Tmp::new("undo-names-field");
    let mut s = tmp.sample_in(Mode::Headless, true, "201");
    done(
        &mut s,
        "command.run",
        json!({"cmd": "fields.set", "params": {"kind": "device", "targets": [{"ref": "tag:-201M1"}],
            "path": "duty.cycles", "value": "12"}}),
    );
    done(&mut s, "edit.undo", json!({}));
    assert!(
        toast(&s).starts_with("Undone: Set Cycles per minute"),
        "{}",
        toast(&s)
    );
}
