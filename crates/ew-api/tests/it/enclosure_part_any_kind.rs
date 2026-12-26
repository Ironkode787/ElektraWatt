// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A part of the project with an enclosure section is offered for an enclosure whatever its kind, as the command
//! that makes the enclosure takes it (a parts import that named no kind gave `device`, and Enclosure…
//! refused the part as not on offer); and a cabinet, its plate and a cable take a part of their own kind only.

use crate::common;
use ew_api::{AnyCommand, AssignMode, PartPick, PartTarget};
use ew_schema::{LibDocument, PartKind};
use serde_json::json;

/// A cabinet, its plate and a cable take a part of their own kind only (doc 12 §3.1): the part dialog greys a cable's
/// row for the cabinet -UC1, a cabinet's for its plate and a breaker's for a cable, and `part.assign` refuses each in
/// the same sentence. Before, any part stood there, and Replace gave the cabinet a cable.
#[test]
fn a_cabinet_its_plate_and_a_cable_take_a_part_of_their_own_kind_only() {
    let mut s = common::sample();
    let held = |s: &ew_api::Session, number: &str| {
        (s.query().parts().iter())
            .find(|(_, c)| c.item.part_number.as_str() == number)
            .map(|(id, _)| id.as_uuid())
            .unwrap_or_else(|| panic!("the sample holds {number}"))
    };
    let plate = (s.query().table::<ew_schema::MountingSurface>().iter())
        .find_map(|(_, m)| m.device)
        .expect("the plate's device")
        .as_uuid();
    let cases = [
        (
            s.resolve_reference("tag:-UC1").expect("-UC1"),
            "EW-GEN-CBL-2",
            "-UC1 can only have an enclosure",
        ),
        (plate, "EW-GEN-ENC-1", "-UC1-U1 can only have a mounting plate"),
        (
            s.resolve_reference("tag:-101W1").expect("-101W1"),
            "EW-GEN-MCB-1",
            "-101W1 can only have a cable",
        ),
    ];
    for (device, number, takes) in cases {
        let said = format!("A part of another kind: {takes}");
        let part = held(&s, number);
        let target = PartTarget::Devices {
            devices: vec![device],
            mode: AssignMode::Own,
        };
        let row = s.own_kind_text(&target, &PartPick::Held(part));
        assert_eq!(row.map(|t| t.english()), Some(said.clone()), "{number}");
        let cmd = AnyCommand {
            name: "part.assign".into(),
            params: json!({"devices": [device], "part": part, "mode": "replace"}),
        };
        match s.execute(&cmd) {
            Err(e) => assert!(e.to_string().contains(&said), "{number}: {e}"),
            Ok(_) => panic!("{number} stood there"),
        }
    }
    // Its own kind stands: the cabinet's own part again, by its section too.
    let enclosure = held(&s, "EW-GEN-ENC-1");
    let uc1 = s.resolve_reference("tag:-UC1").expect("-UC1");
    let target = PartTarget::Devices {
        devices: vec![uc1],
        mode: AssignMode::Own,
    };
    assert_eq!(s.own_kind_text(&target, &PartPick::Held(enclosure)), None);
}

#[test]
fn a_part_with_an_enclosure_section_and_no_enclosure_kind_is_offered() {
    let (project, records, mut lib) = common::sample_records();
    let mut changed = 0;
    for doc in &mut lib {
        if let LibDocument::Part(copy) = doc
            && copy.item.sections.enclosure.is_some()
        {
            copy.item.kind = PartKind::Device;
            changed += 1;
        }
    }
    assert!(changed > 0, "the sample holds an enclosure part");
    let s = common::session_of(project, records, lib);
    let offers = s.layout_part_offers("enclosure");
    assert!(
        offers
            .iter()
            .any(|o| o.copies.is_empty() && o.sections.enclosure.is_some()),
        "the project's part is offered: {:?}",
        offers.iter().map(|o| &o.number).collect::<Vec<_>>()
    );
}
