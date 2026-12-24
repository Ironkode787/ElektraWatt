// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! New cable type…: a cable part made where the cable is made, in a small form, by the window's own path.

use crate::support::Tmp;
use crate::wires_and_cables::{click, key, new_project, select_both, two_named_wires, two_wires};
use ew_viewmodel::shell::parts::dialogs::PartsDialog;

use ew_ui::visual::{Driver, Input};
use ew_viewmodel::shell::{Dialog, Outcome};

/// Clicks the field named `label`, selects its text and types `text`.
fn fill(d: &mut Driver, label: &str, text: &str) {
    d.input(&click(
        d.find(label).unwrap_or_else(|| panic!("no field {label:?}")),
    ));
    d.input(&key("ctrl+a"));
    d.input(&Input::Type {
        text: text.to_owned(),
    });
    d.settle();
}

/// A frame painted after a step the shell took without an input (a dispatch, a form field set).
fn shown(d: &mut Driver) {
    d.input(&Input::Hover { at: (4, 4) });
    d.settle();
}

/// The open dialog's title.
fn title(d: &mut Driver) -> String {
    if let Some(e) = d.shell_mut().parts_place().and_then(|p| p.sheet.as_ref()) {
        return e.title();
    }
    match d.shell_mut().dialog() {
        Some(Dialog::Form(f)) => ew_viewmodel::strings::text(f.title_key).to_owned(),
        other => panic!("no form: {other:?}"),
    }
}

/// The Cable form filled in, New cable type…, then another row of Parts' list and Save in its question: the form is back
/// with what was typed in it and the new type chosen. It went without a word.
#[test]
fn a_cable_form_under_parts_is_back_when_another_row_saves_the_new_type() {
    let tmp = Tmp::new();
    let mut d = new_project(&tmp);
    let pixel = two_wires(&mut d);
    select_both(&mut d, &pixel);
    d.input(&click(d.find("Cable").expect("Cable on the Draw tab")));
    shown(&mut d);
    d.shell_mut().set_form_field("tag", "-W77");
    let entry = match d.shell_mut().dialog() {
        Some(Dialog::Form(f)) => f.fields[0].options.get(1).cloned().expect("a list of types"),
        other => panic!("not the Cable form: {other:?}"),
    };
    d.shell_mut().set_form_field("part", &entry.0);
    shown(&mut d);
    fill(&mut d, "Maker", "Generic");
    fill(&mut d, "Part number", "CTRL-2X1");
    let numbers: Vec<String> = (d.shell_mut().parts_place().expect("Parts").found.iter())
        .map(|f| f.offer.part_number.clone())
        .collect();
    let row = |label: &str| numbers.iter().any(|n| label.starts_with(n.as_str()));
    let labels = d.labels();
    let (_, at) = labels.iter().find(|(l, _)| row(l)).expect("a row of the list");
    d.input(&click(*at));
    shown(&mut d);
    let asks = matches!(
        d.shell_mut().dialog(),
        Some(Dialog::Parts(PartsDialog::ConfirmLeavePart { .. }))
    );
    assert!(asks, "{:?}", d.shell_mut().dialog());
    crate::own_parts::press(&mut d, "Save");
    match d.shell_mut().dialog() {
        Some(Dialog::Form(f)) => {
            let value = |n: &str| f.fields.iter().find(|x| x.name == n).map(|x| x.value.clone());
            assert_eq!(value("part").as_deref(), Some("CTRL-2X1"));
            assert_eq!(value("tag").as_deref(), Some("-W77"));
        }
        other => panic!("not the Cable form: {other:?}"),
    }
}

/// Two wires selected, Cable…, and New cable type… at the end of the list of types: the small form takes the
/// series once (its maker, its type, four numbered cores with green-yellow, 1.5 mm²) and reads it as it will show;
/// Save and add another size keeps everything but the part number and the size; Save comes back to the Cable form with
/// the new type chosen as the type, and Apply makes the cable of that part. Escape in the small form returns to the
/// Cable form.
#[test]
fn a_cable_type_is_made_in_the_cable_form_and_chosen_there() {
    let tmp = Tmp::new();
    let mut d = new_project(&tmp);
    let pixel = two_wires(&mut d);
    select_both(&mut d, &pixel);
    d.input(&click(d.find("Cable").expect("Cable on the Draw tab")));
    shown(&mut d);
    let entry = match d.shell_mut().dialog() {
        Some(Dialog::Form(f)) => f.fields[0].options.get(1).cloned().expect("a list of types"),
        other => panic!("not the Cable form: {other:?}"),
    };
    assert_eq!(entry.1, "New cable type…", "in sight at the top of the list");
    d.shell_mut().set_form_field("part", &entry.0);
    shown(&mut d);
    assert_eq!(title(&mut d), "New part");
    // Escape returns to the Cable form; New cable type… again.
    d.input(&key("escape"));
    shown(&mut d);
    assert!(matches!(d.shell_mut().dialog(), Some(Dialog::Form(f)) if f.action == "cable.from_wires"));
    d.shell_mut().set_form_field("part", &entry.0);
    shown(&mut d);
    fill(&mut d, "Maker", "Generic");
    fill(&mut d, "Type", "CTRL");
    fill(&mut d, "Part number", "CTRL-4G1.5");
    fill(&mut d, "Number of cores", "4");
    assert_eq!(
        d.shell_mut().dispatch(
            "parts.field",
            &serde_json::json!({"field": "cable.marking", "value": "numbers"})
        ),
        Outcome::Done
    );
    shown(&mut d);
    let texts = d.texts();
    assert!(
        texts.iter().any(|t| t == "4G1.5 · 1 2 3 GNYE"),
        "the cable as it will read: {texts:?}"
    );
    d.input(&click(d.find("Save and add another size").expect("the button")));
    shown(&mut d);
    // The next size of the series: everything kept but the part number and the cross-section.
    assert_eq!(title(&mut d), "New part");
    match d.shell_mut().parts_place().and_then(|p| p.sheet.as_ref()) {
        Some(e) => {
            let t = |f: &str| e.sheet.text(f).to_owned();
            assert_eq!(
                [
                    t("manufacturer"),
                    t("type_designation"),
                    t("part_number"),
                    t("cable.cores"),
                    t("cable.csa")
                ],
                ["Generic", "CTRL", "", "4", ""].map(str::to_owned)
            );
        }
        other => panic!("not the editor: {other:?}"),
    }
    fill(&mut d, "Part number", "CTRL-4G2.5");
    fill(&mut d, "Cross-section", "2.5");
    // The dialog's Save, the last of that name (the command bar has one too).
    crate::own_parts::press(&mut d, "Save");
    // Back in the Cable form, the new type chosen and written as the type.
    match d.shell_mut().dialog() {
        Some(Dialog::Form(f)) => {
            let value = |n: &str| f.fields.iter().find(|x| x.name == n).map(|x| x.value.clone());
            assert_eq!(value("part").as_deref(), Some("CTRL-4G2.5"));
            assert_eq!(value("type").as_deref(), Some("CTRL-4G2.5"));
            assert!(
                f.fields[0].options.iter().any(|o| o.0 == "CTRL-4G1.5"),
                "the first size fits too"
            );
        }
        other => panic!("not the Cable form: {other:?}"),
    }
    d.input(&click(d.find("Apply").unwrap()));
    shown(&mut d);
    assert!(d.shell_mut().dialog().is_none(), "applied");
    let made = d.shell_mut().recorded_commands().last().cloned().expect("a step");
    assert_eq!(made.cmd, "cable.apply");
    assert_eq!(
        made.params["cable"]["new"]["conductors"]
            .as_array()
            .map(|c| c.iter().map(|c| c["csa"].clone()).collect::<Vec<_>>()),
        Some(vec![serde_json::json!("2.5"); 4])
    );
    d.shell_mut().shutdown();
}

/// Parts shows a cable part's section where a device part has its pins: a new part made a cable offers its
/// cores.
#[test]
fn a_new_part_of_kind_cable_has_the_cable_section() {
    let tmp = Tmp::new();
    let mut d = new_project(&tmp);
    assert_eq!(
        d.shell_mut()
            .dispatch("parts.new", &serde_json::json!({"start": "device"})),
        Outcome::Done
    );
    shown(&mut d);
    assert!(d.find("Number of cores").is_none(), "a device part has none");
    assert_eq!(
        d.shell_mut().dispatch(
            "parts.field",
            &serde_json::json!({"field": "kind", "value": "cable"})
        ),
        Outcome::Done
    );
    shown(&mut d);
    for label in ["Number of cores", "Cross-section", "Outer diameter (mm)"] {
        assert!(d.find(label).is_some(), "{label}");
    }
    d.shell_mut().shutdown();
}

/// A cable made with a size typed has no part: its finding offers Choose a cable type…, whose part dialog lists the
/// cable parts that fit first and the others after them, greyed, each saying why (here: no green-yellow core for the PE
/// wire).
#[test]
fn a_cable_without_a_part_offers_its_cable_types_the_misfits_greyed() {
    use ew_viewmodel::navigators::NavKind;
    let tmp = Tmp::new();
    let mut d = new_project(&tmp);
    let pixel = two_named_wires(&mut d, ["L1", "PE"]);
    select_both(&mut d, &pixel);
    d.input(&click(d.find("Cable").expect("Cable on the Draw tab")));
    shown(&mut d);
    d.shell_mut().set_form_field("part", "");
    d.shell_mut().set_form_field("type", "2G1.5");
    shown(&mut d);
    d.input(&click(d.find("Apply").unwrap()));
    shown(&mut d);
    assert!(d.shell_mut().dialog().is_none(), "applied");
    assert_eq!(
        d.shell_mut()
            .dispatch("messages.show", &serde_json::json!({"on": true})),
        Outcome::Done
    );
    shown(&mut d);
    let row = d
        .shell_mut()
        .nav(NavKind::Messages)
        .and_then(|n| n.table())
        .and_then(|t| {
            t.nodes
                .iter()
                .find(|n| n.cells.get(1).is_some_and(|c| c == "EW-CORE-041"))
                .cloned()
        })
        .expect("the cable has no part");
    let offer = d.shell_mut().finding_offer(&row.key).expect("an offer");
    assert_eq!(offer.label, "Choose a cable type…");
    assert_eq!(d.shell_mut().dispatch(offer.id, &offer.params), Outcome::Done);
    let misfit_row;
    match d.shell_mut().dialog() {
        Some(Dialog::Parts(PartsDialog::PartChoose(c))) => {
            assert!(c.offers.iter().all(|o| o.kind == "cable"), "cable parts only");
            let first_misfit = c
                .misfits
                .iter()
                .position(Option::is_some)
                .expect("a cable that does not fit");
            misfit_row = first_misfit;
            assert!(first_misfit > 0, "those that fit come first");
            assert!(
                c.misfits[first_misfit..].iter().all(Option::is_some),
                "then the others"
            );
            assert_eq!(
                c.misfit(first_misfit).as_deref(),
                Some("no protective conductor for its PE wire")
            );
        }
        other => panic!("no part dialog: {other:?}"),
    }
    // On the first of those that do not fit, Choose is greyed with why, over the buttons as at the right of the list.
    assert_eq!(
        d.shell_mut()
            .dispatch("part.search", &serde_json::json!({"fits": false})),
        Outcome::Done
    );
    shown(&mut d);
    for _ in 0..=misfit_row {
        d.input(&key("down"));
    }
    let said = "It cannot stand there. no protective conductor for its PE wire";
    let seen = d.texts().iter().filter(|t| t.as_str() == said).count();
    assert!(
        seen >= 2,
        "the reason stands at the right and over the buttons: {seen}"
    );
    // The cable has no length yet, a warning (not an error) whose offer opens its Length row to type it.
    d.input(&key("escape"));
    shown(&mut d);
    let row = d
        .shell_mut()
        .nav(NavKind::Messages)
        .and_then(|n| n.table())
        .and_then(|t| {
            t.nodes
                .iter()
                .find(|n| n.cells.get(1).is_some_and(|c| c == "EW-CORE-033"))
                .cloned()
        })
        .expect("the cable has no length");
    assert_eq!(row.cells[0], "warning");
    let offer = d.shell_mut().finding_offer(&row.key).expect("an offer");
    assert_eq!(offer.label, "Type the length…");
    assert_eq!(d.shell_mut().dispatch(offer.id, &offer.params), Outcome::Done);
    assert_eq!(
        d.shell_mut().property_grid().edit().map(|e| e.row.as_str()),
        Some("device/cable.length")
    );
    d.shell_mut().shutdown();
}

/// R2-3 (and typed cable number evidence): the Cable type list puts "New cable type…" at the top in sight,
/// distinguishes shielded from unshielded cables, shows unchoosable cables (such as EW-GEN-CBL-29 whose cores state no
/// cross-section) with their reason rather than omitting them silently, and typing an existing cable number into Size
/// or part number selects that cable instead of showing "No part".
#[test]
fn cable_type_list_shows_shielded_omitted_reasons_new_in_sight_and_typed_number() {
    let tmp = Tmp::new();
    let mut d = new_project(&tmp);
    let pixel = two_wires(&mut d);
    select_both(&mut d, &pixel);
    d.input(&click(d.find("Cable").expect("Cable on the Draw tab")));
    shown(&mut d);
    let (options, cbl8, cbl23, cbl29) = match d.shell_mut().dialog() {
        Some(Dialog::Form(f)) => {
            let opts = f.fields[0].options.clone();
            let find = |num: &str| {
                opts.iter()
                    .find(|(v, _)| v == num || v.ends_with(&format!(":{num}")))
                    .cloned()
            };
            let c8 = find("EW-GEN-CBL-8");
            let c23 = find("EW-GEN-CBL-23");
            let c29 = find("EW-GEN-CBL-29");
            (opts, c8, c23, c29)
        }
        other => panic!("not the Cable form: {other:?}"),
    };
    assert_eq!(
        options[1].1, "New cable type…",
        "New cable type… at the top in sight"
    );
    let (_, w8) = cbl8.expect("EW-GEN-CBL-8 in list");
    let (_, w23) = cbl23.expect("EW-GEN-CBL-23 in list");
    assert!(w23.contains("shielded"), "shielded cable says shielded: {w23}");
    assert!(!w8.contains("shielded"), "unshielded cable does not: {w8}");
    let (_, w29) = cbl29.expect("EW-GEN-CBL-29 shown with its reason rather than omitted");
    assert!(w29.contains("cores have no cross-section"), "reason shown: {w29}");
    // Typing an existing cable part number selects that part rather than falling back to "No part".
    d.shell_mut().set_form_field("type", "ew-gen-cbl-23");
    match d.shell_mut().dialog() {
        Some(Dialog::Form(f)) => {
            let part = f.fields.iter().find(|x| x.name == "part").expect("part field");
            assert_eq!(part.value, "EW-GEN-CBL-23");
        }
        other => panic!("not the Cable form: {other:?}"),
    }
    d.shell_mut().shutdown();
}

/// R2-4: the empty Cables panel says how a cable is made ("Select the wires on a page, then choose Cable.") and the
/// greyed Cable button carries its reason and how-to tip.
#[test]
fn empty_cables_panel_and_greyed_cable_button_say_how_a_cable_is_made() {
    let tmp = Tmp::new();
    let mut d = new_project(&tmp);
    let _ = two_wires(&mut d);
    // Open the Cables panel while no cables exist.
    assert_eq!(
        d.shell_mut().dispatch(
            "navigator.show",
            &serde_json::json!({"kind": "cables", "on": true})
        ),
        Outcome::Done
    );
    shown(&mut d);
    let texts = d.texts();
    assert!(
        texts.iter().any(|t| t == "No cables yet"),
        "heading shown: {texts:?}"
    );
    assert!(
        texts
            .iter()
            .any(|t| t == "Select the wires on a page, then choose Cable."),
        "empty Cables panel explains how a cable is made: {texts:?}"
    );
    // On the Draw tab with nothing selected, Cable is greyed with its reason and tip.
    let bar = ew_viewmodel::command_bar::shown_command_bar(d.shell_mut());
    let cable = bar
        .groups
        .iter()
        .flat_map(|g| &g.buttons)
        .find(|b| b.id == "cable.from_wires")
        .expect("Cable button on Draw tab");
    assert!(!cable.enabled, "Cable is greyed with nothing selected");
    assert_eq!(
        cable.reason.as_deref(),
        Some("Select the wires that become the cable's cores")
    );
    assert!(
        cable
            .label
            .contains("Select the wires on a page, then choose Cable."),
        "Cable tooltip explains how: {:?}",
        cable.label
    );
    // Clicking the greyed Cable button toasts the reason.
    d.input(&click(d.find("Cable").expect("Cable button")));
    shown(&mut d);
    assert_eq!(
        d.shell_mut().toast().map(|t| t.text.as_str()),
        Some("Select the wires that become the cable's cores")
    );
    // Dutch carries the same explanation in both places.
    assert!(ew_viewmodel::strings::set_locale("nl-NL"));
    shown(&mut d);
    let nl_texts = d.texts();
    assert!(
        nl_texts
            .iter()
            .any(|t| t == "Selecteer de draden op een pagina en kies daarna Kabel."),
        "Dutch empty Cables panel explains how: {nl_texts:?}"
    );
    let nl_bar = ew_viewmodel::command_bar::shown_command_bar(d.shell_mut());
    let nl_cable = nl_bar
        .groups
        .iter()
        .flat_map(|g| &g.buttons)
        .find(|b| b.id == "cable.from_wires")
        .expect("Dutch Cable button");
    assert!(
        nl_cable
            .label
            .contains("Selecteer de draden op een pagina en kies daarna Kabel."),
        "Dutch Cable tooltip explains how: {:?}",
        nl_cable.label
    );
    assert!(ew_viewmodel::strings::set_locale("en-GB"));
    d.shell_mut().shutdown();
}
