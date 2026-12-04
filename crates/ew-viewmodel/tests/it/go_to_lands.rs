// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Go to lands on the thing (doc 16 §3.5, doc 10-window "Following a signal"): a channel row of the PLC panel opens
//! its card's page with the view at the channel's pin, ringed, and the card selected.

use crate::common::{Tmp, done, tables};
use ew_viewmodel::ew_api::output::NavRole;
use ew_viewmodel::navigators::NavKind;
use ew_viewmodel::shell::Mode;
use serde_json::json;

#[test]
fn a_channel_row_lands_on_its_pin() {
    let tmp = Tmp::new("go-to-lands");
    let mut s = tmp.sample_in(Mode::Headless, true, "101");
    done(&mut s, "navigator.show", json!({"kind": "plc"}));
    let (key, open) = {
        let n = s.nav(NavKind::Plc).expect("the PLC navigator");
        let t = n.table().expect("its rows");
        let node = t
            .nodes
            .iter()
            .find(|node| node.role == NavRole::Channel && node.open.as_ref().is_some_and(|o| o.pin.is_some()))
            .expect("a channel drawn at a pin");
        (node.key.clone(), node.open.clone().expect("its place"))
    };
    done(&mut s, "navigator.open", json!({"kind": "plc", "key": key}));
    assert_eq!(tables(&s).page, open.page, "the card's page");
    let (function, idx) = open.pin.expect("the pin");
    let pin = tables(&s)
        .cps
        .iter()
        .find(|c| c.function == function && c.idx == idx)
        .map(|c| c.at)
        .expect("the pin on the page");
    let c = s.canvas().expect("the page on show");
    assert_eq!(c.arrival().map(|a| a.0), Some(pin), "ringed at the pin");
    // In the visible part of the pane: centred, or as near as the page's edge lets the view go.
    let half_width = c.pane().0 / 2.0 * 352_777.8 / c.zoom();
    let centre = c.centre();
    assert_eq!(centre.1, pin.1, "the view centred on it");
    assert!(((centre.0 - pin.0) as f64).abs() < half_width, "{centre:?} {pin:?}");
    let selected: Vec<_> = s.selection().items.iter().map(|e| e.0).collect();
    assert_eq!(selected, open.select, "the card selected");
    assert!(!selected.is_empty());
}
