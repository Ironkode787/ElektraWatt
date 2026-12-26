// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The letter a device placed from a part gets is the one the check asks of it (EW-RDS-003): both read where the part is
//! listed, whichever of its functions is placed first.

use crate::common::{Tmp, at, done, own_of, state};
use ew_viewmodel::shell::{Mode, ShellModel};
use serde_json::json;

/// Places function `template` of part `part` and gives the tag of the new device.
fn placed(s: &mut ShellModel, part: &str, template: usize, k: (i64, i64)) -> String {
    let before: Vec<_> = crate::common::tables(s).reps.iter().map(|r| r.id).collect();
    done(s, "place.pick", json!({ "part": part, "template": template }));
    let p = crate::common::grid_point(s, k);
    done(s, "canvas.press", at(p, json!({"alt": true})));
    done(s, "canvas.release", at(p, json!({"alt": true})));
    let _ = s.dispatch("ui.dismiss", &json!({}));
    let _ = s.dispatch("ui.dismiss", &json!({}));
    let tables = crate::common::tables(s);
    let new = (tables.reps.iter())
        .find(|r| !before.contains(&r.id))
        .expect("a new symbol");
    let label = (tables.cps.iter())
        .find(|c| c.rep == new.id)
        .expect("a pin")
        .label
        .clone();
    label.split(':').next().unwrap_or_default().to_owned()
}

/// A valve's coil placed first makes a valve, Q in EN 81346-2:2009, not the M of an actuating coil; the check finds
/// nothing in it. The same with a copy of the valve in one's own parts.
#[test]
fn a_valves_coil_placed_first_gets_the_letter_the_check_asks() {
    let tmp = Tmp::new("placed-letter");
    let mut s = tmp.new_project_in(Mode::Headless, &[("101", "multi_line", "Valves")]);
    own_of(&mut s, "EW-GEN-VLV-4", "MY-VALVE");
    done(&mut s, "page.goto", json!({ "folio": "101" }));
    for (i, part) in ["EW-GEN-VLV-4", "MY-VALVE"].into_iter().enumerate() {
        let tag = placed(&mut s, part, 1, (10 + 10 * i as i64, 10));
        assert!(tag.contains('Q') && !tag.contains('M'), "{part}: {tag}");
    }
    done(&mut s, "messages.show", json!({ "on": true }));
    done(&mut s, "messages.check", json!({}));
    let said = state(&s)["messages"].to_string();
    assert!(!said.contains("EW-RDS-003"), "{said}");
}
