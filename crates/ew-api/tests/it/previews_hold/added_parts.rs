// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The added parts of the devices whose part is replaced (doc 07 §5.11), audited as the module above says: each is a
//! row of the part dialog with its Take off box, which starts ticked only where the part replaced names it under Goes
//! with it and the new part does not, and a device where a function of it is drawn keeps it. On the sample with three
//! contactors of the test's own drawn by their coils on a page of their own, each with his own contactor OWN-CON-A,
//! which names his auxiliary block OWN-AUX-11 under Goes with it, and that block added; his contactor OWN-CON-B names
//! nothing.

use super::*;

use ew_api::Origin;
use ew_schema::Kind;

/// The grid step of the sample's schematic pages.
const STEP: i64 = 7_937_500;

/// The sample with the three contactors, their IDs, and the copies of OWN-AUX-11, OWN-CON-A and OWN-CON-B; with
/// `drawn`, the block's NO contact of the third is drawn on their page.
fn contactors(drawn: bool) -> (Session, Vec<Uuid>, [Uuid; 3]) {
    let mut s = common::sample();
    let (aux, aux_doc) = own_part(&s, "EW-GEN-CON-1", "OWN-AUX-11", |d| {
        let mut entry = d["function_template"][1].clone();
        entry["cps"] = json!([0, 1]);
        d["function_template"] = json!([entry]);
        d["cp_pattern"] = json!([
            {"idx": 0, "designation": "13", "max_conductors": 2},
            {"idx": 1, "designation": "14", "max_conductors": 2}
        ]);
        d["mech"]["width"] = json!(9_000_000);
        d["description"] = json!({"en": "Auxiliary contact block, 1 NO"});
    });
    let goes_with = json!([{"part": {"library": aux_doc["library_id"], "item": aux_doc["item_id"],
        "version_req": "^0.1"}, "qty": "1", "per": "unit"}]);
    let (a, a_doc) = own_part(&s, "EW-GEN-CON-1", "OWN-CON-A", |d| d["accessories"] = goes_with);
    let (b, b_doc) = own_part(&s, "EW-GEN-CON-1", "OWN-CON-B", |_| {});
    embed(&mut s, vec![aux_doc, a_doc, b_doc]);
    let first = common::first_page(&s);
    let page = (common::run_cmd(
        &mut s,
        "page.create",
        json!({"kind": "multi_line", "after": first.to_string()}),
    ))
    .outcome
    .primary
    .expect("the new page")
    .1
    .as_uuid();
    let place = |s: &mut Session, key: &str, x: i64, target: Value| -> ew_api::Receipt {
        let symbol = s.starter_symbol_copy(key).expect("a starter symbol");
        let copies = s.starter_embed(key).map_or_else(Vec::new, |c| c.copies);
        common::run_cmd(
            s,
            "device.place",
            json!({"page": page.to_string(), "symbol": symbol.to_string(), "pos": [x * STEP, 12 * STEP],
                "target": target, "copies": copies}),
        )
    };
    let mut devices = Vec::new();
    for x in [10, 20, 30] {
        let r = place(
            &mut s,
            "ew.iec.coil@qet10",
            x,
            json!({"new_device": {"letter": "K"}}),
        );
        let device = (r.created.iter())
            .find(|k| k.0 == Kind::Device)
            .expect("a new device")
            .1
            .as_uuid();
        common::run_cmd(
            &mut s,
            "part.assign",
            json!({"devices": [device.to_string()], "part": a.to_string(), "mode": "replace"}),
        );
        common::run_cmd(
            &mut s,
            "part.assign",
            json!({"devices": [device.to_string()], "part": aux.to_string()}),
        );
        devices.push(device);
    }
    if drawn {
        let contact = block_functions(&s, devices[2])[0];
        place(
            &mut s,
            "ew.iec.contact-no@qet10",
            30,
            json!({"existing_function": {"function": contact.to_string()}}),
        );
    }
    (s, devices, [aux, a, b])
}

/// The functions of `device`'s added part 1, in ID order.
fn block_functions(s: &Session, device: Uuid) -> Vec<Uuid> {
    let q = s.query();
    let mut out: Vec<Uuid> = (q.idx().functions_of_device(Id::from_uuid(device)))
        .filter(|f| q.functions().get(*f).is_some_and(|x| x.added == Some(1)))
        .map(|f| f.as_uuid())
        .collect();
    out.sort();
    out
}

/// `device`'s part uses: (copy, number).
fn uses(s: &Session, device: Uuid) -> Vec<(Uuid, Option<u16>)> {
    (s.query()
        .devices()
        .get(Id::from_uuid(device))
        .expect("the device")
        .parts
        .iter())
    .map(|u| (u.part.copy.as_uuid(), u.added))
    .collect()
}

/// The keys of a row's line and of its why.
fn keys(row: &ew_api::part_replace::AddedRow) -> (&str, Option<&str>) {
    (row.line.key(), row.why.as_ref().map(ew_api::Text::key))
}

/// Replace part… on one contactor: the block's box starts ticked where the part replaced names it under Goes with it
/// and the new part does not (OWN-CON-A by OWN-CON-B), and clear where the new part names it (B by A) or neither does
/// (B by the starter contactor); ticked, the block goes with its NO contact, which is not drawn, and one Undo brings
/// back both the part and the block; cleared, it stays; a block whose contact is drawn cannot be taken off, and a
/// script that names it is refused whole.
#[test]
fn the_part_dialog_asks_about_each_added_part() {
    let mut audits = Vec::new();
    let replace = |from: Uuid, devices: Vec<Uuid>| PartTarget::Devices {
        devices,
        mode: AssignMode::Replace { from, added: None },
    };

    // A by B: ticked as it starts; the step takes the block off with its contact, one Undo brings both back.
    let (mut s, k, [aux, a, b]) = contactors(false);
    let before = uses(&s, k[0]);
    let target = replace(a, vec![k[0]]);
    let plan = s
        .replace_plan(&target, &PartPick::Held(b), false, &BTreeMap::new())
        .expect("a plan");
    let row = plan.added.first().expect("the block's row");
    assert!(row.off && row.can, "it starts ticked: {}", row.line.english());
    assert_eq!(
        keys(row),
        ("replace-added-off-one", Some("replace-added-came-with"))
    );
    let a1 = audit_replace_with(
        &mut s,
        "the old part names the block, the new not",
        &target,
        &PartPick::Held(b),
        false,
        &BTreeMap::new(),
    );
    assert!(
        !uses(&s, k[0]).iter().any(|(c, _)| *c == aux),
        "the block is gone"
    );
    assert!(block_functions(&s, k[0]).is_empty(), "with its contact");
    s.undo(&Origin::Gui).expect("undo");
    assert_eq!(
        uses(&s, k[0]),
        before,
        "one Undo brings back the part and the block"
    );
    assert_eq!(block_functions(&s, k[0]).len(), 1, "and its contact");
    audits.push(a1);

    // A by B, the box cleared: the block stays, and the line says to check that it fits.
    let (mut s, k, [aux, a, b]) = contactors(false);
    let target = replace(a, vec![k[0]]);
    let chosen = BTreeMap::from([(aux, false)]);
    let plan = s
        .replace_plan(&target, &PartPick::Held(b), false, &chosen)
        .expect("a plan");
    assert_eq!(
        keys(&plan.added[0]),
        ("replace-added-stays", Some("replace-added-came-with-check"))
    );
    audits.push(audit_replace_with(
        &mut s,
        "the box cleared",
        &target,
        &PartPick::Held(b),
        false,
        &chosen,
    ));

    // B by A, and B by the starter contactor: the box starts clear.
    for (case, why) in [
        ("the new part names the block", "replace-added-named"),
        ("neither part names the block", "replace-added-unnamed"),
    ] {
        let (mut s, k, [_, a, b]) = contactors(false);
        common::run_cmd(
            &mut s,
            "part.assign",
            json!({"devices": [k[0].to_string()], "part": b.to_string(), "mode": "replace",
                "from": a.to_string()}),
        );
        let pick = if why == "replace-added-named" {
            PartPick::Held(a)
        } else {
            PartPick::Held(held(&s, "EW-GEN-CON-1"))
        };
        let target = replace(b, vec![k[0]]);
        let plan = s
            .replace_plan(&target, &pick, false, &BTreeMap::new())
            .expect("a plan");
        let row = &plan.added[0];
        assert!(!row.off, "{case}: it starts clear");
        assert_eq!(keys(row), ("replace-added-stays", Some(why)), "{case}");
        audits.push(audit_replace_with(
            &mut s,
            case,
            &target,
            &pick,
            false,
            &BTreeMap::new(),
        ));
    }

    // A block whose contact is drawn: its box cannot be ticked, the line says why, and a script that names it in
    // `take_off` is refused whole.
    let (mut s, k, [_, a, b]) = contactors(true);
    let target = replace(a, vec![k[2]]);
    let plan = s
        .replace_plan(&target, &PartPick::Held(b), false, &BTreeMap::new())
        .expect("a plan");
    let row = &plan.added[0];
    assert!(!row.can && !row.off && row.taken.is_empty(), "{row:?}");
    assert_eq!(
        row.held.iter().map(ew_api::Text::key).collect::<Vec<_>>(),
        ["replace-added-held-drawn"]
    );
    let before = uses(&s, k[2]);
    let refused = s.execute(&AnyCommand {
        name: "part.assign".into(),
        params: json!({"devices": [k[2].to_string()], "part": b.to_string(), "mode": "replace",
            "from": a.to_string(), "take_off": [{"device": k[2].to_string(), "added": 1}]}),
    });
    let Err(e) = refused else {
        panic!("a block with a drawn contact is not taken off")
    };
    assert!(
        e.to_string().contains("Delete that symbol first, or leave"),
        "{e}"
    );
    assert_eq!(uses(&s, k[2]), before, "refused whole");
    audits.push(audit_replace_with(
        &mut s,
        "a block whose contact is drawn",
        &target,
        &PartPick::Held(b),
        false,
        &BTreeMap::new(),
    ));
    verdict(audits);
}

/// Replace in this project… of OWN-CON-A over the three contactors, the third with its block's contact drawn: one row for
/// the block, ticked as it starts; two lose it and the third keeps it, and the row says so and why.
#[test]
fn replace_in_this_project_takes_a_block_off_where_it_can() {
    let (mut s, k, [aux, a, b]) = contactors(true);
    let target = PartTarget::Devices {
        devices: k.clone(),
        mode: AssignMode::ReplaceEverywhere { from: a },
    };
    let plan = s
        .replace_plan(&target, &PartPick::Held(b), false, &BTreeMap::new())
        .expect("a plan");
    let [row] = plan.added.as_slice() else {
        panic!("one row for the block: {:?}", plan.added)
    };
    assert!(row.off && row.can, "{row:?}");
    assert_eq!(row.uses.len(), 3);
    assert_eq!((row.line.key(), row.taken.len()), ("replace-added-many-some", 2));
    assert_eq!(
        row.held.iter().map(ew_api::Text::key).collect::<Vec<_>>(),
        ["replace-added-held-drawn"]
    );
    let a = audit_replace_with(
        &mut s,
        "over three devices, one with its contact drawn",
        &target,
        &PartPick::Held(b),
        false,
        &BTreeMap::new(),
    );
    let kept: Vec<bool> = (k.iter())
        .map(|d| uses(&s, *d).iter().any(|(c, _)| *c == aux))
        .collect();
    assert_eq!(
        kept,
        [false, false, true],
        "two lose the block, the third keeps it"
    );
    verdict(vec![a]);
}
