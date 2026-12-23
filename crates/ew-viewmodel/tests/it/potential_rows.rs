// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A row of the Potentials list shows its potential in Properties: one with a definition its definition, one without
//! (known by a connection point, a PLC output's `Q1.1`) its wires. Such a row selected the connection point that names it, no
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
    let rows: Vec<(String, String, bool)> = {
        let n = s.nav(NavKind::Potentials).expect("the Potentials list");
        let t = n.table().expect("its rows");
        t.nodes
            .iter()
            .filter(|n| n.parent.is_none())
            .map(|n| (n.key.clone(), n.label.clone(), n.kinds == ["cp"]))
            .collect()
    };
    assert!(
        rows.iter().any(|(_, _, by_point)| *by_point),
        "a potential known by its point"
    );
    for (key, label, by_point) in &rows {
        done(
            &mut s,
            "navigator.select",
            json!({"kind": "potentials", "keys": [key]}),
        );
        // An empty selection shows the page: a potential known by its point selects its wires, a bus line's as well.
        assert!(
            !by_point || !s.selection().items.is_empty(),
            "{label} selects nothing"
        );
        let sheet = s.property_grid().sheet().expect("a sheet");
        assert!(
            sheet.missing == 0 && sheet.header.items > 0,
            "{label}: {}",
            ew_viewmodel::properties::empty_sheet_text(sheet)
        );
    }
}
