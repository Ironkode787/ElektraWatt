// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The previews of the commands that are no part's change, audited as the module above says: the cards of a bulk
//! command (Renumber wires, renumbering devices and pages), a paste, and the Fix of a finding.

use super::*;

// -----------------------------------------------------------------------------------------------------------------
// The cards of a bulk command: Renumber wires, renumbering devices and pages, the Fix of a finding.

/// A bulk card's preview (`Session::preview`) compared with its commit: the records it lists
/// (`Session::preview_entities`), the derived values it says change (`Session::derived_diff`), each wire whose number
/// changes by its two ends (`Session::preview_wire_ends`) and, for Renumber wires, its lead's counts
/// (`Session::renumber_wires_counts`: the numbers that change and the wire markers with them).
fn audit_card(s: &mut Session, preview: &str, case: &str, cmd: &AnyCommand) -> Audit {
    let mut a = Audit::new(preview, case);
    let p = s
        .preview(cmd)
        .unwrap_or_else(|e| panic!("{preview} ({case}): {e}"));
    let entities = s.preview_entities(&p);
    let derived = s.derived_diff(&p);
    let counts = s.renumber_wires_counts(&p);
    let folios = s.preview_folios(&p);
    // Each wire whose number changes, by its two ends (`Session::preview_wire_ends`, the Renumber wires card's rows).
    let wires: Vec<Uuid> = derived.wires.iter().map(|w| w.key.as_uuid()).collect();
    let ends = s.preview_wire_ends(&p, &wires);
    let (before, model) = (Seen::of(s), s.world().model.clone());
    s.commit(p).expect("the card's Apply commits");
    let after = Seen::of(s);
    entities_hold(&mut a, &entities, &model, &s.world().model);
    derived_holds(&mut a, &derived, &before, &after);
    let q = s.query();
    let set = q.get::<ew_derive::WireRecordSet>(());
    for (w, said) in derived.wires.iter().zip(&ends) {
        let did = (set.iter().find(|r| r.wire.id == w.key)).map(|r| {
            [0, 1].map(|i| ew_derive::end_label(&q, r, r.wire.ends[i].cp, &ew_derive::short_names(&q)))
        });
        a.says(
            format!("wire {} runs {said:?}", w.after),
            said.is_some() && *said == did,
            &did,
        );
    }
    if let Some((in_scope, changed, markers)) = counts {
        let numbers: BTreeSet<Id<Connection>> = (before.numbers.iter())
            .filter(|(w, n)| after.numbers.get(*w).is_some_and(|m| m != *n))
            .map(|(w, _)| *w)
            .collect();
        a.says(
            format!("{changed} numbers change"),
            changed == numbers.len(),
            numbers.len(),
        );
        let marked = (before.markers.iter())
            .filter(|(k, m)| numbers.contains(&k.0) && after.markers.get(*k).is_some_and(|n| n != *m))
            .count();
        a.says(
            format!("{markers} wire markers change"),
            markers == marked,
            marked,
        );
        a.says(
            format!("{} keep their number", in_scope.saturating_sub(changed)),
            in_scope >= changed,
            in_scope,
        );
    }
    // The folios the card names for each page.
    let q = s.query();
    let now: Vec<(Uuid, String)> = (q.get::<ew_derive::PageOrder>(()).entries.iter())
        .filter_map(|e| match e.page {
            ew_derive::PageRef::Drawn(p) => Some((p.as_uuid(), e.folio.clone())),
            _ => None,
        })
        .collect();
    a.says("the folios of the pages", folios == now, &now);
    a
}

/// The carrier of the sample's wire printed `number`.
fn wire(s: &Session, number: &str) -> Uuid {
    s.wire_numbers()
        .into_iter()
        .find(|(_, n)| n == number)
        .map(|(w, _)| w)
        .unwrap_or_else(|| panic!("no wire {number}"))
}

/// Renumber wires on page 102 of the sample: as drawn (nothing follows), after a wire before others is deleted (those
/// after it close the gap), with a number typed by hand inside the page's range, left as it is and taken with the
/// others; Renumber devices of the project with a tag typed by hand; Renumber pages of section 1 with a gap.
#[test]
fn the_bulk_cards_say_what_their_apply_does() {
    let mut audits = Vec::new();
    let page = |s: &Session, folio: &str| s.page_tables(folio).expect("a drawn page").page.to_string();
    let renumber = |s: &Session, frozen: bool| AnyCommand {
        name: "numbering.renumber_wires".into(),
        params: json!({"scope": {"pages": [page(s, "102")]}, "include_frozen": frozen}),
    };
    // As drawn: nothing follows.
    let mut s = common::sample();
    let cmd = renumber(&s, false);
    audits.push(audit_card(&mut s, "Renumber wires", "nothing follows", &cmd));
    // A wire before the others deleted.
    let mut s = common::sample();
    let gone = wire(&s, "102.2");
    common::run_cmd(
        &mut s,
        "edit.delete",
        json!({"targets": [{"kind": "connection", "id": gone.to_string()}]}),
    );
    let cmd = renumber(&s, false);
    audits.push(audit_card(&mut s, "Renumber wires", "a gap closed", &cmd));
    // A number typed by hand inside the range: left, then taken.
    for (case, frozen) in [
        ("a number typed by hand, left", false),
        ("a number typed by hand, taken", true),
    ] {
        // 102.4 deleted, its number typed on 102.8: a number by hand inside the range the others take.
        let mut s = common::sample();
        let gone = wire(&s, "102.4");
        common::run_cmd(
            &mut s,
            "edit.delete",
            json!({"targets": [{"kind": "connection", "id": gone.to_string()}]}),
        );
        let typed = wire(&s, "102.8");
        common::run_cmd(
            &mut s,
            "fields.set",
            json!({"kind": "connection", "targets": [typed.to_string()], "path": "number", "value": {"frozen": "102.4"}}),
        );
        let cmd = renumber(&s, frozen);
        audits.push(audit_card(&mut s, "Renumber wires", case, &cmd));
    }
    // Renumber devices of the project, one tag typed by hand.
    let mut s = common::sample();
    let f1 = device(&s, "-102F1");
    common::run_cmd(
        &mut s,
        "fields.set",
        json!({"kind": "device", "targets": [f1.to_string()], "path": "tag.counter", "value": 7}),
    );
    let cmd = AnyCommand {
        name: "numbering.renumber".into(),
        params: json!({"scope": "project", "options": {"only_nonconforming": false}}),
    };
    audits.push(audit_card(
        &mut s,
        "Renumber devices",
        "a counter typed by hand",
        &cmd,
    ));
    // Renumber pages of section 1 from 110 in steps of 3.
    let mut s = common::sample();
    let section = s
        .query()
        .sections()
        .iter()
        .find(|(_, x)| x.number == 1)
        .map(|(id, _)| id.as_uuid())
        .expect("section 1");
    let cmd = AnyCommand {
        name: "page.renumber".into(),
        params: json!({"scope": {"section": section.to_string()}, "start": 110, "step": 3}),
    };
    audits.push(audit_card(
        &mut s,
        "Renumber pages",
        "a section from 110 in steps of 3",
        &cmd,
    ));
    verdict(audits);
}

// -----------------------------------------------------------------------------------------------------------------
// A paste (the paste tool's label after its preview).

/// The paste tool's label for `fragment` put down on `folio` at `at` once previewed, compared with the `edit.paste` it
/// commits: the symbols, wires and other items it says it puts on the page (`window::paste_counts`), the tags it
/// predicts (the preview's derived tags of the devices it makes) and the notices it shows. Before its first preview
/// the label counts the fragment's records (`ParsedFragment::counts`): named, not compared.
fn audit_paste(s: &mut Session, case: &str, text: &str, folio: &str, at: [i64; 2]) -> Audit {
    let mut a = Audit::new("Paste", case);
    let parsed = ew_api::window::parse_fragment(text).expect("the copy reads");
    a.cannot(
        &format!("the label before its first preview, {:?}", parsed.counts()),
        "it counts what the fragment carries until the paste's preview says what it puts down",
    );
    let cmd = AnyCommand {
        name: "edit.paste".into(),
        params: json!({"page": s.page_tables(folio).expect("a drawn page").page.to_string(), "at": at,
            "fragment": parsed.params}),
    };
    let p = s.preview(&cmd).expect("the paste previews");
    let (symbols, wires, other) = ew_api::window::paste_counts(&p);
    let predicted: BTreeSet<String> = s
        .derived_diff(&p)
        .tags
        .iter()
        .filter(|t| t.before.is_empty())
        .map(|t| t.after.clone())
        .collect();
    let notices = p.outcome().notices.len();
    let before = Seen::of(s);
    let receipt = s.commit(p).expect("the paste commits");
    let after = Seen::of(s);
    let made = |kind: ew_schema::Kind| receipt.created.iter().filter(|k| k.0 == kind).count();
    a.says(
        format!("{symbols} symbols"),
        made(ew_schema::Kind::Representation) == symbols,
        made(ew_schema::Kind::Representation),
    );
    // The wires it puts down end at what it puts down; a wire of the page that a pasted symbol cuts is not one of them.
    let laid = {
        let q = s.query();
        let created: BTreeSet<_> = receipt.created.iter().copied().collect();
        let ours = |e: &ew_schema::Endpoint| match e {
            ew_schema::Endpoint::Cp(f, _) => created.contains(&(ew_schema::Kind::Function, f.cast())),
            ew_schema::Endpoint::Junction(j) => created.contains(&(ew_schema::Kind::Junction, j.cast())),
            ew_schema::Endpoint::Unknown(_) => false,
        };
        (receipt.created.iter())
            .filter(|k| k.0 == ew_schema::Kind::Connection)
            .filter(|k| {
                q.connections()
                    .get(k.1.cast())
                    .is_some_and(|c| ours(&c.a) && ours(&c.b))
            })
            .count()
    };
    a.says(format!("{wires} wires"), laid == wires, laid);
    let items = made(ew_schema::Kind::PageItem) + made(ew_schema::Kind::StructureBox);
    a.says(format!("{other} other items"), items == other, items);
    let tags: BTreeSet<String> = (after.tags.iter())
        .filter(|(d, _)| !before.tags.contains_key(*d))
        .map(|(_, t)| t.clone())
        .filter(|t| !t.is_empty())
        .collect();
    a.says(format!("the tags {predicted:?}"), predicted == tags, &tags);
    a.says(
        format!("{notices} notices"),
        receipt.outcome.notices.len() == notices,
        receipt.outcome.notices.len(),
    );
    a
}

/// -102F1 and -102Q1 of the sample copied: pasted on page 103 (they take its tags), and on page 102 itself, which
/// already holds their tags; a copy of the small project's breaker pasted beside it.
#[test]
fn a_paste_says_what_it_puts_down() {
    let mut audits = Vec::new();
    let reps = |s: &Session, tags: &[&str]| -> Vec<Uuid> {
        let devices: Vec<Uuid> = tags.iter().map(|t| device(s, t)).collect();
        (s.page_tables("102").expect("102").reps.iter())
            .filter(|r| r.device.is_some_and(|d| devices.contains(&d)))
            .map(|r| r.id)
            .collect()
    };
    let at = |text: &str, steps: i64| {
        let f = ew_api::window::parse_fragment(text).expect("reads").params;
        let x = f["anchor"][0].as_i64().unwrap() + steps * 7_937_500;
        [x, f["anchor"][1].as_i64().unwrap()]
    };
    for (case, folio, steps) in [
        ("onto another page", "103", 0),
        ("onto the page that holds its tags", "102", 8),
    ] {
        let mut s = common::sample();
        let text = s
            .copy_fragment(&reps(&s, &["-102F1", "-102Q1"]))
            .expect("copied")
            .text;
        audits.push(audit_paste(&mut s, case, &text, folio, at(&text, steps)));
    }
    let (mut s, f1) = own_project();
    let text = s.copy_fragment(&reps_on_first_page(&s, f1)).expect("copied").text;
    let folio = s.page_labels().first().cloned().expect("a page");
    audits.push(audit_paste(
        &mut s,
        "a part of his own beside itself",
        &text,
        &folio,
        at(&text, 6),
    ));
    // His breaker pasted onto a straight wire of the page between two push buttons: the wire is cut at its pins
    // (`connection_split` adds a connection), which the paste does not put down.
    let (mut s, f1) = own_project();
    let page = common::first_page(&s);
    let button = |s: &mut Session, y: i64| -> Uuid {
        let library = common::library_part(s, "EW-GEN-PB-1");
        let symbol = s
            .starter_symbol_copy("ew.iec.pushbutton-no@qet10")
            .expect("a starter symbol");
        let r = common::run_cmd(
            s,
            "device.place",
            json!({"page": page.to_string(), "symbol": symbol.to_string(), "pos": [40 * STEP, y * STEP],
                "target": {"from_part": {"part": library.to_string(), "template": 0, "letter": "S"}}}),
        );
        let rep: Id<Representation> = r.outcome.primary.expect("the representation").1.cast();
        s.query().reps().get(rep).expect("placed").functions[0].as_uuid()
    };
    let (top, bottom) = (button(&mut s, 10), button(&mut s, 50));
    common::run_cmd(
        &mut s,
        "connection.draw",
        json!({"a": {"cp": {"function": top.to_string(), "idx": 1}},
            "b": {"cp": {"function": bottom.to_string(), "idx": 0}}, "page": page.to_string(),
            "route": [[40 * STEP, 11 * STEP], [40 * STEP, 50 * STEP]]}),
    );
    let text = s.copy_fragment(&reps_on_first_page(&s, f1)).expect("copied").text;
    let breaker_at = {
        let q = s.query();
        let r = reps_on_first_page(&s, f1)[0];
        let rep = q.reps().get(Id::from_uuid(r)).expect("the breaker's symbol");
        [rep.pos.x.0, rep.pos.y.0]
    };
    let anchor = ew_api::window::parse_fragment(&text).expect("reads").params["anchor"].clone();
    let onto = [
        anchor[0].as_i64().unwrap() + 40 * STEP - breaker_at[0],
        anchor[1].as_i64().unwrap() + 20 * STEP - breaker_at[1],
    ];
    let wires_before = s.query().connections().len();
    let mut a = audit_paste(
        &mut s,
        "a part of his own onto a wire of the page",
        &text,
        &folio,
        onto,
    );
    let cut = s.query().connections().len() - wires_before;
    a.says("the wire it lands on is cut at its pins", cut == 1, cut);
    audits.push(a);
    verdict(audits);
}

// -----------------------------------------------------------------------------------------------------------------
// The Fix of a finding.

/// Each finding of `s` with a fix that is a command, fixed on its own copy of the set-up (`fresh`): the card's records
/// and derived values compared with the commit, and the finding no longer asks for anything after it (it is gone, or
/// stays as an info without a fix). A fix that opens a place of the window, not a command, is named.
fn audit_fixes(fresh: &dyn Fn() -> Session, setup: &str) -> Vec<Audit> {
    let findings: Vec<ew_api::checks::Finding> = fresh()
        .check(&ew_api::checks::FULL, ew_api::checks::CheckMode::Online)
        .findings
        .into_iter()
        .filter(|f| f.is_open() && f.fix.is_some())
        .collect();
    assert!(!findings.is_empty(), "{setup}: a finding with a fix");
    let mut out = Vec::new();
    for f in findings {
        let fix = f.fix.clone().expect("a fix");
        let case = format!("{setup}, {} {}", f.rule, fix.label.english());
        let mut s = fresh();
        let cmd = AnyCommand {
            name: fix.command.clone(),
            params: fix.params.clone(),
        };
        if let Err(ew_api::CmdError::UnknownCommand { .. }) = s.preview(&cmd) {
            let mut a = Audit::new("Fix", &case);
            a.cannot(
                &format!("{} {}", fix.command, fix.label.english()),
                "it opens a place of the window and changes nothing",
            );
            out.push(a);
            continue;
        }
        let mut a = audit_card(&mut s, "Fix", &case, &cmd);
        let still = s
            .check(&ew_api::checks::FULL, ew_api::checks::CheckMode::Online)
            .findings
            .into_iter()
            .find(|g| g.fingerprint == f.fingerprint && g.is_open() && g.fix.is_some());
        a.says(
            format!("{} is fixed", f.subject_english()),
            still.is_none(),
            still.map(|g| g.rule),
        );
        out.push(a);
    }
    out
}

/// The fixes of the sample without its bond B1 (EW-POT-001) and without the door lamp's 0 V wire (EW-POT-009).
#[test]
fn a_fix_does_what_its_finding_says() {
    let without = |keep: &'static dyn Fn(&ew_schema::Record) -> bool| {
        move || {
            let (project, mut records, lib) = common::sample_records();
            records.retain(|r| keep(r));
            common::session_of(project, records, lib)
        }
    };
    let lamp = wire(&common::sample(), "102.9");
    let lamp: &'static Uuid = Box::leak(Box::new(lamp));
    let mut audits = audit_fixes(
        &without(&|r| !matches!(r, ew_schema::Record::Bond(_))),
        "no bond B1",
    );
    let keep: &'static dyn Fn(&ew_schema::Record) -> bool = Box::leak(Box::new(
        move |r: &ew_schema::Record| !matches!(r, ew_schema::Record::Connection(c) if c.id.as_uuid() == *lamp),
    ));
    audits.extend(audit_fixes(&without(keep), "no wire 102.9"));
    verdict(audits);
}
