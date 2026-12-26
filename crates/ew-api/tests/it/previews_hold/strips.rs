// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The strip edits that make a strip longer or shorter (doc 16 §5.2), audited as the module above says: Add accessory,
//! Take off, Leave off and Take again, Replace part… on an End bracket row, and an inserted terminal. Each says what it
//! does on the layout by `Session::layout_plan`, the reading of Replace's What follows: before it runs where it has a
//! card (Replace part…), in its toast where it has none.

use ew_api::output::StripEdit;

use super::*;

/// What the strip edit `edit` of `strip` says it does on the layout (`Session::layout_plan`), compared with what its
/// command then does: what moves and by how far, what leaves its place, each overlap and thing past its rail's end the
/// check then finds, the ways that no longer valid, and nothing else new on the layout.
fn audit_strip(s: &mut Session, case: &str, strip: Uuid, edit: &StripEdit) -> Audit {
    let mut a = Audit::new("A strip edit", case);
    let cmd = s.strip_edit(edit).unwrap_or_else(|e| panic!("{case}: {e:?}"));
    let plan = s.layout_plan(&cmd, &[strip]).expect("a plan");
    let before = Seen::of(s);
    s.execute(&cmd).expect("the strip edit commits");
    let after = Seen::of(s);
    let moved = before.moved(&after);
    let mut said_moves: Vec<(String, i128)> = (plan.moves.iter())
        .map(|(d, by)| (before.tags[d].clone(), *by))
        .collect();
    said_moves.sort();
    a.says(format!("what moves: {said_moves:?}"), said_moves == moved, &moved);
    a.says_who_moves(&plan.layout, moved);
    let left: BTreeSet<String> = (before.places.iter())
        .filter(|(id, _)| !after.places.contains_key(*id))
        .map(|(_, (tag, ..))| tag.clone())
        .collect();
    let said_leave: BTreeSet<String> = plan.leaving.iter().map(|d| before.tags[d].clone()).collect();
    a.says(
        format!("what leaves its place: {said_leave:?}"),
        said_leave == left,
        &left,
    );
    a.says_what_the_check_finds(&plan.rail, &before, &after);
    let stale: BTreeSet<Id<Connection>> = after.stale.difference(&before.stale).copied().collect();
    let said_stale: BTreeSet<Id<Connection>> = plan.stale.iter().copied().collect();
    a.says(
        format!("ways that no longer valid: {}", said_stale.len()),
        said_stale == stale,
        stale.len(),
    );
    let new_findings: Vec<_> = (after.layout_findings.difference(&before.layout_findings))
        .filter(|(rule, _)| {
            !(rule == "EW-LAY-011" && !plan.stale.is_empty() || FAULT_RULES.contains(&rule.as_str()))
        })
        .collect();
    a.says(
        "nothing else on the layout",
        new_findings.is_empty(),
        &new_findings,
    );
    // The toast's sentences: nothing where nothing follows.
    let told = plan.sentences();
    a.says(
        format!(
            "the toast: {:?}",
            told.iter().map(ew_api::Text::english).collect::<Vec<_>>()
        ),
        told.is_empty()
            == (said_moves.is_empty() && said_leave.is_empty() && plan.rail.is_empty() && stale.is_empty()),
        (&said_moves, &stale),
    );
    a
}

/// The end plate of strip `tag` that its terminals' parts bring, as the strips table keys its row
/// (`<strip>/derived:<copy>:<n>`): the accessory copy the choice of Leave off and Take again names.
fn declared_end_plate(s: &Session, tag: &str) -> Uuid {
    let t = s.navigator_table(ew_api::output::NavKind::Strips);
    (t.nodes.iter())
        .filter(|n| n.cells.first().is_some_and(|c| c == tag) && n.cells.iter().any(|c| c == "End plate"))
        .find_map(|n| n.key.split("/derived:").nth(1)?.split(':').next()?.parse().ok())
        .expect("an end plate its terminals bring")
}

/// On -X1021 of the sample: an end plate added after terminal 3 (the strip grows and pushes what follows it on its
/// rail, whose ways no longer valid), taken off again, the terminals' own end plate left off and taken again, a terminal
/// inserted at the end, and its end brackets given a part of his own of 13.7 mm (they overlap their neighbours).
#[test]
fn a_strip_edit_says_what_follows_on_the_layout() {
    let mut audits = Vec::new();
    let mut s = common::sample();
    let x = device(&s, "-X1021");
    let plate = held(&s, "EW-GEN-EP-1");
    let add = StripEdit::AddAccessory {
        strip: x,
        after_seq: 3,
        kind: "end_plate".to_owned(),
        part: Some(format!("id:{plate}")),
    };
    audits.push(audit_strip(
        &mut s,
        "Add accessory: an end plate after terminal 3",
        x,
        &add,
    ));
    let take_off = StripEdit::RemoveAccessories {
        strip: x,
        indexes: vec![0],
    };
    audits.push(audit_strip(&mut s, "Take off: that end plate", x, &take_off));
    let of = declared_end_plate(&s, "-X1021");
    let leave = StripEdit::Choice {
        strip: x,
        of,
        part: None,
    };
    audits.push(audit_strip(
        &mut s,
        "Leave off: the terminals' end plate",
        x,
        &leave,
    ));
    let again = StripEdit::TakeAgain { strip: x, of };
    audits.push(audit_strip(
        &mut s,
        "Take again: the terminals' end plate",
        x,
        &again,
    ));
    let insert = StripEdit::Insert {
        strip: x,
        before: None,
        count: 1,
        designation: None,
    };
    audits.push(audit_strip(&mut s, "+ Terminal at the end", x, &insert));
    let (bracket, doc) = own_part(&s, "EW-GEN-EB-1", "OWN-EB-13.7", |d| {
        d["mech"]["width"] = json!(13_700_000)
    });
    embed(&mut s, vec![doc]);
    let of = ew_derive::declared_bracket(
        &s.query(),
        s.query().devices().get(Id::from_uuid(x)).expect("-X1021"),
    )
    .expect("the bracket its terminals declare")
    .of
    .as_uuid();
    let replace = StripEdit::Choice {
        strip: x,
        of,
        part: Some(format!("id:{bracket}")),
    };
    let a = audit_strip(&mut s, "Replace part…: its end brackets of 13.7 mm", x, &replace);
    assert!(
        !a.faults.is_empty(),
        "the wider brackets overlap their neighbours, as the check then finds"
    );
    audits.push(a);
    verdict(audits);
}
