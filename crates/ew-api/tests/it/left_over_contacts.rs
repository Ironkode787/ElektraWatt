// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A contact its part has no piece for goes with its symbol (doc 07 §3.3.1 rule 5); one the part has stays, not drawn.

use crate::common;
use crate::joined_contacts::{doubled, drawn, place};
use crate::pins_of_a_part::{NO, connect, lamp, relay_part};
use crate::qet_elements::{choose, functions, wires};

use ew_api::Session;
use ew_ids::Id;
use ew_schema::{Device, Function};
use serde_json::json;

const NC: &str = "ew.fn.contact-nc";

/// A relay with a part of a NO 13-14 and a NC 41-42, both drawn, a wire at the NC's 42.
fn two_contacts() -> (Session, Id<Device>, Id<Function>) {
    let (mut s, k) = drawn();
    relay_part(&mut s, "K-TWO", &[(NO, &["13", "14"]), (NC, &["41", "42"])]);
    relay_part(&mut s, "K-ONE", &[(NO, &["13", "14"])]);
    choose(&mut s, k, "K-TWO");
    let mut nc = None;
    for (i, (pin, symbol)) in (0..).zip([
        ("13", "ew.iec.contact-no@qet10"),
        ("41", "ew.iec.contact-nc@qet10"),
    ]) {
        let (contact, _, _) = (functions(&s, k).into_iter())
            .find(|f| f.1.first().is_some_and(|p| p == pin))
            .expect("the contact");
        let target = json!({"existing_function": {"function": contact.to_string()}});
        place(&mut s, symbol, 30 + 10 * i, &target);
        nc = Some(contact);
    }
    let nc = nc.expect("the NC");
    let to = lamp(&mut s, 70);
    connect(&mut s, (nc, 1), (to, 0));
    (s, k, nc)
}

/// Delete of the symbol that draws `f`, as `edit.delete` takes it.
fn delete_symbol(s: &mut Session, f: Id<Function>) {
    let rep = (s.query().idx().reps_of_function(f).next()).expect("drawn");
    common::run_cmd(
        s,
        "edit.delete",
        json!({"targets": [{"kind": "representation", "id": rep.to_string()}]}),
    );
}

#[test]
fn a_contact_kept_from_the_part_before_goes_with_its_symbol() {
    let (mut s, k, nc) = two_contacts();
    choose(&mut s, k, "K-ONE");
    assert_eq!(doubled(&s).len(), 1, "one NC more than the part has");
    delete_symbol(&mut s, nc);
    assert!(functions(&s, k).iter().all(|f| f.0 != nc), "gone with its symbol");
    assert!(wires(&s).is_empty(), "its wire went with it: {:?}", wires(&s));
    assert_eq!(doubled(&s), Vec::<String>::new());
}

#[test]
fn a_contact_its_part_has_stays_when_its_symbol_is_deleted() {
    let (mut s, k, nc) = two_contacts();
    delete_symbol(&mut s, nc);
    let stays = (functions(&s, k).into_iter()).find(|f| f.0 == nc).expect("kept");
    assert!(!stays.2, "not drawn");
    assert_eq!(wires(&s).len(), 1, "the wire stays on the contact");
    assert_eq!(doubled(&s), Vec::<String>::new());
}

const NC_SYMBOL: &str = "ew.iec.contact-nc@qet10";
const NO_SYMBOL: &str = "ew.iec.contact-no@qet10";

/// A NC from the symbol browser joined to `k`.
fn join_nc(s: &mut Session, k: Id<Device>) -> Id<Function> {
    let before: Vec<_> = functions(s, k).iter().map(|f| f.0).collect();
    let target = json!({"join_device": {"device": k.to_string(), "role": "aux"}});
    place(s, NC_SYMBOL, 50, &target);
    (functions(s, k).into_iter().map(|f| f.0))
        .find(|f| !before.contains(f))
        .expect("the NC")
}

/// Draws the contact of `k` whose first pin is `pin`, at column `col`.
fn draw(s: &mut Session, k: Id<Device>, (pin, symbol): (&str, &str), col: i64) -> Id<Function> {
    let (contact, _, _) = (functions(s, k).into_iter())
        .find(|f| f.1.first().is_some_and(|p| p == pin))
        .expect("the contact");
    place(
        s,
        symbol,
        col,
        &json!({"existing_function": {"function": contact.to_string()}}),
    );
    contact
}

/// Types 71 and 72 at the pins of `f`.
fn type_pins(s: &mut Session, f: Id<Function>) {
    let idx: Vec<u16> = (s.query().get::<ew_derive::FunctionCps>(f).iter())
        .map(|c| c.idx)
        .collect();
    let value = json!([{"idx": idx[0], "designation": "71"}, {"idx": idx[1], "designation": "72"}]);
    let set = json!({"kind": "function", "targets": [f.to_string()], "path": "cp_overrides", "value": value});
    common::run_cmd(s, "fields.set", set);
}

/// A contact its part has no piece for needs no mark of the program to be one: joined before the part was chosen or
/// from the symbol browser, or with its pins typed, it goes with its symbol, and EW-CORE-045 with it.
#[test]
fn a_contact_the_part_never_had_goes_with_its_symbol() {
    type Made = fn() -> (Session, Id<Device>, Id<Function>);
    let rows: [(&str, Made); 4] = [
        ("joined before the part was chosen", || {
            let (mut s, k) = drawn();
            relay_part(&mut s, "K-ONE", &[(NO, &["13", "14"])]);
            let nc = join_nc(&mut s, k);
            choose(&mut s, k, "K-ONE");
            (s, k, nc)
        }),
        ("joined from the symbol browser", || {
            let (mut s, k) = drawn();
            relay_part(&mut s, "K-ONE", &[(NO, &["13", "14"])]);
            choose(&mut s, k, "K-ONE");
            draw(&mut s, k, ("13", NO_SYMBOL), 30);
            let nc = join_nc(&mut s, k);
            (s, k, nc)
        }),
        ("its pins typed", || {
            let (mut s, k, nc) = two_contacts();
            type_pins(&mut s, nc);
            choose(&mut s, k, "K-ONE");
            (s, k, nc)
        }),
        ("a second NO, its pins typed", || {
            let (mut s, k) = drawn();
            relay_part(&mut s, "K-NO2", &[(NO, &["13", "14"]), (NO, &["23", "24"])]);
            relay_part(&mut s, "K-ONE", &[(NO, &["13", "14"])]);
            choose(&mut s, k, "K-NO2");
            draw(&mut s, k, ("13", NO_SYMBOL), 30);
            let second = draw(&mut s, k, ("23", NO_SYMBOL), 40);
            type_pins(&mut s, second);
            choose(&mut s, k, "K-ONE");
            (s, k, second)
        }),
    ];
    for (what, made) in rows {
        let (mut s, k, contact) = made();
        assert_eq!(doubled(&s).len(), 1, "{what}: one contact more than the part has");
        assert!(
            s.part_lacks_contact(contact.as_uuid()),
            "{what}: its Devices row has Delete"
        );
        delete_symbol(&mut s, contact);
        assert!(functions(&s, k).iter().all(|f| f.0 != contact), "{what}: gone");
        assert_eq!(doubled(&s), Vec::<String>::new(), "{what}");
    }
}
