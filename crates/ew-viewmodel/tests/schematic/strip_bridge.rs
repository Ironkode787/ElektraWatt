// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! In the view model: `strip.bridge` (Edit ▸ Bridge terminals)
//! on the sample's -X1021 of folio 102, the bridge group the action derives, one undo step per bridge, and the refusals
//! of a selection that is not terminals of one strip; and the chain over three or more terminals in one undo
//! step and the side-1 end of terminals without a bridge shaft. Every test works on a writable temporary copy of
//! the sample.

use crate::common;

use std::path::Path;

use common::{SAMPLE, Tmp, actual_size, cursor, done, refused, select_ids, tables};
use ew_api::Session;
use ew_api::output::TableRep;
use ew_viewmodel::actions::{ActionItem, Menu, menu_model};
use ew_viewmodel::canvas::pick;
use ew_viewmodel::pointer::HOVER_SLOP_PT;
use ew_viewmodel::shell::ShellModel;
use serde_json::{Value, json};

/// The symbol the sample's terminals use.
const TERMINAL_SYMBOL: &str = "ew.iec.terminal@qet10";

/// What the bridge rule works on in the sample, read from it ([`endpoints`]).
struct Endpoints {
    /// -X1021's terminal functions 1 to 4, in sequence order.
    x: Vec<String>,
    /// -X1021's strip device.
    strip: String,
    /// BR1's three connections, over -X1021 1–2, 2–3 and 3–4.
    br1: Vec<String>,
}

/// The endpoints the bridge rule relies on, from folio 102 shown in `s` (the functions by the labels the page prints)
/// and the sample itself: every function's device is a terminal of -X1021 with the expected sequence, of a part with
/// no bridge shaft (EW-GEN-TRM-1), so a bridge ends on its side-1 CP, index 0; BR1's three connections are the sample's
/// bridge over them. A difference stops the test before its own assertions.
fn endpoints(s: &ShellModel) -> Endpoints {
    let t = tables(s);
    let x: Vec<String> = (1..=4)
        .map(|k| {
            t.cps
                .iter()
                .find(|c| c.label == format!("-X1021:{k}/a"))
                .unwrap_or_else(|| panic!("-X1021:{k} on folio 102"))
                .function
                .to_string()
        })
        .collect();
    let (session, _) =
        Session::open_read_only(Path::new(SAMPLE), "test").expect("the sample opens read-only");
    let q = session.query();
    let terminal = |function: &str| {
        let (_, f) = q
            .functions()
            .iter()
            .find(|(id, _)| id.as_uuid().to_string() == function)
            .unwrap_or_else(|| panic!("the function {function}"));
        let device = q
            .devices()
            .get(f.device.expect("the terminal's device"))
            .expect("the device");
        let term = device.aspects.terminal.as_ref().expect("the terminal aspect");
        let part = device.parts.first().expect("the terminal's part");
        let copy = q
            .parts()
            .iter()
            .find(|(id, _)| id.as_uuid() == part.part.copy.as_uuid())
            .expect("the part copy")
            .1;
        assert!(
            copy.item.cp_pattern.iter().all(|cp| {
                serde_json::to_value(&cp.clamp).map_or(true, |clamp| clamp.get("shaft").is_none())
            }),
            "{function}'s part has no bridge shaft"
        );
        (
            term.seq,
            term.designation.as_str().to_owned(),
            term.strip.as_uuid().to_string(),
        )
    };
    let strip = terminal(&x[0]).2;
    for (k, function) in x.iter().enumerate() {
        let (seq, designation, of) = terminal(function);
        assert_eq!(seq, k as u32 + 1, "{function}'s sequence");
        assert_eq!(designation, (k + 1).to_string());
        assert_eq!(of, strip);
    }
    let br1: Vec<String> = (0..3)
        .map(|k| {
            let (id, c) = q
                .connections()
                .iter()
                .find(|(_, c)| {
                    serde_json::to_value(&c.a).ok() == Some(json!({"cp": [x[k], 0]}))
                        && serde_json::to_value(&c.b).ok() == Some(json!({"cp": [x[k + 1], 0]}))
                })
                .unwrap_or_else(|| panic!("the bridge over -X1021 {} and {}", k + 1, k + 2));
            assert_eq!(
                serde_json::to_value(&c.kind).expect("the kind's JSON"),
                json!({"bridge": {"kind": "plug_in", "group": 1, "shaft": 1}})
            );
            id.as_uuid().to_string()
        })
        .collect();
    Endpoints { x, strip, br1 }
}

/// The representations of `functions` on the page shown, in the same order.
fn reps_of(s: &ShellModel, functions: &[String]) -> Vec<TableRep> {
    let t = tables(s);
    functions
        .iter()
        .map(|function| {
            t.reps
                .iter()
                .find(|r| r.functions.len() == 1 && r.functions[0].to_string() == *function)
                .unwrap_or_else(|| panic!("no representation of {function}"))
                .clone()
        })
        .collect()
}

/// Deletes the connections with these ID texts (`edit.delete`).
fn delete_connections(s: &mut ShellModel, connections: &[String]) {
    let targets: Vec<Value> = connections
        .iter()
        .map(|id| json!({"kind": "connection", "id": id}))
        .collect();
    done(
        s,
        "command.run",
        json!({"cmd": "edit.delete", "params": {"targets": targets}}),
    );
}

/// A row of `n` free grid points four grid steps apart, inside the box of the page's connection points: no entity
/// and no link under any of them.
fn free_row(s: &ShellModel, n: usize) -> Vec<(i64, i64)> {
    let t = tables(s);
    let c = s.canvas().unwrap();
    let sn = &c.page().snapper;
    let slop = HOVER_SLOP_PT / c.points_per_nm();
    let free = |p: (i64, i64)| {
        let q = sn.page_to_sheet(p);
        c.link_at(q).is_none() && pick(&c.page().entities, Some(q), slop).is_none()
    };
    let min_x = t.cps.iter().map(|c| c.at.0).min().unwrap_or(0);
    let max_x = t.cps.iter().map(|c| c.at.0).max().unwrap_or(0);
    let min_y = t.cps.iter().map(|c| c.at.1).min().unwrap_or(0);
    let max_y = t.cps.iter().map(|c| c.at.1).max().unwrap_or(0);
    let (x0, x1) = (sn.grid_index_of(min_x) + 1, sn.grid_index_of(max_x));
    let (y0, y1) = (sn.grid_index_of(min_y) + 1, sn.grid_index_of(max_y));
    let span = 4 * (n as i64 - 1);
    for ky in y0..y1 {
        for kx in x0..=x1 - span {
            let points: Vec<(i64, i64)> = (0..n)
                .map(|i| (sn.page_of_index(kx + 4 * i as i64), sn.page_of_index(ky)))
                .collect();
            if points.iter().all(|p| free(*p)) {
                return points;
            }
        }
    }
    panic!("no free row of {n} grid points on folio {}", c.page().folio);
}

/// Places one terminal at page point `p` through the Place tool, without autoconnect, and leaves Select.
fn place_terminal_at(s: &mut ShellModel, p: (i64, i64), params: Value) {
    done(s, "place.pick", params);
    cursor(s, p);
    done(s, "canvas.activate", json!({"alt": true}));
    done(s, "ui.dismiss", json!({}));
}

/// The `strip.bridge` item of the app menu (Draw, Connect).
fn edit_item(s: &ShellModel, id: &str) -> ActionItem {
    let draw = menu_model(s)
        .into_iter()
        .find(|m| m.menu == Menu::Draw)
        .expect("the Draw menu");
    draw.items()
        .into_iter()
        .find(|item| item.id == id)
        .cloned()
        .unwrap_or_else(|| panic!("no {id} in the Draw menu"))
}

/// The largest group among the bridge connections of the strip `strip` in the project at `dir`.
fn largest_bridge_group(dir: &Path, strip: &str) -> u64 {
    let (session, _) = Session::open_read_only(dir, "test").expect("the project copy opens read-only");
    let q = session.query();
    let mut max = 0;
    for (_, c) in q.connections().iter() {
        let Ok(kind) = serde_json::to_value(&c.kind) else {
            continue;
        };
        let Some(group) = kind
            .get("bridge")
            .and_then(|b| b.get("group"))
            .and_then(Value::as_u64)
        else {
            continue;
        };
        let Some(a_function) = c.a.function() else {
            continue;
        };
        let Some(function) = q.functions().get(a_function) else {
            continue;
        };
        let Some(device) = function.device.and_then(|d| q.devices().get(d)) else {
            continue;
        };
        if device
            .aspects
            .terminal
            .as_ref()
            .map(|t| t.strip.as_uuid().to_string())
            .as_deref()
            == Some(strip)
        {
            max = max.max(group);
        }
    }
    max
}

/// BR1 deleted, its four terminals bridged again pair by pair.
fn three_bridges(tmp: &Tmp) -> (ShellModel, Vec<TableRep>, Vec<u64>) {
    let mut s = actual_size(tmp, "102");
    let e = endpoints(&s);
    delete_connections(&mut s, &e.br1);
    let reps = reps_of(&s, &e.x);
    let mut groups = Vec::new();
    for k in 0..3 {
        select_ids(&mut s, &[reps[k].id.to_string(), reps[k + 1].id.to_string()]);
        let rev = s.revision();
        done(&mut s, "strip.bridge", json!({}));
        assert_eq!(s.revision(), rev.map(|r| r + 1), "one undo step");
        let last = s.recorded_commands().last().expect("the commit");
        assert_eq!(last.cmd, "connection.draw");
        groups.push(last.params["kind"]["bridge"]["group"].as_u64().expect("a group"));
    }
    (s, reps, groups)
}

// ---------------------------------------------------------------------------------------------------------------
// PI10: three bridges join four terminals in one group

#[test]
fn three_bridges_join_four_terminals_in_one_group() {
    let tmp = Tmp::new("bridge-pi10");
    let mut s = actual_size(&tmp, "102");
    let e = endpoints(&s);
    delete_connections(&mut s, &e.br1);
    let reps = reps_of(&s, &e.x);
    // The remaining -X1021 bridge (BR2) is read from the saved modified copy, not from the pristine sample.
    done(&mut s, "file.save", json!({}));
    let remaining = largest_bridge_group(&tmp.sample_copy(), &e.strip);
    let mut groups = Vec::new();
    for k in 0..3 {
        // The first step selects the higher sequence first; the rule still puts :1 in `a` and :2 in `b`.
        let selection = if k == 0 {
            [reps[1].id.to_string(), reps[0].id.to_string()]
        } else {
            [reps[k].id.to_string(), reps[k + 1].id.to_string()]
        };
        select_ids(&mut s, &selection);
        let rev = s.revision();
        done(&mut s, "strip.bridge", json!({}));
        assert_eq!(s.revision(), rev.map(|r| r + 1), "one undo step");
        let last = s.recorded_commands().last().expect("the commit");
        assert_eq!(last.cmd, "connection.draw");
        assert_eq!(last.params["a"], json!({"cp": {"function": e.x[k], "idx": 0}}));
        assert_eq!(
            last.params["b"],
            json!({"cp": {"function": e.x[k + 1], "idx": 0}})
        );
        assert!(last.params.get("page").is_none(), "{}", last.params);
        assert!(last.params.get("route").is_none(), "{}", last.params);
        let group = last.params["kind"]["bridge"]["group"].as_u64().expect("a group");
        assert_eq!(
            last.params["kind"],
            json!({"bridge": {"kind": "plug_in", "group": group, "shaft": 1}})
        );
        groups.push(group);
    }
    let group0 = groups[0];
    assert_eq!(groups[1], group0, "the second bridge joins the first group");
    assert_eq!(groups[2], group0, "the third bridge joins the first group");
    assert_eq!(
        group0,
        remaining + 1,
        "the next free group after the remaining bridges"
    );
    // BR2 remains on -X1021 in group 2 (the sample's script), so the first new bridge takes group 3.
    assert_eq!(group0, 3, "BR2 remains in group 2");
}

// ---------------------------------------------------------------------------------------------------------------
// PI10: every bridge is one undo step

#[test]
fn each_bridge_is_one_undo_step() {
    let tmp = Tmp::new("bridge-undo");
    let (mut s, reps, _) = three_bridges(&tmp);
    let rev = s.revision();
    let steps = s.recorded_commands().len();
    done(&mut s, "edit.undo", json!({}));
    // An undo restores a snapshot and commits a new revision; one undo step took back exactly the third bridge.
    assert_eq!(s.revision(), rev.map(|r| r + 1));
    assert_eq!(s.recorded_commands().len(), steps - 1);
    // The third bridge is undone: :3 and :4 can be bridged again.
    select_ids(&mut s, &[reps[2].id.to_string(), reps[3].id.to_string()]);
    assert!(
        edit_item(&s, "strip.bridge").enabled,
        "the undone pair is bridgeable"
    );
    // The second bridge still stands: :2 and :3 are refused.
    select_ids(&mut s, &[reps[1].id.to_string(), reps[2].id.to_string()]);
    assert_eq!(refused(&mut s, "strip.bridge", json!({})), "reason-bridge-joined");
    done(&mut s, "edit.redo", json!({}));
    select_ids(&mut s, &[reps[2].id.to_string(), reps[3].id.to_string()]);
    assert_eq!(refused(&mut s, "strip.bridge", json!({})), "reason-bridge-joined");
}

// ---------------------------------------------------------------------------------------------------------------
// PI10: the group follows an existing bridge

#[test]
fn a_bridge_extends_the_group_of_an_existing_bridge() {
    let tmp = Tmp::new("bridge-extend");
    let mut s = actual_size(&tmp, "102");
    let e = endpoints(&s);
    delete_connections(&mut s, &e.br1[2..]);
    let reps = reps_of(&s, &e.x[2..]);
    select_ids(&mut s, &[reps[0].id.to_string(), reps[1].id.to_string()]);
    done(&mut s, "strip.bridge", json!({}));
    let last = s.recorded_commands().last().expect("the commit");
    assert_eq!(last.params["kind"]["bridge"]["group"], 1, "{}", last.params);
    // One bridge counts its two terminals.
    assert_eq!(
        s.toast().expect("the bridge toast").text,
        "Added 1 bridge between 2 terminals."
    );
}

/// The greatest group number a bridge can have is taken on the strip: a new group is refused in words, not given the
/// number of a group it must stay apart from.
#[test]
fn a_new_group_is_refused_where_the_greatest_number_is_taken() {
    let tmp = Tmp::new("bridge-group-full");
    let mut s = actual_size(&tmp, "102");
    let e = endpoints(&s);
    delete_connections(&mut s, &e.br1);
    let cp = |function: &str| json!({"cp": {"function": function, "idx": 0}});
    done(
        &mut s,
        "command.run",
        json!({"cmd": "connection.draw", "params": {
            "a": cp(&e.x[0]), "b": cp(&e.x[1]),
            "kind": {"bridge": {"kind": "plug_in", "group": 65535, "shaft": 1}},
        }}),
    );
    let reps = reps_of(&s, &e.x[2..]);
    select_ids(&mut s, &[reps[0].id.to_string(), reps[1].id.to_string()]);
    let rev = s.revision();
    assert_eq!(
        refused(&mut s, "strip.bridge", json!({})),
        "reason-bridge-group-none"
    );
    assert_eq!(s.revision(), rev, "nothing was drawn");
}

/// A bridge made on the page went to the workshop without a part (TBD), its part chosen only in the strip editor: its
/// toast offers Choose bridge part…, which opens the part dialog for the new bridge's group with the parts a bridge
/// takes; the part chosen goes to the group. A bridge that joins a group with its part offers none.
#[test]
fn a_new_bridge_s_toast_offers_its_part() {
    let tmp = Tmp::new("bridge-part-offer");
    let mut s = actual_size(&tmp, "102");
    common::import_parts(&mut s, &tmp, common::ACCESSORY_PARTS);
    let e = endpoints(&s);
    delete_connections(&mut s, &e.br1);
    let reps = reps_of(&s, &e.x);
    select_ids(&mut s, &[reps[0].id.to_string(), reps[1].id.to_string()]);
    done(&mut s, "strip.bridge", json!({}));
    let toast = s.toast().cloned().expect("the bridge toast");
    assert!(
        toast.actions().contains(&"choose_bridge_part"),
        "{}: {:?}",
        toast.text,
        toast.actions()
    );
    done(
        &mut s,
        "notifications.run",
        json!({"entry": toast.serial, "action": "choose_bridge_part"}),
    );
    let describe = s.describe();
    let dialog: Vec<&str> = describe
        .lines()
        .map(str::trim_start)
        .filter(|l| l.starts_with("dialog ") || l.starts_with("query "))
        .collect();
    // The bridge by its strip and its label in the strip editor (BR<n>, numbered over the project's strips).
    assert!(
        dialog
            .first()
            .is_some_and(|l| l.starts_with("dialog \"A part for the bridge -X1021 BR")),
        "{dialog:?}"
    );
    assert!(
        dialog.iter().any(|l| l.contains(" kind accessory ")),
        "{dialog:?}"
    );
    let steps = s.recorded_commands().len();
    done(
        &mut s,
        "part.pick",
        json!({ "part": "BRIDGE-1 (Generic) · Plug-in bridge" }),
    );
    if s.property_grid().card().is_some() {
        done(&mut s, "preview.apply", json!({}));
    }
    assert_eq!(s.recorded_commands().len(), steps + 1);
    let last = s.recorded_commands().last().expect("the part's step");
    assert_eq!(last.params["path"], "overrides.wire_part", "{}", last.params);
    // The next terminal joins the group, which has its part now: nothing to choose.
    select_ids(&mut s, &[reps[1].id.to_string(), reps[2].id.to_string()]);
    done(&mut s, "strip.bridge", json!({}));
    let toast = s.toast().cloned().expect("the bridge toast");
    assert!(!toast.actions().contains(&"choose_bridge_part"), "{}", toast.text);
}

// ---------------------------------------------------------------------------------------------------------------
// PI10: bridging twice is refused

#[test]
fn bridging_twice_is_refused() {
    // The bridge drawn first counts.
    let tmp = Tmp::new("bridge-twice");
    let mut s = actual_size(&tmp, "102");
    let e = endpoints(&s);
    delete_connections(&mut s, &e.br1);
    let reps = reps_of(&s, &e.x[..2]);
    select_ids(&mut s, &[reps[0].id.to_string(), reps[1].id.to_string()]);
    done(&mut s, "strip.bridge", json!({}));
    let rev = s.revision();
    assert_eq!(refused(&mut s, "strip.bridge", json!({})), "reason-bridge-joined");
    assert_eq!(s.revision(), rev, "a refused bridge commits nothing");
    // The sample's own BR1 1–2 counts.
    let tmp = Tmp::new("bridge-twice-sample");
    let mut s = actual_size(&tmp, "102");
    let reps = reps_of(&s, &e.x[..2]);
    select_ids(&mut s, &[reps[0].id.to_string(), reps[1].id.to_string()]);
    assert_eq!(refused(&mut s, "strip.bridge", json!({})), "reason-bridge-joined");
}

/// The sample's BR1 joins -X1021:1 to :4 as 1-2, 2-3 and 3-4. Bridge terminals on :2 and :4 drew a second bridge 2-4
/// into BR1 and said "Added 1 bridge", the terminal table unchanged: they are joined through :3, which is refused in
/// words naming BR1.
#[test]
fn terminals_a_group_joins_through_another_are_refused_naming_it() {
    let tmp = Tmp::new("bridge-through");
    let mut s = actual_size(&tmp, "102");
    let e = endpoints(&s);
    let reps = reps_of(&s, &e.x);
    select_ids(&mut s, &[reps[1].id.to_string(), reps[3].id.to_string()]);
    let rev = s.revision();
    match s.dispatch("strip.bridge", &json!({})) {
        ew_viewmodel::shell::Outcome::Refused { reason } => assert_eq!(
            reason.english(),
            "Bridge BR1 joins -X1021:2 and -X1021:4 already; select terminals it does not join"
        ),
        other => panic!("{other:?}"),
    }
    assert_eq!(s.revision(), rev, "a refused bridge commits nothing");
}

// ---------------------------------------------------------------------------------------------------------------
// The selection must be two or more terminals of one strip

#[test]
fn the_selection_must_be_terminals_of_one_strip() {
    let tmp = Tmp::new("bridge-selection");
    let mut s = actual_size(&tmp, "102");
    let e = endpoints(&s);
    let reps = reps_of(&s, &e.x[..1]);
    // One terminal.
    select_ids(&mut s, &[reps[0].id.to_string()]);
    assert_eq!(
        refused(&mut s, "strip.bridge", json!({})),
        "reason-bridge-selection"
    );
    let item = edit_item(&s, "strip.bridge");
    assert!(!item.enabled);
    assert_eq!(
        item.reason.as_deref(),
        Some("Select two or more terminals of one strip")
    );
    // A terminal and a non-terminal representation.
    let other = tables(&s)
        .reps
        .iter()
        .find(|r| r.ip.is_some())
        .expect("an interruption point on 102")
        .id
        .to_string();
    select_ids(&mut s, &[reps[0].id.to_string(), other]);
    assert_eq!(
        refused(&mut s, "strip.bridge", json!({})),
        "reason-bridge-selection"
    );
    // Two terminals of different strips: their own reason.
    done(
        &mut s,
        "select.set",
        json!({"refs": ["tag:-X1021:1", "tag:-X1011:L1"]}),
    );
    let rev = s.revision();
    assert_eq!(refused(&mut s, "strip.bridge", json!({})), "reason-bridge-strips");
    assert_eq!(s.revision(), rev, "a refused bridge commits nothing");
    let item = edit_item(&s, "strip.bridge");
    assert!(!item.enabled);
    assert_eq!(
        item.reason.as_deref(),
        Some("The selected terminals belong to more than one strip; select terminals of one strip")
    );
}

// ---------------------------------------------------------------------------------------------------------------
// Four terminals are one chain in one undo step

#[test]
fn four_terminals_draw_the_chain_in_one_undo_step() {
    let tmp = Tmp::new("bridge-chain");
    let mut s = actual_size(&tmp, "102");
    let e = endpoints(&s);
    delete_connections(&mut s, &e.br1);
    let reps = reps_of(&s, &e.x);
    // Selected out of order: the chain follows the strip's order, :1-:2, :2-:3, :3-:4.
    let selection: Vec<String> = [3, 0, 2, 1].iter().map(|k| reps[*k].id.to_string()).collect();
    select_ids(&mut s, &selection);
    assert!(edit_item(&s, "strip.bridge").enabled);
    let rev = s.revision();
    let steps = s.recorded_commands().len();
    done(&mut s, "strip.bridge", json!({}));
    assert_eq!(s.revision(), rev.map(|r| r + 1), "one transaction");
    assert_eq!(s.recorded_commands().len(), steps + 1, "one recorded step");
    let last = s.recorded_commands().last().expect("the commit").clone();
    assert_eq!(last.cmd, "connection.draw_many");
    let connections = last.params["connections"].as_array().expect("the entries");
    assert_eq!(connections.len(), 3, "{}", last.params);
    // The outcome is counted in the toast.
    assert_eq!(
        s.toast().expect("the bridge toast").text,
        "Added 3 bridges between 4 terminals."
    );
    for (k, c) in connections.iter().enumerate() {
        assert_eq!(c["a"], json!({"cp": {"function": e.x[k], "idx": 0}}));
        assert_eq!(c["b"], json!({"cp": {"function": e.x[k + 1], "idx": 0}}));
        // BR2 remains on -X1021 in group 2, so the chain takes group 3.
        assert_eq!(
            c["kind"],
            json!({"bridge": {"kind": "plug_in", "group": 3, "shaft": 1}})
        );
        assert!(c.get("page").is_none() && c.get("route").is_none(), "{c}");
    }
    // Every pair is bridged now.
    assert_eq!(refused(&mut s, "strip.bridge", json!({})), "reason-bridge-joined");
    // One undo takes back the whole chain: each pair can be bridged again.
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(s.recorded_commands().len(), steps);
    for k in 0..3 {
        select_ids(&mut s, &[reps[k].id.to_string(), reps[k + 1].id.to_string()]);
        assert!(
            edit_item(&s, "strip.bridge").enabled,
            "pair {k} is bridgeable after the undo"
        );
    }
    // Redo puts it back.
    done(&mut s, "edit.redo", json!({}));
    select_ids(&mut s, &selection);
    assert_eq!(refused(&mut s, "strip.bridge", json!({})), "reason-bridge-joined");
}

#[test]
fn a_chain_draws_only_the_pairs_not_bridged_yet() {
    let tmp = Tmp::new("bridge-chain-gap");
    let mut s = actual_size(&tmp, "102");
    let e = endpoints(&s);
    // BR1 loses its middle bridge :2-:3; :1-:2 and :3-:4 stay in group 1.
    delete_connections(&mut s, &e.br1[1..2]);
    let reps = reps_of(&s, &e.x);
    let selection: Vec<String> = reps.iter().map(|r| r.id.to_string()).collect();
    select_ids(&mut s, &selection);
    done(&mut s, "strip.bridge", json!({}));
    let last = s.recorded_commands().last().expect("the commit");
    assert_eq!(last.cmd, "connection.draw", "one missing pair is one bridge");
    assert_eq!(last.params["a"], json!({"cp": {"function": e.x[1], "idx": 0}}));
    assert_eq!(last.params["b"], json!({"cp": {"function": e.x[2], "idx": 0}}));
    assert_eq!(last.params["kind"]["bridge"]["group"], 1, "{}", last.params);
    // One bridge counts its two terminals.
    assert_eq!(
        s.toast().expect("the bridge toast").text,
        "Added 1 bridge between 2 terminals."
    );
}

// ---------------------------------------------------------------------------------------------------------------
// Terminals without a part shaft bridge at their lowest side-1 CP

/// A new strip on 101 with `n` terminals placed by symbol (no part, so no shaft): their page table rows, in
/// designation order 1 to `n`.
fn partless_strip(s: &mut ShellModel, n: usize) -> Vec<TableRep> {
    done(s, "strip.new", json!({"letter": "X"}));
    // The new strip's ID, through the strip chooser's catalogue (it has no terminals yet).
    done(s, "place.pick", json!({"symbol": TERMINAL_SYMBOL}));
    let strip = {
        let picker = s.picker().expect("the strip chooser");
        picker
            .catalogue
            .strips
            .iter()
            .find(|st| st.next_designation == "1")
            .expect("the new strip")
            .id
            .to_string()
    };
    done(s, "ui.dismiss", json!({}));
    let before: Vec<_> = tables(s).reps.iter().map(|r| r.id).collect();
    let points = free_row(s, n);
    for point in points {
        place_terminal_at(s, point, json!({"symbol": TERMINAL_SYMBOL, "strip": strip}));
    }
    let designations: Vec<String> = s
        .recorded_commands()
        .iter()
        .filter(|c| c.cmd == "device.place")
        .filter_map(|c| {
            c.params["target"]["new_terminal"]["designation"]
                .as_str()
                .map(str::to_owned)
        })
        .collect();
    let expected: Vec<String> = (1..=n).map(|k| k.to_string()).collect();
    assert_eq!(designations, expected);
    let placed = tables(s);
    let reps: Vec<TableRep> = placed
        .reps
        .iter()
        .filter(|r| !before.contains(&r.id))
        .cloned()
        .collect();
    assert_eq!(reps.len(), n);
    reps
}

/// The function ID text of a placed terminal representation.
fn function_of(rep: &TableRep) -> String {
    assert_eq!(rep.functions.len(), 1);
    rep.functions[0].to_string()
}

#[test]
fn partless_terminals_bridge_at_their_side1_cp() {
    let tmp = Tmp::new("bridge-partless");
    let mut s = actual_size(&tmp, "101");
    let reps = partless_strip(&mut s, 2);
    select_ids(&mut s, &[reps[1].id.to_string(), reps[0].id.to_string()]);
    let rev = s.revision();
    done(&mut s, "strip.bridge", json!({}));
    assert_eq!(s.revision(), rev.map(|r| r + 1), "one undo step");
    let last = s.recorded_commands().last().expect("the commit");
    assert_eq!(last.cmd, "connection.draw");
    // The starter terminal's side-1 CP is index 0 (clamp a); the new strip has no bridge, so group 1.
    assert_eq!(
        last.params["a"],
        json!({"cp": {"function": function_of(&reps[0]), "idx": 0}})
    );
    assert_eq!(
        last.params["b"],
        json!({"cp": {"function": function_of(&reps[1]), "idx": 0}})
    );
    assert_eq!(
        last.params["kind"],
        json!({"bridge": {"kind": "plug_in", "group": 1, "shaft": 1}})
    );
}

/// A bridge ends on the clamp the terminal's own part names, whatever order the part lists its pins in: its side-1
/// clamp, or its bridge shaft, by the connection point of the terminal that is drawn as it (doc 08 §6.5).
#[test]
fn a_bridge_ends_on_the_clamp_the_part_names() {
    for (n, cps, template, end) in [
        // Clamp b listed before clamp a: the side-1 clamp is the terminal's second connection point.
        (1, ["0,b,,1,side2,b", "1,a,,1,side1,a"], "0;1", (1, "a")),
        // The template turns them back: the side-1 clamp is its first.
        (2, ["0,b,,1,side2,b", "1,a,,1,side1,a"], "1;0", (0, "a")),
        // A bridge shaft that is the part's pin 5 is the terminal's second connection point.
        (3, ["2,a,,1,side1,a", "5,s1,,1,,s1"], "2;5", (1, "s1")),
    ] {
        let tmp = Tmp::new(&format!("bridge-own-order-{n}"));
        let mut s = actual_size(&tmp, "101");
        let rows: String = cps
            .iter()
            .map(|c| format!("OWN-T:{},OWN-T,{c}\n", &c[..1]))
            .collect();
        std::fs::write(
            tmp.0.join("part_cps.csv"),
            format!("key,part,idx,designation,potential_role,level,side,clamp\n{rows}"),
        )
        .unwrap();
        std::fs::write(
            tmp.0.join("part_templates.csv"),
            format!("key,part,n,fndef,main,cps\nOWN-T:t0,OWN-T,0,ew.fn.terminal,true,{template}\n"),
        )
        .unwrap();
        common::import_parts(
            &mut s,
            &tmp,
            "OWN-T,Generic,OWN-T,terminal,,Terminal of one's own,piece,,,,,,ts35x7_5,,,,,\n",
        );
        let reps = partless_strip(&mut s, 2);
        let ids: Vec<String> = reps.iter().map(|r| r.id.to_string()).collect();
        for id in &ids {
            select_ids(&mut s, std::slice::from_ref(id));
            common::give_part(&mut s, "OWN-T");
        }
        select_ids(&mut s, &ids);
        done(&mut s, "strip.bridge", json!({}));
        let last = s.recorded_commands().last().expect("the commit");
        assert_eq!(
            last.params["a"],
            json!({"cp": {"function": function_of(&reps[0]), "idx": end.0}}),
            "{cps:?} by {template}: clamp {}",
            end.1
        );
    }
}

/// Two terminals of two levels on a new strip of 101, of the part `part`, their second levels' symbols alone on a new
/// page, which is on show: those two symbols.
fn second_levels_on_a_page_of_their_own(s: &mut ShellModel, part: &str) -> Vec<TableRep> {
    let before: Vec<_> = tables(s).reps.iter().map(|r| r.id).collect();
    let at = free_row(s, 3)[0];
    done(
        s,
        "tool.place_terminal",
        json!({"strip": "new", "part": part, "levels": "2", "count": "2"}),
    );
    cursor(s, at);
    done(s, "canvas.activate", json!({"alt": true}));
    done(s, "tool.select", json!({}));
    let t = tables(s);
    let second: Vec<String> = (t.reps.iter())
        .filter(|r| !before.contains(&r.id))
        .filter(|r| t.cps.iter().any(|c| c.rep == r.id && c.level == Some(2)))
        .map(|r| r.id.to_string())
        .collect();
    assert_eq!(second.len(), 2, "a symbol of level 2 for each terminal");
    select_ids(s, &second);
    done(s, "edit.move_to_page", json!({"page": "new"}));
    if s.preview_summary().is_some() {
        done(s, "preview.apply", json!({}));
    }
    let moved: Vec<TableRep> = tables(s).reps.clone();
    let mut ids: Vec<String> = moved.iter().map(|r| r.id.to_string()).collect();
    ids.sort();
    let mut expected = second;
    expected.sort();
    assert_eq!(ids, expected, "the second levels alone on the page shown");
    moved
}

/// Bridge terminals on two terminals' second levels joins those levels, by the clamp of side 1 the part names there, on
/// whatever page their symbols stand and whatever shaft the first level has: beside the bridge of the first levels, and
/// it is one undo step (doc 08 §6.3, §6.5).
#[test]
fn the_second_levels_bridge_on_a_page_of_their_own() {
    for own in [false, true] {
        let tmp = Tmp::new(&format!("bridge-second-level-{own}"));
        let mut s = actual_size(&tmp, "101");
        // The starter's terminal of two levels, and one of one's own whose first level has a bridge shaft.
        let (part, first, second) = if own {
            std::fs::write(
                tmp.0.join("part_cps.csv"),
                "key,part,idx,designation,potential_role,level,side,clamp\n\
                 OWN-2L:0,OWN-2L,0,a,,1,side1,a\nOWN-2L:1,OWN-2L,1,b,,1,side2,b\n\
                 OWN-2L:2,OWN-2L,2,a,,2,side1,a\nOWN-2L:3,OWN-2L,3,b,,2,side2,b\n\
                 OWN-2L:4,OWN-2L,4,s1,,1,,s1\n",
            )
            .unwrap();
            std::fs::write(
                tmp.0.join("part_templates.csv"),
                "key,part,n,fndef,main,cps\nOWN-2L:t0,OWN-2L,0,ew.fn.terminal,true,0;1;2;3;4\n",
            )
            .unwrap();
            common::import_parts(
                &mut s,
                &tmp,
                "OWN-2L,Generic,OWN-2L,terminal,,Terminal of two levels,piece,,,,,,ts35x7_5,,,,,\n",
            );
            ("OWN-2L", 4, 2)
        } else {
            ("EW-GEN-TRM-3", 0, 2)
        };
        let reps = second_levels_on_a_page_of_their_own(&mut s, part);
        let functions: Vec<String> = reps.iter().map(function_of).collect();
        let bridged = |s: &ShellModel| {
            let last = s.recorded_commands().last().expect("the commit").clone();
            assert_eq!(last.cmd, "connection.draw", "{part}");
            let end = |e: &str| last.params[e]["cp"]["idx"].clone();
            (
                end("a"),
                end("b"),
                last.params["kind"]["bridge"]["shaft"].clone(),
            )
        };
        // The terminals themselves selected: their first levels.
        select_ids(&mut s, &functions);
        done(&mut s, "strip.bridge", json!({}));
        assert_eq!(bridged(&s), (json!(first), json!(first), json!(1)), "{part}");
        // Their symbols on the page: the second levels.
        let symbols: Vec<String> = reps.iter().map(|r| r.id.to_string()).collect();
        for _ in 0..2 {
            select_ids(&mut s, &symbols);
            let rev = s.revision();
            done(&mut s, "strip.bridge", json!({}));
            assert_eq!(s.revision(), rev.map(|r| r + 1), "one undo step");
            assert_eq!(bridged(&s), (json!(second), json!(second), json!(2)), "{part}");
            refused(&mut s, "strip.bridge", json!({}));
            done(&mut s, "edit.undo", json!({}));
        }
    }
}

/// The bridges the G-PP drafter drew on folio 103 of the old reference project, on a new strip of 101 whose terminals
/// were placed by symbol and carry no part: a chain of four, a pair and a chain of three, each in one step and its own
/// group.
#[test]
fn bridges_draw_on_terminals_placed_by_symbol() {
    let tmp = Tmp::new("bridge-gpp-103");
    let mut s = actual_size(&tmp, "101");
    let reps = partless_strip(&mut s, 9);
    let mut groups = Vec::new();
    for (range, cmd) in [
        (0..4, "connection.draw_many"),
        (4..6, "connection.draw"),
        (6..9, "connection.draw_many"),
    ] {
        let selection: Vec<String> = reps[range.clone()].iter().map(|r| r.id.to_string()).collect();
        select_ids(&mut s, &selection);
        let rev = s.revision();
        done(&mut s, "strip.bridge", json!({}));
        assert_eq!(s.revision(), rev.map(|r| r + 1), "one undo step");
        let last = s.recorded_commands().last().expect("the commit");
        assert_eq!(last.cmd, cmd);
        let entries: Vec<Value> = match last.params.get("connections") {
            Some(list) => list.as_array().expect("the entries").clone(),
            None => vec![last.params.clone()],
        };
        assert_eq!(entries.len(), range.len() - 1);
        let functions: Vec<String> = reps[range].iter().map(function_of).collect();
        for (k, e) in entries.iter().enumerate() {
            assert_eq!(e["a"], json!({"cp": {"function": functions[k], "idx": 0}}));
            assert_eq!(e["b"], json!({"cp": {"function": functions[k + 1], "idx": 0}}));
        }
        groups.push(entries[0]["kind"]["bridge"]["group"].as_u64().expect("a group"));
    }
    assert_eq!(groups, [1, 2, 3], "each chain takes the next free group");
}

/// A terminal part with a bridge shaft, TRM-TWIN, imported into the project of `s` (the sample's terminal parts have
/// none): a parts table with its CP pattern beside it (`part_cps.csv`: clamps a, b and c on the sides, the shaft-1
/// entry at index 3, as twin terminals have them) and its template (`part_templates.csv`, `ew.fn.terminal` on all
/// four).
fn with_a_shaft_part(s: &mut ShellModel, tmp: &Tmp) {
    std::fs::write(
        tmp.0.join("part_cps.csv"),
        "key,part,idx,designation,potential_role,level,side,clamp\n\
         TRM-TWIN:0,TRM-TWIN,0,a,,1,side1,a\n\
         TRM-TWIN:1,TRM-TWIN,1,b,,1,side2,b\n\
         TRM-TWIN:2,TRM-TWIN,2,c,,1,side2,c\n\
         TRM-TWIN:3,TRM-TWIN,3,s1,,1,,s1\n",
    )
    .unwrap();
    std::fs::write(
        tmp.0.join("part_templates.csv"),
        "key,part,n,fndef,main,cps\nTRM-TWIN:t0,TRM-TWIN,0,ew.fn.terminal,true,0;1;2;3\n",
    )
    .unwrap();
    common::import_parts(
        s,
        tmp,
        "TRM-TWIN,Generic,TRM-TWIN,terminal,,Twin terminal with a bridge shaft,piece,,,,,,ts35x7_5,,,,,\n",
    );
}

/// A bridge joins terminals, not CPs.
/// Two part-less terminals are bridged at their side-1 CP (index 0); once they carry TRM-TWIN, whose shaft-1 entry
/// is CP index 3, Bridge terminals on the pair is refused as "already bridged"; on the pair and a third terminal it
/// draws one connection, into the same group, from the second terminal's shaft CP; the side-1 bridge stays as drawn.
#[test]
fn a_part_added_after_a_partless_bridge_keeps_the_pair_bridged() {
    let tmp = Tmp::new("bridge-partless-then-part");
    let mut s = actual_size(&tmp, "101");
    with_a_shaft_part(&mut s, &tmp);
    let reps = partless_strip(&mut s, 3);
    let ids: Vec<String> = reps.iter().map(|r| r.id.to_string()).collect();
    select_ids(&mut s, &ids[..2]);
    done(&mut s, "strip.bridge", json!({}));
    let first = s.recorded_commands().last().expect("the first bridge").clone();
    assert_eq!(first.params["a"]["cp"]["idx"], 0, "{}", first.params);
    assert_eq!(
        first.params["kind"],
        json!({"bridge": {"kind": "plug_in", "group": 1, "shaft": 1}})
    );
    for id in &ids {
        select_ids(&mut s, std::slice::from_ref(id));
        common::give_part(&mut s, "TRM-TWIN");
    }
    // The pair: bridged already (terminal identity, not the CP).
    select_ids(&mut s, &ids[..2]);
    let rev = s.revision();
    assert_eq!(refused(&mut s, "strip.bridge", json!({})), "reason-bridge-joined");
    assert_eq!(s.revision(), rev, "nothing committed");
    // The pair and a third terminal: one connection, the second to the third, in the pair's group.
    select_ids(&mut s, &ids);
    done(&mut s, "strip.bridge", json!({}));
    assert_eq!(s.revision(), rev.map(|r| r + 1), "one undo step");
    let second = s.recorded_commands().last().expect("the second bridge").clone();
    assert_eq!(second.cmd, "connection.draw", "{}", second.params);
    assert_eq!(
        second.params["a"],
        json!({"cp": {"function": function_of(&reps[1]), "idx": 3}})
    );
    assert_eq!(
        second.params["b"],
        json!({"cp": {"function": function_of(&reps[2]), "idx": 3}})
    );
    assert_eq!(
        second.params["kind"],
        json!({"bridge": {"kind": "plug_in", "group": 1, "shaft": 1}}),
        "the same group: the chain touches the side-1 bridge's terminals"
    );
    // The side-1 bridge is unchanged: no command after it deleted or re-seated a connection.
    let after: Vec<&str> = s
        .recorded_commands()
        .iter()
        .skip_while(|c| c.params != first.params)
        .map(|c| c.cmd.as_str())
        .collect();
    assert!(
        after
            .iter()
            .all(|c| *c != "edit.delete" && *c != "connection.reconnect"),
        "{after:?}"
    );
}

// ---------------------------------------------------------------------------------------------------------------
// Selection by records, the shaft rule and Remove bridge

/// The Terminal strips row keys of terminals `designations` of strip `strip` (the navigator open in table mode).
fn strip_rows(s: &mut ShellModel, strip: &str, designations: &[&str]) -> Vec<String> {
    done(s, "navigator.show", json!({"kind": "strips"}));
    done(s, "navigator.table", json!({"kind": "strips", "on": true}));
    let n = s
        .nav(ew_viewmodel::navigators::NavKind::Strips)
        .expect("the navigator");
    let t = n.table().expect("its table");
    designations
        .iter()
        .map(|d| {
            t.nodes
                .iter()
                .find(|x| {
                    x.label == *d
                        && x.parent
                            .and_then(|p| t.nodes.get(p as usize))
                            .is_some_and(|p| p.label == strip)
                })
                .unwrap_or_else(|| panic!("no row {strip}:{d}"))
                .key
                .clone()
        })
        .collect()
}

/// SE10: Bridge terminals takes the terminals selected by click (representations), by
/// `select.set` with `tag:` references (devices), by navigator marks (devices) and by functions, with one result each
/// time; terminals of two strips refuse `reason-bridge-strips`.
#[test]
fn bridge_terminals_by_reps_tags_marks_and_functions() {
    let tmp = Tmp::new("bridge-se10");
    let mut s = actual_size(&tmp, "102");
    let e = endpoints(&s);
    delete_connections(&mut s, &e.br1);
    let reps = reps_of(&s, &e.x[..2]);
    let mut results: Vec<(&str, String, Value)> = Vec::new();
    let mut bridge = |s: &mut ShellModel, how: &'static str| {
        let rev = s.revision();
        done(s, "strip.bridge", json!({}));
        assert_eq!(s.revision(), rev.map(|r| r + 1), "{how}: one undo step");
        let last = s.recorded_commands().last().expect("the bridge").clone();
        results.push((how, last.cmd, last.params));
        done(s, "edit.undo", json!({}));
    };
    select_ids(&mut s, &[reps[0].id.to_string(), reps[1].id.to_string()]);
    bridge(&mut s, "representations");
    done(
        &mut s,
        "select.set",
        json!({"refs": ["tag:-X1021:1", "tag:-X1021:2"]}),
    );
    bridge(&mut s, "tags");
    select_ids(&mut s, &[e.x[0].clone(), e.x[1].clone()]);
    bridge(&mut s, "functions");
    let keys = strip_rows(&mut s, "-X1021", &["1", "2"]);
    done(
        &mut s,
        "navigator.select",
        json!({"kind": "strips", "keys": keys}),
    );
    bridge(&mut s, "navigator marks");
    let (_, cmd, params) = &results[0];
    assert_eq!(cmd, "connection.draw");
    assert_eq!(params["a"], json!({"cp": {"function": e.x[0], "idx": 0}}));
    assert_eq!(params["b"], json!({"cp": {"function": e.x[1], "idx": 0}}));
    for (how, c, p) in &results[1..] {
        assert_eq!((c, p), (cmd, params), "{how}");
    }
    // Two strips.
    done(
        &mut s,
        "select.set",
        json!({"refs": ["tag:-X1021:1", "tag:-X1011:L1"]}),
    );
    assert_eq!(refused(&mut s, "strip.bridge", json!({})), "reason-bridge-strips");
}

/// SE11: two terminals whose function definition has no side-1 CP and that carry no part with a shaft-1
/// entry refuse `reason-bridge-no-shaft` (the shaft half, part-placed terminals ending on the shaft CPs, is PI10).
#[test]
fn terminals_without_a_shaft_or_a_side1_cp_refuse() {
    // A function definition of the sample with connection points and none of them on side 1.
    let def = {
        let (session, _) =
            Session::open_read_only(Path::new(SAMPLE), "test").expect("the sample opens read-only");
        let q = session.query();
        q.fndefs()
            .iter()
            .find(|(_, d)| {
                !d.item.cps.is_empty()
                    && d.item
                        .cps
                        .iter()
                        .all(|cp| serde_json::to_value(&cp.side).map_or(true, |side| side != "side1"))
            })
            .map(|(id, _)| id.as_uuid().to_string())
            .expect("a definition without side-1 CPs")
    };
    let tmp = Tmp::new("bridge-se11");
    let mut s = actual_size(&tmp, "102");
    let e = endpoints(&s);
    done(
        &mut s,
        "command.run",
        json!({"cmd": "terminal.add", "params": {"strip": e.strip, "fndef": def,
            "terminals": [{"designation": "N1"}, {"designation": "N2"}]}}),
    );
    let keys = strip_rows(&mut s, "-X1021", &["N1", "N2"]);
    done(
        &mut s,
        "navigator.select",
        json!({"kind": "strips", "keys": keys}),
    );
    let rev = s.revision();
    assert_eq!(
        refused(&mut s, "strip.bridge", json!({})),
        "reason-bridge-no-shaft"
    );
    assert_eq!(s.revision(), rev);
}

/// SE13: Take out of the bridge on the sample's BR1 (-X1021 1–2, 2–3, 3–4, doc 08 §6.5): all four terminals take the
/// whole group away in one undo step; 3 and 4 take out 2–3 and 3–4 and leave 1–2; 2 and 3 take out all three and join
/// 1 and 4 with one bridge that passes them, the removal and the join one undo step.
#[test]
fn se13_take_out_of_the_bridge() {
    let tmp = Tmp::new("bridge-se13");
    let mut s = actual_size(&tmp, "102");
    let e = endpoints(&s);
    done(&mut s, "navigator.show", json!({"kind": "strips"}));
    let select = |s: &mut ShellModel, terminals: &[&str]| {
        let refs: Vec<String> = terminals.iter().map(|t| format!("tag:-X1021:{t}")).collect();
        done(s, "select.set", json!({ "refs": refs }));
    };
    // The commands of the last step: their names, and the connections the delete took.
    let last = |s: &ShellModel, n: usize| -> (Vec<String>, Vec<String>) {
        let all = s.recorded_commands();
        let steps = &all[all.len() - n..];
        let mut gone: Vec<String> = steps[0].params["targets"]
            .as_array()
            .expect("targets")
            .iter()
            .map(|t| t["id"].as_str().expect("an ID").to_owned())
            .collect();
        gone.sort();
        (steps.iter().map(|c| c.cmd.clone()).collect(), gone)
    };
    let mut br1 = e.br1.clone();
    br1.sort();
    // The whole group.
    select(&mut s, &["1", "2", "3", "4"]);
    let rev = s.revision();
    done(&mut s, "strip.unbridge", json!({}));
    assert_eq!(s.revision(), rev.map(|r| r + 1), "one undo step");
    assert_eq!(last(&s, 1), (vec!["edit.delete".to_owned()], br1.clone()));
    assert!(
        s.describe()
            .contains("toast \"Took 4 terminals out of their bridges.\" undo"),
        "the toast"
    );
    done(&mut s, "edit.undo", json!({}));
    // The end: 1–2 stays.
    select(&mut s, &["3", "4"]);
    done(&mut s, "strip.unbridge", json!({}));
    let mut end = vec![e.br1[1].clone(), e.br1[2].clone()];
    end.sort();
    assert_eq!(last(&s, 1), (vec!["edit.delete".to_owned()], end));
    done(&mut s, "edit.undo", json!({}));
    // The middle: 1 and 4 joined again by one bridge that passes 2 and 3, which carries the group's part now.
    select(&mut s, &["2", "3"]);
    done(&mut s, "strip.unbridge", json!({}));
    assert_eq!(
        last(&s, 3),
        (
            vec![
                "edit.delete".to_owned(),
                "connection.draw".to_owned(),
                "fields.set".to_owned()
            ],
            br1
        )
    );
    assert!(s.can_undo());
    done(&mut s, "edit.undo", json!({}));
    assert!(!s.can_undo(), "one undo took the removal and the join back");
}

/// The parts the bridge connections of the saved project at `dir` carry, by group (`overrides.wire_part`).
fn bridge_parts(dir: &Path) -> std::collections::BTreeMap<u64, Vec<String>> {
    let (session, _) = Session::open_read_only(dir, "test").expect("the project copy opens read-only");
    let q = session.query();
    let mut out: std::collections::BTreeMap<u64, Vec<String>> = Default::default();
    for (_, c) in q.connections().iter() {
        let Ok(kind) = serde_json::to_value(&c.kind) else {
            continue;
        };
        let Some(group) = kind
            .get("bridge")
            .and_then(|b| b.get("group"))
            .and_then(Value::as_u64)
        else {
            continue;
        };
        let parts = out.entry(group).or_default();
        if let Some(p) = &c.overrides.wire_part {
            parts.push(p.copy.as_uuid().to_string());
        }
    }
    out
}

/// Taking -X1021's 2 and 3 out of BR1 (doc 08 §6.5) deletes every connection of the group, the one that carried its
/// part too; 1 and 4, joined again, keep the part, so the parts list still names the bridge.
#[test]
fn taking_terminals_out_of_a_bridge_keeps_its_part() {
    let tmp = Tmp::new("bridge-take-out-part");
    let mut s = actual_size(&tmp, "102");
    let before = bridge_parts(&tmp.sample_copy());
    assert!(
        before.get(&1).is_some_and(|p| !p.is_empty()),
        "BR1, group 1, has its part: {before:?}"
    );
    done(
        &mut s,
        "select.set",
        json!({ "refs": ["tag:-X1021:2", "tag:-X1021:3"] }),
    );
    done(&mut s, "strip.unbridge", json!({}));
    done(&mut s, "file.save", json!({}));
    assert_eq!(bridge_parts(&tmp.sample_copy()), before);
}

/// Swap sides on -X1021:5 (doc 08 §6.3): its wires change clamp, its symbol draws each clamp at the other pin, and nothing on the page
/// moves: every wire still ends where the page drew it; one undo takes it back.
#[test]
fn swap_sides_changes_the_clamps_and_moves_nothing() {
    let tmp = Tmp::new("swap-sides");
    let mut s = actual_size(&tmp, "102");
    // Each wire end at the terminal: the wire and where the page draws its end.
    let ends = |s: &ShellModel| -> Vec<(String, (i64, i64), String)> {
        let mut v: Vec<(String, (i64, i64), String)> = tables(s)
            .cps
            .iter()
            .filter(|c| c.label.starts_with("-X1021:5"))
            .flat_map(|c| {
                c.connections
                    .iter()
                    .map(move |w| (w.to_string(), c.at, c.label.clone()))
            })
            .collect();
        v.sort();
        v
    };
    let before = ends(&s);
    assert!(!before.is_empty(), "the terminal is wired");
    done(&mut s, "select.set", json!({ "refs": ["tag:-X1021:5"] }));
    let rev = s.revision();
    done(&mut s, "terminal.swap_sides", json!({}));
    assert_eq!(s.revision(), rev.map(|r| r + 1), "one undo step");
    let after = ends(&s);
    let places =
        |v: &[(String, (i64, i64), String)]| v.iter().map(|(w, at, _)| (w.clone(), *at)).collect::<Vec<_>>();
    assert_eq!(places(&after), places(&before), "nothing moved");
    assert_ne!(after, before, "the wires changed clamp");
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(ends(&s), before);
}

/// A terminal drawn alone turns to its first wire (doc 08 §6.3): a wire from the field-side clamp of a new strip's
/// terminal 1 to a push button of the same place lands on its internal side, the unwired terminal 2 of its row turning
/// with it, nothing moving; one undo takes the wire and the turn back. A second wire turns nothing.
#[test]
fn a_terminal_turns_to_its_first_wire() {
    let tmp = Tmp::new("turn-to-wire");
    let mut s = actual_size(&tmp, "102");
    common::place_free_button(&mut s);
    let reps = partless_strip(&mut s, 2);
    let (t1, t2) = (function_of(&reps[0]), function_of(&reps[1]));
    // Each terminal CP of `f`: its point and its side.
    let sides = |s: &ShellModel, f: &str| -> Vec<((i64, i64), Option<&'static str>)> {
        let mut v: Vec<_> = tables(s)
            .cps
            .iter()
            .filter(|c| c.function.to_string() == f)
            .map(|c| (c.at, c.side))
            .collect();
        v.sort();
        v
    };
    let (before1, before2) = (sides(&s, &t1), sides(&s, &t2));
    let cps = tables(&s).cps.clone();
    let field = cps
        .iter()
        .find(|c| c.function.to_string() == t1 && c.side == Some("field"))
        .expect("a field-side clamp")
        .clone();
    let button = cps
        .iter()
        .find(|c| c.label == "-102S3:13")
        .expect("the push button's CP")
        .clone();
    done(&mut s, "tool.wire", json!({}));
    cursor(&mut s, field.at);
    done(&mut s, "canvas.activate", json!({}));
    cursor(&mut s, button.at);
    done(&mut s, "canvas.activate", json!({}));
    let landed = tables(&s)
        .cps
        .iter()
        .find(|c| c.at == field.at && c.function.to_string() == t1)
        .expect("the clamp at the wire's end")
        .clone();
    assert_eq!(
        landed.side,
        Some("internal"),
        "the wire landed on the internal side"
    );
    assert_eq!(landed.connections.len(), 1);
    let flip = |v: &[((i64, i64), Option<&'static str>)]| -> Vec<((i64, i64), Option<&'static str>)> {
        v.iter()
            .map(|(at, side)| (*at, side.map(|x| if x == "field" { "internal" } else { "field" })))
            .collect()
    };
    assert_eq!(sides(&s, &t1), flip(&before1), "terminal 1 turned, nothing moved");
    assert_eq!(
        sides(&s, &t2),
        flip(&before2),
        "terminal 2 of its row turned with it"
    );
    let said = s
        .notifications()
        .entries()
        .map(|n| n.shown().to_owned())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        said.contains("Turned to its first wire: ") && said.contains("the cabinet side."),
        "{said}"
    );
    // One undo takes the wire and the turn back.
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(
        (sides(&s, &t1), sides(&s, &t2)),
        (before1.clone(), before2.clone())
    );
    assert!(
        tables(&s)
            .cps
            .iter()
            .all(|c| c.function.to_string() != t1 || c.connections.is_empty())
    );
    done(&mut s, "edit.redo", json!({}));
    assert_eq!(sides(&s, &t1), flip(&before1));
    // A wired terminal does not turn again.
    let other = tables(&s)
        .cps
        .iter()
        .find(|c| c.function.to_string() == t1 && c.side == Some("field"))
        .expect("the other clamp")
        .clone();
    let button2 = tables(&s)
        .cps
        .iter()
        .find(|c| c.label == "-102S3:14")
        .expect("the other CP")
        .clone();
    cursor(&mut s, other.at);
    done(&mut s, "canvas.activate", json!({}));
    cursor(&mut s, button2.at);
    done(&mut s, "canvas.activate", json!({}));
    assert_eq!(sides(&s, &t1), flip(&before1), "the second wire turned nothing");
}

/// A row of two terminals drawn by two symbols, the second a contact's, whose clamps stand one above the other (doc 08
/// §6.3): the terminal the first wire lands on turns, and the toast says only what happened.
#[test]
fn a_row_terminal_that_cannot_turn_holds_back_no_other() {
    let tmp = Tmp::new("turn-not-all");
    let mut s = actual_size(&tmp, "102");
    common::place_free_button(&mut s);
    done(&mut s, "strip.new", json!({"letter": "X"}));
    done(&mut s, "place.pick", json!({"symbol": TERMINAL_SYMBOL}));
    let strip = s
        .picker()
        .expect("the strip chooser")
        .catalogue
        .strips
        .iter()
        .find(|st| st.next_designation == "1")
        .expect("the new strip")
        .id
        .to_string();
    done(&mut s, "ui.dismiss", json!({}));
    let before: Vec<_> = tables(&s).reps.iter().map(|r| r.id).collect();
    let points = free_row(&s, 2);
    place_terminal_at(
        &mut s,
        points[0],
        json!({"symbol": TERMINAL_SYMBOL, "strip": strip}),
    );
    // Its clamps one above the other from the symbol's origin: no mirror changes their places.
    place_terminal_at(
        &mut s,
        points[1],
        json!({"symbol": "ew.iec.contact-no@qet10", "strip": strip}),
    );
    let reps: Vec<TableRep> = tables(&s)
        .reps
        .iter()
        .filter(|r| !before.contains(&r.id))
        .cloned()
        .collect();
    assert_eq!(reps.len(), 2, "two terminals in the row");
    let t1 = function_of(&reps[0]);
    let field = tables(&s)
        .cps
        .iter()
        .find(|c| c.function.to_string() == t1 && c.side == Some("field"))
        .expect("a field-side clamp")
        .clone();
    let button = tables(&s)
        .cps
        .iter()
        .find(|c| c.label == "-102S3:13")
        .expect("the push button's CP")
        .clone();
    done(&mut s, "tool.wire", json!({}));
    cursor(&mut s, field.at);
    done(&mut s, "canvas.activate", json!({}));
    cursor(&mut s, button.at);
    done(&mut s, "canvas.activate", json!({}));
    let landed = tables(&s)
        .cps
        .iter()
        .find(|c| c.at == field.at && c.function.to_string() == t1)
        .expect("the clamp at the wire's end")
        .clone();
    assert_eq!(
        landed.side,
        Some("internal"),
        "the terminal the wire landed on turned"
    );
    let said = s
        .notifications()
        .entries()
        .map(|n| n.shown().to_owned())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        said.contains("Turned to its first wire: ") && said.contains("the cabinet side."),
        "{said}"
    );
    assert!(
        !said.contains("do not face"),
        "the turn that could not be says nothing: {said}"
    );
}

/// A contact placed above a wired terminal shows, at the clamp its stub lands on, the clamp's letter and side (doc 08
/// §6.3): "· field side" where the wire comes from the field side; the Wire tool shows it at the clamp under its pointer.
#[test]
fn the_stub_at_a_wired_terminal_names_its_clamp_and_side() {
    let tmp = Tmp::new("clamp-chip");
    let mut s = actual_size(&tmp, "102");
    common::place_free_button(&mut s);
    let reps = partless_strip(&mut s, 1);
    let t1 = function_of(&reps[0]);
    let clamp = |s: &ShellModel, side: &str| {
        tables(s)
            .cps
            .iter()
            .find(|c| c.function.to_string() == t1 && c.side == Some(side))
            .cloned()
            .expect("a clamp")
    };
    let button = tables(&s)
        .cps
        .iter()
        .find(|c| c.label == "-102S3:13")
        .cloned()
        .expect("the push button's CP");
    // Wired: its first wire to the push button, on the clamp that faces it.
    done(&mut s, "tool.wire", json!({}));
    let first = clamp(&s, "field").at;
    cursor(&mut s, first);
    done(&mut s, "canvas.activate", json!({}));
    cursor(&mut s, button.at);
    done(&mut s, "canvas.activate", json!({}));
    done(&mut s, "ui.dismiss", json!({}));
    let free = clamp(&s, "field");
    assert!(free.connections.is_empty(), "the field side is free");
    let chips = |s: &ShellModel| -> Vec<String> {
        s.tool_overlay()
            .labels()
            .filter(|l| l.ends_with(" side"))
            .map(str::to_owned)
            .collect()
    };
    let letter = free
        .label
        .rsplit_once('/')
        .map(|(_, l)| l.to_owned())
        .expect("a lettered clamp");
    let want = vec![format!("{letter} \u{b7} field side")];
    // The Wire tool's end under the pointer says it too: armed over the free clamp, and as the end of a wire drawn to it.
    done(&mut s, "tool.wire", json!({}));
    cursor(&mut s, free.at);
    assert_eq!(chips(&s), want, "the Wire tool armed over the clamp");
    let other = tables(&s)
        .cps
        .iter()
        .find(|c| c.label == "-102S3:14")
        .cloned()
        .expect("the push button's other CP");
    cursor(&mut s, other.at);
    assert!(chips(&s).is_empty(), "no chip at a CP that is no clamp");
    done(&mut s, "canvas.activate", json!({}));
    cursor(&mut s, free.at);
    assert_eq!(chips(&s), want, "the wire's end under the pointer");
    done(&mut s, "tool.select", json!({}));
    done(
        &mut s,
        "place.pick",
        json!({"symbol": "ew.iec.contact-no@qet10", "letter": "K"}),
    );
    let sn = s.canvas().unwrap().page().snapper.clone();
    let row = sn.grid_index_of(free.at.1);
    let found = (2..10).find_map(|k| {
        cursor(&mut s, (free.at.0, sn.page_of_index(row - k)));
        let c = chips(&s);
        (!c.is_empty()).then_some(c)
    });
    assert_eq!(found, Some(want));
}

/// The Bridge row of a terminal's Properties (doc 08 §6.5): -X1021:2 is in BR1, which joins 1 to 4; its menu takes it
/// out of the bridge, after which the row says it is not bridged and BR1 passes it. With 1 and 2 selected the menu
/// offers Bridge terminals. The Terminal strips table's row of a terminal has the same two entries.
#[test]
fn the_bridge_row_names_the_bridge_and_its_menu_changes_it() {
    use ew_viewmodel::ew_api::output::RowValue;
    use ew_viewmodel::properties::RowMenuItem;
    const ROW: &str = "device/derived.bridge";
    let tmp = Tmp::new("bridge-row");
    let mut s = actual_size(&tmp, "102");
    done(&mut s, "props.show", json!({"on": true}));
    done(&mut s, "select.set", json!({ "refs": ["tag:-X1021:2"] }));
    let row = |s: &ShellModel| {
        s.property_grid()
            .sheet()
            .and_then(|sh| {
                sh.sections
                    .iter()
                    .flat_map(|x| &x.rows)
                    .find(|r| r.key == ROW)
                    .cloned()
            })
            .expect("the Bridge row")
    };
    let r = row(&s);
    assert!(
        matches!(&r.value, RowValue::One { text, .. } if text == "BR1"),
        "{:?}",
        r.value
    );
    let note = r.note.as_ref().map(ew_viewmodel::strings::render);
    assert_eq!(note.as_deref(), Some("Joins 1, 2, 3 and 4."));
    let menu = s.row_menu(ROW);
    assert!(
        !menu.contains(&RowMenuItem::BridgeTerminals),
        "one terminal takes no bridge: {menu:?}"
    );
    let at = menu
        .iter()
        .position(|i| *i == RowMenuItem::TakeOutOfBridge)
        .unwrap_or_else(|| panic!("Take out of the bridge: {menu:?}"));
    done(&mut s, "props.row", json!({"to": ROW}));
    done(&mut s, "props.row_menu", json!({}));
    done(&mut s, "props.choose", json!({"index": at}));
    let r = row(&s);
    assert!(!matches!(&r.value, RowValue::One { .. }), "{:?}", r.value);
    let note = r
        .note
        .as_ref()
        .map(ew_viewmodel::strings::render)
        .unwrap_or_default();
    assert!(note.starts_with("Not bridged."), "{note}");
    done(&mut s, "select.set", json!({ "refs": ["tag:-X1021:1"] }));
    let note = row(&s).note.as_ref().map(ew_viewmodel::strings::render);
    assert_eq!(note.as_deref(), Some("Joins 1, 3 and 4, passes 2."));
    done(
        &mut s,
        "select.set",
        json!({ "refs": ["tag:-X1021:1", "tag:-X1021:2"] }),
    );
    assert!(s.row_menu(ROW).contains(&RowMenuItem::BridgeTerminals));
    // The Terminal strips table's row of a terminal.
    done(&mut s, "navigator.show", json!({"kind": "strips"}));
    let node = {
        let n = s
            .nav(ew_viewmodel::navigators::NavKind::Strips)
            .expect("the Terminal strips list");
        let t = n.table().expect("its rows");
        t.nodes
            .iter()
            .find(|n| n.role == ew_viewmodel::ew_api::output::NavRole::Terminal && n.label.contains('3'))
            .cloned()
            .expect("a terminal's row")
    };
    let ids: Vec<String> =
        ew_viewmodel::command_bar::navigator_row_menu(&s, ew_viewmodel::navigators::NavKind::Strips, &node)
            .into_iter()
            .map(|i| i.id.to_string())
            .collect();
    for id in ["strip.bridge", "strip.unbridge"] {
        assert!(ids.iter().any(|i| i == id), "{id} in {ids:?}");
    }
}

/// A block of his own of three levels drawn alone turns to its first wire as one terminal (doc 08 §6.3): the wire
/// drawn from the field-side clamp of level 2 to a push button of the same place lands on the cabinet side, every level
/// turning with it; the wire stays where it was drawn, on level 2; one undo takes the wire and the turn back.
#[test]
fn a_block_of_three_levels_turns_to_its_first_wire_on_level_two() {
    let tmp = Tmp::new("turn-block");
    let mut s = actual_size(&tmp, "102");
    common::place_free_button(&mut s);
    done(&mut s, "parts.new", json!({"start": "terminal"}));
    for (field, value) in [
        ("manufacturer", "Example"),
        ("part_number", "MY-TRM-3L"),
        ("levels", "3"),
    ] {
        done(&mut s, "parts.field", json!({"field": field, "value": value}));
    }
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "parts.back", json!({}));
    let before: Vec<_> = tables(&s).reps.iter().map(|r| r.id).collect();
    let at = free_row(&s, 3)[0];
    done(
        &mut s,
        "tool.place_terminal",
        json!({"strip": "new", "part": "MY-TRM-3L", "count": "1"}),
    );
    cursor(&mut s, at);
    done(&mut s, "canvas.activate", json!({"alt": true}));
    done(&mut s, "tool.select", json!({}));
    let reps: Vec<TableRep> = (tables(&s).reps.iter())
        .filter(|r| !before.contains(&r.id))
        .cloned()
        .collect();
    assert_eq!(reps.len(), 3, "one block of three level symbols");
    let f = function_of(&reps[0]);
    assert!(reps.iter().all(|r| function_of(r) == f), "one terminal");
    // Each clamp of the block: (point, level, side).
    type Clamp = ((i64, i64), Option<u8>, Option<&'static str>);
    let clamps = |s: &ShellModel| {
        let mut v: Vec<Clamp> = (tables(s).cps.iter())
            .filter(|c| c.function.to_string() == f && c.side.is_some())
            .map(|c| (c.at, c.level, c.side))
            .collect();
        v.sort();
        v
    };
    let rest = clamps(&s);
    assert_eq!(
        rest.iter()
            .filter_map(|c| c.1)
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
        3,
        "three levels: {rest:?}"
    );
    let field = (tables(&s).cps.iter())
        .find(|c| c.function.to_string() == f && c.level == Some(2) && c.side == Some("field"))
        .expect("level 2's field-side clamp")
        .clone();
    let button = (tables(&s).cps.iter())
        .find(|c| c.label == "-102S3:13")
        .expect("the push button's CP")
        .clone();
    done(&mut s, "tool.wire", json!({}));
    cursor(&mut s, field.at);
    done(&mut s, "canvas.activate", json!({}));
    cursor(&mut s, button.at);
    done(&mut s, "canvas.activate", json!({}));
    done(&mut s, "tool.select", json!({}));
    let turned: Vec<_> = rest
        .iter()
        .map(|(at, level, side)| {
            (
                *at,
                *level,
                side.map(|x| if x == "field" { "internal" } else { "field" }),
            )
        })
        .collect();
    assert_eq!(clamps(&s), turned, "every level turned, nothing moved");
    let landed = (tables(&s).cps.iter())
        .find(|c| c.function.to_string() == f && c.at == field.at)
        .expect("the clamp at the wire's end")
        .clone();
    assert_eq!(
        (landed.level, landed.side, landed.connections.len()),
        (Some(2), Some("internal"), 1),
        "the wire on level 2, on its cabinet side, where it was drawn"
    );
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(clamps(&s), rest, "one undo takes the turn back");
    assert!(
        (tables(&s).cps.iter()).all(|c| c.function.to_string() != f || c.connections.is_empty()),
        "and the wire"
    );
}

/// A terminal drawn by a symbol of his own whose two clamps stand on one side of it (doc 08 §6.3): wired on both
/// clamps, Swap sides leaves the drawing whole: every wire keeps its route and its end at the symbol's pin, and the
/// pins draw each other's clamp, so the sides change places and nothing crosses the symbol.
#[test]
fn a_terminal_whose_clamps_stand_on_one_side_swaps_with_its_drawing_whole() {
    let tmp = Tmp::new("swap-one-side");
    let mut s = actual_size(&tmp, "102");
    common::place_free_button(&mut s);
    common::new_drawing(&mut s, "One-sided terminal");
    done(
        &mut s,
        "parts.field",
        json!({"field": "symbol.what", "value": "ew.fn.terminal"}),
    );
    done(
        &mut s,
        "symbol.draw",
        json!({"tool": "rectangle", "x": 0, "y": 0, "x2": 4, "y2": 8}),
    );
    for y in [0, 8] {
        done(&mut s, "symbol.cp", json!({"x": 0, "y": y, "direction": "left"}));
    }
    done(&mut s, "parts.save", json!({}));
    let key = s.symbol_editor().expect("the drawing").draft.key.clone();
    done(&mut s, "parts.back", json!({}));
    done(&mut s, "parts.back", json!({}));
    done(&mut s, "strip.new", json!({"letter": "X"}));
    done(&mut s, "place.pick", json!({"symbol": key}));
    let strip = (s.picker().expect("the strip chooser").catalogue.strips.iter())
        .find(|st| st.next_designation == "1")
        .expect("the new strip")
        .id
        .to_string();
    done(&mut s, "ui.dismiss", json!({}));
    let before: Vec<_> = tables(&s).reps.iter().map(|r| r.id).collect();
    let at = free_row(&s, 1)[0];
    place_terminal_at(&mut s, at, json!({"symbol": key, "strip": strip}));
    let rep = (tables(&s).reps.iter())
        .find(|r| !before.contains(&r.id))
        .expect("the terminal")
        .clone();
    let f = function_of(&rep);
    let clamp = |s: &ShellModel, i: usize| {
        let mut v: Vec<_> = (tables(s).cps.iter())
            .filter(|c| c.function.to_string() == f)
            .cloned()
            .collect();
        v.sort_by_key(|c| c.at);
        v[i].clone()
    };
    assert_eq!(clamp(&s, 0).at.0, clamp(&s, 1).at.0, "both clamps on one side");
    // A wire from each clamp to the push button.
    done(&mut s, "tool.wire", json!({}));
    for (i, pin) in [(0, "-102S3:13"), (1, "-102S3:14")] {
        let from = clamp(&s, i).at;
        let to = (tables(&s).cps.iter())
            .find(|c| c.label == pin)
            .expect("the push button's CP")
            .at;
        cursor(&mut s, from);
        done(&mut s, "canvas.activate", json!({}));
        cursor(&mut s, to);
        done(&mut s, "canvas.activate", json!({}));
    }
    done(&mut s, "tool.select", json!({}));
    // Each clamp: (point, side, wires); and the wires' routes.
    let ends = |s: &ShellModel| {
        let t = tables(s);
        let mut v: Vec<_> = (t.cps.iter())
            .filter(|c| c.function.to_string() == f)
            .map(|c| (c.at, c.side, c.connections.clone()))
            .collect();
        v.sort();
        v
    };
    let routes = |s: &ShellModel| {
        let mut v: Vec<_> = (tables(s).connections.iter())
            .map(|c| (c.id, c.polyline.clone()))
            .collect();
        v.sort();
        v
    };
    let (rest, drawn) = (ends(&s), routes(&s));
    assert!(
        rest.iter().all(|c| c.1.is_some() && c.2.len() == 1),
        "both clamps with a side and wired: {rest:?}"
    );
    done(&mut s, "select.set", json!({"ids": [rep.id.to_string()]}));
    done(&mut s, "terminal.swap_sides", json!({}));
    let swapped: Vec<_> = rest
        .iter()
        .map(|(at, side, w)| {
            (
                *at,
                side.map(|x| if x == "field" { "internal" } else { "field" }),
                w.clone(),
            )
        })
        .collect();
    assert_eq!(
        ends(&s),
        swapped,
        "the sides changed places, every wire at its pin"
    );
    assert_eq!(routes(&s), drawn, "no wire moved");
}
