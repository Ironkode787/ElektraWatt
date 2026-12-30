// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A block the program numbered on, under another part (doc 07 §3.3.1): a row per block and new part, by every way of
//! choosing one. The helpers of a part's pins are [`crate::pins_of_a_part`]'s.

use crate::joined_contacts::{doubled, drawn, place};
use crate::pins_of_a_part::{
    Contact, NO, On, Route, block_number, command, connect, contacts_of, lamp, offered, part_copy, pick,
    relay_part, replacing, said_by,
};
use crate::qet_elements::{choose, functions, own_part, run};

use ew_api::{AssignMode, PartTarget, Session};
use ew_ids::Id;
use ew_schema::Device;
use serde_json::json;

/// A relay with the NO 13-14 and the block BLK-OLD of the contacts `old`, numbered on past it: the contacts that print
/// `drawn` as their first pin are drawn, and each of `wired`, a second pin of theirs, has a wire.
fn numbered_block(old: &[Contact], drawn_at: &[&str], wired: &[&str]) -> (Session, Id<Device>) {
    let (mut s, k) = drawn();
    relay_part(&mut s, "K-13", &[(NO, &["13", "14"])]);
    own_part(&mut s, "BLK-OLD", old);
    choose(&mut s, k, "K-13");
    let add = pick(&s, &[k], AssignMode::Append, "BLK-OLD");
    run(&mut s, &add);
    for (n, first) in (0..).zip(drawn_at) {
        let (contact, pins, _) = (functions(&s, k).into_iter())
            .find(|f| f.1.first().is_some_and(|pin| pin == first))
            .expect("the block's contact, numbered on");
        let target = json!({"existing_function": {"function": contact.to_string()}});
        place(&mut s, "ew.iec.contact-no@qet10", 30 + 10 * n, &target);
        if wired.contains(&pins[1].as_str()) {
            let to = lamp(&mut s, 70 + 10 * n);
            connect(&mut s, (contact, 1), (to, 0));
        }
    }
    (s, k)
}

/// A block the program numbered on is the pins it prints (doc 07 §3.3.1): a part that prints them, or the part's own,
/// keeps each drawn contact and its wire there; a part with neither is refused while a wire is on it. The contacts of the
/// block go by one kind of name together: an identical block changes nothing.
#[test]
fn a_block_numbered_on_is_the_pins_it_prints_under_another() {
    const N13: Contact = (NO, &["13", "14"]);
    const N23: Contact = (NO, &["23", "24"]);
    const N33: Contact = (NO, &["33", "34"]);
    const N53: Contact = (NO, &["53", "54"]);
    const ONE: &[&[&str]] = &[&[], &["24"]];
    const TWO: &[&[&str]] = &[&[], &["34"], &["24", "34"]];
    // The block before, its drawn contacts, the ways they are wired, the new block, the pin the dialog refuses it for,
    // then what stays: the drawn contacts, the free ones, the lines about contacts and pin names, and whether
    // EW-CORE-045 speaks.
    type Kept = (&'static str, &'static str, &'static [&'static str], bool);
    type Numbered = (
        &'static [Contact],
        &'static [&'static str],
        &'static [&'static [&'static str]],
        &'static [Contact],
        Option<&'static str>,
        Kept,
    );
    let rows: [Numbered; 8] = [
        (&[N13], &["23"], ONE, &[N23], None, ("23-24", "13-14", &[], false)),
        (
            &[N13],
            &["23"],
            ONE,
            &[N13, N23],
            None,
            (
                "23-24",
                "13-14 33-34",
                &["pins 13 and 14 are named 33 and 34 on"],
                false,
            ),
        ),
        (&[N13], &["23"], ONE, &[N13], None, ("23-24", "13-14", &[], false)),
        (
            &[N13],
            &["23"],
            &[&["24"]],
            &[N53],
            Some("24"),
            ("23-24", "13-14 53-54", &["is drawn with 23-24 at "], true),
        ),
        (
            &[N13],
            &["23"],
            &[&[]],
            &[N53],
            None,
            ("53-54", "13-14", &[], false),
        ),
        (
            &[N13, N23],
            &["23", "33"],
            TWO,
            &[N13, N23],
            None,
            ("23-24 33-34", "13-14", &[], false),
        ),
        (
            &[N13, N23],
            &["23", "33"],
            TWO,
            &[N23, N33],
            None,
            ("23-24 33-34", "13-14", &[], false),
        ),
        // The drawn contact goes by the same kind of name as the two free ones.
        (
            &[N13, N23, N33],
            &["23"],
            ONE,
            &[N13, N23, N33],
            None,
            ("23-24", "13-14 33-34 43-44", &[], false),
        ),
    ];
    let mut wrong = Vec::new();
    for (old, drawn_at, ways, new, refused, (drawn_pins, free, lines, check)) in rows {
        for (&wired, route) in ways
            .iter()
            .flat_map(|w| [Route::Replace, Route::ReplaceEverywhere, Route::FieldsSet].map(|r| (w, r)))
        {
            let (mut s, k) = numbered_block(old, drawn_at, wired);
            own_part(&mut s, "BLK-NEW", new);
            let mode = match route {
                Route::ReplaceEverywhere => AssignMode::ReplaceEverywhere {
                    from: part_copy(&s, "BLK-OLD"),
                },
                _ => replacing(&s, k, On::Block, "BLK-OLD"),
            };
            let target = PartTarget::Devices {
                devices: vec![k.as_uuid()],
                mode,
            };
            let row = format!("{old:?} to {new:?} wired {wired:?} {route:?}");
            let offer_said = offered(&s, &target, "BLK-NEW");
            let why = refused.map(|pin| format!("MissingPin {{ pin: \"{pin}\" }}"));
            let sheet = s.part_draft(part_copy(&s, "BLK-NEW")).expect("its sheet");
            let fits = match (&offer_said, &why) {
                (Ok(()), None) => true,
                (Err(said), Some(why)) => said.contains(why),
                _ => false,
            };
            if !fits || s.target_refusal(&target, &sheet).is_some() != refused.is_some() {
                wrong.push(format!("{row}: offered {offer_said:?}"));
            }
            let said = match route {
                Route::FieldsSet => {
                    let value = json!([
                        {"part": {"copy": part_copy(&s, "K-13").to_string()}, "qty": "1"},
                        {"part": {"copy": part_copy(&s, "BLK-NEW").to_string()}, "qty": "1", "added": block_number(&s, k)},
                    ]);
                    let set = json!({"kind": "device", "targets": [k.to_string()], "path": "parts", "value": value});
                    said_by(&mut s, &command("fields.set", set))
                }
                _ => {
                    let cmd = pick(&s, &[k], mode, "BLK-NEW");
                    said_by(&mut s, &cmd)
                }
            };
            let said: Vec<String> = (said.into_iter())
                .filter(|t| {
                    ["is drawn with", " named ", " is now "]
                        .iter()
                        .any(|w| t.contains(w))
                })
                .collect();
            if said.len() != lines.len() || !lines.iter().all(|l| said.iter().any(|t| t.contains(l))) {
                wrong.push(format!("{row}: said {said:?}"));
            }
            let at = wired.join(" ");
            let got = contacts_of(&s, k);
            if got != [drawn_pins, at.as_str(), free] {
                wrong.push(format!("{row}: drawn, wired, free: {got:?}"));
            }
            if doubled(&s).is_empty() == check {
                wrong.push(format!("{row}: EW-CORE-045 {:?}", doubled(&s)));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
