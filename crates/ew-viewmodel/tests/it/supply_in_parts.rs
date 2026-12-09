// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Comes in here… with a field left empty (doc 06 §3.5): an empty field is not known, so a mark named for its
//! signal prints its address alone under it, and one whose far end is not known prints nothing.

use crate::common;

use common::{Tmp, actual_size, done, select_ids, tables};
use serde_json::json;

/// Marks the first interruption point of folio 102 that is no external point, with `location` and `device` as the
/// form gives them; returns what the point prints under it.
fn mark(location: &str, device: &str) -> String {
    let tmp = Tmp::new("supply-in-parts");
    let mut s = actual_size(&tmp, "102");
    let point = tables(&s)
        .reps
        .iter()
        .find(|r| r.ip.as_ref().is_some_and(|ip| !ip.external))
        .expect("an interruption point on 102")
        .id
        .to_string();
    select_ids(&mut s, std::slice::from_ref(&point));
    done(
        &mut s,
        "ip.supply_in",
        json!({"location": location, "device": device}),
    );
    let rep = tables(&s)
        .reps
        .iter()
        .find(|r| r.id.to_string() == point)
        .cloned()
        .expect("the point");
    let ip = rep.ip.expect("still an interruption point");
    assert!(ip.external, "it is an external point");
    ip.continuation
}

#[test]
fn an_empty_field_of_comes_in_here_is_not_known() {
    assert_eq!(mark("", "Q4.1"), "Q4.1", "an address alone");
    assert_eq!(mark("", ""), "", "a far end not known prints nothing");
}

/// The Properties row of where a marked supply comes from offers the project's locations in the Project structure
/// panel's order (the sample's are ordered UP, FLD, CAB, which no sort by code gives).
#[test]
fn the_place_a_supply_comes_from_is_offered_in_the_panels_order() {
    let tmp = Tmp::new("supply-in-order");
    let mut s = actual_size(&tmp, "102");
    let point = tables(&s)
        .reps
        .iter()
        .find(|r| r.ip.as_ref().is_some_and(|ip| !ip.external))
        .expect("an interruption point on 102")
        .id
        .to_string();
    select_ids(&mut s, std::slice::from_ref(&point));
    done(
        &mut s,
        "ip.supply_in",
        json!({"location": "Supply", "device": "-X0"}),
    );
    select_ids(&mut s, std::slice::from_ref(&point));
    done(
        &mut s,
        "props.edit",
        json!({"row": "function/derived.supply_place"}),
    );
    let offered: Vec<String> = s
        .property_grid()
        .choices()
        .expect("the places")
        .items
        .iter()
        .map(|(text, _)| text.clone())
        .collect();
    done(&mut s, "props.cancel", json!({}));
    done(&mut s, "structure.show", json!({}));
    let panel: Vec<String> = s
        .shown_rows(ew_viewmodel::navigators::NavKind::Structure)
        .into_iter()
        .filter(|r| r.key.contains("structure_node:") && r.label.starts_with('+'))
        .filter_map(|r| {
            r.label
                .split_whitespace()
                .next()
                .map(|d| d.trim_start_matches('+').to_owned())
        })
        .collect();
    assert_eq!(offered, panel);
    s.shutdown();
}
