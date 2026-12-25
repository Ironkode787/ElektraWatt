// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A cable between two cabinets has a gland in each (doc 12 §3.9). The sample's -103W1 runs from +CAB to its motor in
//! +FLD; with a cabinet in +FLD too, its gland placed in +CAB says nothing of +FLD: there it waits, EW-LAY-018 says so
//! under a fingerprint of its own, Place cable glands places it, and each bottom draws its own hole. A cable named twice
//! is refused. When the motor moves into +CAB the cable leaves no cabinet, and each of its holes is EW-LAY-018's, with
//! Remove the hole; Keep it as a hole quiets it.

use crate::common;

use ew_api::checks::{CheckMode, PRE_DELIVERY};
use ew_api::{AnyCommand, Session};
use ew_derive::layout::{CableGlands, Owner, SurfaceFeatures};
use ew_ids::{Id, Uuid};
use ew_schema::{Enclosure, LayoutSpace, MountingSurface, SurfaceFeature, SurfaceKind};
use serde_json::{Value, json};

fn run(s: &mut Session, name: &str, params: Value) -> Result<(), ew_api::CmdError> {
    let cmd = AnyCommand {
        name: name.into(),
        params,
    };
    match s.execute(&cmd) {
        Err(ew_api::CmdError::NeedsPreview { .. }) => s.preview(&cmd).and_then(|p| s.commit(p)),
        other => other,
    }
    .map(drop)
}

fn node(s: &Session, code: &str) -> Uuid {
    s.query()
        .structure_nodes()
        .iter()
        .find(|(_, n)| n.code.as_str() == code)
        .map(|(id, _)| id.as_uuid())
        .expect("the location")
}

/// The bottom of the cabinet of location `code`.
fn bottom(s: &Session, code: &str) -> (Id<LayoutSpace>, Id<MountingSurface>) {
    let q = s.query();
    let location = node(s, code);
    let space = q
        .table::<LayoutSpace>()
        .iter()
        .find(|(_, l)| l.location.as_uuid() == location)
        .map(|(id, _)| id)
        .expect("its space");
    let bottom = q
        .table::<MountingSurface>()
        .iter()
        .find(|(_, m)| {
            m.kind == SurfaceKind::Bottom
                && q.table::<Enclosure>()
                    .get(m.enclosure)
                    .is_some_and(|e| e.space == space)
        })
        .map(|(id, _)| id)
        .expect("its bottom");
    (space, bottom)
}

/// Whether the bottom `surface` draws a gland hole for `cable`.
fn drawn_for(s: &Session, surface: Id<MountingSurface>, cable: Uuid) -> bool {
    let q = s.query();
    let features = q.table::<SurfaceFeature>();
    q.get::<SurfaceFeatures>(surface).iter().any(|f| {
        f.owners.iter().any(|o| match o {
            Owner::ByHand { feature } => features
                .get(*feature)
                .is_some_and(|x| x.cable.map(|c| c.as_uuid()) == Some(cable)),
            _ => false,
        })
    })
}

fn gland_findings(s: &Session, form: &str) -> Vec<ew_api::checks::Finding> {
    s.check(&PRE_DELIVERY, CheckMode::Online)
        .findings
        .into_iter()
        .filter(|f| f.rule == "EW-LAY-018" && f.discriminator.starts_with(form))
        .collect()
}

/// A cabinet in +FLD made from the project's enclosure part, with a bottom: that bottom.
fn field_cabinet(s: &mut Session) -> Id<MountingSurface> {
    let part = s
        .layout_part_offers("enclosure")
        .into_iter()
        .find(|o| o.number == "EW-GEN-ENC-1" && o.copies.is_empty())
        .expect("the project's enclosure part")
        .part;
    let field = node(s, "FLD");
    run(
        s,
        "layout.enclosure.create_from_part",
        json!({"location": field.to_string(), "part": part.to_string()}),
    )
    .expect("a cabinet in +FLD");
    let enclosure = {
        let q = s.query();
        q.table::<Enclosure>()
            .iter()
            .find(|(_, e)| {
                q.table::<LayoutSpace>()
                    .get(e.space)
                    .is_some_and(|l| l.location.as_uuid() == field)
            })
            .map(|(id, _)| id.as_uuid())
            .expect("its enclosure")
    };
    run(
        s,
        "layout.surface.add",
        json!({"enclosure": enclosure.to_string(), "kind": "bottom"}),
    )
    .expect("its bottom");
    bottom(s, "FLD").1
}

#[test]
fn a_cable_between_two_cabinets_has_a_gland_in_each() {
    let mut s = common::sample();
    let cable = s.resolve_reference("tag:-103W1").expect("-103W1");
    field_cabinet(&mut s);
    let (cab, cab_bottom) = bottom(&s, "CAB");
    let (fld, fld_bottom) = bottom(&s, "FLD");
    let placed = |s: &Session, space| {
        s.query()
            .get::<CableGlands>(space)
            .iter()
            .find(|g| g.cable.as_uuid() == cable)
            .map(|g| g.placed.is_some())
    };
    assert_eq!(placed(&s, cab), Some(true), "placed in +CAB");
    assert_eq!(placed(&s, fld), Some(false), "waiting in +FLD");
    // The cable's own finding (the sample's field cable -104W1 leaves for +FLD too).
    let of_cable = |s: &Session| {
        gland_findings(s, "unplaced")
            .into_iter()
            .filter(|f| f.targets.iter().any(|t| t.id.as_uuid() == cable))
            .collect::<Vec<_>>()
    };
    let unplaced = of_cable(&s);
    assert_eq!(unplaced.len(), 1, "{unplaced:#?}");
    assert!(unplaced[0].discriminator.ends_with(&fld.as_uuid().to_string()));

    // Named twice: refused in words.
    let twice = run(
        &mut s,
        "layout.glands_place",
        json!({"surface": fld_bottom.as_uuid().to_string(), "at": [80_000_000, 125_000_000],
            "cables": [cable.to_string(), cable.to_string()]}),
    );
    assert!(twice.is_err(), "a cable named twice");
    run(
        &mut s,
        "layout.glands_place",
        json!({"surface": fld_bottom.as_uuid().to_string(), "at": [80_000_000, 125_000_000],
            "cables": [cable.to_string()]}),
    )
    .expect("its gland in +FLD");
    assert_eq!(placed(&s, fld), Some(true));
    assert!(drawn_for(&s, cab_bottom, cable), "+CAB's bottom draws its hole");
    assert!(drawn_for(&s, fld_bottom, cable), "+FLD's bottom draws its own");
    assert!(of_cable(&s).is_empty());

    // The motor moves into +CAB: the cable runs inside +CAB only, and its hole there serves none.
    let motor = s.resolve_reference("tag:-103M1").expect("the motor");
    let cab = node(&s, "CAB");
    run(
        &mut s,
        "fields.set",
        json!({"kind": "device", "targets": [motor.to_string()], "path": "structure.location",
            "value": cab.to_string()}),
    )
    .expect("moved");
    // Both its holes now serve no cable that leaves their cabinet: +CAB's and +FLD's.
    let inside = gland_findings(&s, "inside");
    assert_eq!(inside.len(), 2, "{inside:#?}");
    for f in &inside {
        let fix = f.fix.clone().expect("Remove the hole");
        assert_eq!(fix.command, "edit.delete");
        // Keep it as a hole: the hole stays, made by hand, and nothing is said.
        let feature = f.targets[0].id.as_uuid();
        run(
            &mut s,
            "layout.feature.edit",
            json!({"feature": feature.to_string(), "for_cable": false}),
        )
        .expect("kept as a hole");
    }
    assert!(gland_findings(&s, "inside").is_empty());
    assert!(gland_findings(&s, "no_cable").is_empty());
}

/// Placed without a place, the first gland stands in the face's corner nearest the plate, at the left as a person sees
/// the page of the bottom, whichever corner the workshop measures its holes from.
#[test]
fn the_first_gland_stands_in_the_corner_nearest_the_plate() {
    let mut s = common::sample();
    let cable = s.resolve_reference("tag:-103W1").expect("-103W1");
    let bottom = field_cabinet(&mut s);
    let enclosure = s
        .query()
        .table::<MountingSurface>()
        .get(bottom)
        .expect("the bottom")
        .enclosure;
    for kind in ["top", "left", "right"] {
        run(
            &mut s,
            "layout.surface.add",
            json!({"enclosure": enclosure.as_uuid().to_string(), "kind": kind}),
        )
        .expect("a face");
    }
    for datum in ["bottom_left", "bottom_right", "top_left", "top_right"] {
        run(
            &mut s,
            "project.settings.set",
            json!({"member": "workshop.datum", "value": datum}),
        )
        .expect("the workshop's corner");
        let q = s.query();
        for (id, face) in q
            .table::<MountingSurface>()
            .iter()
            .filter(|(_, f)| f.enclosure == enclosure)
        {
            // Whether the plate stands at the face's right edge, and whether at its top edge.
            let at_plate = match face.kind {
                SurfaceKind::Bottom | SurfaceKind::Left => (false, false),
                SurfaceKind::Right => (true, false),
                SurfaceKind::Top => (false, true),
                _ => continue,
            };
            let start = s.gland_start(id.as_uuid(), &[cable]).expect("room");
            let (w, h) = ew_derive::layout::sheet_size(face).expect("its sheet");
            let (u, v) = (start.at.0 * 2 > w.0.into(), start.at.1 * 2 > h.0.into());
            assert_eq!((u, v), at_plate, "{:?} from {datum}: {:?}", face.kind, start.at);
        }
    }
}

/// A gland not known because its cable's part gives no outer diameter is refused with that lack as data (doc 07
/// §5.7): the cable's part and the field, which the window's Edit part… opens.
#[test]
fn a_gland_of_a_cable_without_an_outer_diameter_is_refused_with_the_lack() {
    // The cable parts without an outer diameter, as a part of his own may be.
    let (project, records, mut lib) = common::sample_records();
    for doc in &mut lib {
        if let ew_schema::LibDocument::Part(c) = doc {
            if let Some(cable) = c.item.sections.cable.as_mut() {
                cable.outer_diameter = None;
            }
            let kept = (c.item.tech_data.clone().into_vec().into_iter())
                .filter(|t| t.key.as_str() != "outer_diameter");
            c.item.tech_data = ew_schema::KeyedList::from_vec(kept.collect()).expect("still keyed");
        }
    }
    let mut s = common::session_of(project, records, lib);
    let cable = s.resolve_reference("tag:-103W1").expect("-103W1");
    let fld_bottom = field_cabinet(&mut s);
    let part = {
        let q = s.query();
        let device = q
            .table::<ew_schema::Device>()
            .get(Id::from_uuid(cable))
            .expect("the cable");
        ew_derive::layout::cable_part_use(&q, device).expect("its cable part")
    };
    // Its gland in +FLD, where it waits: not known.
    let refused = run(
        &mut s,
        "layout.glands_place",
        json!({"surface": fld_bottom.as_uuid().to_string(), "at": [80_000_000, 125_000_000],
            "cables": [cable.to_string()]}),
    )
    .expect_err("its gland is not known");
    let lack = refused.part_lack().expect("the lack as data");
    assert_eq!(lack.copy, part.copy, "the cable's part");
    assert_eq!(lack.field, "sections.cable.outer_diameter");
}

/// The bottom's glands print their cables' tags as the fittings print theirs: each under its gland with a leader, and
/// tags that would overlap stand apart (the sample's three glands at 32 mm and 30 mm centres).
#[test]
fn the_tags_of_a_row_of_glands_stand_apart() {
    let s = common::sample();
    let q = s.query();
    let page = q
        .get::<ew_derive::PageOrder>(())
        .entries
        .iter()
        .find(|e| e.folio == "905")
        .map(|e| e.page)
        .expect("the bottom's page 905");
    let layer = ew_api::output::page_layer(&q, page, ew_dl::Layer::Labels);
    let boxes: Vec<(String, ew_units::Rect)> = layer
        .list
        .items
        .iter()
        .filter_map(|i| match &i.kind {
            ew_dl::ItemKind::Glyphs(run) if ["-101W1", "-103W1", "-104W1"].contains(&run.text.as_str()) => {
                let q = run.layout_quad();
                Some((run.text.clone(), ew_units::Rect::from_points(q[0], q[2])))
            }
            _ => None,
        })
        .collect();
    assert_eq!(boxes.len(), 3, "{boxes:?}");
    for (n, (a, ra)) in boxes.iter().enumerate() {
        for (b, rb) in &boxes[n + 1..] {
            let apart = ra.max().x <= rb.min().x
                || rb.max().x <= ra.min().x
                || ra.max().y <= rb.min().y
                || rb.max().y <= ra.min().y;
            assert!(apart, "{a} {ra:?} and {b} {rb:?} overlap");
        }
    }
}
