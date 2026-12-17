// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Air consumption tab's filter (doc 11 §5.7 "The window") on a copy of the sample whose air supply -201X1 gives
//! Compressed air, with a second medium that nothing uses: a filter keeps a supply's row, its leakage row and its unit
//! rows with its rows that match, and drops a supply none of whose rows match whole.

use crate::common::{Tmp, done, refused};

use ew_viewmodel::navigators::NavKind;
use ew_viewmodel::shell::{Mode, ShellModel};
use serde_json::json;

/// The labels of the Air consumption's rows on show, in display order.
fn shown(s: &ShellModel) -> Vec<String> {
    let n = s.nav(NavKind::Air).expect("the Air consumption tab");
    let t = n.table().expect("its rows");
    n.visible()
        .iter()
        .map(|r| t.nodes[r.node as usize].label.clone())
        .collect()
}

#[test]
fn a_filter_keeps_its_supplys_frame_and_drops_a_supply_with_nothing_that_matches() {
    let tmp = Tmp::new("air-filter");
    let mut s = tmp.sample_in(Mode::Headless, true, "201");
    done(
        &mut s,
        "fluid.medium_new",
        json!({"name": "Compressed air", "p_nom": "6"}),
    );
    done(
        &mut s,
        "fluid.medium_new",
        json!({"name": "Station 2", "p_nom": "4"}),
    );
    done(&mut s, "select.set", json!({"refs": ["tag:-201X1"]}));
    done(&mut s, "props.edit", json!({"row": "device/derived.medium"}));
    let at = s
        .property_grid()
        .choices()
        .expect("the media")
        .items
        .iter()
        .position(|(w, _)| w == "Compressed air")
        .expect("Compressed air among the choices");
    done(&mut s, "props.choose", json!({"index": at}));
    done(&mut s, "navigator.show", json!({"kind": "air", "on": true}));
    let all = shown(&s);
    assert!(all.iter().any(|l| l == "Station 2"), "{all:?}");
    let leakage = all
        .iter()
        .find(|l| l.starts_with("Leakage"))
        .expect("a leakage row")
        .clone();
    // One cylinder's tag: its supply's row, the cylinder, the supply's leakage and its unit, the supply -201X1 itself
    // (EW-GEN-AIR-1 gives a nominal flow). Station 2 matches nothing and goes whole, All supplies with it.
    done(
        &mut s,
        "navigator.filter",
        json!({"kind": "air", "text": "-201M1"}),
    );
    assert_eq!(
        shown(&s),
        ["Compressed air", "-201M1", leakage.as_str(), "-201X1"]
    );
    // A supply's own name keeps its frame and none of its cylinders.
    done(
        &mut s,
        "navigator.filter",
        json!({"kind": "air", "text": "Station"}),
    );
    assert_eq!(shown(&s), ["Station 2", leakage.as_str()]);
}

/// Enter in the empty Medium field of an air supply whose list nothing is highlighted in keeps the list open and says
/// that nothing is chosen, where it closed the field and set nothing, silently; Down then Enter takes the first.
#[test]
fn enter_with_nothing_highlighted_keeps_the_list_and_says_nothing_is_chosen() {
    let tmp = Tmp::new("air-nothing-chosen");
    let mut s = tmp.sample_in(Mode::Headless, true, "201");
    done(
        &mut s,
        "fluid.medium_new",
        json!({"name": "Compressed air", "p_nom": "6"}),
    );
    done(&mut s, "select.set", json!({"refs": ["tag:-201X1"]}));
    done(&mut s, "props.edit", json!({"row": "device/derived.medium"}));
    assert_eq!(
        refused(&mut s, "props.choose", json!({})),
        "reason-nothing-chosen"
    );
    assert!(s.property_grid().choices().is_some(), "the list stays open");
    assert!(s.property_grid().edit().is_some(), "the field stays open");
    done(&mut s, "props.choose", json!({"step": 1}));
    done(&mut s, "props.choose", json!({}));
    assert!(s.property_grid().choices().is_none() && s.property_grid().edit().is_none());
}
