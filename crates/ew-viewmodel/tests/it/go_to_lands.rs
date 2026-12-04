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
    // The tables are in page nm; the view and its ring on the sheet, where the page draws the pin.
    let pin = c.page().snapper.page_to_sheet(pin);
    assert_eq!(c.arrival().map(|a| a.0), Some(pin), "ringed at the pin");
    // In the visible part of the pane: centred, or as near as the page's edge lets the view go.
    let half = |px: f64| px / 2.0 * 352_777.8 / c.zoom();
    let centre = c.centre();
    assert!(
        ((centre.0 - pin.0) as f64).abs() < half(c.pane().0)
            && ((centre.1 - pin.1) as f64).abs() < half(c.pane().1),
        "{centre:?} {pin:?}"
    );
    let selected: Vec<_> = s.selection().items.iter().map(|e| e.0).collect();
    assert_eq!(selected, open.select, "the card selected");
    assert!(!selected.is_empty());
}

/// A link row of the Signal group goes to its station: from the terminal -X1041:2 the Device row lands on the sensor's
/// pin, ringed, the sensor selected.
#[test]
fn a_signal_row_goes_to_its_station() {
    let tmp = Tmp::new("signal-follow");
    let mut s = tmp.sample_in(Mode::Headless, true, "104");
    done(&mut s, "select.set", json!({ "refs": ["tag:-X1041:2"] }));
    let key = "device/derived.signal.device";
    let text = s
        .properties()
        .sheet()
        .and_then(|sh| {
            sh.sections
                .iter()
                .flat_map(|x| &x.rows)
                .find(|r| r.key == key)
                .map(|r| r.key.clone())
        })
        .expect("the Signal group's Device row");
    done(&mut s, "props.follow", json!({ "row": text }));
    let t = tables(&s);
    let sensor = t
        .cps
        .iter()
        .find(|c| c.label.ends_with("-104B1:14"))
        .expect("the sensor's pin on the page")
        .clone();
    let c = s.canvas().expect("a page");
    assert_eq!(
        c.arrival().map(|a| a.0),
        Some(c.page().snapper.page_to_sheet(sensor.at)),
        "ringed at the sensor's pin, on the sheet"
    );
    let selected: Vec<_> = s.selection().items.iter().map(|e| e.0).collect();
    assert_eq!(selected, [sensor.rep], "the sensor selected");
}
