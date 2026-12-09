// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Draw ▸ Bond (`bond.draw`, G-PP triage row 7) on copies of the sample with its one bond removed: drawn again on the
//! 0 V–PE wire of folio 102 it is previewed on a card, Apply commits one `bond.create` (one undo step), 0 V keeps its
//! colour and PE stays PE, and EW-POT-001 and EW-POT-002 no longer report; the CP form `a`/`b`, the kinds, the
//! refusals and the Bond submenu.

use crate::common;
use ew_viewmodel::key;

use common::{Tmp, done, refused};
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
    assert!(en.contains(&format!(" and choose {}, or take that wire away.\n", path())));
    assert!(ew_viewmodel::strings::set_locale("nl"));
    let nl = include_str!("../../../ew-checks/texts/nl-NL/rules.ftl");
    assert!(nl.contains(&format!(" en kies {}, of haal die draad weg.\n", path())));
    assert!(ew_viewmodel::strings::set_locale("en"));
}
