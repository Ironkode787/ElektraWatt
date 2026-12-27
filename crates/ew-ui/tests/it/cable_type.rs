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
    fill(&mut d, "Manufacturer", "Generic");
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
    fill(&mut d, "Manufacturer", "Generic");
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
    let first_reason;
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
            first_reason = c.misfit(first_misfit).expect("first misfit reason");
            assert!(
                c.misfits
                    .iter()
                    .enumerate()
                    .any(|(i, _)| c.misfit(i).as_deref() == Some("no green-yellow core left for PE or PEN")),
                "an unshielded cable without GNYE says no green-yellow core left for PE or PEN"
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
    let said = format!("It does not fit here. {}.", first_reason.trim_end_matches('.'));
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
    assert_eq!(offer.label, "Enter the length…");
    assert_eq!(d.shell_mut().dispatch(offer.id, &offer.params), Outcome::Done);
    assert_eq!(
        d.shell_mut().property_grid().edit().map(|e| e.row.as_str()),
        Some("device/cable.length")
    );
    d.shell_mut().shutdown();
}

/// R2-3 (and typed cable number evidence): the Cable type list puts "New cable type…" at the top in sight,
/// distinguishes shielded from unshielded cables, keeps cables without cross-section (such as EW-GEN-CBL-29)
/// choosable with "no cross-section" as a fact ranked after sized cables and not auto-proposed for non-lead wires,
/// and typing an existing cable number into Size or part number selects that cable instead of showing "No part".
#[test]
fn cable_type_list_shows_shielded_omitted_reasons_new_in_sight_and_typed_number() {
    let tmp = Tmp::new();
    let mut d = new_project(&tmp);
    let pixel = two_wires(&mut d);
    select_both(&mut d, &pixel);
    d.input(&click(d.find("Cable").expect("Cable on the Draw tab")));
    shown(&mut d);
    let (options, proposed_part, cbl8, cbl23, cbl27, cbl27_disabled, cbl8_pos, cbl27_pos) =
        match d.shell_mut().dialog().cloned() {
            Some(Dialog::Form(f)) => {
                let opts = f.fields[0].options.clone();
                let find = |num: &str| {
                    opts.iter()
                        .position(|(v, _)| v == num || v.ends_with(&format!(":{num}")))
                        .map(|i| (i, opts[i].clone()))
                };
                let (i8, c8) = find("EW-GEN-CBL-8").expect("EW-GEN-CBL-8 in list");
                let (_, c23) = find("EW-GEN-CBL-23").expect("EW-GEN-CBL-23 in list");
                let (i27, c27) = find("EW-GEN-CBL-27").expect("EW-GEN-CBL-27 in list");
                let dis27 = d.shell_mut().form_option_disabled(&f, "part", &c27.0);
                (opts, f.fields[0].value.clone(), c8, c23, c27, dis27, i8, i27)
            }
            other => panic!("not the Cable form: {other:?}"),
        };
    assert_eq!(
        options[1].1, "New cable type…",
        "New cable type… at the top in sight"
    );
    assert!(
        cbl23.1.contains("shielded"),
        "shielded cable says shielded: {}",
        cbl23.1
    );
    assert!(
        !cbl8.1.contains("shielded"),
        "unshielded cable does not: {}",
        cbl8.1
    );
    assert!(
        !cbl27_disabled,
        "missing cross-section is not a refusal: {:?}",
        cbl27
    );
    assert!(
        cbl27.1.contains("no cross-section"),
        "missing cross-section noted as fact: {}",
        cbl27.1
    );
    assert!(
        cbl8_pos < cbl27_pos,
        "cables without cross-section rank after sized cables: {cbl8_pos} vs {cbl27_pos}"
    );
    assert_ne!(
        proposed_part, "EW-GEN-CBL-27",
        "missing-csa cable is not auto-proposed for non-lead wires"
    );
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

/// R2-3 / N-59: on a sensor's three wires (-201B1), EW-GEN-CBL-29 is choosable (not greyed) and carries "no
/// cross-section" as a fact; choosing it and opening the form on a second sensor of the same part (-201B2) shows
/// EW-GEN-CBL-29 in Cable type (not "No part"). A user-made cable type via New cable type… goes the same way, and a
/// cable with too few cores is both greyed and refused by Apply with the same sentence when its number is typed.
#[test]
fn sensor_lead_offers_sensor_cable_reopens_on_second_sensor_and_refuses_too_few_cores_consistently() {
    use ew_viewmodel::navigators::NavKind;

    let tmp = Tmp::new();
    let mut d = crate::support::driver_on_sample(&tmp, "104");
    for tag in ["-104W2", "-104W3"] {
        assert_eq!(
            d.shell_mut().dispatch(
                "command.run",
                &serde_json::json!({"cmd": "cable.delete", "params": {"cable": {"ref": format!("tag:{tag}")}}}),
            ),
            Outcome::Done
        );
    }
    assert_eq!(
        d.shell_mut()
            .dispatch("messages.show", &serde_json::json!({"on": true})),
        Outcome::Done
    );
    shown(&mut d);

    let open_sensor_cable = |d: &mut Driver, sensor_tag: &str| {
        let key = d
            .shell_mut()
            .nav(NavKind::Messages)
            .and_then(|n| n.table())
            .and_then(|t| {
                t.nodes.iter().find(|n| {
                    n.cells.get(1).is_some_and(|c| c == "EW-CORE-034")
                        && n.cells.iter().any(|c| c.contains(sensor_tag))
                })
            })
            .map(|n| n.key.clone())
            .unwrap_or_else(|| panic!("EW-CORE-034 finding for {sensor_tag}"));
        assert_eq!(
            d.shell_mut().dispatch(
                "navigator.row",
                &serde_json::json!({"kind": "messages", "key": key})
            ),
            Outcome::Done
        );
        assert_eq!(
            d.shell_mut().dispatch("messages.fix", &serde_json::json!({})),
            Outcome::Done
        );
        shown(d);
    };

    // First sensor (-201B1): EW-GEN-CBL-29 is offered (not greyed) with its 3X0.25 cross-section.
    open_sensor_cable(&mut d, "-201B1");
    match d.shell_mut().dialog().cloned() {
        Some(Dialog::Form(f)) => {
            let part = f.fields.iter().find(|x| x.name == "part").expect("part field");
            let c29 = part
                .options
                .iter()
                .find(|(v, _)| v == "EW-GEN-CBL-29" || v.ends_with(":EW-GEN-CBL-29"))
                .expect("EW-GEN-CBL-29 in Cable type list");
            assert!(
                !d.shell_mut().form_option_disabled(&f, "part", &c29.0),
                "EW-GEN-CBL-29 must be choosable on sensor wires: {c29:?}"
            );
            assert!(c29.1.contains("3X0.25"), "size shown: {}", c29.1);
        }
        other => panic!("not the Cable form: {other:?}"),
    }
    d.shell_mut().set_form_field("part", "EW-GEN-CBL-29");
    shown(&mut d);
    d.input(&click(d.find("Apply").expect("Apply")));
    shown(&mut d);
    assert!(d.shell_mut().dialog().is_none(), "cable created on -201B1");

    // Second sensor of the same part (-201B2, N-59): Cable type names EW-GEN-CBL-29 (not "No part").
    open_sensor_cable(&mut d, "-201B2");
    match d.shell_mut().dialog() {
        Some(Dialog::Form(f)) => {
            let val = |n: &str| f.fields.iter().find(|x| x.name == n).map(|x| x.value.as_str());
            assert_eq!(val("type"), Some("EW-GEN-CBL-29"));
            assert_eq!(
                val("part"),
                Some("EW-GEN-CBL-29"),
                "N-59: Cable type must name EW-GEN-CBL-29, not No part"
            );
        }
        other => panic!("not the Cable form: {other:?}"),
    }
    d.input(&key("escape"));
    shown(&mut d);

    // Undo -201B1's cable, make an own 3-core cable via New cable type…, apply on -201B1, and verify -201B2 opens
    // with that own cable named in Cable type.
    assert_eq!(
        d.shell_mut().dispatch("edit.undo", &serde_json::json!({})),
        Outcome::Done
    );
    assert_eq!(
        d.shell_mut()
            .dispatch("messages.show", &serde_json::json!({"on": true})),
        Outcome::Done
    );
    shown(&mut d);
    open_sensor_cable(&mut d, "-201B1");
    let new_entry = match d.shell_mut().dialog() {
        Some(Dialog::Form(f)) => f.fields[0].options[1].0.clone(),
        other => panic!("not the Cable form: {other:?}"),
    };
    d.shell_mut().set_form_field("part", &new_entry);
    shown(&mut d);
    fill(&mut d, "Manufacturer", "Example");
    fill(&mut d, "Part number", "OWN-SENS-3C");
    fill(&mut d, "Number of cores", "3");
    assert_eq!(
        d.shell_mut().dispatch(
            "parts.field",
            &serde_json::json!({"field": "cable.pe", "value": "false"})
        ),
        Outcome::Done
    );
    fill(&mut d, "Cross-section", "0.34");
    d.input(&click(d.find("Save").expect("Save")));
    shown(&mut d);
    match d.shell_mut().dialog() {
        Some(Dialog::Form(f)) => {
            let val = |n: &str| f.fields.iter().find(|x| x.name == n).map(|x| x.value.as_str());
            assert_eq!(val("part"), Some("OWN-SENS-3C"));
            assert_eq!(val("type"), Some("OWN-SENS-3C"));
        }
        other => panic!("not the Cable form after Save: {other:?}"),
    }
    d.input(&click(d.find("Apply").expect("Apply")));
    shown(&mut d);
    assert!(d.shell_mut().dialog().is_none(), "own cable applied on -201B1");
    open_sensor_cable(&mut d, "-201B2");
    match d.shell_mut().dialog() {
        Some(Dialog::Form(f)) => {
            let val = |n: &str| f.fields.iter().find(|x| x.name == n).map(|x| x.value.as_str());
            assert_eq!(val("type"), Some("OWN-SENS-3C"));
            assert_eq!(val("part"), Some("OWN-SENS-3C"));
        }
        other => panic!("not the Cable form on -201B2: {other:?}"),
    }

    // A cable with too few cores (EW-GEN-CBL-1: 3G1.5 has 2 non-PE cores) is greyed on 3 non-PE wires AND refused by
    // Apply with the exact same sentence when its number is typed.
    let tmp2 = Tmp::new();
    let mut d2 = new_project(&tmp2);
    let pixel = crate::wires_and_cables::named_wires(&mut d2, &["L1", "L2", "L3"]);
    for (i, mods) in [
        egui::Modifiers::NONE,
        egui::Modifiers::SHIFT,
        egui::Modifiers::SHIFT,
    ]
    .into_iter()
    .enumerate()
    {
        let at = crate::wires_and_cables::on_wire(&mut d2, &pixel, i);
        d2.input(&Input::Hover { at });
        d2.input(&Input::Click {
            at,
            button: egui::PointerButton::Primary,
            mods,
        });
        d2.settle();
    }
    d2.input(&click(d2.find("Cable").expect("Cable")));
    shown(&mut d2);
    match d2.shell_mut().dialog().cloned() {
        Some(Dialog::Form(f)) => {
            let part = f.fields.iter().find(|x| x.name == "part").expect("part field");
            let c1 = part
                .options
                .iter()
                .find(|(v, _)| v.ends_with(":EW-GEN-CBL-1") || v == "EW-GEN-CBL-1")
                .expect("EW-GEN-CBL-1 in list");
            assert!(
                d2.shell_mut().form_option_disabled(&f, "part", &c1.0),
                "EW-GEN-CBL-1 must be greyed on 3 non-PE wires"
            );
            assert!(
                c1.1.contains("2 cores available, 3 needed"),
                "list reason: {}",
                c1.1
            );
        }
        other => panic!("not the Cable form: {other:?}"),
    }
    d2.shell_mut().set_form_field("type", "EW-GEN-CBL-1");
    shown(&mut d2);
    d2.input(&click(d2.find("Apply").expect("Apply")));
    shown(&mut d2);
    match d2.shell_mut().dialog() {
        Some(Dialog::Form(f)) => {
            let err = f
                .error
                .as_ref()
                .and_then(ew_viewmodel::strings::Kept::words)
                .unwrap_or_default();
            assert!(
                err.contains("No core is free for") && err.contains("green-yellow"),
                "Apply must refuse with rule 7's sentence naming the wire: {err}"
            );
        }
        other => panic!("Apply should have refused EW-GEN-CBL-1: {other:?}"),
    }
    // An own cable with too few cores made via New cable type… follows the same rule: greyed in the list and refused
    // by rule 7's sentence at typing and Apply.
    let new_entry2 = match d2.shell_mut().dialog() {
        Some(Dialog::Form(f)) => f.fields[0].options[1].0.clone(),
        other => panic!("not the Cable form: {other:?}"),
    };
    d2.shell_mut().set_form_field("part", &new_entry2);
    shown(&mut d2);
    fill(&mut d2, "Manufacturer", "Example");
    fill(&mut d2, "Part number", "OWN-2C-UNFIT");
    fill(&mut d2, "Number of cores", "2");
    assert_eq!(
        d2.shell_mut().dispatch(
            "parts.field",
            &serde_json::json!({"field": "cable.pe", "value": "false"})
        ),
        Outcome::Done
    );
    fill(&mut d2, "Cross-section", "1.5");
    d2.input(&click(d2.find("Save").expect("Save")));
    shown(&mut d2);
    match d2.shell_mut().dialog().cloned() {
        Some(Dialog::Form(f)) => {
            let part = f.fields.iter().find(|x| x.name == "part").expect("part field");
            assert!(
                d2.shell_mut().form_option_disabled(&f, "part", &part.value),
                "unfit own cable must stay greyed: {}",
                part.value
            );
            let err = f
                .error
                .as_ref()
                .and_then(ew_viewmodel::strings::Kept::words)
                .unwrap_or_default();
            assert!(
                err.contains("No core is free for") && err.contains("All 2 cores of this type are in use"),
                "typing must show rule 7's sentence: {err}"
            );
        }
        other => panic!("not the Cable form after Save: {other:?}"),
    }
    d2.input(&click(d2.find("Apply").expect("Apply")));
    shown(&mut d2);
    match d2.shell_mut().dialog() {
        Some(Dialog::Form(f)) => {
            let err = f
                .error
                .as_ref()
                .and_then(ew_viewmodel::strings::Kept::words)
                .unwrap_or_default();
            assert!(
                err.contains("No core is free for") && err.contains("All 2 cores of this type are in use"),
                "Apply must refuse with rule 7's sentence: {err}"
            );
        }
        other => panic!("Apply should have refused OWN-2C-UNFIT: {other:?}"),
    }
    d2.shell_mut().shutdown();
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
