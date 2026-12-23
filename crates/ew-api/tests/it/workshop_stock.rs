// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The workshop stock (doc 07 §2.5): a new project starts with the starter's ferrules and markers; `workshop.stock`
//! embeds what it carries once and refuses a part that is no wire, ferrule or marker; a wire without a part takes the
//! first stock wire part of its size and colour (`wire_part_of`); a wire part of another size is EW-MFG-022; Add the
//! generic stock adds the starter's ferrules and markers a stock lacks.

use crate::common;

use ew_api::{AnyCommand, Session};
use ew_derive::{PhysicalWiresOf, Q, WirePropsOf, wire_part_of};
use ew_ids::Id;
use ew_schema::{Csa, LibCopy, Part, PartKind};
use serde_json::{Value, json};

fn run(s: &mut Session, name: &str, params: Value) -> Result<ew_api::Receipt, ew_api::CmdError> {
    let cmd = AnyCommand {
        name: name.into(),
        params,
    };
    match s.execute(&cmd) {
        Err(ew_api::CmdError::NeedsPreview { .. }) => s.preview(&cmd).and_then(|p| s.commit(p)),
        other => other,
    }
}

/// The first wire of the sample (no cable's core) with a size in mm² and a colour: its carrier connection, size and
/// colour.
fn a_wire(q: &Q) -> (ew_derive::PotentialId, Id<ew_schema::Connection>, String, Value) {
    let partition = q.get::<ew_derive::PotentialPartition>(());
    for p in partition.potentials().map(|p| p.id) {
        let props = q.get::<WirePropsOf>(p);
        for w in q
            .get::<PhysicalWiresOf>(p)
            .wires
            .iter()
            .filter(|w| w.core.is_none())
        {
            let Some(e) = props.wires.get(&w.id) else { continue };
            if let (Some(Csa::Mm2(csa)), Some(colour)) = (e.csa.as_ref().map(|c| &c.value), &e.colour) {
                return (
                    p,
                    w.id,
                    csa.to_string(),
                    serde_json::to_value(&colour.value).unwrap(),
                );
            }
        }
    }
    panic!("the sample has a wire with a size and a colour")
}

/// A new project's stock is the starter's stock parts, each held: its wires, ferrules and ring lug, markers and glands, in
/// that order of kinds ([`ew_schema::STOCK_KINDS`]), within a kind in natural part-number order.
#[test]
fn a_new_project_starts_with_the_generic_stock() {
    let s = common::new_project(11);
    let q = s.query();
    let numbers: Vec<(String, PartKind)> = q
        .project()
        .settings
        .workshop
        .stock
        .iter()
        .map(|r| {
            let c: &LibCopy<Part> = q.parts().get(r.copy).expect("a held stock part");
            (c.item.part_number.as_str().to_owned(), c.item.kind.clone())
        })
        .collect();
    let rank = |k: &PartKind| ew_schema::STOCK_KINDS.iter().position(|s| s == k);
    assert!(numbers.iter().all(|n| rank(&n.1).is_some()), "{numbers:?}");
    assert!(
        numbers.windows(2).all(|w| rank(&w[0].1) <= rank(&w[1].1)),
        "{numbers:?}"
    );
    assert_eq!(numbers.first().map(|n| &n.1), Some(&PartKind::Wire));
    for held in [
        "EW-GEN-WIRE-2.5-GNYE",
        "EW-GEN-FER-2X1.5",
        "EW-GEN-LUG-2.5-M6",
        "EW-GEN-MRK-2",
        "EW-GEN-MRK-4",
    ] {
        assert!(numbers.iter().any(|n| n.0 == held), "{held}: {numbers:?}");
    }
}

/// A cable's core is cut with its cable: it takes no wire part of the stock, though the stock holds one of its size and
/// colour (the sample's -101W1 BK, 2.5 mm², beside EW-GEN-WIRE-2.5-BK), while the wires of that size and colour do.
#[test]
fn a_cable_core_takes_no_wire_part_of_the_stock() {
    let s = common::sample();
    let q = s.query();
    let records = q.get::<ew_derive::WireRecordSet>(());
    let part_number = |r: &ew_derive::WireRecord| {
        r.wire_part
            .as_ref()
            .and_then(|p| q.parts().get(p.copy))
            .map(|c| c.item.part_number.as_str().to_owned())
    };
    let cores: Vec<&ew_derive::WireRecord> = records.iter().filter(|r| r.wire.core.is_some()).collect();
    assert!(!cores.is_empty(), "the sample's cables have cores");
    assert!(
        cores.iter().all(|r| r.wire_part.is_none()),
        "a core takes no wire part"
    );
    assert!(
        records
            .iter()
            .any(|r| r.wire.core.is_none() && part_number(r).as_deref() == Some("EW-GEN-WIRE-2.5-BK")),
        "a wire of 2.5 mm² BK takes the stock's"
    );
}

/// A wire takes the first stock wire part of its size and colour; the stock command embeds its copy once and refuses
/// a part that is no wire, ferrule or marker; a wire part of another size given to the wire is EW-MFG-022.
#[test]
fn a_wire_takes_its_stock_part_and_a_part_of_another_size_is_reported() {
    let mut s = common::sample();
    let (p, wire, csa, colour) = a_wire(&s.query());
    let (other, other_doc) = common::wire_part(0x7101, "WIRE-OTHER", "16", &colour);
    let (fits, fits_doc) = common::wire_part(0x7102, "WIRE-FITS", &csa, &colour);
    let stock = json!([{"copy": other.to_string()}, {"copy": fits.to_string()}]);
    run(
        &mut s,
        "workshop.stock",
        json!({"stock": stock, "copies": [other_doc.clone(), fits_doc.clone()]}),
    )
    .expect("workshop.stock");
    let held = |s: &Session| s.query().parts().iter().filter(|(id, _)| *id == fits).count();
    assert_eq!(held(&s), 1);
    {
        let q = s.query();
        let props = q.get::<WirePropsOf>(p);
        assert_eq!(
            wire_part_of(&q, props.wires.get(&wire).expect("its props")).map(|r| r.copy),
            Some(fits)
        );
        // The wire's record, which the wire list, its exports and the SQL view read, names the same part.
        let records = q.get::<ew_derive::WireRecordSet>(());
        let record = records.iter().find(|r| r.wire.id == wire).expect("its record");
        assert_eq!(record.wire_part.as_ref().map(|r| r.copy), Some(fits));
    }
    // The same copies again: reused, not embedded twice; the stock in another order.
    let again = json!([{"copy": fits.to_string()}, {"copy": other.to_string()}]);
    run(
        &mut s,
        "workshop.stock",
        json!({"stock": again, "copies": [other_doc, fits_doc]}),
    )
    .expect("again");
    assert_eq!(held(&s), 1);
    // A part that is no wire, ferrule or marker.
    let breaker = s
        .query()
        .parts()
        .iter()
        .find(|(_, c)| c.item.part_number.as_str() == "EW-GEN-MCB-1")
        .map(|(id, _)| id)
        .expect("the breaker");
    let refused = run(
        &mut s,
        "workshop.stock",
        json!({"stock": [{"copy": breaker.to_string()}]}),
    )
    .unwrap_err();
    assert!(
        refused
            .to_string()
            .contains("is no wire, ferrule, marker or cable gland"),
        "{refused}"
    );
    // The wire given the 16 mm² part.
    let none = |s: &Session| {
        let q = s.query();
        ew_checks::run(&q, &ew_checks::FULL, ew_checks::CheckMode::Online)
            .findings
            .into_iter()
            .filter(|f| f.rule == "EW-MFG-022")
            .count()
    };
    assert_eq!(none(&s), 0, "silent on the sample");
    run(
        &mut s,
        "fields.set",
        json!({"kind": "connection", "targets": [wire.to_string()], "path": "overrides.wire_part",
               "value": {"copy": other.to_string()}}),
    )
    .expect("the wire's part");
    assert_eq!(none(&s), 1);
    // The wire's size is a measured value (`DECIMAL`): Dutch writes its comma where the project sets no separator, and
    // a project that sets the comma has it in English too (the sample sets the point).
    assert!(
        csa.contains('.'),
        "the sample's wire has a size with decimals: {csa}"
    );
    let q = s.query();
    let mut found = ew_checks::run(&q, &ew_checks::FULL, ew_checks::CheckMode::Online)
        .findings
        .into_iter()
        .find(|f| f.rule == "EW-MFG-022")
        .expect("the finding");
    let comma = format!("{} mm²", csa.replace('.', ","));
    found.decimal_comma = None;
    let dutch = ew_checks::messages::render(&found, "nl-NL");
    assert!(dutch.contains(&comma), "{dutch}");
    found.decimal_comma = Some(true);
    let english = ew_checks::messages::render(&found, "en-GB");
    assert!(english.contains(&comma), "{english}");
}

/// What the cut list cuts to: a length sets it, a command without it keeps it, and `null` (an empty
/// Cut to) clears it, so the 5 mm of an unset increment holds again.
#[test]
fn an_empty_cut_to_clears_the_cut_increment() {
    let mut s = common::sample();
    let stock = serde_json::to_value(&s.query().project().settings.workshop.stock).unwrap();
    let cut = |s: &Session| s.query().project().settings.workshop.cut_increment;
    run(
        &mut s,
        "workshop.stock",
        json!({"stock": stock, "cut_increment": 10_000_000}),
    )
    .expect("cut to 10 mm");
    assert_eq!(cut(&s), Some(ew_units::Nm::from_mm(10)));
    run(&mut s, "workshop.stock", json!({"stock": [], "copies": []}))
        .expect("a stock without the cut increment");
    assert_eq!(cut(&s), Some(ew_units::Nm::from_mm(10)), "absent: it stays");
    run(
        &mut s,
        "workshop.stock",
        json!({"stock": stock, "cut_increment": null}),
    )
    .expect("Cut to emptied");
    assert_eq!(cut(&s), None);
}

/// Add the generic stock: a project without stock gets the starter's stock parts; a project that holds them all is
/// offered nothing; one of its own stock parts stays first, the starter's wires after it.
#[test]
fn add_the_generic_stock_adds_what_the_stock_lacks_after_its_own() {
    let mut s = common::sample();
    assert!(
        s.add_generic_stock_command().is_none(),
        "the sample holds the generic stock"
    );
    let (_, _, _, colour) = a_wire(&s.query());
    let (own, own_doc) = common::wire_part(0x7103, "WIRE-OWN", "1.5", &colour);
    run(
        &mut s,
        "workshop.stock",
        json!({"stock": [{"copy": own.to_string()}], "copies": [own_doc]}),
    )
    .expect("a stock of one wire part");
    let cmd = s
        .add_generic_stock_command()
        .expect("the generic stock is missing");
    let cmd = AnyCommand::of(&cmd).unwrap();
    run(&mut s, &cmd.name, cmd.params).expect("add the generic stock");
    let q = s.query();
    let stock = &q.project().settings.workshop.stock;
    assert_eq!(stock.first().map(|r| r.copy), Some(own));
    let number = |i: usize| {
        let c: &LibCopy<Part> = q.parts().get(stock[i].copy).expect("a held stock part");
        c.item.part_number.as_str().to_owned()
    };
    assert!(number(1).starts_with("EW-GEN-WIRE-"), "{}", number(1));
    drop(q);
    assert!(s.add_generic_stock_command().is_none());
}

/// EW-MFG-023: wires of a size and a colour no wire part of the stock has are one finding for the project that names
/// what is missing and counts the wires, in Dutch with its comma. Add the generic stock mends it where that has the
/// wire; for a colour it does not have the mend opens the stock.
#[test]
fn a_wire_without_a_part_is_said_with_the_mend_that_helps() {
    let mut s = common::sample();
    let found = |s: &Session| {
        let report = s.check(s.online_scheme(), ew_checks::CheckMode::Online);
        (report.findings.iter()).find(|f| f.rule == "EW-MFG-023").cloned()
    };
    assert!(found(&s).is_none(), "every wire of the sample has its part");
    // The stock of a project from before the white wire was in it.
    let (white, stock) = {
        let q = s.query();
        let white = (q.parts().iter())
            .find(|(_, c)| c.item.part_number.as_str() == "EW-GEN-WIRE-0.75-WH")
            .map(|(id, _)| id)
            .expect("the white wire");
        let stock: Vec<Value> = (q.project().settings.workshop.stock.iter())
            .filter(|r| r.copy != white)
            .map(|r| json!({"copy": r.copy.to_string()}))
            .collect();
        (white, stock)
    };
    run(&mut s, "workshop.stock", json!({ "stock": stock })).expect("a stock without white");
    let f = found(&s).expect("the finding");
    let wires = f.targets.len();
    assert!(wires > 1);
    assert_eq!(
        f.message(),
        format!(
            "The workshop stock has no wire of 0.75 mm² WH, so the wire, cut and order lists name no part for {wires} \
             wires."
        )
    );
    let mut dutch = f.clone();
    dutch.decimal_comma = None;
    let dutch = ew_checks::messages::render(&dutch, "nl-NL");
    assert!(dutch.contains("0,75 mm² WH"), "{dutch}");
    let fix = |f: &ew_checks::Finding| f.fix.as_ref().map(|q| q.command.clone());
    assert_eq!(fix(&f).as_deref(), Some("workshop.add_generic"));
    let cmd = AnyCommand::of(&s.add_generic_stock_command().expect("white is missing")).unwrap();
    run(&mut s, &cmd.name, cmd.params).expect("add the generic stock");
    assert!(found(&s).is_none(), "its mend mends it");
    assert!(
        s.query()
            .project()
            .settings
            .workshop
            .stock
            .iter()
            .any(|r| r.copy == white),
        "the white wire is back"
    );
    // A colour the starter has no wire of.
    let (_, wire, _, _) = a_wire(&s.query());
    run(
        &mut s,
        "fields.set",
        json!({"kind": "connection", "targets": [wire.to_string()], "path": "overrides.colour", "value": ["TQ"]}),
    )
    .expect("a turquoise wire");
    let f = found(&s).expect("the finding");
    assert_eq!(f.targets.len(), 1);
    assert!(
        f.message().contains("TQ") && f.message().contains("1 wire."),
        "{}",
        f.message()
    );
    assert_eq!(fix(&f).as_deref(), Some("parts.stock"));
}
