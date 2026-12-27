// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A cable's cores follow its own part (doc 08 §7.2), whichever command gave it another part or corrected the one it
//! has: the normaliser `cable_cores`.
// A reader of ew-model's raw API (ADR-0001 amendment 2): the workspace clippy.toml guard does not apply here.
#![allow(clippy::disallowed_methods)]

use crate::common;

use common::*;
use ew_commands::commands::{
    AssignModeParam, AssignPart, ConductorSpec, CreateCable, DefinePotential, DeleteSelection, EditPartCopy,
    KeepPart, KindName, SetBusCable, TargetRef, UpdateLibraryCopies,
};
use ew_commands::{CmdError, DynCommand, Engine, Receipt};
use ew_format::library_copy_hash;
use ew_ids::Id;
use ew_model::Model;
use ew_model::fixture::*;
use ew_schema::{
    Cable, Conductor, Connection, ConnectionKind, Device, LibCopy, LibDocument, Part, PotentialType, Record,
    Sha256,
};
use serde_json::{Value, json};

/// The library of the cable parts, and the one the same item is kept in.
const LIB: u128 = 0x7700;
const KEPT: u128 = 0x7701;

/// A part of 1.5 mm² cores, and one of 2.5 mm²: BN, BU and green-yellow; `NUMBERED`'s are 1, 2 and 3.
const THIN: u128 = 1;
const THICK: u128 = 2;
const NUMBERED: u128 = 3;
/// A part of one core, and one of BN and green-yellow.
const ONE_CORE: u128 = 4;
const AND_GREEN_YELLOW: u128 = 5;

/// A core of a part as `[name, colour code, cross-section]`.
type Core = [&'static str; 3];

const THREE: [Core; 3] = [["BN", "BN", "1.5"], ["BU", "BU", "1.5"], ["GNYE", "GNYE", "1.5"]];

/// [`THREE`] with a black core where its green-yellow one was.
const NO_GREEN_YELLOW: [Core; 3] = [["BN", "BN", "1.5"], ["BU", "BU", "1.5"], ["BK", "BK", "1.5"]];

fn colour(code: &str) -> Value {
    if code == "GNYE" {
        json!(["GN", "YE"])
    } else {
        json!([code])
    }
}

fn with_hash(mut copy: LibCopy<Part>) -> LibCopy<Part> {
    let hash = library_copy_hash(&LibDocument::Part(copy.clone())).expect("a hash");
    copy.sha256 = Sha256(hash);
    copy
}

fn cable_part(library: u128, item: u128, cores: &[Core]) -> LibCopy<Part> {
    let mut c = lib_part(library, item, &format!("CAB-{item}"));
    c.item.kind = ew_schema::PartKind::Cable;
    c.item.sections.cable_cores = cores
        .iter()
        .map(|[core, code, csa]| {
            serde_json::from_value(json!({"core": core, "colour": colour(code), "csa": csa})).expect("a core")
        })
        .collect();
    with_hash(c)
}

fn doc(copy: LibCopy<Part>) -> Value {
    serde_json::to_value(LibDocument::Part(copy)).expect("a document")
}

/// The mini project with the three cable parts, two wires and a bus line.
fn model() -> Model {
    let (p, mut records, _) = mini_project_parts();
    for (n, end) in [(0x4111u128, 0u16), (0x4112, 1)] {
        records.push(Record::Connection(connection(
            id(n),
            Some(PAGE_102),
            cp(FN_102G1, 0),
            cp(FN_T1, end),
        )));
    }
    let mut bus = connection(id(0x4113), Some(PAGE_102), cp(FN_102G1, 1), cp(FN_T1, 1));
    bus.kind = serde_json::from_value::<ConnectionKind>(json!({"bus": {}})).expect("a bus line");
    records.push(Record::Connection(bus));
    let mut lib = library();
    let mut one_core = cable_part(LIB, ONE_CORE, &[THREE[0]]);
    one_core.item.variants = serde_json::from_value(json!([
        {"key": "100m", "name": "100 m", "part_number": "CAB-4-100"}
    ]))
    .expect("a variant");
    let one_core = with_hash(one_core);
    lib.extend(
        [
            cable_part(LIB, THIN, &THREE),
            cable_part(
                LIB,
                THICK,
                &[["BN", "BN", "2.5"], ["BU", "BU", "2.5"], ["GNYE", "GNYE", "2.5"]],
            ),
            cable_part(
                LIB,
                NUMBERED,
                &[["1", "BK", "1.5"], ["2", "BK", "1.5"], ["3", "BK", "1.5"]],
            ),
            one_core,
            cable_part(LIB, AND_GREEN_YELLOW, &[THREE[0], THREE[2]]),
        ]
        .map(LibDocument::Part),
    );
    Model::from_records(p, records, lib).expect("valid model")
}

fn run(e: &mut Engine, cmd: &dyn DynCommand) -> Result<Receipt, CmdError> {
    let preview = e.preview(cmd)?;
    e.commit(preview)
}

fn assign(cable: Id<Device>, item: u128, mode: AssignModeParam) -> AssignPart {
    AssignPart {
        devices: vec![cable],
        part: lib_part_id(LIB, item),
        copies: vec![],
        mode,
        from: None,
        added: None,
        qty: None,
        variant: None,
        on_rail: Default::default(),
        take_off: Vec::new(),
    }
}

/// An engine with a cable of the part `item`, its cores `wired` on the two wires.
fn with_cable(item: u128, wired: [&str; 2]) -> (Engine, Id<Device>) {
    let mut e = engine(model());
    let conductors = wired
        .iter()
        .zip([0x4111u128, 0x4112])
        .map(|(core, wire)| ConductorSpec {
            core: ident(core),
            colour: None,
            csa: None,
            shield: false,
            pair: None,
            wires: vec![id(wire)],
        })
        .collect();
    let create = CreateCable {
        letter: ident("W"),
        cable: Cable::default(),
        conductors,
        ..CreateCable::default()
    };
    let cable: Id<Device> = primary(&run(&mut e, &create).expect("cable.create"));
    run(&mut e, &assign(cable, item, AssignModeParam::ReplaceAll)).expect("the part's cores");
    (e, cable)
}

/// The cable's cores as `name cross-section colour`, by name.
fn cores(e: &Engine, cable: Id<Device>) -> Vec<String> {
    let mut out: Vec<String> = (e.model().table::<Conductor>().iter())
        .filter(|(_, c)| c.cable == cable)
        .map(|(_, c)| {
            let csa = serde_json::to_value(&c.csa).expect("a csa");
            let colour = serde_json::to_value(&c.colour).expect("a colour");
            let colour: Vec<&str> = (colour.as_array().into_iter().flatten())
                .filter_map(Value::as_str)
                .collect();
            format!(
                "{} {} {}",
                c.core.as_str(),
                csa.as_str().unwrap_or("-"),
                colour.concat()
            )
        })
        .collect();
    out.sort();
    out
}

/// The cores the two wires are, by name.
fn wired(e: &Engine) -> [String; 2] {
    [0x4111u128, 0x4112].map(|w| match row::<Connection>(e, id(w)).kind {
        ConnectionKind::Core(k) => row(e, k).core.as_str().to_owned(),
        ref other => panic!("{other:?}"),
    })
}

/// The part `item` as it stands, its cores `cores` of it.
fn corrected(item: u128, cores: &[Core]) -> Value {
    serde_json::to_value(cable_part(LIB, item, cores).item).expect("a part")
}

fn edit(item: u128, part: Value) -> EditPartCopy {
    EditPartCopy {
        copy: lib_part_id(LIB, item),
        part,
        copies: Vec::new(),
        redraw: Vec::new(),
    }
}

/// What a route that changes a cable's part leaves of its cores.
enum Then {
    /// These cores, the wires on these, and one line that names the cable.
    Follow(&'static [&'static str], [&'static str; 2]),
    /// The cores as they were, and no line.
    Stay,
    /// Refused in words, nothing written.
    Refused(&'static str),
}

/// What is done to the cable before its route.
enum Before {
    Nothing,
    /// Its brown core's colour set by hand.
    ByHand,
    /// The part of one core added to it.
    Added,
    /// Its wires' potential said to be protective earth.
    Earthed,
    /// A core of the part, unwired, deleted from it.
    Lacking,
}

/// A route: its name, the cable's part, the cores on its wires, what is done first, the command, what it leaves.
type Route = (
    &'static str,
    u128,
    [&'static str; 2],
    Before,
    Box<dyn Fn(Id<Device>) -> Box<dyn DynCommand>>,
    Then,
);

#[test]
fn a_cables_cores_follow_its_own_part_by_every_route() {
    const THICKER: &[&str] = &["BN 2.5 BN", "BU 2.5 BU", "GNYE 2.5 GNYE"];
    const RENAMED: &[&str] = &["BN 1.5 BN", "BU 1.5 BU", "GNYE 1.5 GNYE"];
    let thick: [Core; 3] = [["BN", "BN", "2.5"], ["BU", "BU", "2.5"], ["GNYE", "GNYE", "2.5"]];
    let more: [Core; 4] = [THREE[0], THREE[1], THREE[2], ["BK", "BK", "1.5"]];
    let routes: Vec<Route> = vec![
        (
            "part.assign",
            THIN,
            ["BN", "BU"],
            Before::Nothing,
            Box::new(|c| Box::new(assign(c, THICK, AssignModeParam::Replace))),
            Then::Follow(THICKER, ["BN", "BU"]),
        ),
        (
            "fields.set",
            THIN,
            ["BN", "BU"],
            Before::Nothing,
            Box::new(|c| {
                Box::new(set_fields(
                    KindName::Device,
                    c.cast(),
                    "parts",
                    json!([{"part": {"copy": lib_part_id(LIB, THICK)}, "qty": "1"}]),
                ))
            }),
            Then::Follow(THICKER, ["BN", "BU"]),
        ),
        (
            "bus.cable.set",
            THIN,
            ["BN", "BU"],
            Before::Nothing,
            Box::new(|c| {
                Box::new(SetBusCable {
                    lines: vec![id(0x4113)],
                    cable: Some(c),
                    create: None,
                    part: Some(lib_part_id(LIB, THICK)),
                    length: None,
                    plug_a: None,
                    plug_b: None,
                    reset: Vec::new(),
                    copies: Vec::new(),
                })
            }),
            Then::Follow(THICKER, ["BN", "BU"]),
        ),
        (
            "part.edit_copy, another size",
            THIN,
            ["BN", "BU"],
            Before::ByHand,
            Box::new(move |_| Box::new(edit(THIN, corrected(THIN, &thick)))),
            Then::Follow(THICKER, ["BN", "BU"]),
        ),
        (
            "part.edit_copy, a core more",
            THIN,
            ["BN", "BU"],
            Before::Nothing,
            Box::new(move |_| Box::new(edit(THIN, corrected(THIN, &more)))),
            Then::Follow(
                &["BK 1.5 BK", "BN 1.5 BN", "BU 1.5 BU", "GNYE 1.5 GNYE"],
                ["BN", "BU"],
            ),
        ),
        (
            "part.edit_copy, wired cores renamed",
            NUMBERED,
            ["1", "3"],
            Before::Nothing,
            Box::new(|_| Box::new(edit(NUMBERED, corrected(NUMBERED, &THREE)))),
            Then::Follow(RENAMED, ["BN", "GNYE"]),
        ),
        (
            "part.edit_copy, fewer cores than wires",
            THIN,
            ["BN", "BU"],
            Before::Nothing,
            Box::new(|_| Box::new(edit(THIN, corrected(THIN, &[THREE[0]])))),
            Then::Refused(" cannot take CAB-1"),
        ),
        (
            "part.edit_copy, a black core where the green-yellow one was and that one renamed",
            THIN,
            ["BN", "GNYE"],
            Before::Earthed,
            Box::new(|_| {
                let moved = [
                    THREE[0],
                    ["2", "BK", "1.5"],
                    ["3", "BK", "1.5"],
                    ["PE", "GNYE", "1.5"],
                ];
                Box::new(edit(THIN, corrected(THIN, &moved)))
            }),
            Then::Follow(
                &["2 1.5 BK", "3 1.5 BK", "BN 1.5 BN", "PE 1.5 GNYE"],
                ["BN", "PE"],
            ),
        ),
        (
            "part.edit_copy, the protective conductor taken out",
            THIN,
            ["BN", "GNYE"],
            Before::Earthed,
            Box::new(|_| Box::new(edit(THIN, corrected(THIN, &NO_GREEN_YELLOW)))),
            Then::Refused("no green-yellow core left for PE or PEN"),
        ),
        (
            "library.update, the protective conductor taken out",
            THIN,
            ["BN", "GNYE"],
            Before::Earthed,
            Box::new(|_| {
                Box::new(UpdateLibraryCopies {
                    copies: vec![doc(cable_part(LIB, THIN, &NO_GREEN_YELLOW))],
                    cp_maps: Vec::new(),
                    embed: Vec::new(),
                    redraw: Vec::new(),
                    keep: Vec::new(),
                })
            }),
            Then::Refused("no green-yellow core left for PE or PEN"),
        ),
        (
            "library.update, another size",
            THIN,
            ["BN", "BU"],
            Before::Nothing,
            Box::new(move |_| {
                Box::new(UpdateLibraryCopies {
                    copies: vec![doc(cable_part(LIB, THIN, &thick))],
                    cp_maps: Vec::new(),
                    embed: Vec::new(),
                    redraw: Vec::new(),
                    keep: Vec::new(),
                })
            }),
            Then::Follow(THICKER, ["BN", "BU"]),
        ),
        (
            "part.assign, fewer cores than wires",
            THIN,
            ["BN", "BU"],
            Before::Nothing,
            Box::new(|c| Box::new(assign(c, ONE_CORE, AssignModeParam::Replace))),
            Then::Refused(" cannot take CAB-4"),
        ),
        (
            "part.assign, fewer cores than wires (variant)",
            THIN,
            ["BN", "BU"],
            Before::Nothing,
            Box::new(|c| {
                Box::new(AssignPart {
                    variant: Some(ident("100m")),
                    ..assign(c, ONE_CORE, AssignModeParam::Replace)
                })
            }),
            Then::Refused(" cannot take CAB-4-100"),
        ),
        (
            "part.assign, no core for a wire that is no PE",
            THIN,
            ["BN", "BU"],
            Before::Nothing,
            Box::new(|c| Box::new(assign(c, AND_GREEN_YELLOW, AssignModeParam::Replace))),
            Then::Refused(" cannot take CAB-5"),
        ),
        (
            "part.assign, the part it has, chosen again",
            THIN,
            ["BN", "BU"],
            Before::ByHand,
            Box::new(|c| Box::new(assign(c, THIN, AssignModeParam::Replace))),
            Then::Follow(RENAMED, ["BN", "BU"]),
        ),
        (
            "part.assign, the part it has, on a cable that lacks a core",
            THIN,
            ["BN", "BU"],
            Before::Lacking,
            Box::new(|c| Box::new(assign(c, THIN, AssignModeParam::Replace))),
            Then::Follow(RENAMED, ["BN", "BU"]),
        ),
        (
            "its added part replaced",
            THIN,
            ["BN", "BU"],
            Before::Added,
            Box::new(|c| {
                Box::new(AssignPart {
                    from: Some(lib_part_id(LIB, ONE_CORE)),
                    added: Some(1),
                    ..assign(c, NUMBERED, AssignModeParam::Replace)
                })
            }),
            Then::Stay,
        ),
        (
            "a cable part added",
            THIN,
            ["BN", "BU"],
            Before::ByHand,
            Box::new(|c| Box::new(assign(c, ONE_CORE, AssignModeParam::Append))),
            Then::Stay,
        ),
        (
            "a correction elsewhere in the part",
            THIN,
            ["BN", "BU"],
            Before::ByHand,
            Box::new(|_| {
                let mut part = corrected(THIN, &THREE);
                part["description"] = json!("A cable");
                Box::new(edit(THIN, part))
            }),
            Then::Stay,
        ),
        (
            "part.keep, the same item kept",
            THIN,
            ["BN", "BU"],
            Before::ByHand,
            Box::new(|_| {
                Box::new(KeepPart {
                    from: lib_part_id(LIB, THIN),
                    to: lib_part_id(KEPT, THIN),
                    copies: vec![doc(cable_part(KEPT, THIN, &THREE))],
                    also: Vec::new(),
                })
            }),
            Then::Stay,
        ),
    ];
    let mut wrong = Vec::new();
    for (route, item, on, first, change, then) in routes {
        let (mut e, cable) = with_cable(item, on);
        match first {
            Before::Nothing => {}
            Before::ByHand => {
                let bn = (e.model().table::<Conductor>().iter())
                    .find(|(_, c)| c.cable == cable && c.core.as_str() == "BN")
                    .map(|(i, _)| i)
                    .expect("the brown core");
                let set = set_fields(KindName::Conductor, bn.cast(), "colour", json!(["BK"]));
                run(&mut e, &set).expect("a colour by hand");
            }
            Before::Added => {
                let add = assign(cable, ONE_CORE, AssignModeParam::Append);
                run(&mut e, &add).expect("a part added");
            }
            Before::Lacking => {
                let spare = (e.model().table::<Conductor>().iter())
                    .find(|(_, c)| c.cable == cable && c.core.as_str() == "GNYE")
                    .map(|(i, _)| i)
                    .expect("the green-yellow core");
                let delete = DeleteSelection {
                    targets: vec![TargetRef {
                        kind: KindName::Conductor,
                        id: spare.cast(),
                    }],
                };
                run(&mut e, &delete).expect("a core deleted");
            }
            Before::Earthed => {
                let earth = DefinePotential {
                    at: cp_param(FN_102G1, 0),
                    name: ident("PE"),
                    ptype: Some(PotentialType::Pe),
                    voltage: None,
                    env: Default::default(),
                    circuit_class: None,
                    props: Default::default(),
                };
                run(&mut e, &earth).expect("protective earth");
            }
        }
        let before = cores(&e, cable);
        let rev = e.model().rev();
        let done = run(&mut e, change(cable).as_ref());
        let said = |done: &Receipt| {
            (done.outcome.notices.iter())
                .filter(|n| n.english().contains("takes the cores of its part"))
                .count()
        };
        let got = |e: &Engine| (cores(e, cable), wired(e));
        match (then, done) {
            (Then::Follow(expected, wires), Ok(done)) => {
                let (now, on) = got(&e);
                if now != expected || on != wires || said(&done) != 1 {
                    let notices = &done.outcome.notices;
                    wrong.push(format!("{route}: {now:?} on {on:?}, said {notices:?}"));
                }
            }
            (Then::Stay, Ok(done)) => {
                let now = cores(&e, cable);
                if now != before || said(&done) != 0 {
                    wrong.push(format!("{route}: {now:?} was {before:?}"));
                }
            }
            (Then::Refused(words), Err(CmdError::Rejected { text, .. })) => {
                if !text.english().contains(words) || e.model().rev() != rev {
                    wrong.push(format!("{route}: refused as {}", text.english()));
                }
            }
            (_, done) => wrong.push(format!("{route}: {done:?}, cores {:?}", cores(&e, cable))),
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
