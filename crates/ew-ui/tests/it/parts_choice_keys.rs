// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A choice list of Parts' sheet is chosen with the keys as a person expects of a closed list (doc 16a §6.13): clicked
//! open, Arrow Down moves to the next choice and Enter takes it, where the page behind Parts moved its cursor. The
//! window's own path on a new project at 1920 × 1080.

use crate::own_parts::{new_project, press};
use crate::relays_paste_and_ip_wires::key;
use crate::support::Tmp;

use ew_ui::visual::Driver;

/// The text of the open sheet's row `path`.
fn row_text(d: &mut Driver, path: &str) -> String {
    d.shell_mut()
        .parts_place()
        .and_then(|p| p.sheet.as_ref())
        .and_then(|o| o.sheet.row(path).map(|r| r.text.clone()))
        .unwrap_or_default()
}

#[test]
fn a_choice_clicked_open_takes_arrow_down_and_enter() {
    let tmp = Tmp::new();
    let mut d = new_project(&tmp);
    d.input(&key("Shift+I"));
    d.settle();
    press(&mut d, "New part…");
    press(&mut d, "Device with symbols");
    press(&mut d, "In the cabinet section");
    assert_eq!(row_text(&mut d, "mech.mount_kind"), "", "Not given at first");
    press(&mut d, "Mounts on");
    d.input(&key("arrowdown"));
    d.settle();
    d.input(&key("Enter"));
    d.settle();
    assert_eq!(
        row_text(&mut d, "mech.mount_kind"),
        "ts35x7_5",
        "the choice after Not given"
    );
}
