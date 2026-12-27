// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the name of a potential or a supply tells the program (doc 08 §14.6 rule 7): which conductor it is, for the
//! wires a placement makes and for the earth wire that is the bond, and which location a supply comes from.

use crate::common;
use crate::infeeds::project;
use crate::supply_form::{select, strip, terminals};

use common::{Tmp, cursor, done, grid_point, row_key, select_ids, tables};
use ew_api::geometry::Dir;
use ew_api::output::{TableCp, TableRep};
use ew_viewmodel::navigators::{NavKind, NavRole};
use ew_viewmodel::shell::{Outcome, ShellModel};
use serde_json::{Value, json};

/// The point `name` alone at the grid point `at`, a source with its pin to the left or a target with it to the right,
/// and its pin's row of the tables.
fn free_point(s: &mut ShellModel, name: &str, at: (i64, i64), direction: &str) -> (TableRep, TableCp) {
    done(s, "tool.ip", json!({}));
    done(s, "ip.name", json!({ "text": name }));
    done(s, "tool.ip_direction", json!({"direction": direction}));
    let p = grid_point(s, at);
    cursor(s, p);
    done(s, "canvas.activate", json!({}));
    done(s, "tool.select", json!({}));
    let t = tables(s);
    let rep = t
        .reps
        .iter()
        .find(|r| r.ip.as_ref().is_some_and(|ip| ip.name == name));
    let rep = rep.expect("the point").clone();
    let cp = t.cps.iter().find(|c| c.rep == rep.id).expect("its pin").clone();
    (rep, cp)
}

/// The starter power supply placed at the grid point `at`, turned `turns` quarters; its pins that leave it `dir`: the
/// four at its foot, `+`, `+`, `-` and `-`, left to right unturned and top to bottom turned once.
fn supply(s: &mut ShellModel, at: (i64, i64), turns: usize, dir: Dir) -> Vec<TableCp> {
    done(s, "tool.place", json!({}));
    done(
        s,
        "place.pick",
        json!({"symbol": "ew.iec.psu-ac-dc@qet10", "letter": "G"}),
    );
    for _ in 0..turns {
        done(s, "tool.rotate_cw", json!({}));
    }
    let p = grid_point(s, at);
    cursor(s, p);
    done(s, "canvas.activate", json!({}));
    done(s, "tool.select", json!({}));
    let t = tables(s);
    let points: Vec<_> = t.reps.iter().filter(|r| r.ip.is_some()).map(|r| r.id).collect();
    let mut pins: Vec<TableCp> = (t.cps.iter())
        .filter(|c| c.dir == Some(dir) && !points.contains(&c.rep))
        .cloned()
        .collect();
    pins.sort_by_key(|c| (c.at.0, c.at.1));
    pins
}

/// A power supply placed with a `+` pin facing a point takes a point of 24 V and leaves one of a second 0 V, whether
/// the point's own name says so or the potential a person named there.
#[test]
fn a_plus_pin_is_not_joined_to_a_point_of_a_second_0v() {
    for (name, potential, joins) in [
        ("24V", None, true),
        ("0VDC", None, false),
        ("0V-2", None, false),
        ("X7", Some("0VDC"), false),
    ] {
        let tmp = Tmp::new("supply-names-plus");
        let mut s = project(&tmp);
        let (_, point) = free_point(&mut s, name, (10, 20), "target");
        if let Some(potential) = potential {
            let at = json!({"cp": {"function": point.function.to_string(), "idx": point.idx}});
            let params = json!({"at": at, "name": potential});
            done(
                &mut s,
                "command.run",
                json!({"cmd": "potential.define", "params": params}),
            );
        }
        let pins = supply(&mut s, (30, 20), 1, Dir::Left);
        assert_eq!(pins[0].at.1, point.at.1, "the first `+` faces the point");
        let t = tables(&s);
        let now = t.cps.iter().find(|c| c.id == point.id).expect("its pin");
        assert_eq!(!now.connections.is_empty(), joins, "{name} {potential:?}");
    }
}

/// A wire drawn from a 0 V pin to an earth point is the bond, so the pin keeps a potential of its own, whether the
/// point is named `PE` or `PE-1`.
#[test]
fn a_wire_from_a_0v_pin_to_an_earth_point_is_the_bond_by_its_name() {
    for earth in ["PE", "PE-1"] {
        let tmp = Tmp::new("supply-names-bond");
        let mut s = project(&tmp);
        let minus = supply(&mut s, (20, 10), 0, Dir::Down)[2].clone();
        let (_, point) = free_point(&mut s, earth, (34, 24), "source");
        done(&mut s, "tool.wire", json!({}));
        for at in [minus.at, point.at] {
            cursor(&mut s, at);
            done(&mut s, "canvas.activate", json!({}));
        }
        done(&mut s, "tool.select", json!({}));
        let t = tables(&s);
        let cp = t.cps.iter().find(|c| c.id == minus.id).expect("the pin");
        assert_eq!(cp.connections.len(), 1, "{earth}: wired");
        let name = cp.potential.as_ref().map(|p| p.name.as_str());
        assert!(name.is_some_and(|n| n != earth), "{earth}: {name:?}");
    }
}

/// What the point `rep` prints of where it comes from.
fn printed(s: &ShellModel, rep: &TableRep) -> String {
    let t = tables(s);
    let now = t.reps.iter().find(|r| r.id == rep.id).expect("the point");
    now.ip.as_ref().expect("a point").continuation.clone()
}

/// Two locations of one code under two parents: the device typed in the row of an infeed changes the device alone, and
/// the infeed stays at the location it came from. The code alone is refused, naming both, and so is a path that no
/// location has; a new code with its sign is made at the top.
#[test]
fn the_device_typed_for_an_infeed_leaves_its_location_among_two_of_one_code() {
    let tmp = Tmp::new("supply-names-origin");
    let mut s = project(&tmp);
    for (code, parent) in [("MA", ""), ("MB", ""), ("DOWN", "+MA"), ("UP", "+MB")] {
        let mut params = json!({"kind": "location", "designation": code});
        if !parent.is_empty() {
            params["parent"] = Value::from(parent);
        }
        done(&mut s, "structure.new", params);
    }
    let (rep, _) = free_point(&mut s, "L1", (20, 20), "source");
    select_ids(&mut s, &[rep.id.to_string()]);
    done(&mut s, "ip.supply_in", json!({"location": "UP", "device": "-X0"}));
    assert_eq!(printed(&s, &rep), "+MB+UP / -X0");
    // The second location of the code, older than the first.
    done(&mut s, "navigator.show", json!({"kind": "structure"}));
    let key = row_key(&s, NavKind::Structure, NavRole::StructureNode, "+MA+DOWN");
    done(&mut s, "navigator.row", json!({"kind": "structure", "key": key}));
    done(&mut s, "navigator.rename", json!({"kind": "structure"}));
    done(
        &mut s,
        "navigator.rename",
        json!({"kind": "structure", "text": "UP"}),
    );
    select_ids(&mut s, &[rep.id.to_string()]);
    done(
        &mut s,
        "props.set",
        json!({"row": "function/derived.supply_device", "value": "-X1"}),
    );
    assert_eq!(printed(&s, &rep), "+MB+UP / -X1");
    for (typed, named) in [("UP", "+MA+UP, +MB+UP"), ("+MB+DOWN", "+MB+DOWN")] {
        select_ids(&mut s, &[rep.id.to_string()]);
        let out = s.dispatch(
            "props.set",
            &json!({"row": "function/derived.supply_place", "value": typed}),
        );
        assert!(
            out != Outcome::Done && format!("{out:?}").contains(named),
            "{typed}: {out:?}"
        );
        assert_eq!(printed(&s, &rep), "+MB+UP / -X1", "{typed}");
    }
    done(
        &mut s,
        "props.set",
        json!({"row": "function/derived.supply_place", "value": "+Hall"}),
    );
    assert_eq!(printed(&s, &rep), "+Hall / -X1");
    // The form on a new terminal and the marks for the pointer refuse it before a mark stands: nothing to redo.
    strip(&mut s, &["L2"], (40, 20), (4, 0), 0);
    let terminal = terminals(&s);
    select(&mut s, &terminal);
    let out = s.dispatch("ip.supply_in", &json!({"location": "UP", "device": "-X0"}));
    assert!(format!("{out:?}").contains("+MA+UP, +MB+UP"), "{out:?}");
    let redo = s.dispatch("edit.redo", &json!({}));
    assert!(matches!(redo, Outcome::Refused { .. }), "{redo:?}");
    select_ids(&mut s, &[]);
    let out = s.dispatch("supply.place", &json!({"system": "supply_dc", "location": "UP"}));
    assert!(format!("{out:?}").contains("+MA+UP, +MB+UP"), "{out:?}");
}

/// A location coded `MB+UP`, as Comes from made one of a typed path before, prints as `UP` below `MB` does: the infeed
/// at it still takes another device.
#[test]
fn an_infeed_at_one_of_two_locations_that_print_alike_takes_another_device() {
    let tmp = Tmp::new("supply-names-alike");
    let mut s = project(&tmp);
    done(
        &mut s,
        "structure.new",
        json!({"kind": "location", "designation": "MB"}),
    );
    let below = json!({"kind": "location", "designation": "UP", "parent": "+MB"});
    done(&mut s, "structure.new", below);
    let (rep, point) = free_point(&mut s, "L1", (20, 20), "source");
    done(
        &mut s,
        "command.run",
        json!({"cmd": "structure.create_node", "params": {"aspect": "location", "code": "MB+UP"}}),
    );
    done(&mut s, "navigator.show", json!({"kind": "structure"}));
    let nav = s
        .nav(NavKind::Structure)
        .and_then(|n| n.table())
        .expect("structure navigator");
    let legacy = nav
        .nodes
        .iter()
        .find(|n| {
            n.role == NavRole::StructureNode
                && n.label == "+MB+UP"
                && n.parent.is_some_and(|p| nav.nodes[p as usize].parent.is_none())
        })
        .expect("the legacy MB+UP node")
        .records[0];
    let params =
        json!({"points": [point.function.to_string()], "location_node": legacy.to_string(), "device": "-X0"});
    done(
        &mut s,
        "command.run",
        json!({"cmd": "ip.supply_in", "params": params}),
    );
    select_ids(&mut s, &[rep.id.to_string()]);
    done(
        &mut s,
        "props.set",
        json!({"row": "function/derived.supply_device", "value": "-X1"}),
    );
    assert_eq!(printed(&s, &rep), "+MB+UP / -X1");
}
