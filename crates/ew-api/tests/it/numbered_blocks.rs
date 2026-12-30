// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A block the program numbered on, under another part or other pins (doc 07 §3.3.1): a row per block and change, by
//! every way of making it. The helpers of a part's pins are [`crate::pins_of_a_part`]'s.

use crate::common;
use crate::joined_contacts::{doubled, drawn, place};
use crate::pins_of_a_part::{
    Contact, NO, Route, command, connect, contacts_of, lamp, makers_file, newer_version, offered, part_copy,
    pick, relay_here, relay_part, said_by,
};
use crate::qet_elements::{add_pieces, choose, functions, own_part, run};

use ew_api::{AssignMode, PartTarget, Session};
use ew_ids::Id;
use ew_schema::{Device, PartUse};
use serde_json::{Value, json};

const N13: Contact = (NO, &["13", "14"]);
const N23: Contact = (NO, &["23", "24"]);
const N33: Contact = (NO, &["33", "34"]);
const N43: Contact = (NO, &["43", "44"]);
const N53: Contact = (NO, &["53", "54"]);

/// The blocks of a row, in the order they are added.
const BLOCKS: [&str; 2] = ["BLK-OLD", "BLK-2"];

/// The part use of a row's device that changes.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Changed {
    /// The relay's own part.
    Own,
    /// Its first block.
    First,
    /// Its second block.
    Second,
}

/// A step taken before the change.
#[derive(Clone, Copy, Debug)]
enum Step {
    /// The relay's part becomes K-53, whose 53-54 meets no block.
    OwnAway,
    /// The first block is set to Type not known yet.
    Unknown,
    /// The relay's part is taken off.
    OwnOff,
}

/// A way the drawn contacts are wired (each by its place in [`Row::drawn`]), and what the step says then.
type Way = (&'static [usize], &'static [&'static str]);

/// A row: the relay K-13 with `relay` (empty: drawn without a part) and the blocks `blocks`, the contacts `drawn` (by the first pin they print),
/// the change of `changed` to `new`, and what stays.
#[derive(Clone, Copy)]
struct Row {
    /// The case of the question this row answers.
    case: u8,
    relay: &'static [Contact],
    blocks: &'static [&'static [Contact]],
    drawn: &'static [&'static str],
    steps: &'static [Step],
    changed: Changed,
    new: &'static [Contact],
    /// The pin the dialog refuses the new part for.
    refused: Option<&'static str>,
    routes: &'static [Route],
    /// The pins of the drawn contacts after, in the order of `drawn`, and those of the free ones.
    after: (&'static [&'static str], &'static str),
    /// The pins that Save and Update list under What changes: each as it was printed and as it is now.
    lists: &'static [(&'static str, &'static str)],
    ways: &'static [Way],
    /// Whether EW-CORE-045 speaks after.
    check: bool,
}

/// The ways a part is chosen, and the ways a part is corrected.
const CHOOSE: &[Route] = &[Route::Replace, Route::ReplaceEverywhere, Route::FieldsSet];
/// The ways a relay without a part of its own gets one.
const FIRST: &[Route] = &[Route::Replace, Route::FieldsSet];
const EDIT: &[Route] = &[Route::Save, Route::Update];

/// The relay with its NO 13-14 and the block BLK-OLD of the same, numbered on to 23-24 and drawn, under another block.
const ROW: Row = Row {
    case: 0,
    relay: &[N13],
    blocks: &[&[N13]],
    drawn: &["23"],
    steps: &[],
    changed: Changed::First,
    new: &[],
    refused: None,
    routes: CHOOSE,
    after: (&["23-24"], "13-14"),
    lists: &[],
    ways: &[(&[], &[]), (&[0], &[])],
    check: false,
};

const AT_13_14: &str = "pins 13 and 14 are named 33 and 34 on";
const AT_23_24: &str =
    "pins 23 and 24 are named 33 and 34 on {tag} because 23 and 24 are already in use there";
const FREE_ON_23: &str =
    "pins 13 and 14 are named 23 and 24 on {tag} because 13 and 14 are already in use there";

/// A row's project: the contacts drawn are placed, and wired as `wired` says.
fn numbered_block(row: &Row, wired: &[usize]) -> (Session, Id<Device>) {
    let (mut s, k) = drawn();
    for (number, contacts) in BLOCKS.iter().zip(row.blocks) {
        own_part(&mut s, number, contacts);
    }
    if !row.relay.is_empty() {
        relay_part(&mut s, "K-13", row.relay);
        choose(&mut s, k, "K-13");
    }
    for (number, _) in BLOCKS.iter().zip(row.blocks) {
        let add = pick(&s, &[k], AssignMode::Append, number);
        run(&mut s, &add);
    }
    for (i, (n, first)) in (0..).zip(row.drawn).enumerate() {
        let (contact, _, _) = (functions(&s, k).into_iter())
            .find(|f| f.1.first().is_some_and(|pin| pin == first))
            .expect("a contact that prints it");
        let target = json!({"existing_function": {"function": contact.to_string()}});
        place(&mut s, "ew.iec.contact-no@qet10", 30 + 10 * n, &target);
        if wired.contains(&i) {
            let to = lamp(&mut s, 70 + 10 * n);
            connect(&mut s, (contact, 1), (to, 0));
        }
    }
    (s, k)
}

/// The part uses of `k`, the relay's own first, then its blocks by their numbers.
fn uses(s: &Session, k: Id<Device>) -> Vec<PartUse> {
    let mut uses = s.query().devices().get(k).expect("the relay").parts.to_vec();
    uses.sort_by_key(|u| u.added);
    uses
}

/// The part use of `k` that `changed` names; none for the own part of a relay that has none.
fn changed_use(s: &Session, k: Id<Device>, changed: Changed) -> Option<PartUse> {
    let blocks = || uses(s, k).into_iter().filter(|u| u.added.is_some());
    match changed {
        Changed::Own => uses(s, k).into_iter().find(|u| u.added.is_none()),
        Changed::First => blocks().next(),
        Changed::Second => blocks().nth(1),
    }
}

/// The steps a row takes before its change.
fn take_steps(s: &mut Session, k: Id<Device>, steps: &[Step]) {
    for step in steps {
        match step {
            Step::OwnAway => {
                relay_part(s, "K-53", &[N53]);
                choose(s, k, "K-53");
            }
            Step::Unknown => {
                let block = changed_use(s, k, Changed::First).expect("a block");
                let unknown = json!({"devices": [k.to_string()], "description": "A block", "mode": "replace",
                    "from": block.part.copy.to_string(), "added": block.added});
                said_by(s, &command("part.placeholder", unknown));
            }
            Step::OwnOff => {
                let blocks: Vec<Value> = (uses(s, k).iter())
                    .filter(|u| u.added.is_some())
                    .map(|u| json!({"part": {"copy": u.part.copy.to_string()}, "qty": "1", "added": u.added}))
                    .collect();
                let set =
                    json!({"kind": "device", "targets": [k.to_string()], "path": "parts", "value": blocks});
                said_by(s, &command("fields.set", set));
            }
        }
    }
}

/// The part of `use_` chosen as `new`, by `route`; what the step says, and what differs where the dialog's offer of it
/// is not as `refused` says.
fn choose_new(
    s: &mut Session,
    k: Id<Device>,
    use_: Option<&PartUse>,
    row: &Row,
    route: Route,
) -> (Vec<String>, Option<String>) {
    let number = if row.changed == Changed::Own {
        relay_part(s, "K-NEW", row.new);
        "K-NEW"
    } else {
        own_part(s, "BLK-NEW", row.new);
        "BLK-NEW"
    };
    let added = use_.and_then(|u| u.added);
    let from = || use_.expect("a part to replace").part.copy.as_uuid();
    let mode = match route {
        Route::ReplaceEverywhere => AssignMode::ReplaceEverywhere { from: from() },
        _ if row.changed == Changed::Own => AssignMode::Own,
        _ => AssignMode::Replace { from: from(), added },
    };
    let target = PartTarget::Devices {
        devices: vec![k.as_uuid()],
        mode,
    };
    let offer_said = offered(s, &target, number);
    let why = row.refused.map(|pin| format!("MissingPin {{ pin: \"{pin}\" }}"));
    let sheet = s.part_draft(part_copy(s, number)).expect("its sheet");
    let fits = match (&offer_said, &why) {
        (Ok(()), None) => true,
        (Err(said), Some(why)) => said.contains(why),
        _ => false,
    };
    let odd = (!fits || s.target_refusal(&target, &sheet).is_some() != row.refused.is_some())
        .then(|| format!("offered {offer_said:?}"));
    let cmd = match route {
        Route::FieldsSet => {
            let new = part_copy(s, number);
            let mut value: Vec<Value> = (uses(s, k).iter())
                .map(|u| {
                    let copy = if u.added == added {
                        new
                    } else {
                        u.part.copy.as_uuid()
                    };
                    let mut v = json!({"part": {"copy": copy.to_string()}, "qty": "1"});
                    if let Some(n) = u.added {
                        v["added"] = json!(n);
                    }
                    v
                })
                .collect();
            if use_.is_none() {
                value.insert(0, json!({"part": {"copy": new.to_string()}, "qty": "1"}));
            }
            command(
                "fields.set",
                json!({"kind": "device", "targets": [k.to_string()], "path": "parts", "value": value}),
            )
        }
        _ => pick(s, &[k], mode, number),
    };
    (said_by(s, &cmd), odd)
}

/// The part of `use_` corrected to the pins of `new`, piece by piece, and saved (`Save`) or taken from a newer version
/// (`Update`); what the step says, and each pin that What changes lists.
fn correct(s: &mut Session, use_: &PartUse, row: &Row, route: Route) -> (Vec<String>, Vec<(String, String)>) {
    let number = (s.query().parts().get(use_.part.copy))
        .map(|c| c.item.part_number.to_string())
        .expect("the part");
    let mut d = s.part_draft(use_.part.copy.as_uuid()).expect("its sheet");
    // A relay's first row is its coil.
    let first = usize::from(row.changed == Changed::Own);
    for (i, (what, pins)) in (first..).zip(row.new) {
        if i == d.pieces.len() {
            d.add_piece();
            s.set_draft_field(&mut d, &format!("pieces[{i}].what"), what)
                .expect("a kind");
        }
        for (k, pin) in pins.iter().enumerate() {
            s.set_draft_field(&mut d, &format!("pieces[{i}].pins[{k}]"), pin)
                .expect("a pin");
        }
    }
    let save = s.part_edit_plan(&d).expect("a plan");
    let (command, pins) = if matches!(route, Route::Update) {
        let plan = s
            .update_from_documents(&[newer_version(s, &number, &save.command)], &[])
            .expect("an update");
        (plan.command, plan.pins)
    } else {
        (save.command, save.pins)
    };
    let lists = pins.into_iter().flat_map(|(_, change)| change.renamed).collect();
    (said_by(s, &command), lists)
}

/// A block the program numbered on is the pins it prints (doc 07 §3.3.1) while its part calls them what it did before
/// and no part's own name needs them: a part that names them otherwise gives its own, and where two would print the
/// same, the names a part gives beat a number, a contact in use beats a free one, and what gives way is numbered on,
/// with a line that names the pins the page printed. A part with neither the printed pins nor its own is refused while
/// a wire is on one.
#[test]
fn a_block_numbered_on_is_the_pins_it_prints_under_another() {
    let table: &[Row] = &[
        // A block replaced by another: 23-24, its own numbers.
        Row {
            case: 9,
            new: &[N23],
            ..ROW
        },
        Row {
            case: 9,
            new: &[N13, N23],
            after: (&["23-24"], "13-14 33-34"),
            ways: &[(&[], &[AT_13_14]), (&[0], &[AT_13_14])],
            ..ROW
        },
        Row {
            case: 7,
            new: &[N13],
            ..ROW
        },
        Row {
            case: 10,
            new: &[N53],
            refused: Some("24"),
            after: (&["23-24"], "13-14 53-54"),
            ways: &[(&[0], &["is drawn with 23-24 at "])],
            check: true,
            ..ROW
        },
        Row {
            case: 11,
            new: &[N53],
            after: (&["53-54"], "13-14"),
            ways: &[(&[], &[])],
            ..ROW
        },
        Row {
            case: 9,
            blocks: &[&[N13, N23]],
            drawn: &["23", "33"],
            new: &[N13, N23],
            after: (&["23-24", "33-34"], "13-14"),
            ways: &[(&[], &[]), (&[1], &[]), (&[0, 1], &[])],
            ..ROW
        },
        Row {
            case: 9,
            blocks: &[&[N13, N23]],
            drawn: &["23", "33"],
            new: &[N23, N33],
            after: (&["23-24", "33-34"], "13-14"),
            ways: &[(&[], &[]), (&[1], &[]), (&[0, 1], &[])],
            ..ROW
        },
        // The drawn contact goes by the same kind of name as the two free ones.
        Row {
            case: 9,
            blocks: &[&[N13, N23, N33]],
            new: &[N13, N23, N33],
            after: (&["23-24"], "13-14 33-34 43-44"),
            ..ROW
        },
        // The relay's own part.
        Row {
            case: 1,
            changed: Changed::Own,
            new: &[N53],
            after: (&["23-24"], "53-54"),
            ..ROW
        },
        // The relay's own 23-24 beats the block's number: the block is numbered on.
        Row {
            case: 3,
            changed: Changed::Own,
            new: &[N13, N23],
            after: (&["33-34"], "13-14 23-24"),
            ways: &[(&[], &[AT_23_24]), (&[0], &[AT_23_24])],
            ..ROW
        },
        Row {
            case: 5,
            blocks: &[&[N13], &[N53]],
            changed: Changed::Second,
            new: &[N23],
            after: (&["33-34"], "13-14 23-24"),
            ways: &[(&[], &[AT_23_24]), (&[0], &[AT_23_24])],
            ..ROW
        },
        // Both print their part's own names: the one in use stays, the free one is numbered on.
        Row {
            case: 6,
            blocks: &[&[N23]],
            changed: Changed::Own,
            new: &[N13, N23],
            after: (&["23-24"], "13-14 33-34"),
            ways: &[(&[], &[AT_23_24]), (&[0], &[AT_23_24])],
            ..ROW
        },
        Row {
            case: 6,
            blocks: &[&[N23], &[N53]],
            changed: Changed::Second,
            new: &[N23],
            after: (&["23-24"], "13-14 33-34"),
            ways: &[
                (
                    &[],
                    &[
                        "pins 53 and 54 are named 33 and 34 on {tag} because 23 and 24 are already in use there",
                    ],
                ),
                (
                    &[0],
                    &[
                        "pins 53 and 54 are named 33 and 34 on {tag} because 23 and 24 are already in use there",
                    ],
                ),
            ],
            ..ROW
        },
        // Another block with the same pins, the clash gone: the block keeps its numbers.
        Row {
            case: 8,
            steps: &[Step::OwnAway],
            new: &[N13],
            after: (&["23-24"], "53-54"),
            ..ROW
        },
        // The relay's first part of its own, after its block: the drawn contact stays, the free one is numbered on.
        Row {
            case: 3,
            relay: &[],
            drawn: &["13"],
            changed: Changed::Own,
            new: &[N13],
            routes: FIRST,
            after: (&["13-14"], "23-24"),
            ways: &[(&[], &[FREE_ON_23]), (&[0], &[FREE_ON_23])],
            ..ROW
        },
        Row {
            case: 18,
            relay: &[],
            drawn: &["13"],
            changed: Changed::Own,
            new: &[N13, N23],
            routes: FIRST,
            after: (&["13-14"], "23-24 33-34"),
            ways: &[(&[], &[AT_13_14]), (&[0], &[AT_13_14])],
            ..ROW
        },
        // The relay's part taken off, then one whose 23-24 meets the block's number.
        Row {
            case: 3,
            steps: &[Step::OwnOff],
            changed: Changed::Own,
            new: &[N13, N23],
            routes: FIRST,
            after: (&["33-34"], "13-14 23-24"),
            ways: &[(&[], &[AT_23_24]), (&[0], &[AT_23_24])],
            ..ROW
        },
        // Back from Type not known yet with the relay's 13-14 still there, drawn or not: the number stays.
        Row {
            case: 13,
            steps: &[Step::Unknown],
            new: &[N13],
            ..ROW
        },
        Row {
            case: 13,
            drawn: &["23", "13"],
            steps: &[Step::Unknown],
            new: &[N13],
            after: (&["23-24", "13-14"], ""),
            ways: &[(&[], &[]), (&[0], &[]), (&[0, 1], &[])],
            ..ROW
        },
        // A contact left by Type not known yet takes the pins of the part chosen for it.
        Row {
            case: 14,
            steps: &[Step::Unknown, Step::OwnAway],
            new: &[N13],
            after: (&["13-14"], "53-54"),
            ways: &[
                (&[], &[]),
                (&[0], &["{tag}: 24 is now 14 (matched by pin order)"]),
            ],
            ..ROW
        },
        // The block's pins corrected: the part's new names.
        Row {
            case: 15,
            new: &[N43],
            routes: EDIT,
            after: (&["43-44"], "13-14"),
            lists: &[("23", "43"), ("24", "44")],
            ways: &[
                (&[], &[]),
                (&[0], &["{tag}: 24 is now 44 (matched by pin order)"]),
            ],
            ..ROW
        },
        Row {
            case: 16,
            new: &[N23],
            routes: EDIT,
            ..ROW
        },
        // The relay's 43-44 in use: the block is numbered on again, as it was.
        Row {
            case: 17,
            relay: &[N13, N43],
            drawn: &["43", "23"],
            new: &[N43],
            routes: EDIT,
            after: (&["43-44", "23-24"], "13-14"),
            ways: &[(&[], &[]), (&[0, 1], &[])],
            ..ROW
        },
        // A correction that brings a free contact which doubles: it is numbered on.
        Row {
            case: 18,
            new: &[N13, N13],
            routes: EDIT,
            after: (&["23-24"], "13-14 33-34"),
            ways: &[
                (
                    &[],
                    &[
                        "pins 13 and 14 are named 33 and 34 on {tag} because 13 and 14 are already in use there",
                    ],
                ),
                (
                    &[0],
                    &[
                        "pins 13 and 14 are named 33 and 34 on {tag} because 13 and 14 are already in use there",
                    ],
                ),
            ],
            ..ROW
        },
        // The relay's part calls its drawn contact 23-24: the part's word beats the block's number.
        Row {
            case: 19,
            drawn: &["13", "23"],
            changed: Changed::Own,
            new: &[N23],
            routes: EDIT,
            after: (&["23-24", "13-14"], ""),
            lists: &[("13", "23"), ("14", "24"), ("23", "13"), ("24", "14")],
            ways: &[(
                &[0, 1],
                &[
                    "{tag}: 14 is now 24 (matched by pin order)",
                    "pins 23 and 24 are named 13 and 14 on {tag} because 23 and 24 are already in use there",
                ],
            )],
            ..ROW
        },
    ];
    let mut wrong = Vec::new();
    for row in table {
        for (&(wired, lines), &route) in row
            .ways
            .iter()
            .flat_map(|way| row.routes.iter().map(move |route| (way, route)))
        {
            let (mut s, k) = numbered_block(row, wired);
            take_steps(&mut s, k, row.steps);
            let use_ = changed_use(&s, k, row.changed);
            let at = format!(
                "case {} ({:?} to {:?}) wired {wired:?} {route:?}",
                row.case, row.changed, row.new
            );
            let tag = s.device_tag(k.as_uuid()).expect("a tag");
            let (said, odd) = if matches!(route, Route::Save | Route::Update) {
                let (said, listed) = correct(&mut s, use_.as_ref().expect("a part to correct"), row, route);
                let mut listed: Vec<(&str, &str)> = listed
                    .iter()
                    .map(|(was, is)| (was.as_str(), is.as_str()))
                    .collect();
                listed.sort_unstable();
                let odd = (listed != row.lists).then(|| format!("What changes lists {listed:?}"));
                (said, odd)
            } else {
                choose_new(&mut s, k, use_.as_ref(), row, route)
            };
            wrong.extend(odd.map(|odd| format!("{at}: {odd}")));
            let said: Vec<String> = (said.into_iter())
                .filter(|t| {
                    ["is drawn with", " named ", " is now "]
                        .iter()
                        .any(|w| t.contains(w))
                })
                .collect();
            let expected: Vec<String> = lines.iter().map(|l| l.replace("{tag}", &tag)).collect();
            if said.len() != expected.len() || !expected.iter().all(|l| said.iter().any(|t| t.contains(l))) {
                wrong.push(format!("{at}: said {said:?}"));
            }
            let printed = |i: &usize| row.after.0[*i].split('-').nth(1).expect("a second pin");
            let mut at_wires: Vec<&str> = wired.iter().map(printed).collect();
            at_wires.sort_unstable();
            let mut drawn = row.after.0.to_vec();
            drawn.sort_unstable();
            let held = [drawn.join(" "), at_wires.join(" "), row.after.1.to_owned()];
            let got = contacts_of(&s, k);
            if got != held {
                wrong.push(format!("{at}: drawn, wired, free: {got:?}, not {held:?}"));
            }
            if doubled(&s).is_empty() == row.check {
                wrong.push(format!("{at}: EW-CORE-045 {:?}", doubled(&s)));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A newer version of a block that would lose the pin a wire is on leaves the piece as it is, and names that pin as the
/// page prints it: by the number the program gave it.
#[test]
fn a_part_file_that_would_lose_a_numbered_pin_names_it_as_the_page_prints_it() {
    let (s, _) = numbered_block(&ROW, &[0]);
    let held = part_copy(&s, "BLK-OLD");
    let held = s
        .query()
        .parts()
        .get(Id::from_uuid(held))
        .expect("held")
        .item
        .clone();
    let mut part = json!({"function_template": held.function_template, "cp_pattern": held.cp_pattern});
    // Other pins, at indices of their own.
    for (cp, name) in (part["cp_pattern"].as_array_mut().expect("pins").iter_mut()).zip(["43", "44"]) {
        cp["idx"] = json!(cp["idx"].as_u64().expect("an index") + 20);
        cp["designation"] = json!(name);
    }
    for i in (part["function_template"]
        .as_array_mut()
        .expect("pieces")
        .iter_mut())
    .flat_map(|t| t["cps"].as_array_mut().expect("its pins"))
    {
        *i = json!(i.as_u64().expect("an index") + 20);
    }
    let later = newer_version(&s, "BLK-OLD", &command("", json!({ "part": part })));
    let plan = s.update_from_documents(&[later], &[]).expect("an update");
    let words = ew_api::catalogue();
    let stays: Vec<String> = plan.stays.iter().map(|l| words.text_for(l, None)).collect();
    assert!(stays.iter().any(|l| l.contains("at pin 24")), "{stays:?}");
}

/// An added block without pieces that gets its first contacts in Parts or from a maker's file numbers them on past
/// pins already taken on the device, with one pin-renumber notice and no duplicate pins.
#[test]
fn an_added_block_that_gets_its_first_contacts_numbers_on_past_taken_pins() {
    const NC: &str = "ew.fn.contact-nc";
    let contacts: [Contact; 2] = [(NO, &["13", "14"]), (NC, &["21", "22"])];
    for maker in [false, true] {
        let (mut s, k) = relay_here(1, false);
        relay_part(&mut s, "K-13", &[(NO, &["13", "14"])]);
        relay_part(&mut s, "K-ALL", &contacts);
        choose(&mut s, k, "K-13");
        let number = if maker {
            let first = makers_file(&s, "MF-BLK-EMPTY", "Aux block", "");
            let docs: Vec<Value> = (first.manufacturers.iter().chain(&first.parts))
                .map(|d| serde_json::to_value(d).expect("JSON"))
                .collect();
            common::run_cmd(&mut s, "parts.import", json!({"copies": docs}));
            "MF-BLK-EMPTY"
        } else {
            own_part(&mut s, "BLK-EMPTY", &[]);
            "BLK-EMPTY"
        };
        let add = pick(&s, &[k], AssignMode::Append, number);
        run(&mut s, &add);
        let plan = if maker {
            let templates = r#"<functiontemplate connectionDesignation="13&#10;14" functiondefinition="4.2.1"/>
                <functiontemplate connectionDesignation="21&#10;22" functiondefinition="4.2.2"/>"#;
            let again = makers_file(&s, number, "Aux block", templates);
            let update = s.update_parts_from_import(&again).expect("an update");
            update.plan.expect("something changes").command
        } else {
            let mut sheet = s.part_draft(part_copy(&s, number)).expect("its sheet");
            add_pieces(&s, &mut sheet, &contacts);
            s.part_edit_plan(&sheet).expect("a plan").command
        };
        let notices: Vec<String> = said_by(&mut s, &plan)
            .into_iter()
            .filter(|n| n.contains("already in use"))
            .collect();
        assert_eq!(notices.len(), 1, "maker={maker}: {notices:?}");
        assert_eq!(contacts_of(&s, k), ["13-14", "", "23-24 31-32"], "maker={maker}");
        assert!(doubled(&s).is_empty(), "maker={maker}: {:?}", doubled(&s));
    }
}

/// Replacing an added block with one that adds a contact whose tens are free keeps the numbers of the contacts it has:
/// nothing the page printed changes, so nothing is said, and the new contact keeps its part's names.
#[test]
fn replacing_an_added_block_keeps_the_numbers_of_its_contacts() {
    const NC: &str = "ew.fn.contact-nc";
    const CONTACT: &str = "ew.iec.contact-no@qet10";
    let (mut s, k) = relay_here(1, false);
    relay_part(&mut s, "K-12", &[(NO, &["13", "14"]), (NC, &["21", "22"])]);
    choose(&mut s, k, "K-12");
    own_part(
        &mut s,
        "BLK-OLD",
        &[(NO, &["13", "14"]), (NC, &["21", "22"]), (NC, &["31", "32"])],
    );
    own_part(
        &mut s,
        "BLK-NEW",
        &[
            (NO, &["63", "64"]),
            (NO, &["33", "34"]),
            (NC, &["21", "22"]),
            (NC, &["31", "32"]),
        ],
    );
    let add = pick(&s, &[k], AssignMode::Append, "BLK-OLD");
    run(&mut s, &add);
    // Draw the shifted 33-34 contact of BLK-OLD so replacing BLK-OLD with BLK-NEW keeps 33-34 on its own piece.
    let f33 = (functions(&s, k).into_iter())
        .find(|f| !f.2 && f.1 == ["33", "34"])
        .expect("shifted 33-34")
        .0;
    place(
        &mut s,
        CONTACT,
        80,
        &json!({"existing_function": {"function": f33.to_string()}}),
    );
    let from = uses(&s, k)[1].clone();
    let mode = AssignMode::Replace {
        from: from.part.copy.as_uuid(),
        added: from.added,
    };
    let cmd = pick(&s, &[k], mode, "BLK-NEW");
    let said = said_by(&mut s, &cmd);
    assert!(said.iter().all(|n| !n.contains("already in use")), "{said:?}");
    let numbered = functions(&s, k);
    for pins in [["33", "34"], ["41", "42"], ["51", "52"], ["63", "64"]] {
        assert!(numbered.iter().any(|f| f.1 == pins), "{pins:?}: {numbered:?}");
    }
    let f63 = (numbered.iter())
        .find(|f| f.1 == ["63", "64"])
        .expect("63-64 contact")
        .0;
    let func = s.query().functions().get(f63).cloned().expect("function");
    assert!(
        func.cp_overrides.iter().all(|o| !o.by_program),
        "unchanged pins must not be marked by_program: {:?}",
        func.cp_overrides
    );
}
