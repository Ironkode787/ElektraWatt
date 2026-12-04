// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The sheet of Parts keeps its texts inside its card (doc 16a §6.27): a contactor of eleven pins on one clamp row of
//! Connection points elides the row's pins, so the table, its last column and the line under it stay left of the
//! pictures' column. The window's own path on a new project at 1920 × 1080.

use crate::own_parts::{new_project, press};
use crate::relays_paste_and_ip_wires::key;
use crate::support::Tmp;

use ew_viewmodel::shell::Outcome;
use serde_json::json;

#[test]
fn a_long_row_of_pins_keeps_connection_points_inside_the_card() {
    let tmp = Tmp::new();
    let mut d = new_project(&tmp);
    d.input(&key("Shift+I"));
    d.settle();
    press(&mut d, "New part…");
    press(&mut d, "Device with symbols");
    let pieces = [
        ("ew.fn.coil", "A1, A2"),
        ("ew.fn.contact-no", "1/L1, 2/T1, 3/L2, 4/T2, 5/L3, 6/T3"),
        ("ew.fn.contact-no", "13, 14"),
        ("ew.fn.contact-nc", "21, 22"),
    ];
    for (i, (what, pins)) in pieces.into_iter().enumerate() {
        let s = d.shell_mut();
        assert_eq!(
            s.dispatch("parts.row", &json!({"table": "pieces"})),
            Outcome::Done
        );
        for (field, value) in [("what", what), ("pins", pins)] {
            let set = json!({"field": format!("pieces[{i}].{field}"), "value": value});
            assert_eq!(s.dispatch("parts.field", &set), Outcome::Done, "{set}");
        }
    }
    d.settle();
    press(&mut d, "Connection points section");
    let labels = d.labels();
    let x = |prefix: &str| {
        labels
            .iter()
            .find(|(l, _)| l.starts_with(prefix))
            .map(|(_, at)| at.0)
            .unwrap_or_else(|| panic!("no widget {prefix}…"))
    };
    // Wired at, the table's last choice, ends where Mounts on, the fields' right column, ends: their right edges meet
    // where their centres are no more than the half width of the table's choice (70 px) apart.
    let (wired, mounts) = (x("Wired at "), x("Mounts on"));
    assert!(
        wired <= mounts + 70,
        "the last column stands in the card: {wired} against {mounts}"
    );
}
