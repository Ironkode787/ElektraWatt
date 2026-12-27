// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Draw ▸ Bond (`bond.draw`, G-PP triage row 7) on copies of the sample with its one bond removed: drawn again on the
//! 0 V–PE wire of folio 102 it is previewed on a card, Apply commits one `bond.create` (one undo step), 0 V keeps its
//! colour and PE stays PE, and EW-POT-001 and EW-POT-002 no longer report; the CP form `a`/`b`, the kinds, the
//! refusals and the Bond submenu. On the sample as it is: the bond goes with its wire, however a person takes, cuts or
//! moves it (doc 08 §3.7).

use crate::common;
use ew_viewmodel::key;

use common::{Tmp, done, refused};
use ew_api::output::{TableConnection, TableEnd};
use ew_viewmodel::actions::{Menu, Submenu, menu_model};
use ew_viewmodel::navigators::{NavKind, NavRole};
use ew_viewmodel::shell::{Mode, Outcome, ShellModel};
use serde_json::{Value, json};

/// The 0 V–PE wire on folio 102 (from the strip -X1021 to the PE mark), as the page text names it.
const PELV_WIRE: &str = "wire:-X1021:8/b -> PE";

fn failed(shell: &mut ShellModel, action: &str, params: Value) -> String {
    match shell.dispatch(action, &params) {
        Outcome::Failed { message } => message,
        other => panic!("{action} {params}: {other:?}"),
    }
}

/// The open findings of rule `rule` after Run checks.
fn findings(shell: &mut ShellModel, rule: &str) -> usize {
    done(shell, "messages.show", json!({"on": true}));
    done(shell, "messages.check", json!({}));
    let t = shell
        .nav(NavKind::Messages)
        .and_then(|n| n.table())
        .cloned()
        .expect("the Messages table");
    t.nodes
        .iter()
        .filter(|n| n.role == NavRole::Finding && n.cells[1] == rule)
        .count()
}

/// The Potentials rows: (label, kind, colour cell).
fn potentials(shell: &mut ShellModel) -> Vec<(String, String, String)> {
    done(shell, "navigator.show", json!({"kind": "potentials"}));
    let n = shell.nav(NavKind::Potentials).expect("the Potentials navigator");
    let t = n.table().expect("its table");
    let colour = t.columns.iter().position(|c| c.key == "colour").unwrap();
    t.nodes
        .iter()
        .filter(|n| n.role == NavRole::Potential)
        .map(|n| {
            (
                n.label.clone(),
                n.kinds.first().cloned().unwrap_or_default(),
                n.cells[colour].clone(),
            )
        })
        .collect()
}

/// A writable copy of the sample on folio 102 with its one bond, the 0 V–PE bond of -X1021, deleted (one committed
/// step).
fn without_the_bond(tmp: &Tmp) -> ShellModel {
    let mut shell = tmp.sample_in(Mode::Headless, true, "102");
    done(&mut shell, "navigator.show", json!({"kind": "potentials"}));
    let bond = {
        let t = shell.nav(NavKind::Potentials).and_then(|n| n.table()).unwrap();
        let rows: Vec<_> = t.nodes.iter().filter(|n| n.kinds == ["bond"]).collect();
        assert_eq!(rows.len(), 1, "the sample has one bond");
        rows[0].records[0]
    };
    done(
        &mut shell,
        "command.run",
        json!({"cmd": "edit.delete", "params": {"targets": [{"kind": "bond", "id": bond.to_string()}]}}),
    );
    shell
}

/// D-22's situation: without the bond the 0 V–PE wire joins 0 V and PE into one potential, EW-POT-001 reports, and
/// the merged potential takes the first of its two definitions in natural order of name, 0V; Draw ▸ Bond on that
/// wire previews `bond.create` (pelv_0v_pe, via the wire), Apply commits it in one step, EW-POT-001 and EW-POT-002
/// are gone, 0 V keeps its own colour and PE stays PE; Undo brings the merge back.
#[test]
fn a_bond_drawn_on_pelv_wire_keeps_0v_and_pe_apart() {
    let tmp = Tmp::new("bond-pelv-wire");
    let mut shell = without_the_bond(&tmp);
    assert!(findings(&mut shell, "EW-POT-001") >= 1, "the merge reports");
    let merged = potentials(&mut shell);
    assert!(
        merged.iter().any(|(l, _, _)| l == "0V") && !merged.iter().any(|(l, _, _)| l == "PE"),
        "0 V and PE are one potential, named 0V (D9): {merged:?}"
    );

    done(&mut shell, "select.set", json!({"refs": [PELV_WIRE]}));
    let rev = shell.revision();
    let steps = shell.recorded_commands().len();
    done(&mut shell, "bond.draw", json!({}));
    assert_eq!(shell.revision(), rev, "the bond is previewed, not committed");
    let card = shell.property_grid().card().expect("the bond's card");
    assert_eq!(card.preview.name, "bond.create");
    assert_eq!(card.reason, key!("reason-bond"));
    assert!(card.preview.result.is_ok(), "{:?}", card.preview.result);
    assert!(
        shell
            .describe()
            .lines()
            .any(|l| l.starts_with("card ready \"bond.create\"")),
        "{}",
        shell.describe()
    );

    done(&mut shell, "preview.apply", json!({}));
    assert_eq!(shell.revision(), rev.map(|r| r + 1), "one undo step");
    assert_eq!(shell.recorded_commands().len(), steps + 1);
    let last = shell.recorded_commands().last().unwrap();
    assert_eq!(last.cmd, "bond.create");
    assert_eq!(last.params["kind"], "pelv_0v_pe");
    assert!(
        last.params["via"].is_string(),
        "the wire is the bond's via: {}",
        last.params
    );

    assert_eq!(findings(&mut shell, "EW-POT-001"), 0, "no merge of 0 V into PE");
    assert_eq!(
        findings(&mut shell, "EW-POT-002"),
        0,
        "0 V has its one 0 V–PE bond"
    );
    let rows = potentials(&mut shell);
    let row = |name: &str| {
        rows.iter()
            .find(|(l, _, _)| l == name)
            .unwrap_or_else(|| panic!("no potential {name}: {rows:?}"))
            .clone()
    };
    assert!(
        !row("0V").2.contains("GN"),
        "0 V keeps its own colour: {:?}",
        row("0V")
    );
    assert_eq!(row("0V").1, "potential_def");
    assert!(row("PE").2.contains("GN"), "PE stays PE: {:?}", row("PE"));
    assert!(
        rows.iter()
            .any(|(l, k, _)| k == "bond" && l.contains("0V") && l.contains("PE")),
        "the bond row names 0V and PE: {rows:?}"
    );

    done(&mut shell, "edit.undo", json!({}));
    assert!(
        !potentials(&mut shell).iter().any(|(_, k, _)| k == "bond"),
        "Undo takes the bond back in one step"
    );
    assert!(findings(&mut shell, "EW-POT-001") >= 1);
    shell.shutdown();
}

/// The CP form: `a` and `b` name two CPs as the page text prints them; the wire between them is the `via`. A kind
/// other than the default is taken; a CP that the page does not print, two equal ends, a missing end and an unknown
/// kind fail; without a selection and without CPs the action refuses.
#[test]
fn the_cp_form_the_kinds_and_the_refusals() {
    let tmp = Tmp::new("bond-cps");
    let mut shell = without_the_bond(&tmp);
    assert_eq!(
        refused(&mut shell, "bond.draw", json!({})),
        "reason-bond-selection"
    );
    let m = failed(&mut shell, "bond.draw", json!({"a": "-X1021:8/b", "b": "-X9:9"}));
    assert!(m.contains("-X9:9"), "{m}");
    let m = failed(
        &mut shell,
        "bond.draw",
        json!({"a": "-X1021:8/b", "b": "-X1021:8/b"}),
    );
    assert!(m.contains("two different"), "{m}");
    failed(&mut shell, "bond.draw", json!({"a": "-X1021:8/b"}));
    // Without a selection and without ends the action is disabled before its parameters are read.
    assert_eq!(
        refused(&mut shell, "bond.draw", json!({"kind": "copper"})),
        "reason-bond-selection"
    );
    done(&mut shell, "select.set", json!({"refs": [PELV_WIRE]}));
    failed(&mut shell, "bond.draw", json!({"kind": "copper"}));
    done(&mut shell, "ui.dismiss", json!({}));
    assert!(shell.property_grid().card().is_none());

    done(
        &mut shell,
        "bond.draw",
        json!({"a": "-X1021:8/b", "b": "PE", "kind": "equipotential"}),
    );
    let card = shell.property_grid().card().expect("the card");
    assert_eq!(card.preview.command["kind"], "equipotential");
    assert!(
        card.preview.command["via"].is_string(),
        "{}",
        card.preview.command
    );
    assert!(card.preview.command["a"]["cp"].is_object());
    done(&mut shell, "preview.cancel", json!({}));
    shell.shutdown();
}

/// Draw ▸ Connect ▸ Bond lists the four kinds of `bond.create`, the default first, each dispatching `bond.draw` with
/// its kind; they are disabled with their reason until the selection gives the bond two ends.
#[test]
fn the_bond_submenu_lists_the_four_kinds() {
    let tmp = Tmp::new("bond-menu");
    let mut shell = tmp.sample_in(Mode::Headless, true, "102");
    let bond_items = |shell: &ShellModel| {
        let draw = menu_model(shell)
            .into_iter()
            .find(|m| m.menu == Menu::Draw)
            .expect("the Draw menu");
        draw.submenu(Submenu::Bond).expect("the Bond submenu").to_vec()
    };
    let items = bond_items(&shell);
    let reason = ew_viewmodel::strings::text(key!("reason-bond-selection"));
    assert!(
        items
            .iter()
            .all(|i| i.id == "bond.draw" && !i.enabled && i.reason.as_deref() == Some(reason)),
        "{items:?}"
    );
    done(&mut shell, "select.set", json!({"refs": [PELV_WIRE]}));
    let items = bond_items(&shell);
    assert!(items.iter().all(|i| i.id == "bond.draw" && i.enabled));
    let kinds: Vec<&str> = items.iter().map(|i| i.params["kind"].as_str().unwrap()).collect();
    assert_eq!(kinds, ["pelv_0v_pe", "fe_pe", "equipotential", "shield"]);
    assert_eq!(items[0].label, "0 V–PE bond (PELV)");
}

/// EW-POT-001's sentence on a 0 V joined to earth without a bond names the menu path in the registry's words,
/// Draw ▸ Connect ▸ Bond, in both languages.
#[test]
fn the_bond_hint_names_the_menu_path_in_the_registrys_words() {
    let path = || {
        [key!("menu-draw"), key!("group-connect"), key!("submenu-bond")]
            .map(ew_viewmodel::strings::text)
            .join(" \u{25b8} ")
    };
    let en = include_str!("../../../ew-checks/texts/en-GB/rules.ftl");
    assert!(en.contains(&format!(" and choose {}, or remove that wire.\n", path())));
    assert!(ew_viewmodel::strings::set_locale("nl"));
    let nl = include_str!("../../../ew-checks/texts/nl-NL/rules.ftl");
    assert!(nl.contains(&format!(" en kies {}, of verwijder die draad.\n", path())));
    assert!(ew_viewmodel::strings::set_locale("en"));
}

/// The bond rows of the Potentials navigator, which are the Potential Overview's: each its label and its record.
fn bonds(shell: &mut ShellModel) -> Vec<(String, ew_api::output::Uuid)> {
    done(shell, "navigator.show", json!({"kind": "potentials"}));
    let t = shell.nav(NavKind::Potentials).and_then(|n| n.table()).unwrap();
    t.nodes
        .iter()
        .filter(|n| n.kinds == ["bond"])
        .map(|n| (n.label.clone(), n.records[0]))
        .collect()
}

/// The sample on folio 102 with its bond, and the bond's record.
fn with_the_bond(tmp: &Tmp) -> (ShellModel, ew_api::output::Uuid) {
    let mut shell = tmp.sample_in(Mode::Headless, true, "102");
    let rows = bonds(&mut shell);
    assert_eq!(rows.len(), 1, "the sample has one bond: {rows:?}");
    (shell, rows[0].1)
}

/// The bond's wire with its two ends.
fn pelv_wire(shell: &mut ShellModel) -> TableConnection {
    done(shell, "select.set", json!({"refs": [PELV_WIRE]}));
    let id = shell.selection().items[0].0;
    let t = common::tables(shell);
    t.connections
        .iter()
        .find(|c| c.id == id)
        .expect("the wire")
        .clone()
}

/// The parameter of an endpoint of the page tables.
fn end(e: TableEnd) -> Value {
    match e {
        TableEnd::Cp { function, idx } => json!({"cp": {"function": function.to_string(), "idx": idx}}),
        TableEnd::Junction { id } => json!({"junction": {"junction": id.to_string()}}),
    }
}

/// The bond of `kind` chosen on the selected wire and applied.
fn choose_bond(shell: &mut ShellModel, kind: &str) {
    done(shell, "bond.draw", json!({ "kind": kind }));
    done(shell, "preview.apply", json!({}));
}

/// Every sentence the window said: the notifications list's.
fn said(shell: &ShellModel) -> String {
    let texts: Vec<_> = (shell.notifications().entries())
        .map(|n| n.text.clone())
        .collect();
    texts.join("\n")
}

/// What the program says of a bond whose wire no longer joins its two ends.
const GONE: &str = "no longer connects them, so the bond is removed, and if the check reports a missing bond you can choose \
                    Bond on the wire that now connects the two potentials";

/// Delete on the bond's wire takes the bond with it, one Undo brings the same bond back, and the wire drawn again and
/// declared is the one bond (the Potential Overview printed the first beside it, and EW-POT-002 counted two).
#[test]
fn a_bond_goes_with_its_deleted_wire_and_comes_back_with_it() {
    let tmp = Tmp::new("bond-wire-deleted");
    let (mut shell, bond) = with_the_bond(&tmp);
    let target = json!({"kind": "bond", "id": bond.to_string()});
    done(
        &mut shell,
        "command.run",
        json!({"cmd": "edit.delete", "params": {"targets": [target]}}),
    );
    assert!(!said(&shell).contains(GONE), "the bond was what was deleted");
    done(&mut shell, "edit.undo", json!({}));
    let wire = pelv_wire(&mut shell);
    done(&mut shell, "edit.delete_selection", json!({}));
    assert_eq!(bonds(&mut shell), [], "no bond without its wire");
    assert_eq!(findings(&mut shell, "EW-POT-002"), 0);
    assert!(said(&shell).contains(GONE), "{}", said(&shell));
    done(&mut shell, "edit.undo", json!({}));
    let back = bonds(&mut shell);
    assert_eq!(back.iter().map(|b| b.1).collect::<Vec<_>>(), [bond]);
    assert_eq!(
        pelv_wire(&mut shell),
        wire,
        "one Undo gives the wire and the bond back"
    );
    done(&mut shell, "edit.redo", json!({}));

    let page = common::tables(&shell).page.to_string();
    done(
        &mut shell,
        "command.run",
        json!({"cmd": "connection.draw", "params": {"page": page, "a": end(wire.a), "b": end(wire.b)}}),
    );
    assert!(findings(&mut shell, "EW-POT-001") >= 1, "a plain wire again");
    pelv_wire(&mut shell);
    choose_bond(&mut shell, "pelv_0v_pe");
    assert_eq!(bonds(&mut shell).len(), 1, "one bond where one is drawn");
    assert_eq!(findings(&mut shell, "EW-POT-001"), 0);
    assert_eq!(findings(&mut shell, "EW-POT-002"), 0);
    shell.shutdown();
}

/// The delete of the device at an end of the bond's wire takes the wire and the bond with it, which the window says
/// with that end named as it was.
#[test]
fn a_bond_goes_with_the_device_at_its_end_and_names_it() {
    let tmp = Tmp::new("bond-end-deleted");
    let (mut shell, _) = with_the_bond(&tmp);
    done(&mut shell, "select.set", json!({"refs": ["-X1021:8"]}));
    let device = shell.selection().items[0].0;
    done(
        &mut shell,
        "command.run",
        json!({"cmd": "edit.delete", "params": {"targets": [{"kind": "device", "id": device.to_string()}]}}),
    );
    assert_eq!(bonds(&mut shell), [], "no bond without its wire");
    let words = said(&shell);
    assert!(
        words.contains(GONE) && words.contains("between -X1021:8:2 and"),
        "{words}"
    );
    shell.shutdown();
}

/// Bond chosen again on a wire that is a bond changes the bond's kind and makes no second one.
#[test]
fn bond_chosen_again_changes_the_kind_of_the_one_bond() {
    let tmp = Tmp::new("bond-again");
    let (mut shell, bond) = with_the_bond(&tmp);
    pelv_wire(&mut shell);
    choose_bond(&mut shell, "equipotential");
    let rows = bonds(&mut shell);
    assert_eq!(rows.iter().map(|b| b.1).collect::<Vec<_>>(), [bond]);
    done(&mut shell, "file.save", json!({}));
    let (session, _) = ew_api::Session::open_read_only(&tmp.sample_copy(), "test").unwrap();
    let kinds: Vec<_> = (session.query().bonds().iter())
        .map(|(_, b)| serde_json::to_value(&b.kind).unwrap())
        .collect();
    assert_eq!(kinds, [json!("equipotential")]);
    shell.shutdown();
}

/// A terminal placed on the bond's wire cuts it, so no wire joins the bond's two ends: the bond goes, and the window
/// says so and what to do when the check asks for one.
#[test]
fn a_terminal_placed_on_the_bonds_wire_ends_the_bond_and_says_so() {
    let tmp = Tmp::new("bond-wire-cut");
    let (mut shell, bond) = with_the_bond(&tmp);
    let wire = pelv_wire(&mut shell);
    let (a, b) = (wire.polyline.windows(2))
        .map(|s| (s[0], s[1]))
        .find(|(a, b)| a.0 == b.0)
        .expect("a vertical run: a terminal's two clamps are one above the other");
    done(
        &mut shell,
        "tool.place_terminal",
        json!({"strip": "new", "count": 1}),
    );
    common::cursor(&mut shell, ((a.0 + b.0) / 2, (a.1 + b.1) / 2));
    done(&mut shell, "canvas.activate", json!({}));
    done(&mut shell, "tool.select", json!({}));
    let after = common::tables(&shell);
    assert!(
        !after
            .connections
            .iter()
            .any(|c| (c.a, c.b) == (wire.a, wire.b) || (c.b, c.a) == (wire.a, wire.b)),
        "the terminal stands in the wire"
    );
    let rows = bonds(&mut shell);
    assert!(rows.iter().all(|r| r.1 != bond), "{rows:?}");
    assert!(said(&shell).contains(GONE), "{}", said(&shell));
    shell.shutdown();
}

/// The bond's terminal moved to page 101: its wire is cut into a pair of interruption points, so the declared bond goes,
/// which the preview says before Apply; the wire to earth there is one drawn bond, and EW-POT-002 has nothing to say (two
/// rows and its error came of the record that stayed).
#[test]
fn the_bonds_terminal_moved_to_another_page_leaves_one_bond() {
    let tmp = Tmp::new("bond-terminal-moved");
    let (mut shell, bond) = with_the_bond(&tmp);
    done(&mut shell, "select.set", json!({"refs": ["-X1021:8"]}));
    let terminal = shell.selection().items[0].0;
    let symbol = (common::tables(&shell).reps.iter())
        .find(|r| r.device == Some(terminal))
        .expect("its symbol")
        .id;
    done(&mut shell, "select.set", json!({"ids": [symbol.to_string()]}));
    done(&mut shell, "edit.move_to_page", json!({"page": "101"}));
    let words = shell.preview_pane().notice_words();
    assert!(words.iter().any(|w| w.contains(GONE)), "{words:#?}");
    done(&mut shell, "preview.apply", json!({}));
    let rows = bonds(&mut shell);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_ne!(rows[0].1, bond, "the wire to earth, a drawn bond");
    assert_eq!(findings(&mut shell, "EW-POT-002"), 0);
    // The Potential Overview prints the pages of the bond's wire, though the bond is on a piece of it only.
    done(&mut shell, "file.save", json!({}));
    let (session, _) = ew_api::Session::open_read_only(&tmp.sample_copy(), "test").unwrap();
    let list = ew_api::output::RowExport::Kind("potential_overview".into());
    let csv = ew_api::output::row_export(&session.query(), &list, None)
        .expect("the overview")
        .csv;
    let row = csv
        .lines()
        .find(|l| l.contains(",Bond,"))
        .expect("the bond's row");
    let pages = row.split_once(",,,,,,,").expect("no other cell").1;
    assert!(pages.contains("101"), "{row}");
    done(&mut shell, "edit.undo", json!({}));
    assert_eq!(bonds(&mut shell)[0].1, bond);
    shell.shutdown();
}

/// A cut of the bond's terminal takes nothing: the wire and the bond stand until the paste moves them.
#[test]
fn a_cut_of_the_bonds_terminal_keeps_the_bond() {
    let tmp = Tmp::new("bond-terminal-cut");
    let (mut shell, _) = with_the_bond(&tmp);
    let before: Vec<_> = bonds(&mut shell).into_iter().map(|b| b.1).collect();
    done(&mut shell, "select.set", json!({"refs": ["-X1021:8"]}));
    done(&mut shell, "edit.cut", json!({}));
    let after: Vec<_> = bonds(&mut shell).into_iter().map(|b| b.1).collect();
    assert_eq!(after, before);
    shell.shutdown();
}

/// A device replaced by another part whose pins keep its wires keeps the bond declared on one of them.
#[test]
fn a_replaced_device_whose_pin_keeps_the_wire_keeps_the_bond() {
    let tmp = Tmp::new("bond-device-replaced");
    let (mut shell, _) = with_the_bond(&tmp);
    done(&mut shell, "select.set", json!({"refs": ["tag:-102F1"]}));
    let device = shell.selection().items[0].0;
    let t = common::tables(&shell);
    let functions = &t
        .reps
        .iter()
        .find(|r| r.device == Some(device))
        .unwrap()
        .functions;
    let at = |e: &TableEnd| matches!(e, TableEnd::Cp { function, .. } if functions.contains(function));
    let wire = (t.connections.iter())
        .find(|c| c.kind == "wire" && at(&c.a) != at(&c.b))
        .expect("a wire at the breaker")
        .id;
    done(&mut shell, "select.set", json!({"ids": [wire.to_string()]}));
    choose_bond(&mut shell, "equipotential");
    let before: Vec<_> = bonds(&mut shell).into_iter().map(|b| b.1).collect();
    assert_eq!(before.len(), 2);
    done(&mut shell, "select.set", json!({"refs": ["tag:-102F1"]}));
    done(&mut shell, "part.replace", json!({}));
    done(&mut shell, "part.pick", json!({"part": "EW-GEN-MCB-2"}));
    let after: Vec<_> = bonds(&mut shell).into_iter().map(|b| b.1).collect();
    assert_eq!(after, before);
    shell.shutdown();
}

/// Two points no single wire of the page joins: Bond makes nothing and says that a bond is a wire.
#[test]
fn bond_between_two_points_without_a_wire_is_refused_in_words() {
    let tmp = Tmp::new("bond-no-wire");
    let (mut shell, bond) = with_the_bond(&tmp);
    let m = failed(&mut shell, "bond.draw", json!({"a": "-X1021:1/b", "b": "PE"}));
    assert!(
        m.contains("A bond is a wire. Draw one wire between -X1021:1/b and PE, then choose Bond on it."),
        "{m}"
    );
    assert!(shell.property_grid().card().is_none());
    assert_eq!(bonds(&mut shell).iter().map(|b| b.1).collect::<Vec<_>>(), [bond]);
    shell.shutdown();
}
