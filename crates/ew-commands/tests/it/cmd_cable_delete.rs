// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `cable.delete` and `undo` with `integrity_check` for cables with an own part and cables referenced on a layout
//! page (a cable gland hole and a duct route).
// A reader of ew-model's raw API (ADR-0001 amendment 2): the workspace clippy.toml guard does not apply here.
#![allow(clippy::disallowed_methods)]

use crate::common;

use common::*;
use ew_commands::commands::{ConductorSpec, CreateCable, DeleteCable};
use ew_commands::{Engine, Origin};
use ew_derive::Q;
use ew_derive::layout::{CableGlands, DuctFill, surface_glands};
use ew_ids::Id;
use ew_model::fixture::*;
use ew_model::{Entity, Model};
use ew_rds::Aspect;
use ew_schema::{
    Cable, CableSection, Carrier, CarrierKind, CarrierParams, CommittedRoute, Conductor, Connection,
    ConnectionKind, Device, DeviceAspects, DuctParams, DuctStretch, Enclosure, Gland, GlandSection, Hole,
    Kind, LayoutLabels, LayoutSpace, LibCopy, LibDocument, MountingSurface, NumberSpec, PageType, Part,
    PartKind, PartRef, PartUse, Record, RouteEnd, Slot, StructureNode, SurfaceFeature, SurfaceKind,
    SurfaceLabelMode, SurfaceView, WayStep,
};
use ew_units::{Dec3, Grid, Nm, Pose3, Pt2};

const LIB_L: u128 = 0xe100;
const ITEM_ENCL: u128 = 0xe101;
const ITEM_PLATE: u128 = 0xe102;
const ITEM_CABLE: u128 = 0xe103;
const ITEM_GLAND: u128 = 0xe104;

const DEV_UC1: Id<Device> = id(0xe200);
const DEV_PLATE: Id<Device> = id(0xe201);
const DEV_CABLE: Id<Device> = id(0xe202);
const COND_1: Id<Conductor> = id(0xe211);
const COND_2: Id<Conductor> = id(0xe212);
const W1: Id<Connection> = id(0xe301);
const W2: Id<Connection> = id(0xe302);
const SPACE_1: Id<LayoutSpace> = id(0xe350);
const ENC_1: Id<Enclosure> = id(0xe351);
const SURF_1: Id<MountingSurface> = id(0xe352);
const DUCT_1: Id<Carrier> = id(0xe353);
const LAYOUT_PAGE: Id<ew_schema::Page> = id(0xe401);
const GLAND_FEATURE: Id<SurfaceFeature> = id(0xe501);
const LOC_FIELD: Id<StructureNode> = id(0xe601);
const DEV_FIELD: Id<Device> = id(0xe602);
const FN_FIELD: Id<ew_schema::Function> = id(0xe603);
const REP_FIELD: Id<ew_schema::Representation> = id(0xe604);

fn maybe_row<T: Entity<Marker = T>>(e: &Engine, id: Id<T>) -> Option<std::sync::Arc<T>> {
    e.model().table::<T>().get(&id).cloned()
}

fn cable_part(item: u128, number: &str) -> LibCopy<Part> {
    let mut c = lib_part(LIB_L, item, number);
    c.item.kind = PartKind::Cable;
    c.item.sections.cable = Some(CableSection {
        outer_diameter: Some(Nm(8_500_000)),
        extra: Default::default(),
    });
    c
}

fn gland_part(item: u128, number: &str) -> LibCopy<Part> {
    let mut c = lib_part(LIB_L, item, number);
    c.item.kind = PartKind::Gland;
    c.item.sections.gland = Some(GlandSection {
        thread: Gland::M20,
        clamp_min: Nm(6_000_000),
        clamp_max: Nm(12_000_000),
        nut: None,
        extra: Default::default(),
    });
    c
}

fn base_cable_cmd(parts: Vec<PartUse>, wires: &[Id<Connection>]) -> CreateCable {
    CreateCable {
        letter: ident("W"),
        counter: None,
        parts,
        function_text: Default::default(),
        structure: Default::default(),
        cable: Cable::default(),
        copies: vec![],
        frozen_tag: None,
        conductors: vec![
            ConductorSpec {
                core: ident("BN"),
                colour: None,
                csa: None,
                shield: false,
                pair: None,
                wires: vec![wires[0]],
            },
            ConductorSpec {
                core: ident("BU"),
                colour: None,
                csa: None,
                shield: false,
                pair: None,
                wires: vec![wires[1]],
            },
        ],
    }
}

#[test]
fn delete_cable_with_own_part_and_undo_passes_integrity_check() {
    let mm_pt = |x: i64, y: i64| Pt2::new(Nm(x * MM), Nm(y * MM));
    let mut c1 = connection(W1, Some(PAGE_102), cp(FN_102G1, 0), cp(FN_T1, 1));
    c1.route = vec![mm_pt(40, 20), mm_pt(40, 60)];
    c1.number = NumberSpec::Frozen(ident("W-201"));
    let mut c2 = connection(W2, Some(PAGE_102), cp(FN_102G1, 0), cp(FN_T1, 1));
    c2.route = vec![mm_pt(48, 20), mm_pt(48, 60)];

    let own_cable = cable_part(ITEM_CABLE, "OWN-CAB-2X1.5");
    let own_part_id = own_cable.id;

    let (p, mut records, _) = mini_project_parts();
    records.push(Record::Connection(c1));
    records.push(Record::Connection(c2));
    let mut lib = library();
    lib.push(LibDocument::Part(own_cable));
    let model = Model::from_records(p, records, lib).expect("valid model");

    let mut e = engine(model);
    let own_use = PartUse {
        part: PartRef::new(own_part_id),
        qty: Dec3::ONE,
        added: None,
        extra: Default::default(),
    };
    let created_res = e
        .execute(&base_cable_cmd(vec![own_use.clone()], &[W1, W2]))
        .unwrap();
    let cable_id: Id<Device> = primary(&created_res);
    let conductors: Vec<Id<Conductor>> = created(&created_res, Kind::Conductor);
    assert_eq!(get(&e, cable_id).unwrap().parts, vec![own_use.clone()]);

    e.execute(&DeleteCable { cable: cable_id }).unwrap();
    e.model()
        .integrity_check()
        .expect("integrity check after delete of cable with own part");
    assert!(maybe_row(&e, cable_id).is_none());
    for cond in &conductors {
        assert!(maybe_row(&e, *cond).is_none());
    }
    assert_eq!(row(&e, W1).kind, ConnectionKind::Wire);
    assert_eq!(row(&e, W2).kind, ConnectionKind::Wire);
    // The own part copy remains in the project library.
    assert!(e.model().table::<LibCopy<Part>>().get(&own_part_id).is_some());

    e.undo(&Origin::Gui).unwrap();
    e.model()
        .integrity_check()
        .expect("integrity check after undo of cable with own part");
    let restored = get(&e, cable_id).expect("cable restored");
    assert_eq!(restored.parts, vec![own_use]);
    assert_eq!(row(&e, W1).kind, ConnectionKind::Core(conductors[0]));
    assert_eq!(row(&e, W2).kind, ConnectionKind::Core(conductors[1]));
}

#[test]
fn delete_cable_on_layout_page_with_gland_and_duct_route_and_undo_passes_integrity_check() {
    let mm_pt = |x: i64, y: i64| Pt2::new(Nm(x * MM), Nm(y * MM));
    let cable_copy = cable_part(ITEM_CABLE, "CAB-2X1.5");
    let gland_copy = gland_part(ITEM_GLAND, "GLAND-M20");
    let cable_part_id = cable_copy.id;
    let gland_part_id = gland_copy.id;

    let (p, mut records, _) = mini_project_parts();
    for r in &mut records {
        if let Record::Device(d) = r
            && [DEV_102G1, DEV_X1031, DEV_T1].contains(&d.id)
        {
            d.structure.location = Some(Slot::Node(LOC));
        }
    }
    let mut uc1 = device(DEV_UC1, "UC", 1);
    uc1.parts = part_uses(LIB_L, &[ITEM_ENCL]);
    let mut plate = device(DEV_PLATE, "UC", 2);
    plate.parent = Some(DEV_UC1);
    plate.parts = part_uses(LIB_L, &[ITEM_PLATE]);

    let mut field_dev = device(DEV_FIELD, "M", 1);
    field_dev.structure.location = Some(Slot::Node(LOC_FIELD));

    let mut cab_dev = device(DEV_CABLE, "W", 1);
    cab_dev.parts = vec![PartUse {
        part: PartRef::new(cable_part_id),
        qty: Dec3::ONE,
        added: None,
        extra: Default::default(),
    }];
    cab_dev.aspects = DeviceAspects {
        cable: Some(Cable::default()),
        ..Default::default()
    };
    cab_dev.gland = Some(PartRef::new(gland_part_id));

    records.push(Record::StructureNode(structure_node(
        LOC_FIELD,
        Aspect::Location,
        "FIELD",
        None,
    )));
    records.extend([uc1, plate, field_dev, cab_dev].map(Record::Device));
    records.push(Record::Function(function(
        FN_FIELD,
        DEV_FIELD,
        FNDEF_MCB,
        ew_schema::FnRole::Main,
    )));
    records.push(Record::Representation(rep(REP_FIELD, PAGE_102, vec![FN_FIELD])));
    records.push(Record::Conductor(Conductor {
        id: COND_1,
        v: 1,
        cable: DEV_CABLE,
        core: ident("BN"),
        colour: None,
        csa: None,
        shield: false,
        pair: None,
        source_ref: None,
        extra: Default::default(),
    }));
    records.push(Record::Conductor(Conductor {
        id: COND_2,
        v: 1,
        cable: DEV_CABLE,
        core: ident("BU"),
        colour: None,
        csa: None,
        shield: false,
        pair: None,
        source_ref: None,
        extra: Default::default(),
    }));

    let mut c1 = connection(W1, Some(PAGE_102), cp(FN_102G1, 0), cp(FN_T1, 1));
    c1.route = vec![mm_pt(40, 20), mm_pt(40, 60)];
    c1.kind = ConnectionKind::Core(COND_1);
    let mut c2 = connection(W2, Some(PAGE_102), cp(FN_102G1, 1), cp(FN_FIELD, 0));
    c2.route = vec![mm_pt(48, 20), mm_pt(48, 60)];
    c2.kind = ConnectionKind::Core(COND_2);
    records.push(Record::Connection(c1));
    records.push(Record::Connection(c2));

    records.push(Record::LayoutSpace(LayoutSpace {
        id: SPACE_1,
        v: 1,
        location: LOC,
        name: None,
        extra: Default::default(),
    }));
    records.push(Record::Enclosure(Enclosure {
        id: ENC_1,
        v: 1,
        space: SPACE_1,
        device: DEV_UC1,
        pose: Pose3::IDENTITY,
        section: None,
        extra: Default::default(),
    }));
    records.push(Record::MountingSurface(MountingSurface {
        id: SURF_1,
        v: 1,
        enclosure: ENC_1,
        kind: SurfaceKind::Plate,
        device: Some(DEV_PLATE),
        frame: Pose3::IDENTITY,
        usable: vec![mm_pt(0, 0), mm_pt(650, 0), mm_pt(650, 900), mm_pt(0, 900)],
        pe_bond: true,
        hinge: None,
        datum: None,
        edge_margin: None,
        extra: Default::default(),
    }));
    records.push(Record::Carrier(Carrier {
        id: DUCT_1,
        v: 1,
        surface: SURF_1,
        kind: CarrierKind::Duct,
        part: None,
        path: vec![mm_pt(20, 400), mm_pt(520, 400)],
        params: CarrierParams::Duct(DuctParams {
            width: Nm(40 * MM),
            height: Nm(60 * MM),
            slot_pitch: None,
            cover: None,
            extra: Default::default(),
        }),
        pe_bond: false,
        hole_choices: Vec::new(),
        extra: Default::default(),
    }));
    records.push(Record::Page(ew_schema::Page {
        id: LAYOUT_PAGE,
        v: 1,
        folio: ew_schema::Folio {
            section: None,
            number: 902,
            label: None,
            extra: Default::default(),
        },
        kind: PageType::PanelLayout,
        structure: Default::default(),
        form: None,
        title: Default::default(),
        description_override: None,
        scale: ew_schema::Scale::NotToScale,
        grid: Grid::mm(5).unwrap(),
        source_ref: None,
        user_props: Vec::new(),
        extra: Default::default(),
    }));
    records.push(Record::PageItem(ew_schema::PageItem {
        id: id(0xe402),
        v: 1,
        page: LAYOUT_PAGE,
        layer: None,
        kind: ew_schema::PageItemKind::SurfaceView(SurfaceView {
            surface: SURF_1,
            datum_at: mm_pt(50, 50),
            label_mode: SurfaceLabelMode::Abbreviated,
            labels: LayoutLabels::Tags,
            extra: Default::default(),
        }),
        extra: Default::default(),
    }));
    records.push(Record::SurfaceFeature(SurfaceFeature {
        id: GLAND_FEATURE,
        v: 1,
        surface: SURF_1,
        at: mm_pt(100, 100),
        hole: Hole::Round { d: Nm(20_500_000) },
        purpose: Default::default(),
        cable: Some(DEV_CABLE),
        for_cable: true,
        extra: Default::default(),
    }));
    records.push(Record::CommittedRoute(CommittedRoute {
        id: ew_ids::v5::route_id(W1),
        v: 1,
        space: SPACE_1,
        wire: W1,
        ends: [
            RouteEnd {
                cp: (FN_102G1, 0),
                surface: SURF_1,
                at: mm_pt(100, 400),
                h: Nm(40 * MM),
                extra: Default::default(),
            },
            RouteEnd {
                cp: (FN_T1, 1),
                surface: SURF_1,
                at: mm_pt(400, 400),
                h: Nm(40 * MM),
                extra: Default::default(),
            },
        ],
        way: vec![WayStep::Duct(DuctStretch {
            carrier: DUCT_1,
            from: Nm(100 * MM),
            to: Nm(400 * MM),
            extra: Default::default(),
        })],
        run: Nm(300 * MM),
        extra: Default::default(),
    }));

    let mut lib = library();
    lib.extend([
        LibDocument::Part(enclosure_part(LIB_L, ITEM_ENCL, ITEM_PLATE, "NSYS3D10840P")),
        LibDocument::Part(plate_part(LIB_L, ITEM_PLATE, "NSYMM108")),
        LibDocument::Part(cable_copy),
        LibDocument::Part(gland_copy),
    ]);
    let model = Model::from_records(p, records, lib).expect("valid layout cable model");
    let mut e = engine(model);
    e.model()
        .integrity_check()
        .expect("initial layout cable model valid");
    {
        let q = Q::new(e.model());
        let glands = q.get::<CableGlands>(SPACE_1);
        assert_eq!(glands.len(), 1, "{glands:?}");
        assert_eq!(glands[0].cable, DEV_CABLE);
        assert_eq!(glands[0].placed, Some(GLAND_FEATURE));
        assert_eq!(surface_glands(&q, SURF_1).len(), 1);
        assert!(
            q.get::<DuctFill>(DUCT_1)
                .as_ref()
                .as_ref()
                .is_some_and(|f| !f.wires.contains(&W1)),
            "cable core is excluded from duct fill before cable.delete"
        );
    }

    // Delete cable: gland hole unlinks cleanly, converted wire enters duct fill, integrity_check passes.
    e.execute(&DeleteCable { cable: DEV_CABLE }).unwrap();
    e.model()
        .integrity_check()
        .expect("integrity check after delete of layout cable");
    assert!(maybe_row(&e, DEV_CABLE).is_none());
    let hole = get(&e, GLAND_FEATURE).expect("gland hole preserved");
    assert_eq!(hole.cable, None);
    assert!(hole.for_cable);
    assert_eq!(row(&e, W1).kind, ConnectionKind::Wire);
    {
        let q = Q::new(e.model());
        assert!(q.get::<CableGlands>(SPACE_1).is_empty());
        assert!(surface_glands(&q, SURF_1).is_empty());
        assert!(
            q.get::<DuctFill>(DUCT_1)
                .as_ref()
                .as_ref()
                .is_some_and(|f| f.wires.contains(&W1))
        );
    }

    // Undo restores cable, conductors, gland link, and duct fill exclusion.
    e.undo(&Origin::Gui).unwrap();
    e.model()
        .integrity_check()
        .expect("integrity check after undo of layout cable");
    assert!(maybe_row(&e, DEV_CABLE).is_some());
    assert_eq!(get(&e, GLAND_FEATURE).unwrap().cable, Some(DEV_CABLE));
    assert_eq!(row(&e, W1).kind, ConnectionKind::Core(COND_1));
    {
        let q = Q::new(e.model());
        let glands = q.get::<CableGlands>(SPACE_1);
        assert_eq!(glands.len(), 1);
        assert_eq!(glands[0].placed, Some(GLAND_FEATURE));
        assert_eq!(surface_glands(&q, SURF_1).len(), 1);
        assert!(
            q.get::<DuctFill>(DUCT_1)
                .as_ref()
                .as_ref()
                .is_some_and(|f| !f.wires.contains(&W1))
        );
    }
}
