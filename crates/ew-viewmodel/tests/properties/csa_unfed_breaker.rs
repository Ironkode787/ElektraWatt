// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A wire behind a breaker that nothing feeds takes no size from the breaker's rating, since no circuit leads to it
//! (doc 08 §4.2); its Cross-section row says so under the value, naming the breaker, with the way to the supply form
//! (doc 08 §14.5 rule 4), where it said only "profile"; and so does a wire no supply reaches. A wire before any
//! protective device says that.

use crate::common;

use common::{Tmp, done, tables};
use ew_viewmodel::properties::{Provenance, find_row};
use ew_viewmodel::shell::Mode;
use serde_json::json;

/// A 24 V control wire of folio 102, from the C16 breaker -102F1 to the strip -X1021, by its ends.
const W29: &str = "wire:-102F1:2 -> -X1021:1/a";

fn csa_via(shell: &ew_viewmodel::shell::ShellModel) -> ew_viewmodel::ew_api::Text {
    let sheet = shell.property_grid().sheet().expect("a sheet");
    match &find_row(sheet, "connection/derived.csa")
        .expect("the Cross-section row")
        .1
        .provenance
    {
        Provenance::Derived { via } => via.clone(),
        other => panic!("{other:?}"),
    }
}

/// What the row `path` of the wire selected says under its value, with the action of its link.
fn said(shell: &ew_viewmodel::shell::ShellModel, path: &str) -> Option<(String, &'static str)> {
    let sheet = shell.property_grid().sheet().expect("a sheet");
    let (_, row) = find_row(sheet, path)?;
    let action = row.link.as_ref().and_then(|l| l.actions.first()).map(|a| a.0);
    Some((
        row.note.as_ref()?.english().to_owned(),
        action.unwrap_or_default(),
    ))
}

/// The Cross-section rows' texts of every wire of the page shown, where they are derived.
fn page_vias(shell: &mut ew_viewmodel::shell::ShellModel) -> Vec<ew_viewmodel::ew_api::Text> {
    let ids: Vec<String> = tables(shell)
        .connections
        .iter()
        .map(|c| c.id.to_string())
        .collect();
    let mut out = Vec::new();
    for id in ids {
        done(shell, "select.set", json!({"ids": [id]}));
        let Some(sheet) = shell.property_grid().sheet() else {
            continue;
        };
        if let Some((_, row)) = find_row(sheet, "connection/derived.csa")
            && let Provenance::Derived { via } = &row.provenance
        {
            out.push(via.clone());
        }
    }
    out
}

/// Where no rating sizes a wire, its Cross-section row says why at the size: on the supply page a mains wire before
/// any protective device, the supply stating none of its own ("no protection"), and behind a breaker whose feed is taken away a wire that does not end on
/// it ("no supply"); a size from the profile said only "profile" there.
#[test]
fn a_wire_no_protective_device_sizes_says_why_at_its_size() {
    let tmp = Tmp::new("csa-unrated");
    let mut shell = tmp.sample_in(Mode::Headless, true, "101");
    let unstated = json!({"member": "supply.origin.upstream_rating", "value": null});
    done(
        &mut shell,
        "command.run",
        json!({"cmd": "project.settings.set", "params": unstated}),
    );
    let none = page_vias(&mut shell)
        .into_iter()
        .find(|v| v.english().ends_with("no protective device upstream to size it"))
        .expect("a mains wire before the first protective device");
    assert_eq!(
        ew_viewmodel::properties::chip_word(&Provenance::Derived { via: none }),
        "no protection"
    );
    done(&mut shell, "page.goto", json!({"folio": "102"}));
    let feed: Vec<String> = tables(&shell)
        .cps
        .iter()
        .filter(|c| c.label == "-102F1:1")
        .flat_map(|c| c.connections.iter().map(ToString::to_string))
        .collect();
    done(&mut shell, "select.set", json!({"ids": feed}));
    done(&mut shell, "edit.delete_selection", json!({}));
    let unfed = page_vias(&mut shell)
        .into_iter()
        .find(|v| v.english().ends_with("no supply"))
        .expect("a wire behind the breaker");
    assert_eq!(
        ew_viewmodel::properties::chip_word(&Provenance::Derived { via: unfed }),
        "no supply"
    );
    shell.shutdown();
}

/// The Colour rows of every wire of the page shown whose colour is derived, as (chip word, whole text).
fn page_colours(shell: &mut ew_viewmodel::shell::ShellModel) -> Vec<(String, String)> {
    let ids: Vec<String> = tables(shell)
        .connections
        .iter()
        .map(|c| c.id.to_string())
        .collect();
    let mut out = Vec::new();
    for id in ids {
        done(shell, "select.set", json!({"ids": [id]}));
        let Some(sheet) = shell.property_grid().sheet() else {
            continue;
        };
        if let Some((_, row)) = find_row(sheet, "connection/derived.colour")
            && matches!(row.provenance, Provenance::Derived { .. })
        {
            let word = ew_viewmodel::properties::chip_word(&row.provenance).to_owned();
            out.push((word, ew_viewmodel::properties::chip_text(&row.provenance)));
        }
    }
    out
}

/// The sample on 102 with -102F1's feed deleted: no supply reaches the potential of its outgoing wires.
fn unfed_102f1(tmp: &Tmp) -> ew_viewmodel::shell::ShellModel {
    let mut shell = tmp.sample_in(Mode::Headless, true, "102");
    let feed: Vec<String> = tables(&shell)
        .cps
        .iter()
        .filter(|c| c.label == "-102F1:1")
        .flat_map(|c| c.connections.iter().map(ToString::to_string))
        .collect();
    done(&mut shell, "select.set", json!({"ids": feed}));
    done(&mut shell, "edit.delete_selection", json!({}));
    shell
}

/// The Colour row of a built-in colour says the true one of three reasons (doc 08 §4.2). First: its potential has
/// no type, as no supply and no definition names one ("no type"); it said "default" without a reason.
#[test]
fn a_built_in_colour_of_a_potential_without_a_type_says_it_has_none() {
    let tmp = Tmp::new("colour-untyped");
    let mut shell = tmp.sample_in(Mode::Headless, true, "102");
    assert!(
        !page_colours(&mut shell).iter().any(|(w, _)| w == "no type"),
        "fed"
    );
    shell.shutdown();
    let mut shell = unfed_102f1(&tmp);
    let colours = page_colours(&mut shell);
    let untyped = colours
        .iter()
        .find(|(w, _)| w == "no type")
        .unwrap_or_else(|| panic!("a colour said for want of a type: {colours:?}"));
    assert_eq!(untyped.1, "computed · no type");
    // The reason stands under the colour, with the way to the supply form.
    let wires: Vec<String> = tables(&shell)
        .connections
        .iter()
        .map(|c| c.id.to_string())
        .collect();
    let told = wires.iter().any(|id| {
        done(&mut shell, "select.set", json!({"ids": [id]}));
        said(&shell, "connection/derived.colour")
            == Some((
                "The potential has no type, so this is the default colour.".to_owned(),
                "supply.unfed",
            ))
    });
    assert!(told);
    shell.shutdown();
}

/// Second: a potential typed by its own definition (L, without a supply that says AC and a voltage) that no row of
/// the profile matches is told the profile has no row for its type, never that it has no type.
#[test]
fn a_built_in_colour_of_a_typed_potential_says_no_row_is_for_its_type() {
    let tmp = Tmp::new("colour-no-row");
    let mut shell = unfed_102f1(&tmp);
    let out = tables(&shell)
        .cps
        .iter()
        .find(|c| c.label == "-102F1:2")
        .map(|c| json!({"cp": {"function": c.function.to_string(), "idx": c.idx}}))
        .expect("-102F1:2");
    done(
        &mut shell,
        "command.run",
        json!({"cmd": "potential.define", "params": {"at": out, "name": "U9", "ptype": "l"}}),
    );
    let colours = page_colours(&mut shell);
    let no_row = colours
        .iter()
        .find(|(_, t)| t.contains("the colour profile has no row for this potential type"))
        .unwrap_or_else(|| panic!("a colour said for want of a row: {colours:?}"));
    assert_eq!(no_row.0, "default");
    shell.shutdown();
}

/// Third: without a colour profile the built-in default says the project has none.
#[test]
fn a_built_in_colour_without_a_profile_says_there_is_none() {
    let tmp = Tmp::new("colour-no-profile");
    let mut shell = unfed_102f1(&tmp);
    done(
        &mut shell,
        "command.run",
        json!({"cmd": "project.settings.set", "params": {"member": "colour_profile", "value": null}}),
    );
    let colours = page_colours(&mut shell);
    assert!(
        colours
            .iter()
            .any(|(w, t)| w == "default" && t.contains("the project has no profile that sets it")),
        "{colours:?}"
    );
    assert!(!colours.iter().any(|(w, _)| w == "no type"), "{colours:?}");
    shell.shutdown();
}

#[test]
fn a_wire_behind_an_unfed_breaker_says_why_its_rating_is_not_used() {
    let tmp = Tmp::new("csa-unfed");
    let mut shell = tmp.sample_in(Mode::Headless, true, "102");
    done(&mut shell, "select.set", json!({"refs": [W29]}));
    assert!(
        !csa_via(&shell).english().contains("no supply"),
        "fed: {}",
        csa_via(&shell).english()
    );
    // The breaker's feed taken away: the wires at its input.
    let feed: Vec<String> = tables(&shell)
        .cps
        .iter()
        .filter(|c| c.label == "-102F1:1")
        .flat_map(|c| c.connections.iter().map(ToString::to_string))
        .collect();
    assert!(!feed.is_empty(), "the breaker's feed");
    done(&mut shell, "select.set", json!({"ids": feed}));
    done(&mut shell, "edit.delete_selection", json!({}));
    done(&mut shell, "select.set", json!({"refs": [W29]}));
    let via = csa_via(&shell);
    let told = Some((
        "-102F1 has no supply, so its rating is not used to size this wire.".to_owned(),
        "supply.unfed",
    ));
    assert_eq!(said(&shell, "connection/derived.csa"), told);
    assert_eq!(
        ew_viewmodel::properties::chip_word(&Provenance::Derived { via }),
        "no supply"
    );
    // A size set by hand there (0.5 mm² behind the C16 breaker) is checked against no rating, and its row says why.
    let wire = shell.selection().items[0].0.to_string();
    done(
        &mut shell,
        "command.run",
        json!({"cmd": "fields.set", "params": {"kind": "connection", "targets": [wire],
            "path": "overrides.csa", "value": "0.5"}}),
    );
    assert_eq!(said(&shell, "connection/derived.csa"), told);
    shell.shutdown();
}
