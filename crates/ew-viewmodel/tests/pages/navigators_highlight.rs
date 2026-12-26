// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The further navigators and highlighting on the sample: highlighting 24V from the Potentials navigator (slot 0, its members'
//! polylines on folios 102 and 103, the describe lines, one members call per revision, toggling off, a fifth highlight
//! replacing the first), a canvas click on a 24 V wire marking its row in Connections and Potentials, the New structure node
//! pre-fill and the opening of a report block.

use crate::common;
use ew_viewmodel::key;

use std::collections::BTreeSet;

use common::{Tmp, click, done, failed, lines_with, nav_rows, row_key, state};
use ew_viewmodel::highlight::{HighlightTarget, SLOT_COLOURS};
use ew_viewmodel::navigators::{NavKind, NavRole};
use ew_viewmodel::shell::{Dialog, Mode, Outcome, ShellModel};
use ew_viewmodel::tools::OverlayItem;
use serde_json::json;

/// The records of every table row of navigator `kind` whose cell `col` is `text`.
/// The 24 V wire to the output card's supply pin -104A1-A2:L+ on folio 104, the page shown.
fn supply_wire(shell: &ShellModel) -> ew_api::output::Uuid {
    shell
        .canvas()
        .unwrap()
        .page()
        .tables
        .cps
        .iter()
        .find(|c| c.label == "-104A1-A2:L+")
        .and_then(|c| c.connections.first().copied())
        .expect("the wire to -104A1-A2:L+")
}

/// The key and the label of the Connections row of [`supply_wire`].
fn supply_row(shell: &ShellModel) -> (String, String) {
    let wire = supply_wire(shell);
    let t = shell.nav(NavKind::Connections).and_then(|n| n.table()).unwrap();
    t.nodes
        .iter()
        .find(|n| n.role == NavRole::Connection && n.records.contains(&wire))
        .map(|n| (n.key.clone(), n.label.clone()))
        .expect("the wire's row")
}

fn records_where(shell: &ShellModel, kind: NavKind, col: usize, text: &str) -> Vec<ew_api::output::Uuid> {
    let t = shell.nav(kind).and_then(|n| n.table()).unwrap();
    let mut v: Vec<_> = t
        .nodes
        .iter()
        .filter(|n| n.table_row && n.cells[col] == text)
        .flat_map(|n| n.records.clone())
        .collect();
    v.sort();
    v.dedup();
    v
}

/// The drawn polylines of `members` on the shown page of group 0, in sheet nm.
fn drawn(shell: &ShellModel, members: &[ew_api::output::Uuid]) -> Vec<Vec<(i64, i64)>> {
    let page = shell.canvas().unwrap().page();
    page.tables
        .connections
        .iter()
        .filter(|c| members.contains(&c.id))
        .map(|c| {
            c.polyline
                .iter()
                .map(|p| page.snapper.page_to_sheet(*p))
                .collect()
        })
        .collect()
}

/// NP3 (FR-UI-018), the model half: Ctrl+Shift+H on 24V in the Potentials navigator highlights it
/// in slot 0; on folios 101, 102 and 104 the overlay holds exactly its members' polylines, and the members are the
/// connections of the wire-list rows whose potential is 24V; the describe lines; one `highlight_members` call per
/// highlight and revision; pressing it again removes it; a fifth highlight replaces the first; other rows refuse.
#[test]
fn highlighting_24v_from_the_potentials_navigator() {
    let tmp = Tmp::new("nav2-hl");
    let mut shell = tmp.sample_in(Mode::Headless, true, "102");
    done(&mut shell, "navigator.show", json!({"kind": "connections"}));
    done(&mut shell, "navigator.show", json!({"kind": "potentials"}));
    let key = row_key(&shell, NavKind::Potentials, NavRole::Potential, "24V");
    let calls = shell.session_calls().highlight_members;
    done(
        &mut shell,
        "navigator.highlight",
        json!({"kind": "potentials", "key": key}),
    );
    assert_eq!(shell.session_calls().highlight_members, calls + 1);
    let h = &shell.highlights().items()[0];
    assert_eq!(h.slot, 0);
    assert!(matches!(h.target, HighlightTarget::Potential(_)));
    let members = h.members.as_ref().clone();
    // Column 5 of the wire list is the potential.
    assert_eq!(
        members,
        records_where(&shell, NavKind::Connections, 5, "24V"),
        "the connections of the wire-list rows whose potential is 24V"
    );
    for folio in ["101", "102", "104"] {
        done(&mut shell, "page.goto", json!({"folio": folio}));
        let overlay = shell.highlight_overlay(0);
        assert_eq!(overlay.len(), 1, "{folio}");
        let (OverlayItem::Highlight { polylines, slot }, n) = &overlay[0] else {
            panic!("a highlight item");
        };
        assert_eq!(*slot, 0);
        let want = drawn(&shell, &members);
        assert!(!want.is_empty(), "24V is drawn on {folio}");
        assert_eq!(polylines, &want, "{folio}: exactly the members' polylines");
        assert_eq!(*n, want.len());
        assert_eq!(
            lines_with(&shell, "  highlight "),
            [format!("  highlight slot 0 potential \"24V\" connections {n}")]
        );
    }
    assert_eq!(
        shell.session_calls().highlight_members,
        calls + 1,
        "page switches read no members"
    );
    // The row line ends with its slot.
    let line = nav_rows(&shell, "Potentials")
        .into_iter()
        .find(|l| l.contains("row level 1 potential \"24V\""))
        .unwrap();
    assert!(line.ends_with(" highlight 0"), "{line}");
    let group = nav_rows(&shell, "Connections")
        .into_iter()
        .find(|l| l.contains("row level 1 potential \"24V\""))
        .unwrap();
    assert!(
        !group.contains("highlight"),
        "a group row names no potential: {group}"
    );
    // A new revision reads the members once more; the highlight survives it.
    done(
        &mut shell,
        "pages.reorder",
        json!({"pages": ["104"], "before": "103"}),
    );
    done(&mut shell, "navigator.apply", json!({}));
    assert_eq!(shell.session_calls().highlight_members, calls + 2);
    assert_eq!(shell.highlights().items().len(), 1);
    // The undo is a revision too (and gives the folios back).
    done(&mut shell, "edit.undo", json!({}));
    assert_eq!(shell.session_calls().highlight_members, calls + 3);
    // Pressing it again removes it.
    done(
        &mut shell,
        "navigator.highlight",
        json!({"kind": "potentials", "key": key}),
    );
    assert!(shell.highlights().is_empty());
    assert!(lines_with(&shell, "  highlight ").is_empty());
    // Four slots, then a fifth replaces the oldest.
    for (i, name) in ["24V", "L1", "L2", "L3", "0V"].iter().enumerate() {
        let k = row_key(&shell, NavKind::Potentials, NavRole::Potential, name);
        done(
            &mut shell,
            "navigator.highlight",
            json!({"kind": "potentials", "key": k}),
        );
        let slots: Vec<(u8, &str)> = shell
            .highlights()
            .items()
            .iter()
            .map(|h| (h.slot, h.name.as_str()))
            .collect();
        match i {
            0..=3 => assert_eq!(slots.last(), Some(&(u8::try_from(i).unwrap(), *name))),
            _ => assert_eq!(slots, [(1, "L1"), (2, "L2"), (3, "L3"), (0, "0V")]),
        }
    }
    // `off` only removes.
    let k = row_key(&shell, NavKind::Potentials, NavRole::Potential, "24V");
    done(
        &mut shell,
        "navigator.highlight",
        json!({"kind": "potentials", "key": k, "off": true}),
    );
    assert_eq!(shell.highlights().items().len(), 4);
    // A connection row highlights its net: the row of the 24 V wire to the output card's L+ on 104.
    done(&mut shell, "view.clear_highlights", json!({}));
    assert!(shell.highlights().is_empty());
    assert_eq!(
        shell.dispatch("view.clear_highlights", &json!({})),
        Outcome::refused(key!("reason-no-highlights"))
    );
    done(&mut shell, "page.goto", json!({"folio": "104"}));
    let (w, label) = supply_row(&shell);
    done(
        &mut shell,
        "navigator.highlight",
        json!({"kind": "connections", "key": w}),
    );
    let h = &shell.highlights().items()[0];
    assert!(matches!(h.target, HighlightTarget::Net(_)));
    assert_eq!(h.word(), "connection");
    // Its page-local net is drawn on 104.
    let l = lines_with(&shell, "  highlight ");
    assert_eq!(l.len(), 1);
    assert!(
        l[0].starts_with(&format!("  highlight slot 0 connection \"{label}\" connections ")),
        "{}",
        l[0]
    );
    // Any other row refuses; the bond row too (it names no potential).
    let bond = row_key(
        &shell,
        NavKind::Potentials,
        NavRole::Potential,
        "B1 (0V \u{21C4} PE)",
    );
    let m = failed(
        &mut shell,
        "navigator.highlight",
        json!({"kind": "potentials", "key": bond}),
    );
    assert_eq!(m, "Only potentials and connections can be highlighted.");
    let group = row_key(&shell, NavKind::Connections, NavRole::Potential, "24V");
    let m = failed(
        &mut shell,
        "navigator.highlight",
        json!({"kind": "connections", "key": group}),
    );
    assert_eq!(m, "Only potentials and connections can be highlighted.");
    assert_eq!(SLOT_COLOURS[0], (0x98, 0x78, 0xFC), "violet");
    shell.shutdown();
}

/// With Connections and Potentials open, selecting the 24 V wire to the output card's L+ on folio 104 from the canvas
/// marks its wire row in both (in Potentials under 24V), reveals them and leaves the focus on the canvas. The first
/// click on the wire's route picks the first wire of the pick stack there, and repeated clicks walk to it where other
/// wires share the point (which closes deviation N30-3); every click marks the row of the wire it selects.
#[test]
fn selecting_a_wire_on_the_canvas_marks_its_rows_in_both_navigators() {
    let tmp = Tmp::new("nav2-sync");
    let mut shell = tmp.sample_in(Mode::Headless, false, "104");
    done(&mut shell, "navigator.show", json!({"kind": "connections"}));
    done(&mut shell, "navigator.show", json!({"kind": "potentials"}));
    let (row, _) = supply_row(&shell);
    let wire = supply_wire(&shell);
    // Collapse 24V in Potentials, so that the selection must reveal the row.
    let pot = row_key(&shell, NavKind::Potentials, NavRole::Potential, "24V");
    let under = format!("{pot}/");
    done(
        &mut shell,
        "navigator.toggle",
        json!({"kind": "potentials", "key": pot}),
    );
    done(&mut shell, "ui.focus", json!({"area": "canvas"}));
    let marked = |shell: &ShellModel, kind| {
        shell
            .nav(kind)
            .unwrap()
            .marked()
            .iter()
            .cloned()
            .collect::<BTreeSet<String>>()
    };
    // A pointer click on the middle of the wire's second segment on 104.
    let page = shell.canvas().unwrap().page();
    let line = page
        .tables
        .connections
        .iter()
        .find(|x| x.id == wire)
        .unwrap()
        .polyline
        .clone();
    let p = page
        .snapper
        .page_to_sheet(((line[1].0 + line[2].0) / 2, (line[1].1 + line[2].1) / 2));
    click(&mut shell, p, json!({}));
    let picked = shell.selection().items.clone();
    assert_eq!(picked.len(), 1, "the click selects one wire");
    let k = marked(&shell, NavKind::Connections);
    assert_eq!(k.len(), 1);
    let (_, n) = shell
        .nav(NavKind::Connections)
        .unwrap()
        .node_of(k.iter().next().unwrap())
        .unwrap();
    assert!(n.records.contains(&picked[0].0));
    let in_pots = marked(&shell, NavKind::Potentials);
    assert_eq!(in_pots.len(), 1);
    assert!(in_pots.iter().next().unwrap().contains("/connection:"));
    assert_eq!(state(&shell)["focus"], "canvas");
    // The wire itself: the same click repeated walks the pick stack to it.
    let stack = {
        let c = shell.canvas().unwrap();
        let page = c.page();
        ew_viewmodel::tools::pick_stack(
            page,
            &page.snapper,
            p,
            ew_viewmodel::pointer::HOVER_SLOP_PT / c.points_per_nm(),
        )
    };
    assert_eq!(
        picked[0], stack[0],
        "the first click picks the first of the stack"
    );
    let at_w29 = stack
        .iter()
        .position(|e| e.0 == wire)
        .expect("the wire is in the pick stack at its route");
    for (k, next) in stack.iter().enumerate().take(at_w29 + 1).skip(1) {
        click(&mut shell, p, json!({}));
        assert_eq!(shell.selection().items, vec![*next], "click {}", k + 1);
    }
    assert_eq!(shell.selection().items[0].0, wire);
    assert_eq!(
        marked(&shell, NavKind::Connections),
        BTreeSet::from([row.clone()])
    );
    let in_pots = marked(&shell, NavKind::Potentials);
    assert_eq!(in_pots.len(), 1);
    let k = in_pots.into_iter().next().unwrap();
    assert!(k.starts_with(&under), "{k} under 24V");

    let segment = &row[row.rfind('/').unwrap()..];
    assert!(k.ends_with(segment), "{k}: the same wire row");
    assert!(
        shell.shown_rows(NavKind::Potentials).iter().any(|r| r.key == k),
        "the collapsed potential was expanded"
    );
    assert_eq!(shell.nav_cursor(NavKind::Potentials).as_deref(), Some(k.as_str()));
    assert_eq!(state(&shell)["focus"], "canvas", "the focus stays on the canvas");
    shell.shutdown();
}

/// Structure ▸ New node with +CAB marked and kind `location` opens with the
/// parent filled in; with kind `function` it is left empty.
#[test]
fn new_structure_node_prefills_the_marked_parent() {
    let tmp = Tmp::new("nav2-struct");
    let mut shell = tmp.sample_in(Mode::Gui, true, "102");
    done(&mut shell, "navigator.show", json!({"kind": "structure"}));
    let k = row_key(&shell, NavKind::Structure, NavRole::StructureNode, "+CAB");
    done(
        &mut shell,
        "navigator.select",
        json!({"kind": "structure", "keys": [k]}),
    );
    assert_eq!(shell.new_structure_parent("location"), "+CAB");
    assert_eq!(shell.new_structure_parent("function"), "");
    shell.dispatch("structure.new", &json!({"kind": "location"}));
    let Some(Dialog::Form(f)) = shell.dialog() else {
        panic!("the New structure node dialog");
    };
    let field = |name: &str| f.fields.iter().find(|x| x.name == name).unwrap().value.clone();
    assert_eq!(field("kind"), "location");
    assert_eq!(field("parent"), "+CAB");
    shell.shutdown();
}

/// R30 F9: opening a paged report-block row goes to its first folio's page and selects the block; an embedded block
/// (no generated pages) has no open target and leaves the page unchanged.
#[test]
fn opening_a_paged_report_block_goes_to_its_first_folio() {
    let tmp = Tmp::new("nav2-blocks-open");
    // An embedded block: a legend box beside a layout.
    let (mut shell, _) = common::legend_box(&tmp);
    done(&mut shell, "page.goto", json!({"folio": "102"}));
    done(&mut shell, "navigator.show", json!({"kind": "blocks"}));
    let t = shell.nav(NavKind::Blocks).and_then(|n| n.table()).unwrap();
    let wire = t
        .nodes
        .iter()
        .find(|n| n.role == NavRole::ReportBlock && n.cells[2] == "907")
        .cloned()
        .expect("a paged block at folio 907");
    let embedded = t
        .nodes
        .iter()
        .find(|n| n.role == NavRole::ReportBlock && n.cells[4] == "0")
        .cloned()
        .expect("an embedded block");
    done(
        &mut shell,
        "navigator.open",
        json!({"kind": "blocks", "key": wire.key}),
    );
    assert_eq!(shell.current_folio(), Some("907"));
    let selected: Vec<_> = shell.selection().items.iter().map(|e| e.0).collect();
    assert_eq!(selected, wire.records, "the block is selected");
    assert!(embedded.open.is_none(), "an embedded block has no open target");
    let _ = shell.dispatch("navigator.open", &json!({"kind": "blocks", "key": embedded.key}));
    assert_eq!(shell.current_folio(), Some("907"), "the page is unchanged");
    shell.shutdown();
}

#[test]
fn structure_unified_attach_merge_delete_and_page_form() {
    let tmp = Tmp::new("nav2-struct-unified");
    let mut shell = tmp.sample_in(Mode::Gui, true, "101");

    // 1. structure.show opens Structure pane; structure.more_aspects toggles secondary aspects.
    done(&mut shell, "structure.show", json!({}));
    assert!(!shell.structure_show_all_aspects());
    done(&mut shell, "structure.more_aspects", json!({ "on": true }));
    assert!(shell.structure_show_all_aspects());
    let labels_all: Vec<_> = shell
        .shown_rows(NavKind::Structure)
        .into_iter()
        .map(|r| r.label)
        .collect();
    assert!(
        labels_all.iter().any(|l| l.contains("Functional assignment")),
        "{labels_all:?}"
    );
    done(&mut shell, "structure.more_aspects", json!({ "on": false }));

    // 2. Create two locations and attach a new section to +PANEL1; verify page.new shows section inheritance.
    done(
        &mut shell,
        "structure.new",
        json!({ "kind": "location", "designation": "+PANEL1", "description": "Control panel 1" }),
    );
    done(
        &mut shell,
        "structure.new",
        json!({ "kind": "location", "designation": "+PANEL2" }),
    );
    done(
        &mut shell,
        "section.new",
        json!({
            "number": 4,
            "title": "Controls",
            "first": 400,
            "last": 499,
            "location": "+PANEL1",
        }),
    );

    // Open page.new for section 4 and verify live location options reflect inheritance from +PANEL1.
    done(&mut shell, "page.new", json!({ "section": "4" }));
    let loc_options = match shell.dialog() {
        Some(Dialog::Form(f)) if f.action == "page.new" => f
            .fields
            .iter()
            .find(|x| x.name == "location")
            .expect("location field on page.new")
            .options
            .clone(),
        other => panic!("expected page.new dialog, got {other:?}"),
    };
    assert!(
        loc_options
            .iter()
            .any(|(v, l)| v.is_empty() && l.contains("+PANEL1")),
        "expected inherit option naming +PANEL1: {loc_options:?}"
    );
    assert!(
        loc_options.iter().any(|(v, _)| v == "__none__"),
        "expected explicit none option to override section: {loc_options:?}"
    );
    done(&mut shell, "ui.dismiss", json!({}));

    // Create page 401 inheriting section 4's +PANEL1, then check Structure navigator shows inherited badge.
    done(
        &mut shell,
        "page.new",
        json!({ "folio": "401", "type": "multi_line", "title": "Loop 1", "section": "4" }),
    );
    let rows = shell.shown_rows(NavKind::Structure);
    assert!(
        rows.iter()
            .any(|r| r.label.starts_with("401") && r.badges.iter().any(|b| b == "inherited")),
        "page 401 should appear with inherited badge: {rows:?}"
    );

    // 3. structure.merge opens GUI target picker when `into` is omitted, and merges +PANEL2 into +PANEL1 on its card's
    // Apply.
    done(&mut shell, "structure.merge", json!({ "from": "+PANEL2" }));
    assert!(
        matches!(shell.dialog(), Some(Dialog::Form(f)) if f.action == "structure.merge"),
        "expected merge dialog"
    );
    done(
        &mut shell,
        "structure.merge",
        json!({ "from": "+PANEL2", "into": "+PANEL1" }),
    );
    done(&mut shell, "preview.apply", json!({}));
    done(&mut shell, "file.save", json!({}));
    {
        let (session, _) = ew_api::Session::open_read_only(&tmp.sample_copy(), "test").expect("saved copy");
        let q = session.query();
        let nodes = q.structure_nodes();
        assert!(
            !nodes.iter().any(|(_, n)| n.code.as_str() == "PANEL2"),
            "merged node PANEL2 should be deleted"
        );
        let panel1 = nodes
            .iter()
            .find(|(_, n)| n.code.as_str() == "PANEL1")
            .map(|(_, n)| n)
            .expect("PANEL1 remains");
        assert!(
            panel1.aliases.iter().any(|a| a.as_str() == "PANEL2"),
            "PANEL1 keeps PANEL2 as alias: {:?}",
            panel1.aliases
        );
    }

    // 4. Delete in the tree on used +PANEL1 (the key and the search's `navigator.delete`) asks what becomes of what
    // uses it, as Delete in its menu does; then the node is deleted and that is reassigned to +CAB.
    let used = (shell.shown_rows(NavKind::Structure).into_iter())
        .find(|r| r.role == "structure_node" && r.label.starts_with("+PANEL1"))
        .expect("the row of +PANEL1")
        .key;
    done(
        &mut shell,
        "navigator.row",
        json!({ "kind": "structure", "key": used }),
    );
    done(&mut shell, "navigator.delete", json!({ "kind": "structure" }));
    let Some(Dialog::Form(form)) = shell.dialog() else {
        panic!("expected delete dialog");
    };
    assert_eq!(form.action, "structure.delete");
    assert!(
        form.fields[0].options[0].1.contains("1 reference,"),
        "{:?}",
        form.fields[0].options
    );
    done(
        &mut shell,
        "structure.delete",
        json!({ "node": "+PANEL1", "resolution": "reassign_to", "target": "+CAB" }),
    );
    done(&mut shell, "file.save", json!({}));
    {
        let (session, _) = ew_api::Session::open_read_only(&tmp.sample_copy(), "test").expect("saved copy");
        let q = session.query();
        assert!(
            !q.structure_nodes()
                .iter()
                .any(|(_, n)| n.code.as_str() == "PANEL1"),
            "deleted node PANEL1 should be gone"
        );
        let cab_id = q
            .structure_nodes()
            .iter()
            .find(|(_, n)| n.code.as_str() == "CAB")
            .map(|(id, _)| id)
            .expect("+CAB node");
        let sec4 = q
            .sections()
            .iter()
            .find(|(_, s)| s.number == 4)
            .map(|(_, s)| s)
            .expect("section 4");
        assert_eq!(
            serde_json::to_value(&sec4.structure).unwrap()["location"],
            cab_id.as_uuid().to_string(),
            "section 4 location reassigned to +CAB"
        );
    }
    let rows_after = shell.shown_rows(NavKind::Structure);
    assert!(
        rows_after
            .iter()
            .any(|r| r.label.starts_with("401") && r.key.starts_with("aspect:location/")),
        "page 401 remains visible under Locations after reassigning to +CAB: {rows_after:?}"
    );
    shell.shutdown();
}

/// The action ids and parameters of the context menu of the first Structure row `pick` accepts.
fn structure_menu(
    shell: &ShellModel,
    pick: impl Fn(&ew_viewmodel::navigators::NavNode) -> bool,
) -> Vec<(String, serde_json::Value)> {
    let t = shell.nav(NavKind::Structure).and_then(|n| n.table()).unwrap();
    let node = t.nodes.iter().find(|n| pick(n)).cloned().unwrap_or_else(|| {
        panic!(
            "the row in {:?}",
            t.nodes.iter().map(|n| &n.key).collect::<Vec<_>>()
        )
    });
    ew_viewmodel::command_bar::navigator_row_menu(shell, NavKind::Structure, &node)
        .into_iter()
        .map(|i| (i.id.to_owned(), i.params))
        .collect()
}

fn ids(menu: &[(String, serde_json::Value)]) -> Vec<&str> {
    menu.iter().map(|(id, _)| id.as_str()).collect()
}

/// Every row of the Project structure navigator (hierarchical keys `aspect:<w>/structure_node:<id>/...`) offers
/// its own context menu: an aspect root New node, a node New child / Rename / Merge / Delete, a section Edit section and
/// Remove, an inherited page Open in new tab and Block inheritance, a layout Move layout, and an `Unassigned` child
/// its entries without Remove; the `Unassigned` bucket itself offers nothing.
#[test]
fn every_structure_row_offers_its_own_context_menu() {
    let tmp = Tmp::new("nav2-struct-menus");
    let mut shell = tmp.sample_in(Mode::Gui, true, "101");
    done(&mut shell, "structure.show", json!({}));
    done(
        &mut shell,
        "structure.new",
        json!({ "kind": "location", "designation": "+PANEL1" }),
    );
    done(
        &mut shell,
        "section.new",
        json!({ "number": 4, "title": "Controls", "first": 400, "last": 499, "location": "+PANEL1" }),
    );
    done(
        &mut shell,
        "page.new",
        json!({ "folio": "401", "type": "multi_line", "title": "Loop 1", "section": "4" }),
    );
    let _ = shell.shown_rows(NavKind::Structure);
    let has = |n: &ew_viewmodel::navigators::NavNode, role: NavRole, root: &str| {
        n.role == role && n.key.starts_with(root)
    };

    // The aspect root.
    let root = structure_menu(&shell, |n| n.key == "aspect:function");
    assert_eq!(ids(&root), ["structure.new"], "{root:?}");
    assert_eq!(root[0].1["kind"], "function");

    // A node: New child node, Rename, Merge, Delete, Properties (+PANEL1 is top level: no Move to top level).
    let node = structure_menu(&shell, |n| {
        has(n, NavRole::StructureNode, "aspect:location/") && n.label.starts_with("+PANEL1")
    });
    let node_ids = ids(&node);
    for id in [
        "structure.new",
        "navigator.rename",
        "structure.merge",
        "structure.delete",
    ] {
        assert!(node_ids.contains(&id), "{id} in {node_ids:?}");
    }
    assert_eq!(node[0].1["kind"], "location", "{node:?}");
    assert!(node[0].1["parent"].is_string(), "{node:?}");
    // Rename opens the row it is chosen on, not the cursor's row.
    let table = shell.nav(NavKind::Structure).and_then(|n| n.table()).unwrap();
    let chosen = (table.nodes.iter())
        .find(|n| has(n, NavRole::StructureNode, "aspect:location/") && n.label.starts_with("+PANEL1"))
        .map(|n| n.key.clone());
    let rename = node
        .iter()
        .find(|(id, _)| id == "navigator.rename")
        .expect("Rename");
    done(&mut shell, "navigator.rename", rename.1.clone());
    assert_eq!(shell.nav_rename().map(|r| r.key.clone()), chosen);

    // A section attached to +PANEL1: Edit section and Remove from the node.
    let section = structure_menu(&shell, |n| {
        has(n, NavRole::Section, "aspect:location/structure_node:") && n.records.len() == 1
    });
    let section_ids = ids(&section);
    assert!(section_ids.contains(&"section.edit"), "{section_ids:?}");
    let unassign = section
        .iter()
        .find(|(id, _)| id == "structure.assign")
        .expect("Remove from node");
    assert_eq!(unassign.1["aspect"], "location");
    assert_eq!(unassign.1["node"], "");

    // Its inheriting page: Open in new tab and Block inheritance.
    let page = structure_menu(&shell, |n| {
        has(n, NavRole::Page, "aspect:location/structure_node:") && n.badges.iter().any(|b| b == "inherited")
    });
    let page_ids = ids(&page);
    assert!(page_ids.contains(&"navigator.open"), "{page_ids:?}");
    let block = page
        .iter()
        .find(|(id, _)| id == "structure.assign")
        .expect("Block inheritance");
    assert_eq!(block.1["node"], "__none__");
    assert_eq!(block.1["aspect"], "location");

    // A section and a page in Functions ▸ Unassigned: their entries, without Remove.
    let un_section = structure_menu(&shell, |n| {
        has(n, NavRole::Section, "aspect:function/unassigned:function/") && n.records.len() == 1
    });
    assert!(ids(&un_section).contains(&"section.edit"), "{un_section:?}");
    assert!(!ids(&un_section).contains(&"structure.assign"), "{un_section:?}");
    let un_page = structure_menu(&shell, |n| {
        has(n, NavRole::Page, "aspect:function/unassigned:function/")
    });
    assert!(ids(&un_page).contains(&"navigator.open"), "{un_page:?}");
    assert!(!ids(&un_page).contains(&"structure.assign"), "{un_page:?}");

    // The bucket itself offers nothing.
    let bucket = structure_menu(&shell, |n| n.key == "aspect:function/unassigned:function");
    assert!(bucket.is_empty(), "{bucket:?}");

    // A panel layout space under its Location node: Move layout (create one on +PANEL2 so coverage always runs).
    done(
        &mut shell,
        "structure.new",
        json!({ "kind": "location", "designation": "+PANEL2" }),
    );
    let panel2_id = shell
        .nav(NavKind::Structure)
        .and_then(|n| n.table())
        .and_then(|t| {
            t.nodes
                .iter()
                .find(|n| n.role == NavRole::StructureNode && n.label.starts_with("+PANEL2"))
                .and_then(|n| n.records.first().copied())
        })
        .expect("+PANEL2 node")
        .to_string();
    done(
        &mut shell,
        "command.run",
        json!({ "cmd": "layout.space.create", "params": { "location": panel2_id } }),
    );
    let _ = shell.shown_rows(NavKind::Structure);
    let layout = structure_menu(&shell, |n| n.role == NavRole::LayoutSpace);
    assert!(ids(&layout).contains(&"structure.move_layout"), "{layout:?}");
    shell.shutdown();
}

/// Double-clicking or opening a leaf node, a section without inheriting pages, or `Unassigned` in Project structure
/// toggles expandable rows and otherwise does nothing (never "It is not drawn on a page yet").
#[test]
fn opening_structure_rows_without_page_toggles_or_is_noop() {
    let tmp = Tmp::new("nav2-struct-open");
    let mut shell = tmp.sample_in(Mode::Gui, true, "101");
    done(&mut shell, "structure.show", json!({}));
    done(
        &mut shell,
        "structure.new",
        json!({ "kind": "location", "designation": "+LEAF" }),
    );
    done(
        &mut shell,
        "structure.new",
        json!({ "kind": "location", "designation": "+EMPTYSEC" }),
    );
    done(
        &mut shell,
        "section.new",
        json!({ "number": 4, "title": "Empty section", "first": 400, "last": 499, "location": "+EMPTYSEC" }),
    );
    let rows = shell.shown_rows(NavKind::Structure);
    let leaf_key = rows
        .iter()
        .find(|r| r.role == "structure_node" && r.label.starts_with("+LEAF"))
        .map(|r| r.key.clone())
        .expect("leaf node row");
    done(
        &mut shell,
        "navigator.open",
        json!({ "kind": "structure", "key": leaf_key }),
    );

    let empty_sec_row = rows
        .iter()
        .find(|r| r.role == "structure_node" && r.label.starts_with("+EMPTYSEC"))
        .expect("emptysec node");
    let empty_sec_parent = empty_sec_row.key.clone();
    if empty_sec_row.expanded == Some(false) {
        done(
            &mut shell,
            "navigator.toggle",
            json!({ "kind": "structure", "key": empty_sec_parent }),
        );
    }
    let rows = shell.shown_rows(NavKind::Structure);
    let sec_key = rows
        .iter()
        .find(|r| r.role == "section" && r.parent.as_deref() == Some(empty_sec_parent.as_str()))
        .map(|r| r.key.clone())
        .unwrap_or_else(|| {
            let summary: Vec<_> = rows
                .iter()
                .map(|r| (&r.role, &r.key, &r.parent, &r.label))
                .collect();
            panic!("section row without inheriting pages; rows={summary:?}");
        });
    done(
        &mut shell,
        "navigator.open",
        json!({ "kind": "structure", "key": sec_key }),
    );

    // Expanding/collapsing an expandable bucket via navigator.open toggles its expansion state.
    let unassigned_key = "aspect:location/unassigned:location";
    let was_expanded = shell
        .shown_rows(NavKind::Structure)
        .iter()
        .find(|r| r.key == unassigned_key)
        .and_then(|r| r.expanded)
        .expect("unassigned bucket row");
    done(
        &mut shell,
        "navigator.open",
        json!({ "kind": "structure", "key": unassigned_key }),
    );
    let now_expanded = shell
        .shown_rows(NavKind::Structure)
        .iter()
        .find(|r| r.key == unassigned_key)
        .and_then(|r| r.expanded)
        .expect("unassigned bucket row after toggle");
    assert_ne!(was_expanded, now_expanded);
    shell.shutdown();
}

/// `structure.assign` on a page: given the node its section already gives, it goes back to inheriting it; put in
/// `Unassigned` where its section gives no node, it stores nothing (no explicit none); a nested node named by its full
/// path (`=P77.S9`) is found.
#[test]
fn structure_assign_keeps_inheritance_clean_and_finds_nested_groups() {
    let tmp = Tmp::new("nav2-struct-assign");
    let mut shell = tmp.sample_in(Mode::Gui, true, "101");
    done(
        &mut shell,
        "structure.new",
        json!({ "kind": "location", "designation": "+PANEL1" }),
    );
    done(
        &mut shell,
        "section.new",
        json!({ "number": 4, "title": "Controls", "first": 400, "last": 499, "location": "+PANEL1" }),
    );
    done(
        &mut shell,
        "page.new",
        json!({ "folio": "401", "type": "multi_line", "title": "Loop 1", "section": "4" }),
    );
    // Page 401's stored slot of `aspect`, read back from the saved project.
    let slot = |shell: &mut ShellModel, aspect: &str| -> serde_json::Value {
        done(shell, "file.save", json!({}));
        let id = shell
            .page_rows()
            .iter()
            .find(|r| r.folio == "401")
            .map(|r| r.id.to_string())
            .expect("page 401");
        let (session, _) = ew_api::Session::open_read_only(&tmp.sample_copy(), "test").expect("the copy");
        let q = session.query();
        let page = q.pages().get(id.parse().unwrap()).cloned().expect("page 401");
        serde_json::to_value(&page.structure).unwrap()[aspect].clone()
    };
    // The section's own node: the page keeps inheriting (no override stored).
    done(
        &mut shell,
        "structure.assign",
        json!({ "target_kind": "page", "target_id": "401", "aspect": "location", "node": "+PANEL1" }),
    );
    let s = slot(&mut shell, "location");
    assert!(s.is_null(), "{s:?}");
    // Unassigned where the section gives no function: nothing stored.
    done(
        &mut shell,
        "structure.assign",
        json!({ "target_kind": "page", "target_id": "401", "aspect": "function", "node": "__none__" }),
    );
    let s = slot(&mut shell, "function");
    assert!(s.is_null(), "{s:?}");
    // Unassigned where the section gives +PANEL1: an explicit none blocks the inheritance.
    done(
        &mut shell,
        "structure.assign",
        json!({ "target_kind": "page", "target_id": "401", "aspect": "location", "node": "__none__" }),
    );
    assert_eq!(slot(&mut shell, "location"), "none");

    // A nested node found by its full path.
    done(
        &mut shell,
        "structure.new",
        json!({ "kind": "function", "designation": "=P77" }),
    );
    done(
        &mut shell,
        "structure.new",
        json!({ "kind": "function", "designation": "S9", "parent": "=P77" }),
    );
    done(
        &mut shell,
        "structure.assign",
        json!({ "target_kind": "page", "target_id": "401", "aspect": "function", "node": "=P77.S9" }),
    );
    let s = slot(&mut shell, "function");
    assert!(s.is_string(), "{s:?}");
    shell.shutdown();
}

/// While a station's rack is on show the page list marks no page as the one on show: it said 104, where the rack was
/// opened from. Back on the page its row is marked again.
#[test]
fn a_rack_on_show_marks_no_page_in_the_list() {
    let tmp = Tmp::new("rack-no-page-marked");
    let mut s = tmp.sample_in(Mode::Gui, true, "104");
    let marked = |s: &ShellModel| -> Vec<String> {
        (s.shown_rows(NavKind::Pages).into_iter())
            .filter(|r| r.current)
            .map(|r| r.label)
            .collect()
    };
    assert_eq!(marked(&s), ["104 PLC"]);
    done(&mut s, "plc.rack_editor", json!({"station": "tag:-104A1"}));
    assert_eq!(marked(&s), Vec::<String>::new());
    done(&mut s, "page.goto", json!({"folio": "104"}));
    assert_eq!(marked(&s), ["104 PLC"]);
    s.shutdown();
}
