// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Go to lands on the thing (doc 16 §3.5, doc 10-window "Following a signal"): a channel row of the PLC panel opens
//! its card's page with the view at the channel's pin, ringed, and the card selected.

use crate::common::{Tmp, click_at, done, grid_point, new_project, tables};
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
        .property_grid()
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

/// The PLC grid's Target and Module cells are links as its Address is (doc 16a §6.6, doc 10-window "Following a
/// signal"): a double click on a channel's Target lands on the device the signal ends at, Enter with the cursor on its
/// Module on the card. And a module's row of the panel says where the card sits, its slot and its addresses.
#[test]
fn the_target_and_module_cells_go_to_what_they_name() {
    let tmp = Tmp::new("plc-link-cells");
    let mut s = tmp.sample_in(Mode::Headless, true, "101");
    done(&mut s, "navigator.show", json!({"kind": "plc"}));
    let (key, target, module, meta) = {
        let t = s.nav(NavKind::Plc).and_then(|n| n.table()).expect("the PLC rows");
        let cell = |n: &ew_viewmodel::ew_api::output::NavNode, k: &str| {
            let i = t.columns.iter().position(|c| c.key == k).expect(k);
            n.cells[i].clone()
        };
        let link = |n: &ew_viewmodel::ew_api::output::NavNode, k: &str| {
            n.links.iter().find(|(c, _)| c == k).map(|(_, r)| *r)
        };
        let node = t
            .nodes
            .iter()
            .find(|n| {
                n.role == NavRole::Channel && link(n, "target").is_some() && !cell(n, "slot").is_empty()
            })
            .expect("a channel with a target");
        let module = link(node, "module").expect("its module's link");
        // The module's slot and its first to its last address, as its channel rows print them.
        let addresses: Vec<String> = t
            .nodes
            .iter()
            .filter(|n| n.role == NavRole::Channel && link(n, "module") == Some(module))
            .map(|n| cell(n, "address"))
            .filter(|a| !a.is_empty())
            .collect();
        let meta = format!(
            "slot {} \u{b7} {}\u{2013}{}",
            cell(node, "slot"),
            addresses.first().expect("an address"),
            addresses.last().expect("an address")
        );
        (node.key.clone(), link(node, "target").unwrap(), module, meta)
    };
    let row = s
        .shown_rows(NavKind::Plc)
        .into_iter()
        .find(|r| r.key.ends_with(&format!("module:{module}")))
        .expect("the module's row");
    assert_eq!(
        row.meta,
        Some(meta),
        "the module's row says its slot and addresses"
    );
    // The device a selection stands for: what its representation draws.
    let selected_device = |s: &ew_viewmodel::shell::ShellModel| {
        let t = tables(s);
        let sel: Vec<_> = s.selection().items.iter().map(|e| e.0).collect();
        t.reps
            .iter()
            .filter(|r| sel.contains(&r.id))
            .filter_map(|r| r.device)
            .collect::<Vec<_>>()
    };
    done(&mut s, "navigator.table", json!({"kind": "plc", "on": true}));
    done(
        &mut s,
        "navigator.open",
        json!({"kind": "plc", "key": key, "column": "target"}),
    );
    assert_eq!(
        selected_device(&s),
        [target],
        "the Target cell lands on its device"
    );
    done(
        &mut s,
        "table.cell",
        json!({"kind": "plc", "row": key, "column": "module"}),
    );
    done(&mut s, "navigator.open", json!({"kind": "plc"}));
    assert_eq!(
        selected_device(&s),
        [module],
        "Enter on the Module cell lands on the card"
    );
}

/// Show on page finds what Find and Properties do: a relay of which only a contact is placed, and a strip whose
/// terminals are drawn and no segment of its own.
#[test]
fn show_on_page_finds_a_device_whose_main_function_is_not_drawn() {
    let tmp = Tmp::new("show-contact");
    let mut s = new_project(&tmp);
    done(&mut s, "view.zoom_actual", json!({}));
    done(
        &mut s,
        "place.pick",
        json!({"part": "EW-GEN-RLY-1", "template": 1}),
    );
    let p = grid_point(&s, (40, 30));
    click_at(&mut s, p);
    let relay = (tables(&s).reps.iter())
        .find_map(|r| r.device)
        .expect("the contact's relay");
    done(&mut s, "tool.select", json!({}));
    done(
        &mut s,
        "page.new",
        json!({"folio": "102", "type": "multi_line", "title": "Control"}),
    );
    done(&mut s, "nav.show", json!({"record": relay.to_string()}));
    assert_eq!(s.current_folio(), Some("101"));

    let tmp = Tmp::new("show-strip");
    let mut s = tmp.sample_in(Mode::Headless, true, "101");
    done(&mut s, "navigator.show", json!({"kind": "strips"}));
    let strips: Vec<_> = (s
        .nav(NavKind::Strips)
        .and_then(|n| n.table())
        .expect("the strips"))
    .nodes
    .iter()
    .filter(|n| n.role == NavRole::Strip)
    .filter_map(|n| n.records.first().copied())
    .collect();
    assert!(!strips.is_empty());
    for strip in strips {
        done(&mut s, "nav.show", json!({"record": strip.to_string()}));
    }
}
