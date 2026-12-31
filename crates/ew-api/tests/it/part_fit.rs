// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What fits -102F1 of the sample (doc 07 §4.3 "What fits"): its own breaker fits; a breaker whose clamps take too small
//! a wire, one without the pins it has wired, and one of another kind do not, each with its sentence.

use crate::common;
use crate::joined_contacts::{drawn, place};
use crate::pins_of_a_part::{connect, lamp, relay_part};
use crate::qet_elements::{choose, functions, offer};

use ew_derive::{ContactMisfit, Misfit, fit_report};
use ew_ids::Id;
use ew_schema::{CpData, Device, KeyedList, LibRef, Part};
use serde_json::json;

const NC: &str = "ew.fn.contact-nc";

/// The part's CP pattern with `edit` applied to each CP.
fn pattern(part: &Part, edit: impl Fn(&mut CpData)) -> KeyedList<CpData> {
    let cps: Vec<CpData> = part
        .cp_pattern
        .iter()
        .cloned()
        .map(|mut cp| {
            edit(&mut cp);
            cp
        })
        .collect();
    KeyedList::from_vec(cps).unwrap()
}

#[test]
fn the_reasons_a_part_does_not_fit_102f1() {
    let s = common::sample();
    let device = s.resolve_reference("tag:-102F1").expect("-102F1");
    let q = s.query();
    let id: Id<Device> = Id::from_uuid(device);
    let held = |r: &LibRef| {
        let copy = ew_ids::v5::lib_copy_id(r.library.as_uuid(), r.item.as_uuid());
        q.fndefs().get(copy).map(|c| c.item.clone())
    };
    let own: Part = q
        .parts()
        .iter()
        .find(|(_, c)| c.item.part_number.as_str() == "EW-GEN-MCB-1")
        .map(|(_, c)| c.item.clone())
        .expect("the breaker");
    assert_eq!(
        fit_report(&q, id, &own, true, &held).0,
        None,
        "its own breaker fits"
    );
    // Its clamps have sizes; the same breaker without them fits, and says that its clamp sizes are not given.
    assert_eq!(fit_report(&q, id, &own, true, &|_| None), (None, false));
    let mut bare = own.clone();
    bare.cp_pattern = pattern(&own, |cp| {
        cp.csa_min = None;
        cp.csa_max = None;
    });
    assert_eq!(fit_report(&q, id, &bare, true, &|_| None), (None, true));
    // A part of another kind names both kinds.
    let contactor: Part = q
        .parts()
        .iter()
        .find(|(_, c)| c.item.part_number.as_str() == "EW-GEN-CON-1")
        .map(|(_, c)| c.item.clone())
        .expect("the contactor");
    let Some(m @ Misfit::Function { .. }) = fit_report(&q, id, &contactor, false, &held).0 else {
        panic!("another kind")
    };
    let text = s.misfit_text(device, &m).english();
    assert_eq!(text, "A part of another kind: A1A2 coil, not 1P MCB");
    // Clamps that take 0.1 to 0.2 mm² only: a wire on the first wired pin is larger.
    let mut small = own.clone();
    small.cp_pattern = pattern(&own, |cp| {
        cp.csa_min = Some("0.1".parse().unwrap());
        cp.csa_max = Some("0.2".parse().unwrap());
    });
    assert!(
        !fit_report(&q, id, &small, true, &|_| None).1,
        "its clamps have sizes"
    );
    let Some(m @ Misfit::ClampTooSmall { .. }) = fit_report(&q, id, &small, true, &held).0 else {
        panic!("a clamp too small")
    };
    let text = s.misfit_text(device, &m).english();
    assert!(
        text.starts_with("Clamp ") && text.contains(" is for 0.1 to 0.2 mm², but wire "),
        "{text}"
    );
    // Both its pins are wired: a breaker without the one says so of it, one without either names both at once.
    let without = |gone: &[&str]| {
        let mut other = own.clone();
        other.cp_pattern = pattern(&own, |cp| {
            if gone.contains(&cp.designation.as_str()) {
                cp.designation = format!("X{}", cp.designation.as_str()).parse().unwrap();
            }
        });
        let m = fit_report(&q, id, &other, true, &held).0.expect("a pin it lacks");
        assert!(
            matches!(&m, Misfit::Contacts(c) if c.iter().all(|c| matches!(c, ContactMisfit::MissingPin { .. })))
        );
        s.misfit_text(device, &m).english()
    };
    assert_eq!(without(&["2"]), "It has no pin 2, but -102F1:2 is wired");
    assert_eq!(
        without(&["1", "2"]),
        "It has no pins 1 and 2, which are wired on -102F1."
    );
}

/// The part dialog judges every device it chooses for (doc 07 §4.3): the one-pole breaker offered to -102F1 and the
/// two-pole -101F1 fits the first and not the second, so it does not fit and says for how many and names the first it
/// does not fit; "Only parts that fit" keeps it, since it fits one, and hides a part of another kind, which fits none.
#[test]
fn an_offer_for_several_devices_is_judged_on_each() {
    use ew_api::{OfferView, PartOfferQuery};
    let s = common::sample();
    let one = s.resolve_reference("tag:-102F1").expect("-102F1");
    let two = s.resolve_reference("tag:-101F1").expect("-101F1");
    let query = |text: &str, fits_only: bool| PartOfferQuery {
        text: text.to_owned(),
        function: s.main_function(one).map(|f| f.0),
        devices: vec![one, two],
        fits_only,
        view: OfferView::All,
        ..PartOfferQuery::default()
    };
    let offers = s.part_offers(&query("EW-GEN-MCB-1", false));
    let offer = offers
        .iter()
        .find(|o| o.part_number == "EW-GEN-MCB-1")
        .expect("the one-pole breaker");
    let m = offer.misfit.as_ref().expect("it does not fit -101F1");
    assert_eq!((m.device, m.count, m.of), (two, 1, 2));
    let text = s.offer_misfit_text(m).english();
    assert!(
        text.starts_with("Does not fit 1 of 2, such as -101F1: It has no pins 3 and 4, "),
        "{text}"
    );
    // Offered to -102F1 alone it fits, its clamp sizes given.
    let alone = PartOfferQuery {
        devices: vec![one],
        ..query("EW-GEN-MCB-1", false)
    };
    let fits = s.part_offers(&alone);
    let offer = fits
        .iter()
        .find(|o| o.part_number == "EW-GEN-MCB-1")
        .expect("the breaker");
    assert!(offer.misfit.is_none() && !offer.clamps_unsized);
    // A terminal chosen with it is judged by its own function, not by the breaker's.
    let terminal = s.resolve_reference("tag:-X1021:1").expect("-X1021:1");
    let mixed = PartOfferQuery {
        devices: vec![one, terminal],
        ..query("EW-GEN-MCB-1", false)
    };
    let offers = s.part_offers(&mixed);
    let m = (offers.iter().find(|o| o.part_number == "EW-GEN-MCB-1"))
        .and_then(|o| o.misfit.as_ref())
        .expect("a breaker is no terminal");
    assert_eq!((m.device, m.count, m.of), (terminal, 1, 2));
    assert!(matches!(m.misfit, Misfit::Function { .. }), "{m:?}");
    let kept = s.part_offers(&query("EW-GEN-MCB-1", true));
    assert!(
        kept.iter().any(|o| o.part_number == "EW-GEN-MCB-1"),
        "it fits one of them"
    );
    let hidden = s.part_offers(&query("EW-GEN-CON-1", true));
    assert!(
        hidden.iter().all(|o| o.part_number != "EW-GEN-CON-1"),
        "a contactor fits neither"
    );
    // Cables have no function to fit: their wires say whether a cable part has cores for them, on each of several.
    let cables = ["tag:-101W1", "tag:-103W1"].map(|c| s.resolve_reference(c).expect(c));
    let query = PartOfferQuery {
        devices: cables.to_vec(),
        ..query("EW-GEN-CBL", false)
    };
    let offers = s.part_offers(&query);
    let why = |devices: &[ew_ids::Uuid], number: &str| {
        let target = ew_api::PartTarget::Devices {
            devices: devices.to_vec(),
            mode: ew_api::AssignMode::Own,
        };
        let offer = offers.iter().find(|o| o.part_number == number).expect(number);
        s.own_kind_text(&target, &offer.pick).map(|t| t.english())
    };
    let few = "2 cores available, 4 needed";
    for devices in [&cables[..1], &cables[..]] {
        assert_eq!(why(devices, "EW-GEN-CBL-15").as_deref(), Some(few), "{devices:?}");
    }
    assert_eq!(why(&cables[..1], "EW-GEN-CBL-17"), None, "its own part");
}

/// The part a device uses stands there: over every device of the sample, none of its wired pins or ports is said to be
/// missing from its own part. A valve terminal's supply ports 1, 3 and 5 stand on the supply plate drawn with it (doc 11
/// §3.2) and a station's bus pins A and B on its bus port, which no part's pins describe: they are no pins it lacks.
#[test]
fn the_part_in_use_fits_its_own_device() {
    let s = common::sample();
    let q = s.query();
    let held = |r: &LibRef| {
        let copy = ew_ids::v5::lib_copy_id(r.library.as_uuid(), r.item.as_uuid());
        q.fndefs().get(copy).map(|c| c.item.clone())
    };
    let misfits: Vec<String> = (q.devices().iter())
        .filter_map(|(id, _)| Some((id, ew_derive::main_part(&q, id)?)))
        .filter_map(|(id, part)| {
            let m = fit_report(&q, id, &part.item, true, &held).0?;
            Some(s.misfit_text(id.as_uuid(), &m).english())
        })
        .collect();
    assert!(misfits.is_empty(), "{misfits:#?}");
}

/// Choosing the part a device uses again changes nothing, so the plan names no other drawing: over every part of the
/// sample, on the first device that uses it. A valve terminal is drawn as its positions whichever terminal part it
/// uses (doc 11 §3.2), never with a symbol to place again.
#[test]
fn choosing_the_part_in_use_names_no_other_drawing() {
    use ew_api::{AssignMode, PartPick, PartTarget};
    let s = common::sample();
    let q = s.query();
    let mut first = std::collections::BTreeMap::new();
    for (id, d) in q.devices().iter() {
        if let Some(used) = d.parts.iter().find(|u| u.added.is_none()) {
            first.entry(used.part.copy).or_insert(id);
        }
    }
    let mut said = Vec::new();
    for (copy, device) in first {
        let target = PartTarget::Devices {
            devices: vec![device.as_uuid()],
            mode: AssignMode::Replace {
                from: copy.as_uuid(),
                added: None,
            },
        };
        let plan = s.replace_plan(
            &target,
            &PartPick::Held(copy.as_uuid()),
            false,
            &Default::default(),
        );
        if let Some(d) = plan.and_then(|p| p.drawn) {
            said.push(format!("{device}: {} / {}", d.now.english(), d.then.english()));
        }
    }
    assert!(said.is_empty(), "{said:#?}");
}

/// With several cables selected, `own_kind_stands` names all of them instead of the first alone.
#[test]
fn own_kind_stands_names_every_selected_cable() {
    use ew_api::{AssignMode, PartPick, PartTarget};
    let s = common::sample();
    let q = s.query();
    let cables: Vec<(ew_ids::Uuid, String)> = q
        .devices()
        .iter()
        .filter(|(_, d)| d.aspects.cable.is_some())
        .map(|(id, _)| (id.as_uuid(), ew_derive::short_tag(&q, id)))
        .take(2)
        .collect();
    assert_eq!(cables.len(), 2, "sample has at least two cables");
    let cable_part = q
        .parts()
        .iter()
        .find(|(_, c)| c.item.kind == ew_schema::PartKind::Cable)
        .map(|(id, _)| id.as_uuid())
        .expect("a cable part in sample");
    let target = PartTarget::Devices {
        devices: cables.iter().map(|(id, _)| *id).collect(),
        mode: AssignMode::Own,
    };
    let text = s
        .own_kind_stands(&target, &PartPick::Held(cable_part))
        .expect("kind_stands text")
        .english();
    assert!(
        text.contains(&cables[0].1) && text.contains(&cables[1].1),
        "{text}"
    );
}

/// `part_offers` (`uses_fit`) resolves function definitions held in the project when the library they came from is not
/// installed on this computer, instead of greying out fitting parts as missing a wired contact.
#[test]
fn part_offers_resolves_project_held_fndefs_not_in_installed_libraries() {
    use crate::pins_of_a_part::offered;
    use ew_api::{AssignMode, PartTarget};
    use ew_schema::{ContactKind, FnRole, LibDocument};

    let (project, records, mut lib) = common::sample_records();
    let s0 = common::session_of(project.clone(), records.clone(), lib.clone());
    let q = s0.query();
    let (dev, own_copy, contact_def) = q
        .devices()
        .iter()
        .find_map(|(d, dev)| {
            let own = dev.own_part()?;
            let copy = q.parts().get(own.part.copy)?;
            let f = q.idx().functions_of_device(d).find(|&f| {
                let Some(func) = q.functions().get(f) else {
                    return false;
                };
                let Some(def) = q.fndefs().get(func.def) else {
                    return false;
                };
                func.role != FnRole::Main
                    && matches!(
                        def.item.contact_kind,
                        ContactKind::No | ContactKind::Nc | ContactKind::Co
                    )
                    && !q.idx().connected_cps_of_function(f).is_empty()
            })?;
            let def = q.fndefs().get(q.functions().get(f)?.def)?;
            Some((d, (**copy).clone(), (**def).clone()))
        })
        .expect("a sample device with a wired contact");
    drop(q);
    drop(s0);

    let colleague = ew_ids::Uuid::from_u128(0xc011_ea90_0000_4000_8000_0000_0000_0077);
    let mut col_def = contact_def.clone();
    col_def.library_id = Id::from_uuid(colleague);
    col_def.id = ew_ids::v5::lib_copy_id(colleague, col_def.item_id.as_uuid());
    let mut col_doc = LibDocument::Fndef(col_def);
    let hash = ew_format::library_copy_hash(&col_doc).expect("hash");
    if let LibDocument::Fndef(ref mut c) = col_doc {
        c.sha256 = ew_schema::Sha256(hash);
    }
    lib.push(col_doc);

    let mut col_part = own_copy;
    col_part.library_id = Id::from_uuid(colleague);
    col_part.item_id = Id::from_uuid(ew_ids::Uuid::from_u128(0xc011_ea90_0000_4000_8000_0000_0000_0078));
    col_part.id = ew_ids::v5::lib_copy_id(colleague, col_part.item_id.as_uuid());
    col_part.item.part_number = "K-COL-FIT".parse().expect("ident");
    for entry in &mut col_part.item.function_template {
        if entry.fndef.library == contact_def.library_id && entry.fndef.item == contact_def.item_id {
            entry.fndef.library = Id::from_uuid(colleague);
        }
    }
    let mut part_doc = LibDocument::Part(col_part);
    let hash = ew_format::library_copy_hash(&part_doc).expect("hash");
    if let LibDocument::Part(ref mut c) = part_doc {
        c.sha256 = ew_schema::Sha256(hash);
    }
    lib.push(part_doc);

    let s = common::session_of(project, records, lib);
    let target = PartTarget::Devices {
        devices: vec![dev.as_uuid()],
        mode: AssignMode::Own,
    };
    assert_eq!(
        offered(&s, &target, "K-COL-FIT"),
        Ok(()),
        "uses_fit must resolve project-held FnDefs from q.fndefs()"
    );
}

/// A relay with a NC 31-32 wired at 31, and what each part says of it: one without the pin, one with the pin on a
/// changeover contact beside a free NC, one with the pin on its NC.
#[test]
fn a_wired_pin_on_a_contact_of_another_kind_is_said_so() {
    const CO: &str = "ew.fn.contact-co";
    const CO31: (&str, &[&str]) = (CO, &["31", "32", "34"]);
    let (mut s, k) = drawn();
    relay_part(&mut s, "K-NC", &[(NC, &["31", "32"])]);
    relay_part(&mut s, "K-21", &[(NC, &["21", "22"])]);
    relay_part(&mut s, "K-CO", &[CO31, (NC, &["21", "22"])]);
    relay_part(&mut s, "K-31", &[(NC, &["31", "32"])]);
    choose(&mut s, k, "K-NC");
    let (nc, _, _) = (functions(&s, k).into_iter())
        .find(|f| f.1.first().is_some_and(|p| p == "31"))
        .expect("the NC");
    let target = json!({"existing_function": {"function": nc.to_string()}});
    place(&mut s, "ew.iec.contact-nc@qet10", 30, &target);
    let to = lamp(&mut s, 70);
    connect(&mut s, (nc, 0), (to, 0));
    let said = |number: &str, tag: &str| {
        offer(&s, k, number).misfit.map(|m| {
            let text = s.misfit_text(k.as_uuid(), &m.misfit);
            ew_api::catalogue().text_or_english(&text, tag)
        })
    };
    let rows = [
        ("K-21", "en-GB", Some("It has no pin 31, but -1K1:31 is wired")),
        (
            "K-CO",
            "en-GB",
            Some(
                "Its pin 31 is on a changeover contact, and -1K1:31-32 is a normally closed contact. Take that \
                 contact off the page first, or choose a part with a normally closed contact 31-32.",
            ),
        ),
        (
            "K-CO",
            "nl-NL",
            Some(
                "Aansluiting 31 zit bij dit artikel op een wisselcontact, en -1K1:31-32 is een verbreekcontact. Haal \
                 dat contact eerst van de pagina, of kies een artikel met een verbreekcontact 31-32.",
            ),
        ),
        ("K-31", "en-GB", None),
    ];
    for (number, tag, expected) in rows {
        assert_eq!(said(number, tag).as_deref(), expected, "{number} {tag}");
    }
    // What the sentence asks: with the contact off the page, and its wire with it, the part stands.
    let rep = (s.query().idx().reps_of_function(nc).next()).expect("drawn");
    let wire = (s.query().connections().iter().next()).expect("the wire").0;
    common::run_cmd(
        &mut s,
        "edit.delete",
        json!({"targets": [
            {"kind": "representation", "id": rep.to_string()},
            {"kind": "connection", "id": wire.to_string()},
        ]}),
    );
    assert!(offer(&s, k, "K-CO").misfit.is_none());
}

/// When more than one wired contact stands in the way of a replacement part (as in Q1-2: an extra wired NO contact
/// and a wired NC contact whose pin sits on a changeover contact of the candidate), one reason names every blocking
/// contact in both English and Dutch, so the designer sees them all before taking contacts off the page.
#[test]
fn every_blocking_contact_is_named_in_one_reason() {
    const NO: &str = "ew.fn.contact-no";
    const CO: &str = "ew.fn.contact-co";
    let (mut s, k) = drawn();
    relay_part(
        &mut s,
        "RX-22",
        &[
            (NO, &["13", "14"]),
            (NO, &["23", "24"]),
            (NC, &["31", "32"]),
            (NC, &["41", "42"]),
        ],
    );
    relay_part(
        &mut s,
        "RX-21C",
        &[
            (NO, &["13", "14"]),
            (NC, &["21", "22"]),
            (CO, &["31", "32", "34"]),
        ],
    );
    relay_part(&mut s, "RX-10", &[(NO, &["13", "14"])]);
    choose(&mut s, k, "RX-22");
    let fn_of = |s: &ew_api::Session, pin: &str| {
        (functions(s, k).into_iter())
            .find(|f| f.1.first().is_some_and(|p| p == pin))
            .expect(pin)
            .0
    };
    let no1 = fn_of(&s, "13");
    let no2 = fn_of(&s, "23");
    let nc1 = fn_of(&s, "31");
    for (i, (sym, f)) in [
        ("ew.iec.contact-no@qet10", no1),
        ("ew.iec.contact-no@qet10", no2),
        ("ew.iec.contact-nc@qet10", nc1),
    ]
    .into_iter()
    .enumerate()
    {
        let target = json!({"existing_function": {"function": f.to_string()}});
        let x = 30 + (i as i64) * 30;
        place(&mut s, sym, x, &target);
        let to = lamp(&mut s, x + 15);
        connect(&mut s, (f, 0), (to, 0));
    }
    let said = |number: &str, tag: &str| {
        let m = offer(&s, k, number).misfit.expect("part does not fit");
        let text = s.misfit_text(k.as_uuid(), &m.misfit);
        ew_api::catalogue().text_or_english(&text, tag)
    };
    // Mixed blockers: NO 23-24 has no free NO, and NC 31-32 has pin 31 on a changeover contact.
    assert_eq!(
        said("RX-21C", "en-GB"),
        "It cannot take -1K1:23-24 (no free contact of the same kind) and 31-32 (pin 31 is on a changeover contact), which are wired."
    );
    assert_eq!(
        said("RX-21C", "nl-NL"),
        "Het kan niet overnemen wat bedraad is op -1K1:23-24 (geen vrij contact van dezelfde soort) en 31-32 (aansluiting 31 zit op een wisselcontact)."
    );
    // Two contacts both missing a free contact of their kind (NO 23-24 and NC 31-32 against RX-10).
    assert_eq!(
        said("RX-10", "en-GB"),
        "It has no free contacts of the same kind for -1K1:23-24 and 31-32, which are wired."
    );
    assert_eq!(
        said("RX-10", "nl-NL"),
        "Het heeft geen vrije contacten van dezelfde soort voor -1K1:23-24 en 31-32, die bedraad zijn."
    );
}
