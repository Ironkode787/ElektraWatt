// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The PLC navigator and grid on the sample (acceptance PG1, PG4, PG5): the tree's levels and badges,
//! the grid's facets (`spare`, `unplaced`, `unassigned`, `tbd`, `duplicate`, `config:<name>`) before and after the
//! edits that set them, and the typed editors of a channel's address and target and a module's slot and start.

use crate::common;

use ew_api::output::{InputError, NavKind, NavNode, NavRole, NavTable};
use ew_api::{AnyCommand, Session};
use serde_json::{Value, json};

fn run(s: &mut Session, name: &str, params: Value) {
    s.execute(&AnyCommand {
        name: name.into(),
        params,
    })
    .unwrap_or_else(|e| panic!("{name}: {e:?}"));
}

fn channels(t: &NavTable) -> Vec<&NavNode> {
    t.nodes.iter().filter(|n| n.role == NavRole::Channel).collect()
}

/// The channel rows carrying the flag or facet `name` (with `value`, or any value for a flag).
fn with<'t>(t: &'t NavTable, name: &str, value: &str) -> Vec<&'t NavNode> {
    channels(t)
        .into_iter()
        .filter(|n| n.facets.iter().any(|(f, v)| f == name && v == value))
        .collect()
}

fn cell<'t>(t: &'t NavTable, n: &'t NavNode, key: &str) -> &'t str {
    let i = t.columns.iter().position(|c| c.key == key).unwrap();
    &n.cells[i]
}

/// The channel row whose module prints `module` and whose number is `number`.
fn channel<'t>(t: &'t NavTable, module: &str, number: u16) -> &'t NavNode {
    channels(t)
        .into_iter()
        .find(|n| cell(t, n, "module") == module && cell(t, n, "channel") == number.to_string())
        .unwrap_or_else(|| panic!("no channel {module} {number}"))
}

fn set(s: &mut Session, targets: &[&NavNode], path: &str, value: Value) {
    let ids: Vec<String> = targets.iter().map(|n| n.records[0].to_string()).collect();
    run(
        s,
        "fields.set",
        json!({"kind": "channel", "targets": ids, "path": path, "value": value}),
    );
}

/// The stored form of an address text of the sample's profile.
fn parsed(text: &str) -> Value {
    let area = ew_derive::channel_area(&ew_schema::ChannelKind::Di);
    let a = ew_derive::parse_plc_address(
        ew_derive::builtin_profiles(),
        "siemens-tia-intl@2027.1",
        area,
        text,
    )
    .expect("an address of the profile");
    serde_json::to_value(a).unwrap()
}

/// A session over the sample with members merged into the channel records of `edits`: a state that an import or a
/// merge brings and that the strict edit path refuses.
fn with_channels(edits: &[(&NavNode, Value)]) -> Session {
    let (project, mut records, lib) = common::sample_records();
    for r in &mut records {
        let ew_schema::Record::Channel(c) = r else {
            continue;
        };
        for (node, members) in edits {
            if node.records[0].to_string() == c.id.to_string() {
                let mut v = serde_json::to_value(&*c).unwrap();
                for (k, m) in members.as_object().unwrap() {
                    v[k] = m.clone();
                }
                *c = serde_json::from_value(v).unwrap();
            }
        }
    }
    common::session_of(project, records, lib)
}

/// PG1: the configuration project above the stations -104A1 and -201K1, its role word as a station's badge, the module
/// levels, and the `unplaced` badge on exactly the channels without a binding (the valve terminal's four deactivated
/// outputs, which no valve takes), beside `spare` on the spare channels. The channels of the valve terminal's input
/// module have no pin a page could draw: the sensors plugged into it are left out of the `unplaced` rules.
#[test]
fn the_tree_levels_and_badges() {
    let s = common::sample();
    let t = s.navigator_table(NavKind::Plc);
    let top: Vec<&NavNode> = t.nodes.iter().filter(|n| n.parent.is_none()).collect();
    assert_eq!(top.len(), 1);
    assert_eq!(top[0].role, NavRole::ConfigProject);
    assert!(!top[0].label.is_empty(), "the configuration project's name");
    let station = &t.nodes[t.nodes.iter().position(|n| n.role == NavRole::Station).unwrap()];
    assert_eq!(station.parent, Some(0));
    assert_eq!(station.badges.len(), 1, "the station's role word");
    let all = channels(&t);
    assert_eq!(
        all.len(),
        32,
        "two cards, the valve terminal and its input module, eight channels each"
    );
    for n in &all {
        let state = cell(&t, n, "state");
        let unplaced = n.badges.iter().any(|b| b == "unplaced");
        if cell(&t, n, "module") != "-201K1-K1" {
            assert_eq!(unplaced, cell(&t, n, "placed_on").is_empty(), "{:?}", n.cells);
            assert_eq!(unplaced, state == "deactivated", "{:?}", n.cells);
        }
        assert_eq!(n.badges.iter().any(|b| b == "spare"), state == "spare");
        assert_eq!(n.records.len(), 2, "the channel and its module");
        assert_eq!(n.kinds, ["channel", "device"]);
    }
}

/// PG4: each facet on the sample, then after the edit that sets it. FR-PLC-021: `spare` shows the spare channels,
/// those of the two cards and of the valve terminal's input module without a target; `unplaced` those drawn on no
/// page.
#[test]
fn each_facet_on_the_sample() {
    let s = common::sample();
    let t = s.navigator_table(NavKind::Plc);
    let spare = with(&t, "spare", "");
    assert!(!spare.is_empty(), "FR-PLC-021");
    for n in &spare {
        assert!(cell(&t, n, "target").is_empty(), "a spare channel has no target");
        assert!(
            ["-104A1-A1", "-104A1-A2", "-201K1-K1"].contains(&cell(&t, n, "module")),
            "FR-PLC-021: a channel of the two cards or of the input module"
        );
    }
    let unplaced = with(&t, "unplaced", "");
    assert!(!unplaced.is_empty());
    // The plugged sensors' channels aside, as in `the_tree_levels_and_badges`.
    for n in channels(&t)
        .into_iter()
        .filter(|n| cell(&t, n, "module") != "-201K1-K1")
    {
        assert_eq!(
            unplaced.iter().any(|u| u.key == n.key),
            cell(&t, n, "placed_on").is_empty(),
            "a channel is unplaced when it is on no page"
        );
    }
    let config = t.nodes[0].label.clone();
    assert_eq!(
        with(&t, "config", &config).len(),
        ew_testdir::sample_facts().channels
    );
    assert!(with(&t, "unassigned", "").is_empty());
    assert!(with(&t, "tbd", "").is_empty());
    assert!(with(&t, "duplicate", "").is_empty());
    let a2_0 = channel(&t, "-104A1-A2", 0).clone();
    let a2_1 = channel(&t, "-104A1-A2", 1).clone();
    let a2_2 = channel(&t, "-104A1-A2", 2).clone();
    let a2_3 = channel(&t, "-104A1-A2", 3).clone();
    let k1_2 = channel(&t, "-201K1", 2).clone();
    let other = cell(&t, &a2_3, "address").to_owned();

    // EW-PLC-007's duplicate symbol and EW-PLC-001's overlap (a manual address equal to another channel's): states the
    // strict edit path refuses, which a lenient import or a merge brings; the session opens over them.
    let mut s = with_channels(&[
        (&a2_2, json!({"symbol": "B1_Start"})),
        (&k1_2, json!({"symbol": "B1_Start"})),
        (&a2_1, json!({"address": {"manual": parsed(&other)}})),
    ]);
    set(&mut s, &[&a2_0], "address", json!("excluded"));
    let t = s.navigator_table(NavKind::Plc);
    let keys = |v: Vec<&NavNode>| -> Vec<String> { v.into_iter().map(|n| n.key.clone()).collect() };
    assert_eq!(keys(with(&t, "unassigned", "")), std::slice::from_ref(&a2_0.key));
    assert_eq!(cell(&t, channel(&t, "-104A1-A2", 0), "address"), "");
    let mut dup = keys(with(&t, "duplicate", ""));
    dup.sort();
    let mut want = vec![
        a2_1.key.clone(),
        a2_2.key.clone(),
        a2_3.key.clone(),
        k1_2.key.clone(),
    ];
    want.sort();
    assert_eq!(dup, want, "the duplicate symbol and the overlapping address");

    set(&mut s, &[&a2_1], "address", json!("tbd"));
    let t = s.navigator_table(NavKind::Plc);
    assert_eq!(keys(with(&t, "tbd", "")), std::slice::from_ref(&a2_1.key));
    assert_eq!(cell(&t, channel(&t, "-104A1-A2", 1), "address"), "TBD");
    assert_eq!(cell(&t, channel(&t, "-104A1-A2", 2), "symbol"), "B1_Start");
}

/// PG5: the typed editors. A channel's address passes its text to `fields.set`, which reads it by the profile; a
/// target is a device tag (its main function); a slot a number, `<rack>.<slot>` or `auto`; a module's start the
/// profile's start text for `plc.set_start`.
#[test]
fn the_typed_editors() {
    let mut s = common::sample();
    let parse = |s: &Session, kind: &str, path: &str, text: &str| {
        s.parse_field_input(kind, path, text).map(|p| p.value)
    };
    assert_eq!(parse(&s, "channel", "address", " I4.0 ").unwrap(), json!("I4.0"));
    assert_eq!(parse(&s, "channel", "address", "tbd").unwrap(), json!("tbd"));
    assert!(matches!(
        parse(&s, "channel", "address", ""),
        Err(InputError::Invalid(_))
    ));
    assert_eq!(parse(&s, "channel", "target", "").unwrap(), Value::Null);
    assert!(matches!(
        parse(&s, "channel", "target", "-999Z9"),
        Err(InputError::Invalid(_))
    ));
    assert_eq!(
        parse(&s, "device", "plc_module.slot", "auto").unwrap(),
        json!("positional")
    );
    assert_eq!(
        parse(&s, "device", "plc_module.slot", "3").unwrap(),
        json!({"rack": {"rack": 0, "slot": 3}})
    );
    assert_eq!(
        parse(&s, "device", "plc_module.slot", "1.4.2").unwrap(),
        json!({"rack": {"rack": 1, "slot": 4, "subslot": 2}})
    );
    assert!(matches!(
        parse(&s, "device", "plc_module.slot", "x"),
        Err(InputError::Invalid(_))
    ));
    assert_eq!(
        parse(&s, "device", "plc_module.start.output", "Q10").unwrap(),
        json!("Q10")
    );

    let t = s.navigator_table(NavKind::Plc);
    let u5_0 = channel(&t, "-104A1-A2", 0).clone();
    let u5 = u5_0.records[1];
    // The slot through `fields.set` on the module (the route of the Slot column).
    let slot = parse(&s, "device", "plc_module.slot", "9").unwrap();
    run(
        &mut s,
        "fields.set",
        json!({"kind": "device", "targets": [u5.to_string()], "path": "plc_module.slot", "value": slot}),
    );
    // The start through `plc.set_start`.
    let spec = parse(&s, "device", "plc_module.start.output", "Q10").unwrap();
    run(
        &mut s,
        "plc.set_start",
        json!({"modules": [u5.to_string()], "dir": "output", "spec": spec}),
    );
    // A target by its device's tag.
    let target = parse(&s, "channel", "target", "-102E1").unwrap();
    set(&mut s, &[&u5_0], "target", target);
    let t = s.navigator_table(NavKind::Plc);
    let row = t.nodes.iter().find(|n| n.key == u5_0.key).unwrap();
    assert_eq!(cell(&t, row, "slot"), "9");
    assert_eq!(cell(&t, row, "address"), "Q10.0");
    assert_eq!(cell(&t, row, "target"), "-102E1");
}

/// The grid's routes: the channel members through `fields.set`, the slot on the module; the
/// derived columns read-only. The function text is typed on a wired channel's row (the wired device's) and
/// read-only with the reason on a channel nothing is wired to.
#[test]
fn the_grid_columns_and_routes() {
    let s = common::sample();
    let t = s.navigator_table(NavKind::Plc);
    let route = |k: &str| {
        t.columns
            .iter()
            .find(|c| c.key == k)
            .and_then(|c| c.route.clone())
            .map(|(a, b)| format!("{a}/{b}"))
    };
    for k in ["designation", "address", "symbol", "state", "target", "comment"] {
        assert_eq!(route(k), Some(format!("channel/{k}")));
    }
    assert_eq!(route("slot").as_deref(), Some("device/plc_module.slot"));
    for k in ["process_tag", "placed_on"] {
        let c = t.columns.iter().find(|c| c.key == k).unwrap();
        assert!(c.derived && c.route.is_none(), "{k}");
    }
    let text = t.columns.iter().position(|c| c.key == "function_text").unwrap();
    let target = t.columns.iter().position(|c| c.key == "target").unwrap();
    let channels = t.nodes.iter().filter(|n| n.role == NavRole::Channel);
    let reasons: std::collections::BTreeSet<(bool, Option<&str>)> = channels
        .map(|n| {
            let wired = !n.cells[target].is_empty();
            (wired, ew_api::output::table_edit::cell_reason_key(&t, n, text))
        })
        .collect();
    assert!(
        reasons.contains(&(true, None)),
        "a wired channel's is typed: {reasons:?}"
    );
    assert!(
        reasons.contains(&(false, Some("rack-channel-no-device"))),
        "{reasons:?}"
    );
    assert!(reasons.iter().all(|(w, r)| *w == r.is_none()), "{reasons:?}");
    for k in ["station", "module", "channel", "kind"] {
        assert_eq!(route(k), None, "{k}");
    }
    assert!(t.columns[0].key_column);
}

/// The station's bus port under it with the net as every channel's `bus:` facet; a rack level
/// once a module has an authored rack, the module keeping its key; the data type, signal range and safety cells and
/// the `safety` flag after the edits that set them; the PLC grid shows the PLC navigator's rows and columns.
#[test]
fn racks_bus_ports_the_new_columns_and_facets() {
    let mut s = common::sample();
    let t = s.navigator_table(NavKind::Plc);
    let station = t
        .nodes
        .iter()
        .position(|n| n.role == NavRole::Station && n.label.contains("-201K1"))
        .expect("the valve terminal's station");
    let ports: Vec<&NavNode> = t
        .nodes
        .iter()
        .filter(|n| n.role == NavRole::BusPort && n.parent == u32::try_from(station).ok())
        .collect();
    assert_eq!(ports.len(), 1, "-201K1's DP port");
    assert_eq!(ports[0].label, "DP · PROFIBUS DP");
    assert!(!ports[0].table_row);
    let on_dp: Vec<&NavNode> = with(&t, "bus", "profibus-dp");
    assert_eq!(
        on_dp.iter().filter(|n| cell(&t, n, "module") == "-201K1").count(),
        8,
        "every channel of the station"
    );
    assert!(
        t.nodes.iter().all(|n| n.role != NavRole::Rack),
        "positional slots: no rack"
    );
    assert!(with(&t, "safety", "").is_empty());

    let u5 = channel(&t, "-104A1-A2", 0).clone();
    let module_key = t.nodes[u5.parent.unwrap() as usize].key.clone();
    run(
        &mut s,
        "fields.set",
        json!({"kind": "device", "targets": [u5.records[1].to_string()], "path": "plc_module.slot",
            "value": {"rack": {"rack": 1, "slot": 3}}}),
    );
    let u3 = channel(&t, "-104A1-A1", 0).clone();
    set(&mut s, &[&u3], "data_type", json!("Bool"));
    set(&mut s, &[&u3], "signal_range", json!("24 V DC"));
    set(
        &mut s,
        &[&u3],
        "safety",
        json!({"evaluation": "1oo2", "requirement": "SIL 2"}),
    );
    let t = s.navigator_table(NavKind::Plc);
    let rack = t.nodes.iter().find(|n| n.role == NavRole::Rack).expect("rack 1");
    assert_eq!(rack.label, "Rack 1");
    let moved = channel(&t, "-104A1-A2", 0);
    let module = &t.nodes[moved.parent.unwrap() as usize];
    assert_eq!(module.key, module_key, "the module's key is stable");
    assert_eq!(t.nodes[module.parent.unwrap() as usize].role, NavRole::Rack);
    assert_eq!(cell(&t, moved, "rack"), "1");
    assert_eq!(cell(&t, moved, "slot"), "1.3");
    let u3 = channel(&t, "-104A1-A1", 0);
    assert_eq!(cell(&t, u3, "data_type"), "Bool");
    assert_eq!(cell(&t, u3, "signal_range"), "24 V DC");
    assert_eq!(cell(&t, u3, "safety"), "1oo2 · SIL 2");
    let safe: Vec<&str> = with(&t, "safety", "").iter().map(|n| n.key.as_str()).collect();
    assert_eq!(safe, [u3.key.as_str()]);

    let grid = s.navigator_table(NavKind::PlcGrid);
    assert_eq!(grid.kind, NavKind::PlcGrid);
    assert_eq!(grid.columns, t.columns);
    assert_eq!(grid.nodes, t.nodes);
}

/// A PLC programmer's run: the grid's Target column printed "-104B1" where the page prints "+FLD-104B1". A target is
/// printed against its card, as the lists print a device: with its location where it stands in another one than the
/// card, without it where it shares the card's; the station view's Wired to reads the same.
#[test]
fn a_target_outside_its_cards_location_carries_it() {
    let s = common::sample();
    let t = s.navigator_table(NavKind::Plc);
    let sensor = channel(&t, "-104A1-A1", 1);
    assert_eq!(cell(&t, sensor, "target"), "+FLD-104B1");
    let lamp = channel(&t, "-104A1-A2", 1);
    assert_eq!(
        cell(&t, lamp, "target"),
        "-104E1",
        "a target in the card's own location"
    );
    let module = s.resolve_reference("-104A1-A1").expect("the card");
    let wired: Vec<String> = s.module_channels(module).into_iter().map(|c| c.wired).collect();
    assert!(wired.iter().any(|w| w == "+FLD-104B1"), "{wired:?}");
}
