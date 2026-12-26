// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The pins of a contact that joins a relay (doc 03 §7, *The default on attaching*), one answer for every way it comes:
//! at a relay drawn here and at one imported from QElectroTech, with a part of one's own and without a part; and the
//! check that names two contacts of one device with the same pins (EW-CORE-045).

use crate::common;
use crate::qet_elements::{choose, drawn_pins, functions, imported, own_relay, relay, run, tagged};

use ew_api::{NewProjectKind, ProjectTemplate, Session, SessionOptions};
use ew_ids::{Id, Uuid};
use ew_schema::Device;
use serde_json::{Value, json};

const COIL: &str = "ew.iec.coil@qet10";
pub(crate) const CONTACT: &str = "ew.iec.contact-no@qet10";

/// Places the starter symbol `key` on the first page at column `col` of row 40, for `target`.
pub(crate) fn place(s: &mut Session, key: &str, col: i64, target: &Value) {
    if let Some(embed) = s.starter_embed(key) {
        common::run_cmd(s, "library.embed", json!(embed));
    }
    let symbol = s.starter_symbol_copy(key).expect("a starter symbol").to_string();
    let page = s.query().pages().iter().next().expect("a page").0.to_string();
    let step = ew_units::Grid::QET_10PX;
    let pos = [
        step.at(col).expect("on the page"),
        step.at(40).expect("on the page"),
    ];
    common::run_cmd(
        s,
        "device.place",
        json!({"page": page, "symbol": symbol, "pos": pos, "target": target}),
    );
}

/// A contact from the symbol browser placed for `device`, as Join places it where the device has no free contact.
pub(crate) fn join(s: &mut Session, device: Id<Device>, col: i64) {
    let target = json!({"join_device": {"device": device.to_string(), "role": "aux"}});
    place(s, CONTACT, col, &target);
}

/// What EW-CORE-045 says of `s`.
pub(crate) fn doubled(s: &Session) -> Vec<String> {
    (ew_checks::run(&s.query(), &ew_checks::FULL, ew_checks::CheckMode::Online).findings)
        .into_iter()
        .filter(|f| f.rule == "EW-CORE-045")
        .map(|f| f.message().to_string())
        .collect()
}

/// A project with a relay's coil drawn here, and the relay.
pub(crate) fn drawn() -> (Session, Id<Device>) {
    let mut s = Session::new_project(
        ProjectTemplate::Builtin,
        NewProjectKind::Schematic,
        SessionOptions::default(),
    )
    .expect("a new project");
    place(&mut s, COIL, 20, &json!({"new_device": {"letter": "K"}}));
    let k = s.query().devices().iter().next().expect("the relay").0;
    (s, k)
}

fn pins(v: &[[&str; 2]]) -> Vec<Vec<String>> {
    v.iter()
        .map(|p| p.iter().map(|s| (*s).to_owned()).collect())
        .collect()
}

#[test]
fn a_contact_joined_to_a_relay_takes_pins_the_relay_has_not() {
    // Drawn here, without a part.
    let (mut s, k) = drawn();
    join(&mut s, k, 30);
    join(&mut s, k, 40);
    assert_eq!(
        drawn_pins(&s, k),
        pins(&[["13", "14"], ["23", "24"], ["A1", "A2"]])
    );
    assert_eq!(doubled(&s), Vec::<String>::new());

    // With a part of one's own whose one contact is drawn.
    let (mut s, k) = drawn();
    own_relay(&mut s, "K-1NO", &[("ew.fn.contact-no", ["13", "14"])]);
    choose(&mut s, k, "K-1NO");
    let free = s.unplaced_contacts(k.as_uuid());
    assert_eq!(free.len(), 1, "the part's contact is offered: {free:?}");
    place(
        &mut s,
        CONTACT,
        30,
        &json!({"existing_function": {"function": free[0].0.to_string()}}),
    );
    join(&mut s, k, 40);
    assert_eq!(
        drawn_pins(&s, k),
        pins(&[["13", "14"], ["23", "24"], ["A1", "A2"]])
    );

    // Imported, with a part whose contacts are both drawn.
    let mut s = imported("joined", &relay());
    let k = tagged(&s, "-K1");
    own_relay(
        &mut s,
        "K-2NO",
        &[
            ("ew.fn.contact-no", ["13", "14"]),
            ("ew.fn.contact-no", ["23", "24"]),
        ],
    );
    choose(&mut s, k, "K-2NO");
    join(&mut s, k, 60);
    assert_eq!(
        drawn_pins(&s, k),
        pins(&[["13", "14"], ["23", "24"], ["33", "34"], ["A1", "A2"]])
    );
}

/// Two contacts of one device that print the same pins are named by the rule that judges a device's contacts, with a
/// part that has contacts to spare and without a part; other pins typed end it.
#[test]
fn two_contacts_with_the_same_pins_are_a_finding() {
    for part in [false, true] {
        let (mut s, k) = drawn();
        if part {
            own_relay(
                &mut s,
                "K-3NO",
                &[
                    ("ew.fn.contact-no", ["13", "14"]),
                    ("ew.fn.contact-no", ["23", "24"]),
                    ("ew.fn.contact-no", ["33", "34"]),
                ],
            );
            choose(&mut s, k, "K-3NO");
            let free: Vec<Uuid> = s
                .unplaced_contacts(k.as_uuid())
                .into_iter()
                .map(|f| f.0)
                .collect();
            for (i, f) in free[..2].iter().enumerate() {
                let target = json!({"existing_function": {"function": f.to_string()}});
                place(&mut s, CONTACT, 30 + 10 * i as i64, &target);
            }
        } else {
            join(&mut s, k, 30);
            join(&mut s, k, 40);
        }
        assert_eq!(doubled(&s), Vec::<String>::new());
        let second = (functions(&s, k).into_iter())
            .find(|f| f.2 && f.1 == ["23", "24"])
            .expect("the second contact")
            .0;
        let rename = |s: &mut Session, names: [&str; 2]| {
            let q = s.query();
            let idx: Vec<u16> = q
                .get::<ew_derive::FunctionCps>(second)
                .iter()
                .map(|c| c.idx)
                .collect();
            drop(q);
            let value =
                json!([{"idx": idx[0], "designation": names[0]}, {"idx": idx[1], "designation": names[1]}]);
            let cmd = ew_api::AnyCommand {
                name: "fields.set".into(),
                params: json!({"kind": "function", "targets": [second.to_string()],
                    "path": "cp_overrides", "value": value}),
            };
            run(s, &cmd);
        };
        rename(&mut s, ["13", "14"]);
        let said = doubled(&s);
        assert_eq!(said.len(), 1, "part: {part}: {said:?}");
        assert!(said[0].contains("13") && said[0].contains("14"), "{said:?}");
        rename(&mut s, ["43", "44"]);
        assert_eq!(doubled(&s), Vec::<String>::new());
    }
}
