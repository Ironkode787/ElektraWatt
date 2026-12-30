// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The `layout.*` commands at the command layer and the part follow in
//! `part.assign`, each refusal with its text or pointer, each command one undo step.
// A reader of ew-model's raw API (ADR-0001 amendment 2): the workspace clippy.toml guard does not apply here.
#![allow(clippy::disallowed_methods)]

use crate::common;

use common::*;
use ew_commands::commands::{
    AddCarrier, AssignModeParam, AssignPart, CarrierKindParam, CarrierParamsParam, CarrierThen,
    CreateEnclosure, CreateLayoutSpace, DeleteCarrier, DeleteEnclosure, DeleteLayoutSpace, DeleteSelection,
    EditCarrier, EditLayoutSpace, KindName, LabelModeParam, LockPlacement, MoveLayoutLabel, MoveLayoutSpace,
    MovePlacement, PlaceDevice, PlaceOnParam, RemovePlacement, TargetRef,
};
use ew_commands::{CmdError, Command, Engine, Origin};
use ew_derive::{PageStructure, Q, StructureOf};
use ew_ids::Id;
use ew_model::fixture::*;
use ew_model::{Model, ModelError};
use ew_rds::Aspect;
use ew_schema::{
    BoxStyle, Carrier, CarrierRef, Device, Enclosure, Kind, LayoutSpace, LibCopy, LibDocument, MechData,
    MountKind, MountingSurface, Page, PageType, Part, PartRef, PartUse, Placement, Record, Scale, Slot,
    StructureAssignment, StructureBox, StructureNode, SurfaceKind,
};
use ew_units::{Grid, Nm, Pose3, Pt2, Quat9};

/// The library of this file's part copies.
const LIB_L: u128 = 0xd000;
const ITEM_ENCL: u128 = 0xd001;
const ITEM_PLATE: u128 = 0xd002;
const ITEM_RAIL35: u128 = 0xd003;
const ITEM_RAIL32: u128 = 0xd004;
const ITEM_MCB: u128 = 0xd005;
const ITEM_MCB_WIDE: u128 = 0xd006;
const ITEM_ACC: u128 = 0xd007;
const ITEM_G_RAIL: u128 = 0xd008;
const ITEM_LABEL: u128 = 0xd009;
/// A TS 35 part that gives no width or height.
const ITEM_MCB_UNSIZED: u128 = 0xd00a;
/// A 60 × 40 mm screw-mounted part for face tests (A1–A5).
const ITEM_FACE_60: u128 = 0xd00b;
/// A screw-mounted own part without width or height (A5).
const ITEM_FACE_NOSIZE: u128 = 0xd00c;
/// A 200 × 90 mm TS 35 part for rail-to-surface rehome rework tests (M1).
const ITEM_RAIL_200: u128 = 0xd00d;

/// The enclosure device (-UC1), its plate child, two MCBs, a G-rail device, a second enclosure device (-UC20, no
/// plate child) and an empty location.
const DEV_UC1: Id<Device> = id(0xa00);
const DEV_PLATE: Id<Device> = id(0xa01);
const DEV_K1: Id<Device> = id(0xa02);
const DEV_K2: Id<Device> = id(0xa03);
const DEV_K3: Id<Device> = id(0xa04);
const DEV_UC2: Id<Device> = id(0xa05);
/// A device whose uses are an accessory on its parent, a label that does not mount and a TS 35 MCB.
const DEV_K4: Id<Device> = id(0xa06);
const LOC_206: Id<StructureNode> = id(0xa10);

fn copy_id(item: u128) -> Id<Part> {
    lib_part_id(LIB_L, item)
}

fn uses(parts: &[u128]) -> Vec<PartUse> {
    part_uses(LIB_L, parts)
}

/// The part copies: an enclosure (750 × 1000 × 420 mm, its plate 650 × 900 mm), TS 35 and TS 32 rails, a TS 35 MCB
/// (18 × 90 mm), a wider TS 35 MCB, an accessory mounted on another device and a TS 32 device.
fn copies() -> Vec<LibCopy<Part>> {
    let encl = enclosure_part(LIB_L, ITEM_ENCL, ITEM_PLATE, "NSYS3D10840P");
    let plate = plate_part(LIB_L, ITEM_PLATE, "NSYMM108");
    let rail = |item, profile| rail_part(LIB_L, item, profile);
    let device = |item, m: MechData| {
        let number = match item {
            ITEM_ACC => "ACC-9",
            ITEM_LABEL => "LBL-1",
            _ => "DEV",
        };
        let mut c = lib_part(LIB_L, item, number);
        c.item.mech = Some(m);
        c
    };
    vec![
        encl,
        plate,
        rail(ITEM_RAIL35, MountKind::Ts35x7_5),
        rail(ITEM_RAIL32, MountKind::Ts32),
        device(ITEM_MCB, mech(MountKind::Ts35x7_5, 18, 90)),
        device(ITEM_MCB_WIDE, mech(MountKind::Ts35x7_5, 36, 90)),
        device(ITEM_ACC, mech(MountKind::OnParent, 9, 45)),
        device(ITEM_G_RAIL, mech(MountKind::Ts32, 12, 60)),
        device(ITEM_LABEL, mech(MountKind::None, 20, 10)),
        device(
            ITEM_MCB_UNSIZED,
            MechData {
                width: None,
                height: None,
                ..mech(MountKind::Ts35x7_5, 18, 90)
            },
        ),
        device(ITEM_FACE_60, mech(MountKind::Screw, 60, 40)),
        device(
            ITEM_FACE_NOSIZE,
            MechData {
                width: None,
                height: None,
                ..mech(MountKind::Screw, 60, 40)
            },
        ),
        device(ITEM_RAIL_200, mech(MountKind::Ts35x7_5, 200, 90)),
    ]
}

/// The mini project with the devices and copies above.
fn model() -> Model {
    let (p, mut records, _) = mini_project_parts();
    let mut uc1 = device(DEV_UC1, "UC", 1);
    uc1.parts = uses(&[ITEM_ENCL]);
    let mut plate = device(DEV_PLATE, "UC", 2);
    plate.parent = Some(DEV_UC1);
    plate.parts = uses(&[ITEM_PLATE]);
    let mut k1 = device(DEV_K1, "K", 1);
    k1.parts = uses(&[ITEM_MCB]);
    let mut k2 = device(DEV_K2, "K", 2);
    k2.parts = uses(&[ITEM_ACC, ITEM_MCB_WIDE, ITEM_MCB]);
    let mut k3 = device(DEV_K3, "K", 3);
    k3.parts = uses(&[ITEM_G_RAIL]);
    let mut uc2 = device(DEV_UC2, "UC", 20);
    uc2.parts = uses(&[ITEM_ENCL]);
    let mut k4 = device(DEV_K4, "K", 4);
    k4.parts = uses(&[ITEM_ACC, ITEM_LABEL, ITEM_MCB]);
    records.extend([uc1, plate, k1, k2, k3, uc2, k4].map(Record::Device));
    records.push(Record::StructureNode(structure_node(
        LOC_206,
        Aspect::Location,
        "J-E-206",
        None,
    )));
    let mut lib = library();
    lib.extend(copies().into_iter().map(LibDocument::Part));
    Model::from_records(p, records, lib).expect("valid")
}

fn pointer(r: Result<ew_commands::Receipt, CmdError>) -> String {
    match r {
        Err(CmdError::InvalidParams { path, .. }) => path,
        other => panic!("expected invalid parameters, got {other:?}"),
    }
}

fn referenced(r: Result<ew_commands::Receipt, CmdError>) -> String {
    match r {
        Err(CmdError::Model(ModelError::Referenced { link, .. }, _)) => link,
        other => panic!("expected a forbid refusal, got {other:?}"),
    }
}

/// A layout: the space of +J-E-2416, -UC1's enclosure with its plate, a TS 35 rail (20, 800)–(620, 800) mm with its
/// part and a TS 32 rail (20, 600)–(620, 600) mm.
struct Layout {
    e: Engine,
    space: Id<LayoutSpace>,
    enclosure: Id<Enclosure>,
    surface: Id<MountingSurface>,
    rail: Id<Carrier>,
    rail32: Id<Carrier>,
}

fn rail_cmd(surface: Id<MountingSurface>, y: i64, item: u128, profile: MountKind) -> AddCarrier {
    AddCarrier {
        surface,
        kind: CarrierKindParam::Rail,
        part: Some(copy_id(item)),
        path: vec![p(20, y), p(620, y)],
        params: CarrierParamsParam::Rail { profile },
        pe_bond: Some(true),
        copies: vec![],
    }
}

fn layout() -> Layout {
    let mut e = engine(model());
    let (space, enclosure, surface) = space_with_enclosure(&mut e, DEV_UC1, Some(true));
    let rail = made(
        e.execute(&rail_cmd(surface, 800, ITEM_RAIL35, MountKind::Ts35x7_5))
            .unwrap(),
    );
    let rail32 = made(
        e.execute(&rail_cmd(surface, 600, ITEM_RAIL32, MountKind::Ts32))
            .unwrap(),
    );
    Layout {
        e,
        space,
        enclosure,
        surface,
        rail,
        rail32,
    }
}

fn place(device: Id<Device>, on: PlaceOnParam, pose: Pose3) -> PlaceDevice {
    PlaceDevice {
        device,
        part: None,
        added: None,
        function: None,
        carrier: on,
        pose,
        mode: None,
    }
}

/// One layout space per location, the second refused naming the first; a node that is not a location refused;
/// the location's structure node cannot be deleted while the space exists, and can once it is gone.
#[test]
fn a_location_has_one_layout_space() {
    let mut e = engine(model());
    let r = e
        .execute(&CreateLayoutSpace {
            location: LOC_206,
            name: Some(ident("Cabinet 206")),
        })
        .unwrap();
    let space: Id<LayoutSpace> = made(r);
    let spaces = rows::<LayoutSpace>(&e);
    assert_eq!(spaces.len(), 1);
    assert_eq!(
        (spaces[0].location, spaces[0].name.clone()),
        (LOC_206, Some(ident("Cabinet 206")))
    );
    let second = reason(e.execute(&CreateLayoutSpace {
        location: LOC_206,
        name: None,
    }));
    assert_eq!(
        second,
        "location J-E-206 already has layout space “Cabinet 206”. A location can have only one layout space."
    );
    let not_location = reason(e.execute(&CreateLayoutSpace {
        location: FUNC_P01,
        name: None,
    }));
    assert_eq!(
        not_location,
        "node P01 is not a location. Only a location can have a layout space."
    );
    // An unnamed space is named by its location (no ID in a refusal).
    let unnamed_space: Id<LayoutSpace> = made(
        e.execute(&CreateLayoutSpace {
            location: LOC,
            name: None,
        })
        .unwrap(),
    );
    let unnamed = reason(e.execute(&CreateLayoutSpace {
        location: LOC,
        name: Some(ident("Second")),
    }));
    assert_eq!(
        unnamed,
        "the layout space of location J-E-2416 already exists. A location can have only one layout space."
    );
    e.execute(&DeleteLayoutSpace { space: unnamed_space }).unwrap();
    assert_eq!(
        pointer(e.execute(&CreateLayoutSpace {
            location: id(0xeeee),
            name: None
        })),
        "/location"
    );
    let delete_node = DeleteSelection {
        targets: vec![TargetRef {
            kind: KindName::StructureNode,
            id: LOC_206.cast(),
        }],
    };
    assert_eq!(referenced(e.execute(&delete_node)), "layout_space.location");
    e.execute(&DeleteLayoutSpace { space }).unwrap();
    assert!(rows::<LayoutSpace>(&e).is_empty());
    e.execute(&delete_node).unwrap();
}

/// -UC1's enclosure part (750 × 1000 × 420 mm, plate 650 × 900 mm) gives one enclosure and one plate surface
/// whose device is the child carrying the plate, its frame at (50, 50, 0) mm and its usable rectangle (0, 0)–(650, 900)
/// mm; a device without an enclosure part is refused with the text; a second enclosure in the space is refused.
#[test]
fn an_enclosure_brings_its_plate() {
    let mut e = engine(model());
    let space = made(
        e.execute(&CreateLayoutSpace {
            location: LOC,
            name: None,
        })
        .unwrap(),
    );
    let none = reason(e.execute(&CreateEnclosure {
        space,
        device: DEV_K1,
        pose: None,
        pe_bond: None,
    }));
    assert_eq!(none, "device -?K1 has no enclosure part");
    let enclosure: Id<Enclosure> = made(
        e.execute(&CreateEnclosure {
            space,
            device: DEV_UC1,
            pose: None,
            pe_bond: None,
        })
        .unwrap(),
    );
    let encl = get(&e, enclosure).unwrap();
    assert_eq!(
        (encl.space, encl.device, encl.pose),
        (space, DEV_UC1, Pose3::IDENTITY)
    );
    let surfaces = rows::<MountingSurface>(&e);
    assert_eq!(surfaces.len(), 1);
    let s = &surfaces[0];
    assert_eq!(
        (s.enclosure, s.kind.clone(), s.device, s.pe_bond),
        (enclosure, SurfaceKind::Plate, Some(DEV_PLATE), false)
    );
    assert_eq!(
        s.frame,
        Pose3 {
            t: [Nm(50 * MM), Nm(50 * MM), Nm(0)],
            q: Quat9::IDENTITY
        }
    );
    assert_eq!(s.usable, vec![p(0, 0), p(650, 0), p(650, 900), p(0, 900)]);
    let second = reason(e.execute(&CreateEnclosure {
        space,
        device: DEV_UC1,
        pose: None,
        pe_bond: None,
    }));
    assert_eq!(
        second,
        "the layout space already has enclosure -UC1 and can have only one. Choose another layout space, or edit -UC1."
    );
    assert_eq!(e.history().cursor(), 2, "one step each");
}

/// A rail (two points, its profile from its part's rail section) and a 40 × 60 mm duct on an orthogonal polyline
/// are added; a profile that differs from the part's, a diagonal segment and the wrong parameters are refused at their
/// pointer.
#[test]
fn carriers_are_axis_parallel() {
    let Layout {
        mut e, surface, rail, ..
    } = layout();
    let r = get(&e, rail).unwrap();
    assert_eq!(r.path, vec![p(20, 800), p(620, 800)]);
    assert_eq!(r.part, Some(PartRef::new(copy_id(ITEM_RAIL35))));
    assert!(r.pe_bond);
    let duct = AddCarrier {
        surface,
        kind: CarrierKindParam::Duct,
        part: None,
        path: vec![p(0, 880), p(650, 880), p(650, 20)],
        params: CarrierParamsParam::Duct {
            width: Nm(40 * MM),
            height: Nm(60 * MM),
            slot_pitch: None,
            cover: Some(true),
        },
        pe_bond: None,
        copies: vec![],
    };
    let d: Id<Carrier> = made(e.execute(&duct).unwrap());
    assert_eq!(get(&e, d).unwrap().kind, ew_schema::CarrierKind::Duct);
    let wrong_profile = rail_cmd(surface, 700, ITEM_RAIL35, MountKind::Ts32);
    assert_eq!(pointer(e.execute(&wrong_profile)), "/params/rail/profile");
    let mut diagonal = rail_cmd(surface, 700, ITEM_RAIL35, MountKind::Ts35x7_5);
    diagonal.path = vec![p(20, 700), p(620, 720)];
    assert_eq!(pointer(e.execute(&diagonal)), "/path");
    let mut bent = duct.clone();
    bent.path = vec![p(0, 0), p(100, 0), p(150, 100)];
    assert_eq!(pointer(e.execute(&bent)), "/path");
    let mut mixed = duct;
    mixed.kind = CarrierKindParam::Rail;
    assert_eq!(pointer(e.execute(&mixed)), "/params");
}

/// An occupied rail is refused without `then`; with `remove_placements` the preview lists the placement and the
/// rail and the commit is one step (undone in one); with `rehome_to_surface` the placement moves to the plate at the
/// equivalent surface pose (the 18 × 90 mm MCB at s = 96 mm on the rail from (20, 800) mm: origin (107, 755) mm).
#[test]
fn an_occupied_rail_goes_only_with_then() {
    let Layout {
        mut e, surface, rail, ..
    } = layout();
    let pl: Id<Placement> = made(
        e.execute(&place(DEV_K1, PlaceOnParam::Carrier(rail), at(96)))
            .unwrap(),
    );
    let refused = reason(e.execute(&DeleteCarrier {
        carrier: rail,
        then: None,
    }));
    assert_eq!(
        refused,
        "the carrier has 1 placement(s). Set `then` to `remove_placements` or `rehome_to_surface`."
    );
    let cursor = e.history().cursor();
    let remove = DeleteCarrier {
        carrier: rail,
        then: Some(CarrierThen::RemovePlacements),
    };
    let preview = e.preview(&remove).unwrap();
    let removed: Vec<_> = preview
        .ops()
        .iter()
        .filter(|o| o.after().is_none())
        .map(|o| o.key())
        .collect();
    assert!(
        removed.contains(&(Kind::Placement, pl.cast())) && removed.contains(&(Kind::Carrier, rail.cast()))
    );
    e.commit(preview).unwrap();
    assert_eq!(e.history().cursor(), cursor + 1);
    assert!(get(&e, pl).is_none() && get(&e, rail).is_none());
    e.undo(&Origin::Gui).unwrap();
    assert!(get(&e, pl).is_some() && get(&e, rail).is_some());

    e.execute(&DeleteCarrier {
        carrier: rail,
        then: Some(CarrierThen::RehomeToSurface),
    })
    .unwrap();
    let moved = get(&e, pl).unwrap();
    assert_eq!(moved.carrier, CarrierRef::Surface(surface));
    assert_eq!(
        moved.pose,
        Pose3 {
            t: [Nm(107 * MM), Nm(755 * MM), Nm(0)],
            q: Quat9::IDENTITY
        }
    );
    assert_eq!(
        moved.part,
        Some(PartRef::new(copy_id(ITEM_MCB))),
        "the part stays"
    );
    assert!(get(&e, rail).is_none());
}

/// Place, move, lock and remove are one undo step each; `part` is the device's part, or for a device with an
/// accessory and two mountable part uses the first mountable one.
#[test]
fn placements_are_one_step_each() {
    let Layout {
        mut e, surface, rail, ..
    } = layout();
    let start = e.history().cursor();
    let k1: Id<Placement> = made(
        e.execute(&place(DEV_K1, PlaceOnParam::Carrier(rail), at(0)))
            .unwrap(),
    );
    let row = get(&e, k1).unwrap();
    assert_eq!(
        (row.device, row.part.clone(), row.carrier.clone(), row.locked),
        (
            DEV_K1,
            Some(PartRef::new(copy_id(ITEM_MCB))),
            CarrierRef::Carrier(rail),
            false
        )
    );
    let on_plate = Pose3 {
        t: [Nm(300 * MM), Nm(100 * MM), Nm(0)],
        q: Quat9::new(707_106_781, 0, 0, 707_106_781).unwrap(),
    };
    let k2: Id<Placement> = made(
        e.execute(&place(DEV_K2, PlaceOnParam::Surface(surface), on_plate))
            .unwrap(),
    );
    assert_eq!(
        get(&e, k2).unwrap().part,
        Some(PartRef::new(copy_id(ITEM_MCB_WIDE)))
    );
    e.execute(&MovePlacement {
        placement: k1,
        carrier: None,
        pose: at(200),
        mode: None,
        part: None,
        added: None,
    })
    .unwrap();
    assert_eq!(get(&e, k1).unwrap().pose, at(200));
    e.execute(&LockPlacement {
        placement: k1,
        locked: true,
    })
    .unwrap();
    assert!(get(&e, k1).unwrap().locked);
    // The label moves alone and goes back (F21); the placement's pose stays.
    let up = Pt2::new(Nm(0), Nm(40 * MM));
    e.execute(&MoveLayoutLabel {
        placement: k1,
        at: Some(up),
    })
    .unwrap();
    assert_eq!(
        (get(&e, k1).unwrap().label_at, get(&e, k1).unwrap().pose),
        (Some(up), at(200))
    );
    e.execute(&MoveLayoutLabel {
        placement: k1,
        at: None,
    })
    .unwrap();
    assert_eq!(get(&e, k1).unwrap().label_at, None);
    e.execute(&RemovePlacement { placement: k2 }).unwrap();
    assert!(get(&e, k2).is_none());
    assert_eq!(e.history().cursor(), start + 7, "seven commands, seven steps");
    for _ in 0..7 {
        e.undo(&Origin::Gui).unwrap();
    }
    assert!(rows::<Placement>(&e).is_empty());
}

/// A TS 35 device on a TS 32 rail, a pose off the rail or off its axis, a second placement of one (device, part,
/// function) and a part the device does not use are each refused; so is a move onto an unfit rail.
#[test]
fn lm5_placement_refusals() {
    let Layout {
        mut e,
        surface,
        rail,
        rail32,
        ..
    } = layout();
    let unfit = reason(e.execute(&place(DEV_K1, PlaceOnParam::Carrier(rail32), at(10))));
    assert_eq!(
        unfit,
        "-?K1 (TS 35×7.5) does not fit a TS 32 rail. Drop it on a matching rail, or change Mounts on in Parts."
    );
    e.execute(&place(DEV_K3, PlaceOnParam::Carrier(rail32), at(10)))
        .unwrap();
    let off = reason(e.execute(&place(DEV_K1, PlaceOnParam::Carrier(rail), at(601))));
    assert_eq!(off, "the pose is off the rail: s = 601 mm is outside [0, 600 mm]");
    let mut lifted = at(10);
    lifted.t[1] = Nm(5 * MM);
    let axis = reason(e.execute(&place(DEV_K1, PlaceOnParam::Carrier(rail), lifted)));
    assert_eq!(axis, "a pose on a rail must be on the rail's axis: t = (s, 0, 0)");
    let mut quarter = at(10);
    quarter.q = Quat9::new(707_106_781, 0, 0, 707_106_781).unwrap();
    reason(e.execute(&place(DEV_K1, PlaceOnParam::Carrier(rail), quarter)));
    let mut flipped = at(10);
    flipped.q = Quat9::new(0, 0, 0, 1_000_000_000).unwrap();
    let k1: Id<Placement> = made(
        e.execute(&place(DEV_K1, PlaceOnParam::Carrier(rail), flipped))
            .unwrap(),
    );
    let twice = reason(e.execute(&place(DEV_K1, PlaceOnParam::Surface(surface), Pose3::IDENTITY)));
    assert_eq!(
        twice,
        "-?K1 is already placed with this part and function. Move the existing placement instead."
    );
    let mut not_used = place(DEV_K1, PlaceOnParam::Carrier(rail), at(100));
    not_used.part = Some(copy_id(ITEM_G_RAIL));
    assert_eq!(pointer(e.execute(&not_used)), "/part");
    let mut foreign = place(DEV_K1, PlaceOnParam::Carrier(rail), at(100));
    foreign.function = Some(FN_101F1);
    assert_eq!(pointer(e.execute(&foreign)), "/function");
    assert_eq!(
        pointer(e.execute(&place(id(0xeeee), PlaceOnParam::Carrier(rail), at(1)))),
        "/device"
    );
    assert_eq!(
        pointer(e.execute(&place(DEV_K2, PlaceOnParam::Carrier(id(0xeeee)), at(1)))),
        "/carrier"
    );
    let onto = reason(e.execute(&MovePlacement {
        placement: k1,
        carrier: Some(PlaceOnParam::Carrier(rail32)),
        pose: at(10),
        mode: None,
        part: None,
        added: None,
    }));
    assert_eq!(
        onto,
        "-?K1 (TS 35×7.5) does not fit a TS 32 rail. Drop it on a matching rail, or change Mounts on in Parts."
    );
    // the explicit part of another use of K2 is recorded with that use's reference
    let mut explicit = place(DEV_K2, PlaceOnParam::Carrier(rail), at(300));
    explicit.part = Some(copy_id(ITEM_MCB));
    let k2: Id<Placement> = made(e.execute(&explicit).unwrap());
    assert_eq!(get(&e, k2).unwrap().part, Some(PartRef::new(copy_id(ITEM_MCB))));
}

/// "a part whose mount kind is `none` or `on_parent` is refused on a surface by `layout.place`,
/// `layout.move` and `layout.place_assembly`, \"Part {part number} does not mount on a surface; choose a part that
/// mounts on it.\"". `layout.place_assembly` takes a rail only ("An assembly can only be placed on a rail.", pinned in
/// `cmd_layout_assembly`), so a surface never reaches its fit. A mounting part still fits the surface.
#[test]
fn a_part_that_does_not_mount_is_refused_on_a_surface() {
    let Layout {
        mut e, surface, rail, ..
    } = layout();
    let on_plate = Pose3 {
        t: [Nm(300 * MM), Nm(100 * MM), Nm(0)],
        q: Quat9::IDENTITY,
    };
    for (item, number) in [(ITEM_LABEL, "LBL-1"), (ITEM_ACC, "ACC-9")] {
        let mut cmd = place(DEV_K4, PlaceOnParam::Surface(surface), on_plate);
        cmd.part = Some(copy_id(item));
        assert_eq!(
            reason(e.execute(&cmd)),
            format!("Part {number} cannot be mounted on a surface. Choose a part for surface mounting.")
        );
    }
    // without a part, the placement realises the first use that mounts: the MCB
    let start = e.history().cursor();
    let k4: Id<Placement> = made(
        e.execute(&place(DEV_K4, PlaceOnParam::Surface(surface), on_plate))
            .unwrap(),
    );
    assert_eq!(get(&e, k4).unwrap().part, Some(PartRef::new(copy_id(ITEM_MCB))));
    for (item, number) in [(ITEM_LABEL, "LBL-1"), (ITEM_ACC, "ACC-9")] {
        let moved = reason(e.execute(&MovePlacement {
            placement: k4,
            carrier: None,
            pose: on_plate,
            mode: None,
            part: Some(copy_id(item)),
            added: None,
        }));
        assert_eq!(
            moved,
            format!("Part {number} cannot be mounted on a surface. Choose a part for surface mounting.")
        );
    }
    let mut mcb = place(DEV_K1, PlaceOnParam::Surface(surface), on_plate);
    mcb.part = Some(copy_id(ITEM_MCB));
    made::<Placement>(e.execute(&mcb).unwrap());
    // the move's own fit still holds on a rail: the MCB moves onto the TS 35 rail
    e.execute(&MovePlacement {
        placement: k4,
        carrier: Some(PlaceOnParam::Carrier(rail)),
        pose: at(100),
        mode: None,
        part: None,
        added: None,
    })
    .unwrap();
    assert_eq!(e.history().cursor(), start + 3, "the refusals took no step");
}

/// Deleting a placed device removes its placement in the same transaction, listed in the preview; an occupied
/// carrier cannot go with its enclosure or space, and an enclosure's device cannot be deleted; the plate's device is
/// unlinked from its surface.
#[test]
fn a_placement_never_outlives_its_device() {
    let Layout {
        mut e,
        space,
        enclosure,
        surface,
        rail,
        ..
    } = layout();
    let pl: Id<Placement> = made(
        e.execute(&place(DEV_K1, PlaceOnParam::Carrier(rail), at(50)))
            .unwrap(),
    );
    assert_eq!(
        referenced(e.execute(&DeleteEnclosure { enclosure })),
        "placement.carrier.carrier"
    );
    assert_eq!(
        referenced(e.execute(&DeleteLayoutSpace { space })),
        "placement.carrier.carrier"
    );
    let delete = |d: Id<Device>| DeleteSelection {
        targets: vec![TargetRef {
            kind: KindName::Device,
            id: d.cast(),
        }],
    };
    // the plate's device is unlinked from its surface; then -UC1 has no child, and its enclosure keeps it
    e.execute(&delete(DEV_PLATE)).unwrap();
    assert_eq!(get(&e, surface).unwrap().device, None, "unlinked");
    // edit.delete refuses a plan that removes an enclosure's device before the model's forbid
    assert_eq!(
        reason(e.execute(&delete(DEV_UC1))),
        "-UC1 has an enclosure on it. Delete the enclosure first."
    );
    let preview = e.preview(&delete(DEV_K1)).unwrap();
    assert!(
        preview
            .ops()
            .iter()
            .any(|o| o.key() == (Kind::Placement, pl.cast()) && o.after().is_none()),
        "the preview lists the placement"
    );
    e.commit(preview).unwrap();
    assert!(get(&e, pl).is_none());
    e.execute(&DeleteLayoutSpace { space }).unwrap();
    assert!(
        rows::<Enclosure>(&e).is_empty()
            && rows::<MountingSurface>(&e).is_empty()
            && rows::<Carrier>(&e).is_empty()
    );
}

/// How many of `notices` say that a placement went with its part use.
fn taken_along(notices: &[ew_l10n::Text]) -> usize {
    (notices.iter())
        .filter(|n| n.english().ends_with("and from the cabinet layout"))
        .count()
}

/// `part.assign replace` of the placed copy by a new one moves the placement's `part` in the same step;
/// `replace_all` by a copy the device already uses removes the placed use without putting one in its place (-K2's
/// placed part is its second use without a number), and the placement goes with it, which a notice says.
#[test]
fn a_part_change_follows_the_placement() {
    let Layout { mut e, rail, .. } = layout();
    let k1: Id<Placement> = made(
        e.execute(&place(DEV_K1, PlaceOnParam::Carrier(rail), at(50)))
            .unwrap(),
    );
    let cursor = e.history().cursor();
    e.execute(&AssignPart {
        devices: vec![DEV_K1],
        part: copy_id(ITEM_MCB_WIDE),
        copies: vec![],
        mode: AssignModeParam::Replace,
        from: Some(copy_id(ITEM_MCB)),
        added: None,
        qty: None,
        variant: None,
        on_rail: Default::default(),
        take_off: Vec::new(),
    })
    .unwrap();
    assert_eq!(e.history().cursor(), cursor + 1);
    assert_eq!(
        get(&e, k1).unwrap().part,
        Some(PartRef::new(copy_id(ITEM_MCB_WIDE)))
    );
    e.undo(&Origin::Gui).unwrap();
    assert_eq!(get(&e, k1).unwrap().part, Some(PartRef::new(copy_id(ITEM_MCB))));

    let k2: Id<Placement> = made(
        e.execute(&place(DEV_K2, PlaceOnParam::Carrier(rail), at(300)))
            .unwrap(),
    );
    assert_eq!(
        get(&e, k2).unwrap().part,
        Some(PartRef::new(copy_id(ITEM_MCB_WIDE)))
    );
    let r = e
        .execute(&AssignPart {
            devices: vec![DEV_K2],
            part: copy_id(ITEM_MCB),
            copies: vec![],
            mode: AssignModeParam::ReplaceAll,
            from: None,
            added: None,
            qty: None,
            variant: None,
            on_rail: Default::default(),
            take_off: Vec::new(),
        })
        .unwrap();
    assert_eq!(get(&e, DEV_K2).unwrap().parts, uses(&[ITEM_MCB]));
    assert!(get(&e, k2).is_none(), "the placement went with its use");
    assert_eq!(taken_along(&r.outcome.notices), 1, "{:?}", r.outcome.notices);
}

/// `replace_all` that replaces two placed part uses of one device (-K2's TS 35 MCBs, its second and third uses without
/// a number, placed in the opposite order to its part uses) with one new copy, the device's own part: neither use has
/// a use in its place, so both placements go with them, with a notice, and no placement is left naming a part
/// the device does not use. Undo restores both.
#[test]
fn replace_all_takes_both_placed_uses_placements() {
    let Layout { mut e, rail, .. } = layout();
    let mut mcb = place(DEV_K2, PlaceOnParam::Carrier(rail), at(350));
    mcb.part = Some(copy_id(ITEM_MCB));
    let mcb: Id<Placement> = made(e.execute(&mcb).unwrap());
    let mut wide = place(DEV_K2, PlaceOnParam::Carrier(rail), at(300));
    wide.part = Some(copy_id(ITEM_MCB_WIDE));
    let wide: Id<Placement> = made(e.execute(&wide).unwrap());
    let cursor = e.history().cursor();
    let r = e
        .execute(&AssignPart {
            devices: vec![DEV_K2],
            part: copy_id(ITEM_G_RAIL),
            copies: vec![],
            mode: AssignModeParam::ReplaceAll,
            from: None,
            added: None,
            qty: None,
            variant: None,
            on_rail: Default::default(),
            take_off: Vec::new(),
        })
        .unwrap();
    assert_eq!(e.history().cursor(), cursor + 1);
    assert_eq!(get(&e, DEV_K2).unwrap().parts, uses(&[ITEM_G_RAIL]));
    assert!(
        get(&e, wide).is_none() && get(&e, mcb).is_none(),
        "both went with their uses"
    );
    // The fixture's parts print alike, so the two notices read alike and are said once.
    assert_eq!(taken_along(&r.outcome.notices), 1, "{:?}", r.outcome.notices);
    e.undo(&Origin::Gui).unwrap();
    assert_eq!(get(&e, mcb).unwrap().part, Some(PartRef::new(copy_id(ITEM_MCB))));
    assert_eq!(
        get(&e, wide).unwrap().part,
        Some(PartRef::new(copy_id(ITEM_MCB_WIDE)))
    );
}

/// `layout.carrier.edit`: moving a rail to another space's plate carries its placements (their poses are relative to
/// it); a member-less edit and a path at another angle are refused; `part: null` removes the part.
#[test]
fn a_carrier_edit_moves_its_placements_with_it() {
    let Layout { mut e, rail, .. } = layout();
    let space2 = made(
        e.execute(&CreateLayoutSpace {
            location: LOC_206,
            name: None,
        })
        .unwrap(),
    );
    let encl2: Id<Enclosure> = made(
        e.execute(&CreateEnclosure {
            space: space2,
            device: DEV_UC2,
            pose: None,
            pe_bond: None,
        })
        .unwrap(),
    );
    let surface2 = rows::<MountingSurface>(&e)
        .into_iter()
        .find(|s| s.enclosure == encl2)
        .expect("the second plate");
    assert_eq!(surface2.device, None, "-UC20 has no plate child");
    let pl: Id<Placement> = made(
        e.execute(&place(DEV_K1, PlaceOnParam::Carrier(rail), at(50)))
            .unwrap(),
    );
    let empty = EditCarrier {
        carrier: rail,
        surface: None,
        part: None,
        path: None,
        params: None,
        pe_bond: None,
    };
    assert_eq!(pointer(e.execute(&empty)), "");
    let mut bad = empty.clone();
    bad.path = Some(vec![p(0, 0), p(10, 10)]);
    assert_eq!(pointer(e.execute(&bad)), "/path");
    let mut moved = empty.clone();
    moved.surface = Some(surface2.id);
    moved.path = Some(vec![p(20, 700), p(640, 700)]);
    e.execute(&moved).unwrap();
    let r = get(&e, rail).unwrap();
    assert_eq!((r.surface, r.path[1]), (surface2.id, p(640, 700)));
    let after = get(&e, pl).unwrap();
    assert_eq!(
        (after.carrier.clone(), after.pose),
        (CarrierRef::Carrier(rail), at(50)),
        "untouched, moved along"
    );
    let mut unpart = empty;
    unpart.part = Some(None);
    e.execute(&unpart).unwrap();
    assert_eq!(get(&e, rail).unwrap().part, None);
}

/// Every layout command's parameters round-trip through their JSON form (the journal form).
#[test]
fn layout_commands_round_trip_as_json() {
    let surface: Id<MountingSurface> = id(0xb1);
    let rail: Id<Carrier> = id(0xb2);
    let json = serde_json::to_value(place(DEV_K1, PlaceOnParam::Carrier(rail), at(96))).unwrap();
    assert_eq!(
        json["carrier"],
        serde_json::json!({ "carrier": rail.to_string() })
    );
    assert_eq!(
        json["pose"],
        serde_json::json!({"t": [96_000_000, 0, 0], "q": [1_000_000_000, 0, 0, 0]})
    );
    let back: PlaceDevice = serde_json::from_value(json).unwrap();
    assert_eq!(back.carrier, PlaceOnParam::Carrier(rail));
    let edit: EditCarrier =
        serde_json::from_value(serde_json::json!({"carrier": rail.to_string(), "part": null})).unwrap();
    assert_eq!(edit.part, Some(None));
    assert_eq!(
        serde_json::to_value(&edit).unwrap()["part"],
        serde_json::Value::Null
    );
    let add = rail_cmd(surface, 800, ITEM_RAIL35, MountKind::Ts35x7_5);
    let v = serde_json::to_value(&add).unwrap();
    assert_eq!(v["params"], serde_json::json!({"rail": {"profile": "ts35x7_5"}}));
    assert_eq!(serde_json::from_value::<AddCarrier>(v).unwrap(), add);
    assert_eq!(PlaceDevice::NAME, "layout.place");
}

/// The pose along its rail of placement `p`, in millimetres.
fn s_mm(e: &Engine, p: Id<Placement>) -> i64 {
    get(e, p).unwrap().pose.t[0].0 / 1_000_000
}

/// -K1 (an 18 mm MCB) at 50 mm and -K4 (another) right after it on the TS 35 rail.
fn k1_and_k4(e: &mut Engine, rail: Id<Carrier>) -> (Id<Placement>, Id<Placement>) {
    let k1 = made(
        e.execute(&place(DEV_K1, PlaceOnParam::Carrier(rail), at(50)))
            .unwrap(),
    );
    let k4 = made(
        e.execute(&place(DEV_K4, PlaceOnParam::Carrier(rail), at(68)))
            .unwrap(),
    );
    (k1, k4)
}

/// `part.assign replace` of -K1's MCB by one of `to`, with `on_rail`.
fn replace_k1(e: &mut Engine, to: u128, on_rail: ew_commands::commands::OnRail) {
    e.execute(&AssignPart {
        devices: vec![DEV_K1],
        part: copy_id(to),
        copies: vec![],
        mode: AssignModeParam::Replace,
        from: Some(copy_id(ITEM_MCB)),
        added: None,
        qty: None,
        variant: None,
        on_rail,
        take_off: Vec::new(),
    })
    .unwrap();
}

/// A part swapped by `fields.set` of a device's `parts` (as Properties' Parts rows do) moves its placement to the new
/// copy as `part.assign` does: the normaliser every change of a device's parts passes (no EW-LAY-003 left behind).
#[test]
fn a_part_swapped_by_fields_set_moves_its_placement() {
    let Layout { mut e, rail, .. } = layout();
    let k1: Id<Placement> = made(
        e.execute(&place(DEV_K1, PlaceOnParam::Carrier(rail), at(50)))
            .unwrap(),
    );
    e.execute(&ew_commands::commands::SetFields {
        kind: KindName::Device,
        targets: vec![DEV_K1.cast()],
        path: "parts".into(),
        value: serde_json::json!([{"part": {"copy": copy_id(ITEM_MCB_WIDE).to_string()}, "qty": "1"}]),
        copies: Vec::new(),
    })
    .unwrap();
    assert_eq!(
        get(&e, k1).unwrap().part,
        Some(PartRef::new(copy_id(ITEM_MCB_WIDE)))
    );
}

/// A wider part makes room on its rail (doc 12 §3.5): the items after it move by the difference (18 mm), a locked one
/// stops the push, and one Undo puts every pose back.
#[test]
fn a_wider_part_pushes_the_items_after_it_by_the_difference() {
    let Layout { mut e, rail, .. } = layout();
    let (k1, k4) = k1_and_k4(&mut e, rail);
    let (a, b) = (s_mm(&e, k1), s_mm(&e, k4));
    replace_k1(&mut e, ITEM_MCB_WIDE, Default::default());
    assert_eq!(s_mm(&e, k4), b + 18, "the next item moved by the difference");
    assert!(s_mm(&e, k1) >= a, "the start edge stays: {a} -> {}", s_mm(&e, k1));
    e.undo(&Origin::Gui).unwrap();
    assert_eq!((s_mm(&e, k1), s_mm(&e, k4)), (a, b));
    e.execute(&LockPlacement {
        placement: k4,
        locked: true,
    })
    .unwrap();
    replace_k1(&mut e, ITEM_MCB_WIDE, Default::default());
    assert_eq!(s_mm(&e, k4), b, "a locked item stops the push");
}

/// `on_rail: unplace` takes the device off its rail and moves nothing else; a part its rail does not take (one not
/// mounted on a rail) is unplaced whatever `on_rail` says.
#[test]
fn unplace_removes_the_placement_and_a_part_the_rail_does_not_take_leaves_it() {
    let Layout { mut e, rail, .. } = layout();
    let (k1, k4) = k1_and_k4(&mut e, rail);
    let b = s_mm(&e, k4);
    replace_k1(&mut e, ITEM_MCB_WIDE, ew_commands::commands::OnRail::Unplace);
    assert!(get(&e, k1).is_none(), "taken off the rail");
    assert_eq!(s_mm(&e, k4), b, "nothing else moved");
    e.undo(&Origin::Gui).unwrap();
    replace_k1(&mut e, ITEM_LABEL, Default::default());
    assert!(get(&e, k1).is_none(), "a part the rail does not take is unplaced");
    assert_eq!(s_mm(&e, k4), b);
}

/// Two neighbours on one rail that both take the wider part (Replace in this project…) end side by side: the second
/// keeps the place the first one's push gave it, and the step settles (it was refused as normalisers that did not
/// converge).
#[test]
fn two_neighbours_that_both_grow_stand_side_by_side() {
    let Layout { mut e, rail, .. } = layout();
    let (k1, k4) = k1_and_k4(&mut e, rail);
    let (a, b) = (s_mm(&e, k1), s_mm(&e, k4));
    e.execute(&AssignPart {
        devices: vec![DEV_K1, DEV_K4],
        part: copy_id(ITEM_MCB_WIDE),
        copies: vec![],
        mode: AssignModeParam::Replace,
        from: Some(copy_id(ITEM_MCB)),
        added: None,
        qty: None,
        variant: None,
        on_rail: Default::default(),
        take_off: Vec::new(),
    })
    .expect("one step");
    // 18 mm wide with the clip at the centre, now 36 mm: each start edge stays, the second after the first.
    assert_eq!(s_mm(&e, k1), a + 9, "-K1 keeps its start edge");
    assert_eq!(
        s_mm(&e, k4),
        b + 18 + 9,
        "-K4 stands after -K1 and keeps its own growth"
    );
}

/// A part that gives no width moves nothing: its size is unknown, so the rail neither keeps its edge for it nor
/// makes room (as a strip whose size is unknown pushes nothing).
#[test]
fn a_part_without_a_width_moves_nothing() {
    let Layout { mut e, rail, .. } = layout();
    let (k1, k4) = k1_and_k4(&mut e, rail);
    let (a, b) = (s_mm(&e, k1), s_mm(&e, k4));
    replace_k1(&mut e, ITEM_MCB_UNSIZED, Default::default());
    assert_eq!(
        get(&e, k1).unwrap().part,
        Some(PartRef::new(copy_id(ITEM_MCB_UNSIZED)))
    );
    assert_eq!((s_mm(&e, k1), s_mm(&e, k4)), (a, b));
}

/// `layout.space.edit` renames a layout space only (location moves belong to `layout.space.move`).
#[test]
fn edit_layout_space_renames_only() {
    let Layout { mut e, space, .. } = layout();
    e.execute(&EditLayoutSpace {
        space,
        name: Some(Some(ident("Cabinet A"))),
    })
    .unwrap();
    assert_eq!(
        get(&e, space).unwrap().name.as_ref().map(|n| n.as_str()),
        Some("Cabinet A")
    );
    e.execute(&EditLayoutSpace {
        space,
        name: Some(None),
    })
    .unwrap();
    assert_eq!(get(&e, space).unwrap().name, None);
    assert!(matches!(
        e.execute(&EditLayoutSpace { space, name: None }),
        Err(CmdError::InvalidParams { path, .. }) if path == "/name"
    ));
}

/// Moving a layout space to another location moves its enclosure and explicit devices, keeps inheriting placed
/// devices' `None` slots while moving their owning page/section, requires preview (`Cost::Bulk`), leaves unplaced
/// devices at the old node untouched, and restores everything in one undo step.
#[test]
fn moving_layout_space_carries_enclosure_and_placed_devices_and_is_undoable() {
    let Layout {
        mut e, space, rail, ..
    } = layout();
    e.execute(&PlaceDevice {
        device: DEV_K1,
        function: None,
        part: None,
        added: None,
        carrier: PlaceOnParam::Carrier(rail),
        pose: Pose3::IDENTITY,
        mode: None,
    })
    .unwrap();

    // No-op move to the current location is Interactive.
    let noop = MoveLayoutSpace { space, location: LOC };
    assert_eq!(noop.cost(e.model()), ew_commands::Cost::Interactive);

    let cmd = MoveLayoutSpace {
        space,
        location: LOC_206,
    };
    assert_eq!(cmd.cost(e.model()), ew_commands::Cost::Bulk);
    assert!(matches!(
        e.execute(&cmd),
        Err(CmdError::NeedsPreview { command }) if command == "layout.space.move"
    ));

    let preview = e.preview(&cmd).unwrap();
    e.commit(preview).unwrap();
    e.model().integrity_check().expect("valid after move");

    assert_eq!(get(&e, space).unwrap().location, LOC_206);
    assert_eq!(
        get(&e, DEV_UC1).unwrap().structure.location,
        Some(Slot::Node(LOC_206))
    );
    assert_eq!(
        get(&e, DEV_PLATE).unwrap().structure.location,
        Some(Slot::Node(LOC_206))
    );
    assert_eq!(
        get(&e, DEV_K1).unwrap().structure.location,
        Some(Slot::Node(LOC_206))
    );
    // Unplaced device at the old location keeps its old location.
    assert_eq!(get(&e, DEV_K3).unwrap().structure.location, Some(Slot::Node(LOC)));

    e.undo(&Origin::Gui).unwrap();
    e.model().integrity_check().expect("valid after undo");
    assert_eq!(get(&e, space).unwrap().location, LOC);
    assert_eq!(
        get(&e, DEV_UC1).unwrap().structure.location,
        Some(Slot::Node(LOC))
    );
    assert_eq!(
        get(&e, DEV_PLATE).unwrap().structure.location,
        Some(Slot::Node(LOC))
    );
    assert_eq!(get(&e, DEV_K1).unwrap().structure.location, Some(Slot::Node(LOC)));
}

/// Moving a layout space moves the sections, pages (including panel layout pages with SurfaceView), and structure
/// boxes that give its devices and layout pages the old location, keeps inheriting devices' `structure.location` as
/// `None`, trims redundant page slots when both a section and its page move, and undoes cleanly.
#[test]
fn moving_layout_space_carries_page_and_section_inherited_devices_and_undoes() {
    let (p, mut records, _) = mini_project_parts();
    for r in &mut records {
        match r {
            Record::Section(s) if s.id == SEC1 => {
                s.structure.location = Some(Slot::Node(LOC));
            }
            Record::Page(pg) if pg.id == PAGE_101 => {
                pg.structure.location = Some(Slot::Node(LOC));
            }
            Record::Page(pg) if pg.id == PAGE_102 => {
                pg.structure.location = None;
            }
            _ => {}
        }
    }
    let panel_page = id::<Page>(0xe01);
    records.push(Record::Page(Page {
        id: panel_page,
        v: 1,
        kind: PageType::PanelLayout,
        folio: ew_schema::Folio {
            section: Some(SEC1),
            number: 109,
            label: None,
            extra: Default::default(),
        },
        title: Default::default(),
        description_override: None,
        scale: Scale::NotToScale,
        form: None,
        structure: StructureAssignment {
            location: Some(Slot::Node(LOC)),
            ..Default::default()
        },
        grid: Grid::mm(5).unwrap(),
        source_ref: None,
        user_props: Vec::new(),
        extra: Default::default(),
    }));
    let box_page = id::<Page>(0xe02);
    records.push(Record::Page(Page {
        id: box_page,
        v: 1,
        kind: PageType::MultiLine,
        folio: ew_schema::Folio {
            section: None,
            number: 205,
            label: None,
            extra: Default::default(),
        },
        title: Default::default(),
        description_override: None,
        scale: Scale::NotToScale,
        form: None,
        structure: StructureAssignment::default(),
        grid: Grid::mm(5).unwrap(),
        source_ref: None,
        user_props: Vec::new(),
        extra: Default::default(),
    }));
    let sbox_id = id::<StructureBox>(0xe03);
    records.push(Record::StructureBox(StructureBox {
        id: sbox_id,
        v: 1,
        page: box_page,
        outline: vec![
            Pt2::new(Nm(0), Nm(0)),
            Pt2::new(Nm(100 * MM), Nm(0)),
            Pt2::new(Nm(100 * MM), Nm(100 * MM)),
            Pt2::new(Nm(0), Nm(100 * MM)),
        ],
        style: BoxStyle::DashDot,
        caption: None,
        assigns: StructureAssignment {
            location: Some(Slot::Node(LOC)),
            ..Default::default()
        },
        external: None,
        extra: Default::default(),
    }));
    let mut uc1 = device(DEV_UC1, "UC", 1);
    uc1.parts = uses(&[ITEM_ENCL]);
    let mut plate = device(DEV_PLATE, "UC", 2);
    plate.parent = Some(DEV_UC1);
    plate.parts = uses(&[ITEM_PLATE]);
    let mut page_dev = device(DEV_K1, "K", 1);
    page_dev.structure.location = None;
    page_dev.parts = uses(&[ITEM_MCB]);
    let mut sec_dev = device(DEV_K4, "K", 4);
    sec_dev.structure.location = None;
    sec_dev.parts = uses(&[ITEM_MCB]);
    let mut box_dev = device(DEV_K2, "K", 2);
    box_dev.structure.location = None;
    box_dev.parts = uses(&[ITEM_MCB]);
    // Unplaced device with explicit LOC on an unrelated page must stay untouched.
    let mut unplaced_dev = device(DEV_K3, "K", 3);
    unplaced_dev.structure.location = Some(Slot::Node(LOC));
    unplaced_dev.parts = uses(&[ITEM_MCB]);

    let fn_k1 = id(0xb01);
    let fn_k4 = id(0xb02);
    let fn_k3 = id(0xb03);
    let fn_k2 = id(0xb04);
    records.extend([uc1, plate, page_dev, sec_dev, box_dev, unplaced_dev].map(Record::Device));
    records.extend(
        [
            function(fn_k1, DEV_K1, FNDEF_MCB, ew_schema::FnRole::Main),
            function(fn_k4, DEV_K4, FNDEF_MCB, ew_schema::FnRole::Main),
            function(fn_k3, DEV_K3, FNDEF_MCB, ew_schema::FnRole::Main),
            function(fn_k2, DEV_K2, FNDEF_MCB, ew_schema::FnRole::Main),
        ]
        .map(Record::Function),
    );
    let mut box_rep = rep(id(0xc04), box_page, vec![fn_k2]);
    box_rep.pos = Pt2::new(Nm(50 * MM), Nm(50 * MM));
    records.extend(
        [
            rep(id(0xc01), PAGE_101, vec![fn_k1]),
            rep(id(0xc02), PAGE_102, vec![fn_k4]),
            rep(id(0xc03), box_page, vec![fn_k3]),
            box_rep,
        ]
        .map(Record::Representation),
    );
    records.push(Record::StructureNode(structure_node(
        LOC_206,
        Aspect::Location,
        "J-E-206",
        None,
    )));
    let mut lib = library();
    lib.extend(copies().into_iter().map(LibDocument::Part));
    let mut e = engine(Model::from_records(p, records, lib).expect("valid"));

    let (space, _, surface) = space_with_enclosure(&mut e, DEV_UC1, Some(true));
    e.execute(&ew_commands::commands::SetSurfaceView {
        page: panel_page,
        surface,
        datum_at: Pt2::new(Nm(0), Nm(0)),
        scale: None,
        label_mode: LabelModeParam::Abbreviated,
        labels: None,
    })
    .unwrap();
    let rail = made(
        e.execute(&rail_cmd(surface, 800, ITEM_RAIL35, MountKind::Ts35x7_5))
            .unwrap(),
    );
    for (dev, x) in [(DEV_K1, 100), (DEV_K4, 200), (DEV_K2, 300)] {
        e.execute(&PlaceDevice {
            device: dev,
            function: None,
            part: None,
            added: None,
            carrier: PlaceOnParam::Carrier(rail),
            pose: Pose3 {
                t: [Nm(x * MM), Nm(0), Nm(0)],
                q: Quat9::IDENTITY,
            },
            mode: None,
        })
        .unwrap();
    }

    assert_eq!(get(&e, DEV_K1).unwrap().structure.location, None);
    assert_eq!(get(&e, DEV_K4).unwrap().structure.location, None);
    assert_eq!(get(&e, DEV_K2).unwrap().structure.location, None);

    let cmd = MoveLayoutSpace {
        space,
        location: LOC_206,
    };
    let preview = e.preview(&cmd).unwrap();
    e.commit(preview).unwrap();
    e.model().integrity_check().expect("valid after move");

    assert_eq!(get(&e, space).unwrap().location, LOC_206);
    assert_eq!(
        get(&e, SEC1).unwrap().structure.location,
        Some(Slot::Node(LOC_206))
    );
    // Redundant page slots trimmed when SEC1 moved to the same location.
    assert_eq!(get(&e, PAGE_101).unwrap().structure.location, None);
    assert_eq!(get(&e, panel_page).unwrap().structure.location, None);
    assert_eq!(
        get(&e, sbox_id).unwrap().assigns.location,
        Some(Slot::Node(LOC_206))
    );
    // Inheriting devices keep their None slot and resolve to LOC_206.
    assert_eq!(get(&e, DEV_K1).unwrap().structure.location, None);
    assert_eq!(get(&e, DEV_K4).unwrap().structure.location, None);
    assert_eq!(get(&e, DEV_K2).unwrap().structure.location, None);
    assert_eq!(get(&e, DEV_K3).unwrap().structure.location, Some(Slot::Node(LOC)));

    let q = Q::new(e.model());
    assert_eq!(
        q.get::<PageStructure>(panel_page).node(Aspect::Location),
        Some(LOC_206)
    );
    assert_eq!(q.get::<StructureOf>(DEV_K1).node(Aspect::Location), Some(LOC_206));
    assert_eq!(q.get::<StructureOf>(DEV_K4).node(Aspect::Location), Some(LOC_206));
    assert_eq!(q.get::<StructureOf>(DEV_K2).node(Aspect::Location), Some(LOC_206));

    e.undo(&Origin::Gui).unwrap();
    e.model().integrity_check().expect("valid after undo");
    assert_eq!(get(&e, space).unwrap().location, LOC);
    assert_eq!(get(&e, SEC1).unwrap().structure.location, Some(Slot::Node(LOC)));
    assert_eq!(get(&e, sbox_id).unwrap().assigns.location, Some(Slot::Node(LOC)));
    assert_eq!(get(&e, DEV_K1).unwrap().structure.location, None);
    assert_eq!(get(&e, DEV_K4).unwrap().structure.location, None);
    assert_eq!(get(&e, DEV_K2).unwrap().structure.location, None);
    assert_eq!(get(&e, DEV_K3).unwrap().structure.location, Some(Slot::Node(LOC)));
}

/// Reproducing A3, A4, A5 through real commands (D1): on a face a device keeps its footprint's middle when its part is
/// cleared, chosen or sized in Parts.
#[test]
fn a_face_placement_keeps_its_middle_when_its_part_changes() {
    use ew_commands::commands::{EditPartCopy, ShiftThings};
    use ew_derive::ReworkAction as A;
    let Layout { mut e, surface, .. } = layout();
    let p_60_id = copy_id(ITEM_FACE_60);
    let p_nosize_id = copy_id(ITEM_FACE_NOSIZE);
    let centre_of = |e: &Engine, pl: Id<Placement>| -> (i128, i128) {
        let q = Q::new(e.model());
        ew_derive::layout::surface_items(&q, surface)
            .into_iter()
            .find(|i| i.placement == pl)
            .expect("on surface")
            .at
    };
    // Give -K1 the 60 × 40 part and place it on the surface with corner (210, 220) -> centre (240, 240).
    e.execute(&ew_commands::commands::SetFields {
        kind: KindName::Device,
        targets: vec![DEV_K1.cast()],
        path: "parts".into(),
        value: serde_json::json!([{"part": {"copy": p_60_id.to_string()}, "qty": "1"}]),
        copies: Vec::new(),
    })
    .unwrap();
    let pl: Id<Placement> = made(
        e.execute(&PlaceDevice {
            device: DEV_K1,
            function: None,
            part: None,
            added: None,
            carrier: PlaceOnParam::Surface(surface),
            pose: Pose3 {
                t: [Nm(210 * MM), Nm(220 * MM), Nm::ZERO],
                q: Quat9::IDENTITY,
            },
            mode: None,
        })
        .unwrap(),
    );
    let base_a3 = e.model().clone();
    assert_eq!(centre_of(&e, pl), (240 * i128::from(MM), 240 * i128::from(MM)));

    // A3: loses its part, goes 20 mm right -> paper X 260, Y 240, rework MoveDevice X 240 → X 260.
    e.execute(&ew_commands::commands::SetFields {
        kind: KindName::Device,
        targets: vec![DEV_K1.cast()],
        path: "parts".into(),
        value: serde_json::json!([]),
        copies: Vec::new(),
    })
    .unwrap();
    e.execute(&ShiftThings {
        things: vec![pl.cast()],
        by: Pt2::new(Nm(20 * MM), Nm::ZERO),
    })
    .unwrap();
    let a3_centre = centre_of(&e, pl);
    let rework_a3 = ew_derive::rework(&Q::new(&base_a3), &Q::new(e.model()));
    let moves_a3: Vec<_> = rework_a3
        .iter()
        .filter(|i| i.action == A::MoveDevice)
        .map(|i| ew_derive::text::rework_changes(&i.changes).english())
        .collect();

    // Undo back to base_a3, then A5: own part without a size at (240, 240), size 60 × 40 typed later in Parts.
    e.undo(&Origin::Gui).unwrap();
    e.undo(&Origin::Gui).unwrap();
    e.execute(&ew_commands::commands::SetFields {
        kind: KindName::Device,
        targets: vec![DEV_K1.cast()],
        path: "parts".into(),
        value: serde_json::json!([{"part": {"copy": p_nosize_id.to_string()}, "qty": "1"}]),
        copies: Vec::new(),
    })
    .unwrap();
    // Put at (240, 240) directly so base_a5 has centre (240, 240) regardless of step 1.
    e.execute(&MovePlacement {
        placement: pl,
        carrier: Some(PlaceOnParam::Surface(surface)),
        part: None,
        added: None,
        pose: Pose3 {
            t: [Nm(240 * MM), Nm(240 * MM), Nm::ZERO],
            q: Quat9::IDENTITY,
        },
        mode: None,
    })
    .unwrap();
    let base_a5 = e.model().clone();
    assert_eq!(centre_of(&e, pl), (240 * i128::from(MM), 240 * i128::from(MM)));
    let copy = e
        .model()
        .table::<LibCopy<Part>>()
        .get(&p_nosize_id)
        .expect("copy")
        .as_ref()
        .clone();
    let mut part_val = serde_json::to_value(&copy.item).unwrap();
    part_val["mech"]["width"] = serde_json::json!(60 * MM);
    part_val["mech"]["height"] = serde_json::json!(40 * MM);
    let preview = e
        .preview(&EditPartCopy {
            copy: p_nosize_id,
            part: part_val,
            copies: Vec::new(),
            redraw: Vec::new(),
        })
        .unwrap();
    e.commit(preview).unwrap();
    let a5_centre = centre_of(&e, pl);
    let rework_a5 = ew_derive::rework(&Q::new(&base_a5), &Q::new(e.model()));
    let moves_a5: Vec<_> = rework_a5
        .iter()
        .filter(|i| i.action == A::MoveDevice)
        .map(|i| ew_derive::text::rework_changes(&i.changes).english())
        .collect();
    assert_eq!(
        (a3_centre, moves_a3, a5_centre, moves_a5),
        (
            (260 * i128::from(MM), 240 * i128::from(MM)),
            vec!["take off part DEV; Mounting plate of +J-E-2416 · X 240, Y 240 → X 260, Y 240 mm from its bottom-left corner".to_owned()],
            (240 * i128::from(MM), 240 * i128::from(MM)),
            Vec::<String>::new(),
        ),
        "A3 and A5"
    );

    // A1 (loses part, stays) and A2 (placed without a part, then part chosen) both keep centre (240, 240),
    // including when turned 90° on the face, and Undo puts the exact stored corner back.
    let turned_pose = Pose3 {
        t: [Nm(260 * MM), Nm(210 * MM), Nm::ZERO],
        q: ew_derive::layout::Quarter::new(1).quat(),
    };
    e.execute(&MovePlacement {
        placement: pl,
        carrier: Some(PlaceOnParam::Surface(surface)),
        part: None,
        added: None,
        pose: turned_pose,
        mode: None,
    })
    .unwrap();
    assert_eq!(centre_of(&e, pl), (240 * i128::from(MM), 240 * i128::from(MM)));
    e.execute(&ew_commands::commands::SetFields {
        kind: KindName::Device,
        targets: vec![DEV_K1.cast()],
        path: "parts".into(),
        value: serde_json::json!([]),
        copies: Vec::new(),
    })
    .unwrap();
    assert_eq!(centre_of(&e, pl), (240 * i128::from(MM), 240 * i128::from(MM)));
    assert_eq!(
        get(&e, pl).unwrap().pose.t,
        [Nm(240 * MM), Nm(240 * MM), Nm::ZERO]
    );
    // Re-assigning the 60 × 40 part restores the turned corner so the middle stays (240, 240).
    e.execute(&AssignPart {
        devices: vec![DEV_K1],
        part: p_60_id,
        copies: Vec::new(),
        mode: AssignModeParam::ReplaceAll,
        from: None,
        added: None,
        qty: None,
        variant: None,
        on_rail: Default::default(),
        take_off: Vec::new(),
    })
    .unwrap();
    assert_eq!(centre_of(&e, pl), (240 * i128::from(MM), 240 * i128::from(MM)));
    assert_eq!(get(&e, pl).unwrap().pose, turned_pose);
    e.undo(&Origin::Gui).unwrap();
    assert_eq!(
        get(&e, pl).unwrap().pose.t,
        [Nm(240 * MM), Nm(240 * MM), Nm::ZERO]
    );
}

/// Deleting a rail with `rehome_to_surface` leaves a 200 × 90 mm device at the same place on the plate: the rework
/// list reports no Check length row (M1), and shifting it 100 mm left afterward does report Check length.
#[test]
fn deleting_a_rail_with_rehome_to_surface_keeps_wire_lengths_and_detects_a_later_shift() {
    use ew_commands::commands::{Connect, EndpointParam, ShiftThings};
    use ew_derive::{ReworkAction as A, ReworkSubject};
    let Layout {
        mut e, surface, rail, ..
    } = layout();
    let p_200 = copy_id(ITEM_RAIL_200);
    // Give -102F2 (wired on page 102) the 200 × 90 mm rail part and place it on the rail; place -102G1 on the plate.
    e.execute(&ew_commands::commands::SetFields {
        kind: KindName::Device,
        targets: vec![DEV_102F2.cast()],
        path: "parts".into(),
        value: serde_json::json!([{"part": {"copy": p_200.to_string()}, "qty": "1"}]),
        copies: Vec::new(),
    })
    .unwrap();
    let pl_f2: Id<Placement> = made(
        e.execute(&PlaceDevice {
            device: DEV_102F2,
            function: None,
            part: None,
            added: None,
            carrier: PlaceOnParam::Carrier(rail),
            pose: Pose3 {
                t: [Nm(150 * MM), Nm::ZERO, Nm::ZERO],
                q: Quat9::IDENTITY,
            },
            mode: None,
        })
        .unwrap(),
    );
    e.execute(&PlaceDevice {
        device: DEV_102G1,
        function: None,
        part: None,
        added: None,
        carrier: PlaceOnParam::Surface(surface),
        pose: Pose3 {
            t: [Nm(400 * MM), Nm(200 * MM), Nm::ZERO],
            q: Quat9::IDENTITY,
        },
        mode: None,
    })
    .unwrap();
    // Draw a direct wire between -102F2 and -102G1 so Check length depends only on -102F2's movement.
    e.execute(&Connect {
        a: EndpointParam::Cp {
            function: FN_102F2,
            idx: 4,
        },
        b: EndpointParam::Cp {
            function: FN_102G1,
            idx: 1,
        },
        page: Some(PAGE_102),
        route: Vec::new(),
        kind: ew_schema::ConnectionKind::Wire,
        computed: false,
        dot: false,
        copies: Vec::new(),
    })
    .unwrap();
    let base = e.model().clone();

    // Delete the rail with rehome_to_surface: -102F2 stays at the exact same place on the plate -> no CheckLength.
    e.execute(&DeleteCarrier {
        carrier: rail,
        then: Some(CarrierThen::RehomeToSurface),
    })
    .unwrap();
    let wire_actions = |now: &Model| -> Vec<A> {
        ew_derive::rework(&Q::new(&base), &Q::new(now))
            .into_iter()
            .filter(|i| matches!(i.subject, ReworkSubject::Wire(_)))
            .map(|i| i.action)
            .collect()
    };
    assert_eq!(
        wire_actions(e.model()),
        Vec::<A>::new(),
        "rehome_to_surface keeps the device in place: no false CheckLength"
    );

    // Shifting it 100 mm left on the plate (above the 50 mm reserve) must report CheckLength.
    e.execute(&ShiftThings {
        things: vec![pl_f2.cast()],
        by: Pt2::new(Nm(-100 * MM), Nm::ZERO),
    })
    .unwrap();
    assert!(
        wire_actions(e.model()).contains(&A::CheckLength),
        "shifting 100 mm left after rehome_to_surface must report CheckLength"
    );
}
