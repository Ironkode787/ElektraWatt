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
pub(crate) fn kind(of: &[(&str, &str)]) -> String {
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
        def(
            "",
            "coil",
            "master",
            &kind(&[("type", "coil")]),
            1,
            &ends("A1", "A2"),
        ),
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
    import_qet_file(&qet_folder(
        &format!("ew-qet-elements-{name}"),
        "drawn.qet",
        text,
        "",
    ))
    .session
    .expect("a session")
}

/// A relay of one's own, made on the sheet of Parts: a coil A1, A2 and a contact per row of `contacts`.
pub(crate) fn own_relay(s: &mut Session, number: &str, contacts: &[(&str, [&str; 2])]) {
    let coil: (&str, &[&str]) = ("ew.fn.coil", &["A1", "A2"]);
    let contacts = contacts.iter().map(|(what, pins)| (*what, pins.as_slice()));
    let pieces: Vec<_> = [coil].into_iter().chain(contacts).collect();
    own_part(s, number, &pieces);
}

/// A part of one's own, made on the sheet of Parts: a piece per row of `pieces`, what it is and its pins.
pub(crate) fn own_part(s: &mut Session, number: &str, pieces: &[(&str, &[&str])]) {
    let start = ew_api::parts::start_named("device").expect("a device");
    let mut d = s.start_sheet(start).expect("a sheet");
    for (f, v) in [("manufacturer", "Example"), ("part_number", number)] {
        s.set_draft_field(&mut d, f, v).expect(f);
    }
    add_pieces(s, &mut d, pieces);
    let made = s.new_part_command(&d).expect("the part saves");
    run(s, &made.command);
}

/// The rows of `pieces` added to the sheet `d`, which has none yet.
pub(crate) fn add_pieces(s: &Session, d: &mut ew_api::PartSheet, pieces: &[(&str, &[&str])]) {
    for (i, (what, pins)) in pieces.iter().enumerate() {
        d.add_piece();
        let pins = (pins.iter().enumerate()).map(|(k, pin)| (format!("pieces[{i}].pins[{k}]"), *pin));
        for (f, v) in [(format!("pieces[{i}].what"), *what)].into_iter().chain(pins) {
            s.set_draft_field(d, &f, v)
                .unwrap_or_else(|e| panic!("{f}: {e:?}"));
        }
    }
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
    f.sort_by_key(|f| {
        (
            q.functions().get(*f).map(|f| f.role != ew_schema::FnRole::Main),
            *f,
        )
    });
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
pub(crate) fn offer(s: &Session, device: Id<Device>, number: &str) -> PartOffer {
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
pub(crate) fn wires(s: &Session) -> Vec<(String, String)> {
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

pub(crate) fn strs(v: &[&[&str]]) -> Vec<Vec<String>> {
    v.iter()
        .map(|p| p.iter().map(|s| (*s).to_owned()).collect())
        .collect()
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
    assert!(
        !lamp.stands && lamp.misfit.is_some(),
        "a lamp cannot, with the reason: {lamp:?}"
    );
    let drawing = |s: &Session| -> Vec<_> {
        let q = s.query();
        q.reps()
            .iter()
            .map(|(_, r)| (r.symbol, r.pos, r.orient))
            .collect()
    };
    let before = drawing(&s);

    choose(&mut s, k1, "K-22");
    assert_eq!(
        drawn_pins(&s, k1),
        strs(&[&["13", "14"], &["43", "44"], &["A1", "A2"]])
    );
    let free: Vec<String> = (s.unplaced_contacts(k1.as_uuid()).into_iter())
        .map(|(_, slot)| slot)
        .collect();
    assert_eq!(free.len(), 2, "{free:?}");
    assert!(free[0].contains("21") && free[1].contains("31"), "{free:?}");
    let ends: Vec<String> = wires(&s).into_iter().flat_map(|(a, b)| [a, b]).collect();
    assert_eq!(ends.len(), 4);
    assert!(
        ends.contains(&"A1".to_owned()) && ends.contains(&"X1".to_owned()),
        "{ends:?}"
    );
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

/// The project an earlier version made of the QET file `text`, opened now.
pub(crate) fn older(text: &str) -> Session {
    use ew_interop_api::ImportInput;
    // The importer without the starter content leaves each element in QElectroTech's words, as 0.4.5 wrote it.
    let input = ImportInput::new("drawn.qet", text.to_owned().into_bytes()).expect("an input");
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
    let rows = batch
        .records
        .into_iter()
        .filter(|r| !matches!(r, Record::Project(_)));
    let raw =
        (batch.lib.iter()).any(|d| matches!(d, LibDocument::Fndef(c) if c.item.category.1.as_str() == "QET"));
    assert!(raw, "an element in QElectroTech's words");
    // The steps on open run where a session is made of records.
    Session::from_records(project, rows, batch.lib.clone(), SessionOptions::default()).expect("a session")
}

/// A project an earlier version imported holds the elements in QElectroTech's words: it opens as what the importer
/// writes today, once, and its lamp takes a lamp part.
#[test]
fn a_project_an_earlier_version_imported_opens_as_the_importer_writes_it() {
    let today = imported("older-today", &relay());
    let older = older(&relay());
    let of = |s: &Session| -> Vec<_> { own_defs(s).into_iter().map(|c| (c.item, c.sha256)).collect() };
    assert_eq!(of(&older), of(&today), "what a re-import would write");
    assert!(offer(&older, tagged(&older, "-P1"), "EW-GEN-LMP-1").stands);
}

/// Three elements of one symbol QElectroTech says nothing of (-G1, -G2, -G3), with five points named 1 to 5, the first
/// wired from -G1 to -G2.
pub(crate) fn unknown() -> String {
    let points: [(i32, i32, &str, &str); 5] = [
        (-20, -10, "n", "1"),
        (-10, -10, "n", "2"),
        (0, -10, "n", "3"),
        (-10, 10, "s", "4"),
        (10, 10, "s", "5"),
    ];
    let defs = def("", "thing", "simple", "", 1, &points);
    let place = |id: u32, x: u32, tag: &str| placed("thing.elmt", id, (x, 200), 5, tag, true, "", &[]);
    let f = diagram(
        1,
        &[place(1, 100, "-G1"), place(2, 300, "-G2"), place(3, 500, "-G3")],
        &[wire(1, 1, 0, 2, 1, 0, &[])],
    );
    format!(
        r#"<project version="0.80" title="Unknown">{f}<collection><category name="import">{defs}</category></collection></project>"#
    )
}

/// Doc 14 §4.18, What it is…: said once, it holds for every element of the symbol; supplies can stand there, the wire
/// stays, one Undo takes it back, and a re-import of the file finds nothing new and keeps it.
#[test]
fn a_person_says_what_an_unknown_element_is() {
    use ew_schema::starter::FN_BLACKBOX;
    const SUPPLY: &str = "ew.fn.psu-ac-dc";
    let folder = qet_folder("ew-qet-elements-unknown", "drawn.qet", &unknown(), "");
    let mut s = import_qet_file(&folder).session.expect("a session");
    let g1 = tagged(&s, "-G1");
    let main = functions(&s, g1)[0].0.as_uuid();
    let element = s.imported_element(main).expect("an imported element");
    assert_eq!((element.function, element.drawn), (FN_BLACKBOX, 3));
    assert_eq!(element.points, ["1", "2", "3", "4", "5"]);
    assert!(!offer(&s, g1, "EW-GEN-PSU-1").stands, "a box is no supply");
    assert!(ew_api::element_function::element_kinds().any(|k| k.key == SUPPLY));

    // A pin given to two points is refused in words, by its name.
    let twice = s
        .set_element_function(
            element.definition,
            SUPPLY,
            vec![Some(0), Some(0), None, None, None],
        )
        .expect("a command");
    let why = s.execute(&twice).expect_err("refused").to_string();
    assert!(why.contains("Pin L"), "{why}");
    // Nor does it become a terminal.
    let terminal = s
        .set_element_function(element.definition, "ew.fn.terminal", vec![None; 5])
        .expect("a command");
    assert!(s.execute(&terminal).is_err());

    // The points 1 and 2 turned round: 1 is N, 2 is L.
    let pins = vec![Some(1), Some(0), Some(2), Some(3), Some(4)];
    let said = s
        .set_element_function(element.definition, SUPPLY, pins.clone())
        .expect("a command");
    let before = wires(&s).len();
    run(&mut s, &said);
    for tag in ["-G1", "-G2", "-G3"] {
        let device = tagged(&s, tag);
        assert!(
            offer(&s, device, "EW-GEN-PSU-1").stands,
            "a supply can stand at {tag}"
        );
        assert_eq!(
            functions(&s, device)[0].1[..2],
            ["N", "L"],
            "a point is the pin he said"
        );
    }
    assert_eq!(
        wires(&s),
        [("N".to_owned(), "N".to_owned())],
        "the wire stays on its point"
    );
    assert_eq!(before, 1);
    let now = s.imported_element(main).expect("still an imported element");
    assert_eq!(now.function, SUPPLY);
    assert_eq!(
        s.proposed_element_pins(&now, SUPPLY),
        pins,
        "the form opens on what was said"
    );
    choose(&mut s, g1, "EW-GEN-PSU-1");
    assert_eq!(s.imported_element(main), None, "it is what its part is");
    let g2 = tagged(&s, "-G2");
    let main = functions(&s, g2)[0].0.as_uuid();

    // The file again: nothing new, and what he said is kept.
    let library = ew_api::import::StarterLibrary::from_dir(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content"),
    )
    .expect("the starter content");
    let detected = ew_api::import::detect_qet_reimport(
        &s.qet_lineages().expect("the lineages"),
        "drawn.qet",
        unknown().into_bytes(),
        &library,
    )
    .expect("an import of this project")
    .0;
    let ew_api::import::Detected::Lineage(lineage) = detected else {
        panic!("{detected:?}")
    };
    let again = s
        .reimport_qet("drawn.qet", unknown().into_bytes(), &library, &lineage)
        .expect("the re-import");
    if let Some(preview) = again.preview {
        s.commit(preview).expect("applied");
    }
    assert_eq!(s.imported_element(main).expect("the element").function, SUPPLY);

    // One Undo takes it back.
    let mut s = import_qet_file(&qet_folder("ew-qet-elements-undo", "drawn.qet", &unknown(), ""))
        .session
        .expect("a session");
    run(&mut s, &said);
    s.undo(&ew_api::Origin::Gui).expect("undone");
    assert_eq!(s.imported_element(main).map(|e| e.function), Some(FN_BLACKBOX));
}

/// A part of a person's own drawn as a box with the pins `pins`.
pub(crate) fn own_box(s: &mut Session, number: &str, pins: &[&str]) {
    let start = ew_api::parts::start_named("box").expect("a box");
    let mut d = s.start_sheet(start).expect("a sheet");
    for (f, v) in [("manufacturer", "Example"), ("part_number", number)] {
        s.set_draft_field(&mut d, f, v).expect(f);
    }
    for pin in pins {
        d.add_pin(Some(*pin));
    }
    let made = s.new_part_command(&d).expect("the part saves");
    run(s, &made.command);
}

/// A box of a person's own, five pins and no kind, takes his own part drawn as a box with those pins; a part without a
/// wired pin is refused by that pin. A terminal and a function drawn here have no What it is….
#[test]
fn a_box_takes_a_part_with_its_pins() {
    let mut s = imported("box", &unknown());
    let g1 = tagged(&s, "-G1");
    own_box(&mut s, "BOX-5", &["1", "2", "3", "4", "5"]);
    own_box(&mut s, "BOX-4", &["2", "3", "4", "5"]);
    assert!(offer(&s, g1, "BOX-5").stands);
    let short = offer(&s, g1, "BOX-4");
    assert!(!short.stands && short.misfit.is_some(), "{short:?}");
    choose(&mut s, g1, "BOX-5");
    assert_eq!(functions(&s, g1)[0].1, ["1", "2", "3", "4", "5"]);

    let mut s = imported("no-element", &relay());
    own_relay(&mut s, "K-22", TWO_AND_TWO);
    let k1 = tagged(&s, "-K1");
    let coil = functions(&s, k1)[0].0.as_uuid();
    let element = s.imported_element(coil).expect("an imported coil");
    assert_eq!(element.function, "ew.fn.coil");
    choose(&mut s, k1, "K-22");
    assert_eq!(s.imported_element(coil), None, "drawn as its part says now");
}

/// A part added to an imported device (+ Add part…, doc 07 §4.4) that a person made himself: its functions come with
/// it, though the project held none of their definitions.
#[test]
fn a_part_of_ones_own_is_added_to_an_imported_device() {
    let mut s = imported("added", &relay());
    own_relay(&mut s, "AUX-1", TWO_AND_TWO);
    let k1 = tagged(&s, "-K1");
    let before = functions(&s, k1).len();
    let target = PartTarget::Devices {
        devices: vec![k1.as_uuid()],
        mode: AssignMode::Append,
    };
    let pick = offer(&s, k1, "AUX-1").pick;
    let cmd = s.part_pick_command(&target, &pick).expect("the pick's command");
    run(&mut s, &cmd);
    // The part's coil and its four contacts.
    assert_eq!(functions(&s, k1).len(), before + 5);
}

/// Three lamps in a row, each wired from the top of the one before it and numbered `numbers`.
fn lamps(numbers: [&str; 2]) -> String {
    let ends = [(0, -10, "n", "X1"), (0, 10, "s", "X2")];
    let defs = def("40_signaling", "lamp", "simple", "", 1, &ends);
    let place = |id: u32| {
        let tag = format!("-P{id}");
        placed(
            "40_signaling/lamp.elmt",
            id,
            (100 * id, 100),
            2,
            &tag,
            true,
            "",
            &[],
        )
    };
    let numbered =
        |a: u32, n: &str| wire(a, 1, 0, a + 1, 1, 0, &[]).replace(r#"num="""#, &format!(r#"num="{n}""#));
    let f = diagram(
        1,
        &[place(1), place(2), place(3)],
        &[numbered(1, numbers[0]), numbered(2, numbers[1])],
    );
    format!(
        r#"<project version="0.80" title="Lamps">{f}<collection><category name="import">{defs}</category></collection></project>"#
    )
}

/// The findings of rule `rule`.
pub(crate) fn found(s: &Session, rule: &str) -> Vec<ew_checks::Finding> {
    let report = ew_checks::run(&s.query(), &ew_checks::FULL, ew_checks::CheckMode::Release);
    report.findings.into_iter().filter(|f| f.rule == rule).collect()
}

/// QElectroTech's wires of one potential share a number: the finding offers Number wires by potential, which takes it
/// away and keeps the numbers; a number on two potentials is one the switch does not mend, so it is not offered.
#[test]
fn wires_that_share_the_number_of_their_potential_are_numbered_by_potential() {
    let mut s = imported("numbered", &lamps(["1", "1"]));
    let conflict = found(&s, "EW-POT-015");
    assert_eq!(conflict.len(), 1, "{conflict:#?}");
    assert!(ew_api::import::numbers_by_potential(&s));
    let fix = conflict[0].fix.clone().expect("the switch");
    assert_eq!(fix.label.english(), "Number wires by potential");
    run(
        &mut s,
        &AnyCommand {
            name: fix.command,
            params: fix.params,
        },
    );
    assert!(found(&s, "EW-POT-015").is_empty());

    // One number each: nothing to propose.
    assert!(!ew_api::import::numbers_by_potential(&imported(
        "numbered-own",
        &lamps(["1", "2"])
    )));
}

/// The migration report names the device by its tag, not by the ID it had in the file, and the pin numbers of an
/// imported project are high enough to read, as those of a new project are.
#[test]
fn the_report_names_a_device_by_its_tag_and_its_pins_can_be_read() {
    let s = imported("report", &relay().replace("-P1", "-P01"));
    let kept = found(&s, "EW-IMP-103");
    assert!(!kept.is_empty(), "the labels fit no rule");
    for f in &kept {
        let subject = f.subject_english();
        assert!(
            subject.ends_with(" -P01") || subject.ends_with(" -K1"),
            "{subject}"
        );
    }
    assert!(found(&s, "EW-CORE-061").is_empty());
}
