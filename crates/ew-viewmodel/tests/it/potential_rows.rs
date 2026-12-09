// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A row of the Potentials list shows its potential in Properties: one with a definition its definition, one without
//! (named by its connection point, `-104A1-A2:2`) its wires. Such a row selected the connection point that names it, no
//! record, and Properties said "Object no longer exists".

use crate::common::{Tmp, done};
use ew_viewmodel::navigators::NavKind;
use ew_viewmodel::shell::Mode;
use serde_json::json;

#[test]
fn every_potential_row_shows_something_in_properties() {
    let tmp = Tmp::new("potential-rows");
    let mut s = tmp.sample_in(Mode::Headless, true, "104");
    done(&mut s, "navigator.show", json!({"kind": "potentials"}));
    let rows: Vec<(String, String)> = {
        let n = s.nav(NavKind::Potentials).expect("the Potentials list");
        let t = n.table().expect("its rows");
        t.nodes
            .iter()
            .filter(|n| n.parent.is_none())
            .map(|n| (n.key.clone(), n.label.clone()))
            .collect()
    };
    assert!(
        rows.iter().any(|(_, l)| l == "-104A1-A2:2"),
        "a potential named by its point"
    );
    for (key, label) in &rows {
        done(
            &mut s,
            "navigator.select",
            json!({"kind": "potentials", "keys": [key]}),
        );
        let sheet = s.property_grid().sheet().expect("a sheet");
        assert!(
            sheet.missing == 0 && sheet.header.items > 0,
            "{label}: {}",
            ew_viewmodel::properties::empty_sheet_text(sheet)
        );
    }
}
