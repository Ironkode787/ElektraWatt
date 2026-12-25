// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What an element imported from QElectroTech is (doc 14 §4.18), as a person meets it: a relay drawn there takes a
//! relay part, one he made himself in Parts, and its free contacts are offered; a project an earlier version imported
//! gets the same when it opens.

use crate::common::{import_qet_file, qet_folder};
use crate::qet_bound::{def, diagram, placed, wire};
use ew_api::{
    AnyCommand, AssignMode, PartOffer, PartOfferQuery, PartPick, PartTarget, Session, SessionOptions,
};
use ew_ids::Id;
use ew_schema::{Device, FnDef, Function, LibDocument, Record};

pub(crate) fn run(s: &mut Session, cmd: &AnyCommand) {
    match s.execute(cmd) {
        Err(ew_api::CmdError::NeedsPreview { .. }) => {
            let p = s.preview(cmd).expect("a preview");
            s.commit(p).expect("committed");
        }
        other => {
            other.expect("committed");
        }
    }
}

/// `kindInformation`s, `type` first.
fn kind(of: &[(&str, &str)]) -> String {
    of.iter()
        .map(|(n, v)| format!(r#"<kindInformation name="{n}">{v}</kindInformation>"#))
        .collect()
}

const NO: &[(&str, &str)] = &[("type", "simple"), ("state", "NO")];

/// A relay as QElectroTech draws it: the coil -K1 (1, points A1 and A2) with two linked NO contacts (2 and 3, their
/// points without names), the lamp -P1 (4), and wires from the coil to the first contact and on to the lamp.
pub(crate) fn relay() -> String {
    let ends = |a, b| [(0, -10, "n", a), (0, 10, "s", b)];
    let defs = [
        def("", "coil", "master", &kind(&[("type", "coil")]), 1, &ends("A1", "A2")),
        def("", "contact", "slave", &kind(NO), 2, &ends("", "")),
        def("40_signaling", "lamp", "simple", "", 3, &ends("X1", "X2")),
    ]
    .concat();
    let f = diagram(
        1,
        &[
            placed("coil.elmt", 1, (100, 100), 2, "-K1", true, "", &[2, 3]),
            placed("contact.elmt", 2, (200, 100), 2, "", false, "", &[1]),
            placed("contact.elmt", 3, (300, 300), 2, "", false, "", &[1]),
            placed("40_signaling/lamp.elmt", 4, (400, 100), 2, "-P1", true, "", &[]),
        ],
        &[wire(1, 1, 0, 2, 2, 0, &[]), wire(2, 2, 1, 4, 3, 0, &[])],
    );
    format!(
        r#"<project version="0.80" title="Relay">{f}<collection><category name="import">{defs}</category></collection></project>"#
    )
}

/// The project of the QET file `text`, imported.
pub(crate) fn imported(name: &str, text: &str) -> Session {
    import_qet_file(&qet_folder(&format!("ew-qet-elements-{name}"), "drawn.qet", text, ""))
        .session
        .expect("a session")
}

/// A relay of one's own, made on the sheet of Parts: a coil A1, A2 and a contact per row of `contacts`.
pub(crate) fn own_relay(s: &mut Session, number: &str, contacts: &[(&str, [&str; 2])]) {
    let start = ew_api::parts::start_named("device").expect("a device");
    let mut d = s.start_sheet(start).expect("a sheet");
    let pieces = [("ew.fn.coil", ["A1", "A2"])].into_iter().chain(contacts.iter().copied());
    for (f, v) in [("manufacturer", "Example"), ("part_number", number)] {
        s.set_draft_field(&mut d, f, v).expect(f);
    }
    for (i, (what, pins)) in pieces.enumerate() {
        d.add_piece();
        for (f, v) in [
            (format!("pieces[{i}].what"), what),
            (format!("pieces[{i}].pins[0]"), pins[0]),
            (format!("pieces[{i}].pins[1]"), pins[1]),
        ] {
            s.set_draft_field(&mut d, &f, v).unwrap_or_else(|e| panic!("{f}: {e:?}"));
        }
    }
    let made = s.new_part_command(&d).expect("the part saves");
    run(s, &made.command);
}

pub(crate) const TWO_AND_TWO: &[(&str, [&str; 2])] = &[
    ("ew.fn.contact-no", ["13", "14"]),
    ("ew.fn.contact-nc", ["21", "22"]),
    ("ew.fn.contact-nc", ["31", "32"]),
    ("ew.fn.contact-no", ["43", "44"]),
];

pub(crate) fn tagged(s: &Session, tag: &str) -> Id<Device> {
    Id::from_uuid(s.resolve_reference(&format!("tag:{tag}")).expect(tag))
}

/// The functions of `device`, the main one first, each with its FnDef and what it prints.
pub(crate) fn functions(s: &Session, device: Id<Device>) -> Vec<(Id<Function>, Vec<String>, bool)> {
    let q = s.query();
    let mut f: Vec<_> = q.idx().functions_of_device(device).collect();
    f.sort_by_key(|f| (q.functions().get(*f).map(|f| f.role != ew_schema::FnRole::Main), *f));
    f.into_iter()
        .map(|f| {
            let pins = q.get::<ew_derive::FunctionCps>(f);
            let drawn = q.idx().reps_of_function(f).next().is_some();
            (f, pins.iter().map(|c| c.designation.to_string()).collect(), drawn)
        })
        .collect()
}

/// The pins the drawn functions of `device` print, in order.
pub(crate) fn drawn_pins(s: &Session, device: Id<Device>) -> Vec<Vec<String>> {
    let mut out: Vec<_> = (functions(s, device).into_iter())
        .filter(|f| f.2)
        .map(|f| f.1)
        .collect();
    out.sort();
    out
}

/// The offer of the part numbered `number` for `device`'s main function.
fn offer(s: &Session, device: Id<Device>, number: &str) -> PartOffer {
    s.part_offers(&PartOfferQuery {
        text: number.to_owned(),
        function: Some(functions(s, device)[0].0.as_uuid()),
        ..PartOfferQuery::default()
    })
    .into_iter()
    .find(|o| o.part_number == number)
    .unwrap_or_else(|| panic!("{number} is listed"))
}

pub(crate) fn choose(s: &mut Session, device: Id<Device>, number: &str) {
    let pick: PartPick = offer(s, device, number).pick;
    let target = PartTarget::Devices {
        devices: vec![device.as_uuid()],
        mode: AssignMode::Own,
    };
    let cmd = s.part_pick_command(&target, &pick).expect("the pick's command");
    run(s, &cmd);
}

/// The wires' ends as `tag:pin` pairs.
fn wires(s: &Session) -> Vec<(String, String)> {
    let q = s.query();
    let end = |e: &ew_schema::Endpoint| match e {
        ew_schema::Endpoint::Cp(f, idx) => {
            let pins = q.get::<ew_derive::FunctionCps>(*f);
            let pin = pins.iter().find(|p| p.idx == *idx).expect("a pin");
            pin.designation.to_string()
        }
        other => format!("{other:?}"),
    };
    let mut out: Vec<_> = (q.connections().iter())
        .map(|(_, c)| (end(&c.a), end(&c.b)))
        .collect();
    out.sort();
    out
}

fn strs(v: &[&[&str]]) -> Vec<Vec<String>> {
    v.iter().map(|p| p.iter().map(|s| (*s).to_owned()).collect()).collect()
}

/// Doc 14 §4.18: relays can stand at the coil, a lamp cannot; once the relay is chosen, one a person made himself, the
/// two contacts print two different pairs, their wires stay on them, and the two contacts not drawn are offered.
#[test]
fn an_imported_relay_takes_a_part_of_ones_own_and_offers_its_free_contacts() {
    let mut s = imported("relay", &relay());
    let k1 = tagged(&s, "-K1");
    own_relay(&mut s, "K-22", TWO_AND_TWO);
    assert!(offer(&s, k1, "K-22").stands, "his relay can stand there");
    assert!(offer(&s, k1, "EW-GEN-CON-1").stands, "one of the starter too");
    let lamp = offer(&s, k1, "EW-GEN-LMP-1");
    assert!(!lamp.stands && lamp.misfit.is_some(), "a lamp cannot, with the reason: {lamp:?}");
    let drawing = |s: &Session| -> Vec<_> {
        let q = s.query();
        q.reps().iter().map(|(_, r)| (r.symbol, r.pos, r.orient)).collect()
    };
    let before = drawing(&s);

    choose(&mut s, k1, "K-22");
    assert_eq!(drawn_pins(&s, k1), strs(&[&["13", "14"], &["43", "44"], &["A1", "A2"]]));
    let free: Vec<String> = (s.unplaced_contacts(k1.as_uuid()).into_iter()).map(|(_, slot)| slot).collect();
    assert_eq!(free.len(), 2, "{free:?}");
    assert!(free[0].contains("21") && free[1].contains("31"), "{free:?}");
    let ends: Vec<String> = wires(&s).into_iter().flat_map(|(a, b)| [a, b]).collect();
    assert_eq!(ends.len(), 4);
    assert!(ends.contains(&"A1".to_owned()) && ends.contains(&"X1".to_owned()), "{ends:?}");
    assert_eq!(drawing(&s), before, "the page looks as before");
    // The lamp takes a lamp.
    assert!(offer(&s, tagged(&s, "-P1"), "EW-GEN-LMP-1").stands);
    // One step back takes the part and its free contacts away.
    s.undo(&ew_api::Origin::Gui).expect("undone");
    assert_eq!(functions(&s, k1).len(), 3);
}

/// The FnDefs of a project's own library, by their ID.
fn own_defs(s: &Session) -> Vec<ew_schema::LibCopy<FnDef>> {
    let q = s.query();
    let project = q.project().id.as_uuid();
    (q.fndefs().iter())
        .filter(|(_, c)| c.library_id.as_uuid() == project)
        .map(|(_, c)| (**c).clone())
        .collect()
}

/// A project an earlier version imported holds the elements in QElectroTech's words: it opens as what the importer
/// writes today, once, and its lamp takes a lamp part.
#[test]
fn a_project_an_earlier_version_imported_opens_as_the_importer_writes_it() {
    use ew_interop_api::ImportInput;
    let today = imported("older-today", &relay());
    // The importer without the starter content leaves each element in QElectroTech's words, as 0.4.5 wrote it.
    let input = ImportInput::new("drawn.qet", relay().into_bytes()).expect("an input");
    let mut ctx = ew_import_qet::project::new_project_context();
    let batch = ew_import_qet::QetProjectImporter::new()
        .import(&input, &mut ctx)
        .expect("the import");
    let project = (batch.records.iter())
        .find_map(|r| match r {
            Record::Project(p) => Some(p.clone()),
            _ => None,
        })
        .expect("a project");
    let rows = batch.records.into_iter().filter(|r| !matches!(r, Record::Project(_)));
    let raw = (batch.lib.iter()).any(|d| matches!(d, LibDocument::Fndef(c) if c.item.category.1.as_str() == "QET"));
    assert!(raw, "an element in QElectroTech's words");
    // The steps on open run where a session is made of records.
    let older =
        Session::from_records(project, rows, batch.lib.clone(), SessionOptions::default()).expect("a session");
    let of = |s: &Session| -> Vec<_> { own_defs(s).into_iter().map(|c| (c.item, c.sha256)).collect() };
    assert_eq!(of(&older), of(&today), "what a re-import would write");
    assert!(offer(&older, tagged(&older, "-P1"), "EW-GEN-LMP-1").stands);
}
