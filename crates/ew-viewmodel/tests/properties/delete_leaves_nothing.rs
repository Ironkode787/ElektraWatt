// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Delete and Cut on a page leave nothing behind unseen (doc 06 §3.4, §3.6): the wire drawn to a deleted or cut
//! terminal goes with it, so no wire stays drawn on no page, and the toast says so. A delete's toast says the terminal
//! stays in the project and its lists, and its Remove them from the project takes it out in one step; a cut's says
//! what it took, and its paste brings back the wires between the cut terminals only. A cable whose last core goes with
//! a delete stays too, named by the toast and offered the same way (doc 08 §7.8).

use crate::common;

use common::{Tmp, done, tables};
use ew_api::output::{NavRole, TableCp, TableRep};
use ew_viewmodel::navigators::NavKind;
use ew_viewmodel::notifications::NoteTone;
use ew_viewmodel::shell::{Mode, ShellModel};
use serde_json::json;

/// The rows of role `role` in navigator `kind`'s table.
fn rows(s: &mut ShellModel, kind: NavKind, role: NavRole) -> usize {
    done(s, "navigator.show", json!({ "kind": kind.word() }));
    s.nav(kind)
        .and_then(|n| n.table())
        .map_or(0, |t| t.nodes.iter().filter(|n| n.role == role).count())
}

/// A new project with `count` terminals of a new strip placed on its first page, their symbols from left to right.
fn terminals(tmp: &Tmp, count: usize) -> (ShellModel, Vec<TableRep>) {
    let mut s = tmp.empty_shell(Mode::Headless);
    crate::common::make_project(&mut s, &tmp.0.join("new.ew"), &[]);
    done(
        &mut s,
        "tool.place_terminal",
        json!({"strip": "new", "count": count.to_string()}),
    );
    let p = {
        let sn = &s.canvas().unwrap().page().snapper;
        sn.page_to_sheet((sn.page_of_index(30), sn.page_of_index(20)))
    };
    common::click(&mut s, p, json!({"alt": true}));
    done(&mut s, "tool.select", json!({}));
    let mut reps: Vec<TableRep> = tables(&s).reps.iter().filter(|r| r.terminal).cloned().collect();
    reps.sort_by_key(|r| r.pos);
    (s, reps)
}

/// The upper (`upper`) or lower pin of the terminal symbol `rep`.
fn pin(s: &ShellModel, rep: &TableRep, upper: bool) -> TableCp {
    let mut cps: Vec<TableCp> = tables(s)
        .cps
        .iter()
        .filter(|c| c.rep == rep.id)
        .cloned()
        .collect();
    cps.sort_by_key(|c| c.at.1);
    if upper {
        cps.remove(0)
    } else {
        cps.pop().expect("a pin")
    }
}

/// A wire drawn from pin `a` to pin `b` on the page shown.
fn wire(s: &mut ShellModel, a: &TableCp, b: &TableCp) {
    let page = tables(s).page.to_string();
    done(
        s,
        "command.run",
        json!({"cmd": "connection.draw", "params": {"page": page,
            "a": {"cp": {"function": a.function.to_string(), "idx": a.idx}},
            "b": {"cp": {"function": b.function.to_string(), "idx": b.idx}}}}),
    );
}

#[test]
fn a_deleted_terminal_takes_its_wire_and_the_toast_offers_to_remove_it() {
    let tmp = Tmp::new("delete-leaves-nothing");
    let (mut s, reps) = terminals(&tmp, 2);
    let (a, b) = (pin(&s, &reps[0], true), pin(&s, &reps[1], true));
    wire(&mut s, &a, &b);
    assert_eq!(rows(&mut s, NavKind::Connections, NavRole::Connection), 1);
    done(&mut s, "select.set", json!({"ids": [reps[1].id.to_string()]}));
    done(&mut s, "edit.delete_selection", json!({}));
    assert_eq!(
        rows(&mut s, NavKind::Connections, NavRole::Connection),
        0,
        "no wire stays drawn on no page"
    );
    let toast = s.toast().cloned().expect("the delete's toast");
    assert_eq!(
        toast.text,
        "1 wire that ended at the deleted symbols was deleted with them. \
         1 terminal is no longer drawn; it stays in the project and its lists."
    );
    assert_eq!(toast.actions(), ["undo", "remove_undrawn"]);
    // One terminal is "it" (the label said "them" for one).
    assert_eq!(toast.label("remove_undrawn"), "Remove it from the project");
    // Its tone says what happened, a delete done; the toast goes as any other, and its offer stays in the list.
    assert_eq!(toast.tone(), NoteTone::Success);
    assert_eq!(rows(&mut s, NavKind::Strips, NavRole::Terminal), 2);
    s.dismiss_toast(toast.serial);
    assert!(s.notifications().visible().is_empty(), "off the sheet");
    done(
        &mut s,
        "notifications.run",
        json!({"entry": toast.serial, "action": "remove_undrawn"}),
    );
    assert_eq!(
        rows(&mut s, NavKind::Strips, NavRole::Terminal),
        1,
        "removed from the project"
    );
}

/// In the Terminal strips table a row chosen whole (the cursor in its key column, Strip) is deleted by Delete, its
/// terminal with its symbol and wires, with the page Delete's toast; a cell elsewhere is cleared (`tb5_the_policy`).
#[test]
fn delete_in_the_strips_table_deletes_whole_rows() {
    let tmp = Tmp::new("delete-table-rows");
    let (mut s, reps) = terminals(&tmp, 3);
    let (a, b) = (pin(&s, &reps[0], true), pin(&s, &reps[1], true));
    wire(&mut s, &a, &b);
    done(&mut s, "select.set", json!({"ids": []}));
    done(&mut s, "navigator.show", json!({"kind": "strips"}));
    done(&mut s, "navigator.table", json!({"kind": "strips", "on": true}));
    let second = reps[1].device.expect("its terminal");
    let row = s
        .nav(NavKind::Strips)
        .and_then(|n| n.table())
        .and_then(|t| {
            t.nodes
                .iter()
                .find(|n| n.key.ends_with(&format!("terminal:{second}")))
                .map(|n| n.key.clone())
        })
        .expect("the second terminal's row");
    done(&mut s, "table.cell", json!({"row": row, "column": "strip"}));
    done(&mut s, "table.clear", json!({}));
    assert_eq!(
        s.toast().map(|t| t.text.as_str()),
        Some(
            "-1X1:2 is removed from its strip and the project. The part EW-GEN-TRM-1 went with it. 1 wire that \
             ended at the deleted symbols was deleted with them."
        )
    );
    assert_eq!(
        tables(&s).reps.iter().filter(|r| r.terminal).count(),
        2,
        "the terminal is deleted with its symbol"
    );
    assert_eq!(
        rows(&mut s, NavKind::Strips, NavRole::Terminal),
        2,
        "and from the strip"
    );
    assert_eq!(rows(&mut s, NavKind::Connections, NavRole::Connection), 0);
}

#[test]
fn a_cut_says_what_it_took_and_its_paste_keeps_the_wires_between_the_cut_terminals() {
    let tmp = Tmp::new("cut-says-what");
    let (mut s, reps) = terminals(&tmp, 3);
    // One wire between the two terminals cut, one from the second to the third, which stays.
    let (a, b) = (pin(&s, &reps[0], true), pin(&s, &reps[1], true));
    wire(&mut s, &a, &b);
    let (b, c) = (pin(&s, &reps[1], false), pin(&s, &reps[2], false));
    wire(&mut s, &b, &c);
    let ids: Vec<String> = reps[..2].iter().map(|r| r.id.to_string()).collect();
    done(&mut s, "select.set", json!({ "ids": ids }));
    done(&mut s, "edit.cut", json!({}));
    let toast = s.toast().cloned().expect("the cut's toast");
    assert_eq!(
        toast.text,
        "Cut 2 terminals. 2 wires that ended at them are removed with them; \
         a paste keeps the wires between the cut items only."
    );
    assert_eq!(
        toast.actions(),
        ["undo"],
        "nothing to remove: the paste brings them back"
    );
    assert_eq!(rows(&mut s, NavKind::Connections, NavRole::Connection), 0);
    // Its tone says what happened, a cut done.
    assert_eq!(toast.tone(), NoteTone::Success);
    done(&mut s, "select.set", json!({ "ids": [reps[2].id.to_string()] }));
    done(&mut s, "tool.rotate_cw", json!({}));
    done(&mut s, "edit.paste_in_place", json!({}));
    assert_eq!(
        rows(&mut s, NavKind::Connections, NavRole::Connection),
        1,
        "the wire between the cut terminals comes back"
    );
}

/// The EW-CORE-047 findings after Check project, each its row's texts.
fn not_connected(s: &mut ShellModel) -> Vec<String> {
    done(s, "messages.show", json!({"on": true}));
    done(s, "messages.check", json!({}));
    let t = s
        .nav(NavKind::Messages)
        .and_then(|n| n.table())
        .expect("the Messages table");
    t.nodes
        .iter()
        .filter(|n| n.role == NavRole::Finding && n.cells[1] == "EW-CORE-047")
        .map(|n| format!("{} {}", n.label, n.cells.join(" ")))
        .collect()
}

/// The finding of the cable -104W1 with none of its cores on a wire: without a page, its tag is -W1.
const CONNECTS_NOTHING: &str = "-W1 connects nothing: no wire is on its cores, and the lists still count it. Put wires \
                                on its cores, or delete it.";

/// The sample's position switch -104B1 deleted: its two wires are all -104W1 connects, so the toast names the cable
/// beside Undo and offers to remove it, the check names it while it is there, and Undo or the removal ends that.
#[test]
fn a_cable_left_connecting_nothing_is_named_and_offered_for_removal() {
    let tmp = Tmp::new("delete-leaves-a-cable");
    let mut s = tmp.sample_in(Mode::Headless, true, "104");
    let cables = rows(&mut s, NavKind::Cables, NavRole::Cable);
    assert_eq!(not_connected(&mut s), [""; 0]);
    done(&mut s, "select.set", json!({"refs": ["tag:-104B1"]}));
    done(&mut s, "edit.delete_selection", json!({}));
    let toast = s.toast().cloned().expect("the delete's toast");
    assert_eq!(
        toast.text,
        "2 wires that ended at the deleted symbols were deleted with them. \
         -104W1 (now -W1) connects nothing now; it stays in the project and its lists."
    );
    assert_eq!(toast.actions(), ["undo", "remove_undrawn"]);
    assert_eq!(toast.label("remove_undrawn"), "Remove it from the project");
    assert_eq!(
        rows(&mut s, NavKind::Cables, NavRole::Cable),
        cables,
        "the lists keep it"
    );
    let found = not_connected(&mut s);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains(CONNECTS_NOTHING), "{found:?}");

    done(&mut s, "edit.undo", json!({}));
    assert_eq!(not_connected(&mut s), [""; 0]);

    done(&mut s, "select.set", json!({"refs": ["tag:-104B1"]}));
    done(&mut s, "edit.delete_selection", json!({}));
    let toast = s.toast().cloned().expect("the delete's toast");
    done(
        &mut s,
        "notifications.run",
        json!({"entry": toast.serial, "action": "remove_undrawn"}),
    );
    assert_eq!(rows(&mut s, NavKind::Cables, NavRole::Cable), cables - 1);
    assert_eq!(not_connected(&mut s), [""; 0]);
}

/// The two cores of -104W1 deleted one after the other: with one still on a wire nothing is said of the cable, with the
/// last it is named, though no symbol went.
#[test]
fn a_cable_is_named_when_its_last_core_is_deleted() {
    let tmp = Tmp::new("delete-the-last-core");
    let mut s = tmp.sample_in(Mode::Headless, true, "104");
    done(
        &mut s,
        "select.set",
        json!({"refs": ["wire:-X1041:1/b -> -104B1:13"]}),
    );
    done(&mut s, "edit.delete_selection", json!({}));
    assert!(
        !common::toast(&s).contains("connects nothing"),
        "{}",
        common::toast(&s)
    );
    assert_eq!(not_connected(&mut s), [""; 0]);
    done(
        &mut s,
        "select.set",
        json!({"refs": ["wire:-104B1:14 -> -X1041:2/b"]}),
    );
    done(&mut s, "edit.delete_selection", json!({}));
    let toast = s.toast().cloned().expect("the delete's toast");
    assert_eq!(
        toast.text,
        "-104W1 (now -W1) connects nothing now; it stays in the project and its lists."
    );
    assert_eq!(toast.actions(), ["undo", "remove_undrawn"]);
    assert_eq!(not_connected(&mut s).len(), 1);
}

/// Cut on the switch leaves the cable as Delete does: the check names it, the cut's toast does not, since its paste
/// brings the wires back.
#[test]
fn a_cut_names_no_cable_and_the_check_does() {
    let tmp = Tmp::new("cut-leaves-a-cable");
    let mut s = tmp.sample_in(Mode::Headless, true, "104");
    done(&mut s, "select.set", json!({"refs": ["tag:-104B1"]}));
    done(&mut s, "edit.cut", json!({}));
    let toast = s.toast().cloned().expect("the cut's toast");
    assert!(!toast.text.contains("connects nothing"), "{}", toast.text);
    assert_eq!(toast.actions(), ["undo"]);
    let found = not_connected(&mut s);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains(CONNECTS_NOTHING), "{found:?}");
}
