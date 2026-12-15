// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Shared helpers of the integration tests: the mini project fixture (`ew_model::fixture`) with a library that
//! adds a two-CP symbol, and engines with a seeded ID source.

#![allow(dead_code)]
// A reader of ew-model's raw API (ADR-0001 amendment 2): the workspace clippy.toml guard does not apply here.
#![allow(clippy::disallowed_methods)]

use ew_commands::commands::{CreateEnclosure, CreateLayoutSpace, EndpointParam, KindName, SetFields};
use ew_commands::{CmdError, Engine, EngineOptions, HistoryLimits, Receipt};
use ew_ids::{Id, Uuid};
use ew_model::{AnyKey, Entity, Model};
use ew_schema::{
    AnyId, Device, Dir4, Enclosure, EnclosureSection, Endpoint, Extra, FnDef, Function, KeyedList, Kind,
    LayoutSpace, LibCopy, LibDocument, MechData, MountKind, MountingSurface, Page, Part, PartRef, PartUse,
    PlateSection, Project, RailSection, Record, Section, SymbolCp, SymbolDef,
};
use ew_testids::SeededSource;
use ew_units::{Dec3, Nm, Pose3, Pt2, Quat9};

use ew_model::fixture::*;

/// The seed of [`engine`].
pub const SEED: u64 = 7;

/// A symbol copy with two CPs: CP 0 at (0, 0) and CP 1 at (0, 10 mm), both pointing along the y axis,
/// drawing FnDef CPs 0 and 1. Its `fndef` reference resolves to [`FNDEF_TWO`].
pub const SYM_TWO: Id<SymbolDef> = id(0x60);
/// The FnDef copy `v5(NS_LIBCOPY, LIBRARY_X ‖ ITEM_X)` that [`SYM_TWO`] resolves to: CPs "1" and "2".
pub fn fndef_two() -> Id<FnDef> {
    ew_ids::v5::lib_copy_id(LIBRARY_X, ITEM_X)
}

/// 10 mm in nanometres (symbol geometry; not a position of the fixture pages' connection grid).
pub const MM10: i64 = 10_000_000;

/// One position step of the tests on the connection grid of the fixture pages (QET 10 px =
/// `7_937_500/3` nm): three grid steps, 30 px = 7.9375 mm, exactly representable, so every multiple of
/// `G` is on the grid. Representation positions, move deltas, split points and route vertices of the
/// tests are multiples of `G`.
pub const G: i64 = 7_937_500;

/// A point in nanometres.
pub fn pt(x: i64, y: i64) -> Pt2 {
    Pt2::new(Nm(x), Nm(y))
}

/// The two-CP symbol copy.
pub fn symbol_two() -> ew_schema::LibCopy<SymbolDef> {
    let mut copy = symbol_using(SYM_TWO, LIBRARY_X, ITEM_X);
    copy.item.cps = KeyedList::from_vec(vec![
        SymbolCp {
            idx: 0,
            fn_cp: 0,
            pos: pt(0, 0),
            dir: Dir4::Up,
            discipline: Default::default(),
            interface: None,
            port_label: None,
            extra: Extra::new(),
        },
        SymbolCp {
            idx: 1,
            fn_cp: 1,
            pos: pt(0, MM10),
            dir: Dir4::Down,
            discipline: Default::default(),
            interface: None,
            port_label: None,
            extra: Extra::new(),
        },
    ])
    .expect("distinct CP indexes");
    copy
}

/// The mini project library plus [`symbol_two`] and its FnDef copy.
pub fn library() -> Vec<LibDocument> {
    let (_, _, mut lib) = mini_project_parts();
    lib.push(LibDocument::Fndef(fndef_copy_for(LIBRARY_X, ITEM_X, &["1", "2"])));
    lib.push(LibDocument::Symbol(symbol_two()));
    lib
}

/// The mini project row.
pub fn project() -> Project {
    mini_project_parts().0
}

/// A model with the project row and [`library`] only: the starting point of command-built models.
pub fn empty_model() -> Model {
    Model::from_records(project(), [], library()).expect("library-only model is valid")
}

/// The mini model plus [`symbol_two`] and its FnDef copy.
pub fn mini_model() -> Model {
    let (p, r, _) = mini_project_parts();
    Model::from_records(p, r, library()).expect("the mini project is valid")
}

/// The mini model with `f` applied to its records first.
pub fn mini_model_with(f: impl FnOnce(&mut Vec<Record>)) -> Model {
    let (p, mut records, _) = mini_project_parts();
    f(&mut records);
    Model::from_records(p, records, library()).expect("valid model")
}

/// Section 2 (200–299) of [`below_range_model`].
pub const SEC2_BELOW: Id<Section> = id(0x9200);
/// Page 150 of section 2 in [`below_range_model`]: below its section's range.
pub const PAGE_150: Id<Page> = id(0x9150);

/// The mini model as a project saved before the ranges were held (0.4.0): section 2 (200–299) holds page 150, which a
/// renumbering left below its range.
pub fn below_range_model() -> Model {
    mini_model_with(|records| {
        records.push(Record::Section(section(SEC2_BELOW, 2, 200, 299, "Control")));
        records.push(Record::Page(page(
            PAGE_150,
            Some(SEC2_BELOW),
            150,
            "Control 24 V DC",
        )));
    })
}

/// Connection point `idx` of `function`, as a command parameter.
pub fn cp_param(function: Id<Function>, idx: u16) -> EndpointParam {
    EndpointParam::Cp { function, idx }
}

/// An engine over `model` with a seeded ID source ([`SEED`]) and default history limits.
pub fn engine(model: Model) -> Engine {
    engine_seeded(model, SEED)
}

/// An engine over `model` with a seeded ID source.
pub fn engine_seeded(model: Model, seed: u64) -> Engine {
    Engine::new(
        model,
        EngineOptions {
            ids: Some(Box::new(SeededSource::new(seed))),
            ..EngineOptions::default()
        },
    )
}

/// An engine with explicit history limits.
pub fn engine_with_limits(model: Model, limits: HistoryLimits) -> Engine {
    Engine::new(
        model,
        EngineOptions {
            ids: Some(Box::new(SeededSource::new(SEED))),
            history: limits,
            ..EngineOptions::default()
        },
    )
}

/// Every record of a model as `(key, canonical JSON)`: equal lines mean byte-identical records.
pub fn lines(model: &Model) -> Vec<(AnyKey, String)> {
    ew_commands::rows::model_lines(model).expect("every record has a JSON form")
}

/// The typed ID of an outcome key or created key.
pub fn typed<T>(key: AnyKey) -> Id<T> {
    key.1.cast()
}

/// A UUID from a number (placeholder IDs).
pub fn uuid(n: u128) -> Uuid {
    Uuid::from_u128(n)
}

/// A row of the engine's model; panics when it does not exist.
pub fn row<T: Entity<Marker = T>>(e: &Engine, id: Id<T>) -> std::sync::Arc<T> {
    e.model().table::<T>().get(&id).expect("row exists").clone()
}

/// The IDs of the rows of `kind` that a receipt created.
pub fn created<T>(r: &Receipt, kind: Kind) -> Vec<Id<T>> {
    r.created
        .iter()
        .filter(|k| k.0 == kind)
        .map(|k| typed(*k))
        .collect()
}

/// The primary outcome of a receipt, typed.
pub fn primary<T>(r: &Receipt) -> Id<T> {
    typed(r.outcome.primary.expect("primary outcome"))
}

/// Panics unless the result is a rejection.
#[track_caller]
pub fn rejected<T: std::fmt::Debug>(r: Result<T, CmdError>) {
    match r {
        Err(CmdError::Rejected { .. }) => {}
        other => panic!("expected a rejection, got {other:?}"),
    }
}

/// Panics unless the result is `NotFound`.
#[track_caller]
pub fn not_found<T: std::fmt::Debug>(r: Result<T, CmdError>) {
    match r {
        Err(CmdError::NotFound { .. }) => {}
        other => panic!("expected NotFound, got {other:?}"),
    }
}

/// The path of an `InvalidParams` refusal of `command`; panics on anything else.
#[track_caller]
pub fn invalid_path<T: std::fmt::Debug>(r: Result<T, CmdError>, command: &str) -> String {
    match r {
        Err(CmdError::InvalidParams { command: c, path, .. }) => {
            assert_eq!(c, command);
            path
        }
        other => panic!("expected InvalidParams, got {other:?}"),
    }
}

/// The reason of a `Rejected` refusal; panics on anything else.
#[track_caller]
pub fn reason<T: std::fmt::Debug>(r: Result<T, CmdError>) -> String {
    match r {
        Err(CmdError::Rejected { text, .. }) => text.english(),
        other => panic!("expected a refusal, got {other:?}"),
    }
}

/// `fields.set` of `path` on one target.
pub fn set_fields(kind: KindName, target: AnyId, path: &str, value: serde_json::Value) -> SetFields {
    SetFields {
        kind,
        targets: vec![target],
        path: path.into(),
        value,
        copies: Vec::new(),
    }
}

/// The primary record of a receipt, typed.
pub fn made<T>(r: Receipt) -> Id<T> {
    r.outcome.primary.expect("a primary record").1.cast()
}

/// A row of the engine's model, cloned.
pub fn get<T: Entity<Marker = T> + Clone>(e: &Engine, id: Id<T>) -> Option<T> {
    e.model().table::<T>().get(&id).map(|r| (**r).clone())
}

/// Every row of one table, cloned.
pub fn rows<T: Entity + Clone>(e: &Engine) -> Vec<T> {
    e.model()
        .table::<T>()
        .iter()
        .map(|(_, r)| (**r).clone())
        .collect()
}

// ---------------------------------------------------------------------------------------------------------
// A wire's own values (doc 13 §2.3), as a person sets them and the wire list reads them

/// What a person reads of one wire: its typed length in mm, its colour (its JSON form, `["BU"]`), and the treatment set
/// by hand at each of the two clamps asked for (`"bare"`).
pub type WireSeen = (Option<i64>, Option<String>, [Option<String>; 2]);

/// The wire between the clamps `x` and `y`, as the wire list reads it; `None` when no wire runs between them.
pub fn wire_seen(model: &Model, x: &Endpoint, y: &Endpoint) -> Option<WireSeen> {
    let q = ew_derive::Q::new(model);
    let clamp = |e: &Endpoint| match e {
        Endpoint::Cp(f, i) => Some(ew_derive::CpRef {
            function: *f,
            idx: *i,
        }),
        _ => None,
    };
    let (x, y) = (clamp(x)?, clamp(y)?);
    let records = q.get::<ew_derive::WireRecordSet>(());
    let r = records.iter().find(|r| {
        let ends = [r.wire.ends[0].cp, r.wire.ends[1].cp];
        ends == [x, y] || ends == [y, x]
    })?;
    let values = ew_derive::wire_values(&q, &r.wire);
    let word = |cp: ew_derive::CpRef| {
        (0..2)
            .find(|i| r.wire.ends[*i].cp == cp)
            .and_then(|i| values.ends[i].clone())
            .and_then(|e| e.treatment)
            .map(|t| {
                serde_json::to_value(t)
                    .expect("a treatment")
                    .as_str()
                    .expect("a word")
                    .to_owned()
            })
    };
    Some((
        r.length.value().map(|n| n.0 / MM),
        values.members.get("colour").map(ToString::to_string),
        [word(x), word(y)],
    ))
}

/// The clamps every wire of `model` ends at, each wire once, sorted: what a test reads to find a wire it did not draw.
pub fn wire_clamps(model: &Model) -> Vec<[Endpoint; 2]> {
    let q = ew_derive::Q::new(model);
    let records = q.get::<ew_derive::WireRecordSet>(());
    let mut out: Vec<[Endpoint; 2]> = records
        .iter()
        .map(|r| r.wire.ends.map(|e| Endpoint::Cp(e.cp.function, e.cp.idx)))
        .collect();
    out.sort_by_key(|e| format!("{e:?}"));
    out
}

/// `model` with values set on the wire between `x` and `y` where a person sets them (the wire's first own connection,
/// `WireRecord::own`; each end in the slot `EndRecord::hand_at` names): a length in mm, a colour (`"BU"`), the
/// treatment at `x` and at `y`.
pub fn with_wire_values(
    model: &Model,
    (x, y): (&Endpoint, &Endpoint),
    length: i64,
    colour: Option<&str>,
    ends: [Option<&str>; 2],
) -> Model {
    let q = ew_derive::Q::new(model);
    let records = q.get::<ew_derive::WireRecordSet>(());
    let at = |e: &Endpoint| match e {
        Endpoint::Cp(f, i) => (*f, *i),
        _ => panic!("a wire ends at a clamp"),
    };
    let r = records
        .iter()
        .find(|r| {
            let ends = r.wire.ends.map(|e| (e.cp.function, e.cp.idx));
            ends == [at(x), at(y)] || ends == [at(y), at(x)]
        })
        .expect("a wire between the two clamps");
    let mut rows: std::collections::BTreeMap<Id<ew_schema::Connection>, ew_schema::Connection> =
        Default::default();
    let first = *r.own().first().expect("a connection of its own");
    let conns = q.connections();
    let fresh = |c: Id<ew_schema::Connection>| (**conns.get(c).expect("the connection")).clone();
    let o = &mut rows.entry(first).or_insert_with(|| fresh(first)).overrides;
    o.length = Some(Nm(length * MM));
    o.colour = colour.map(|c| serde_json::from_value(serde_json::json!([c])).expect("a colour"));
    for (i, end) in r.ends.iter().enumerate() {
        let k = usize::from((r.wire.ends[i].cp.function, r.wire.ends[i].cp.idx) != at(x));
        let (Some(word), Some((c, a))) = (ends[k], end.hand_at) else {
            continue;
        };
        let value = serde_json::from_value(serde_json::json!({"treatment": word})).expect("an end");
        let o = &mut rows.entry(c).or_insert_with(|| fresh(c)).overrides;
        if a {
            o.end_a = Some(value);
        } else {
            o.end_b = Some(value);
        }
    }
    let ops: Vec<ew_model::Op> = rows
        .into_values()
        .map(|after| {
            let before = q.connections().get(after.id).expect("the connection").clone();
            ew_model::Op::update(ew_model::AnyRow::Connection(before), ew_model::AnyRow::of(after))
        })
        .collect();
    model
        .apply_history(&ops, ew_model::Rev(model.rev().0 + 1))
        .expect("the values apply")
}

// ---------------------------------------------------------------------------------------------------------
// Layout fixtures: part copies of one library, millimetre points and rail poses

/// One millimetre in nanometres.
pub const MM: i64 = 1_000_000;

/// A point in millimetres.
pub fn p(u: i64, v: i64) -> Pt2 {
    Pt2::new(Nm(u * MM), Nm(v * MM))
}

/// A rail pose at clip point `s` mm, not turned.
pub fn at(s: i64) -> Pose3 {
    Pose3 {
        t: [Nm(s * MM), Nm(0), Nm(0)],
        q: Quat9::IDENTITY,
    }
}

/// Mechanical data of `width` × `height` mm with a mount kind.
pub fn mech(kind: MountKind, width: i64, height: i64) -> MechData {
    MechData {
        width: Some(Nm(width * MM)),
        height: Some(Nm(height * MM)),
        mount_kind: Some(kind),
        ..MechData::default()
    }
}

/// The copy identity of `item` of `library`.
pub fn lib_part_id(library: u128, item: u128) -> Id<Part> {
    ew_ids::v5::lib_copy_id(uuid(library), uuid(item))
}

/// A part copy of `item` of `library` with its copy identity.
pub fn lib_part(library: u128, item: u128, number: &str) -> LibCopy<Part> {
    let mut c = part(lib_part_id(library, item), number);
    c.library_id = Id::from_uuid(uuid(library));
    c.item_id = Id::from_uuid(uuid(item));
    c
}

/// One use of each part copy of `items`, quantity one.
pub fn part_uses(library: u128, items: &[u128]) -> Vec<PartUse> {
    items
        .iter()
        .map(|i| PartUse {
            part: PartRef::new(lib_part_id(library, *i)),
            qty: Dec3::ONE,
            added: None,
            extra: Default::default(),
        })
        .collect()
}

/// An enclosure part (750 × 1000 × 420 mm) whose plate part is `plate_item`.
pub fn enclosure_part(library: u128, item: u128, plate_item: u128, number: &str) -> LibCopy<Part> {
    let mut c = lib_part(library, item, number);
    c.item.kind = ew_schema::PartKind::Enclosure;
    c.item.sections.enclosure = Some(EnclosureSection {
        width: Some(Nm(750 * MM)),
        height: Some(Nm(1000 * MM)),
        depth: Some(Nm(420 * MM)),
        plate: Some(lib_ref_to(uuid(library), uuid(plate_item))),
        ..EnclosureSection::default()
    });
    c
}

/// A mounting plate part of 650 × 900 mm.
pub fn plate_part(library: u128, item: u128, number: &str) -> LibCopy<Part> {
    let mut c = lib_part(library, item, number);
    c.item.sections.mounting_plate = Some(PlateSection {
        width: Some(Nm(650 * MM)),
        height: Some(Nm(900 * MM)),
        ..PlateSection::default()
    });
    c
}

/// A rail part of `profile`.
pub fn rail_part(library: u128, item: u128, profile: MountKind) -> LibCopy<Part> {
    let mut c = lib_part(library, item, "RAIL");
    c.item.sections.rail = Some(RailSection {
        profile,
        stock_length: None,
        extra: Default::default(),
    });
    c
}

/// The layout space of [`LOC`] with the enclosure of `device`: the space, the enclosure and its plate surface.
pub fn space_with_enclosure(
    e: &mut Engine,
    device: Id<Device>,
    pe_bond: Option<bool>,
) -> (Id<LayoutSpace>, Id<Enclosure>, Id<MountingSurface>) {
    let space = made(
        e.execute(&CreateLayoutSpace {
            location: LOC,
            name: None,
        })
        .unwrap(),
    );
    let enclosure = made(
        e.execute(&CreateEnclosure {
            space,
            device,
            pose: None,
            pe_bond,
        })
        .unwrap(),
    );
    let surface = rows::<MountingSurface>(e)[0].id;
    (space, enclosure, surface)
}
