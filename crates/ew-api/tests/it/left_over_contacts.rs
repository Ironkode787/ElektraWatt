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
