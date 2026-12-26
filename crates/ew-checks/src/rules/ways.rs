// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The rules of a cabinet's ways and room (doc 15 §4.5.4, §4.5.5; doc 12 §7 to §9): EW-LAY-007, a footprint or a duct
//! inside the room a device's part keeps free; EW-LAY-008, a duct over the fill limit where it is fullest; EW-LAY-011,
//! ways that no longer valid, one finding per cause; EW-MFG-001, the wires of a cabinet without a length. They run at
//! the project scope, as the other layout rules (`rules/layout.rs`), and read `ew_derive::layout`.

use std::collections::BTreeMap;

use ew_derive::Q;
use ew_derive::layout::{
    CabinetWire, DuctFill, PlacementGeometry, RouteStatus, StaleWhy, cabinet_name, cabinet_wires,
    carrier_label, route_status,
};
use ew_ids::Id;
use ew_l10n::TextArg;
use ew_schema::{Carrier, CarrierKind, Kind, LayoutSpace, LibCopy, Part, Placement};
use ew_units::Rect;
use serde_json::json;

use crate::finding::{Finding, QuickFix, Severity, Target};
use crate::rule::{Modes, Release, Rule, RuleKind, RuleMeta, Scope, ScopeKind};
use crate::rules::layout::device_name;
use ew_derive::text::mm_words;

/// A duct inside a sentence: its label ("duct 1"); `None` for a carrier that is gone or of a newer kind.
fn duct_name(q: &Q, c: Id<Carrier>) -> Option<TextArg> {
    carrier_label(q, c).map(|l| ew_derive::text::carrier_in_sentence(l).into())
}

/// Route as a finding's quick fix: `layout.route` over the space.
fn route_fix(space: Id<LayoutSpace>) -> QuickFix {
    QuickFix {
        label: text!("fix-route"),
        command: "layout.route".to_owned(),
        params: json!({ "space": space.as_uuid() }),
    }
}

// ---------------------------------------------------------------------------------------------------------
// EW-LAY-007

/// EW-LAY-007 "Clearance violated" (doc 15 §4.5.4): conflict, o r, warning, space (as built: project) (FR-LAY-029).
pub const CLEARANCE: RuleMeta = RuleMeta {
    id: "EW-LAY-007",
    message: key!("rule-ew-lay-007"),
    code: "130007",
    kind: RuleKind::Conflict,
    modes: Modes::letters("or"),
    severity: Severity::Warning,
    release_severity: None,
    scope: ScopeKind::Project,
    supersedes: &[],
    release: Release::V1_0,
};

/// The four sides of a footprint in the surface's frame, by the word the message prints.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Side {
    Above,
    Below,
    Left,
    Right,
}

impl Side {
    fn word(self) -> &'static str {
        match self {
            Side::Above => "above",
            Side::Below => "below",
            Side::Left => "left",
            Side::Right => "right",
        }
    }
}

/// The clearance a placement's part keeps on each side in the surface's frame: the part's top, bottom, left and right
/// turned with the part (a quarter turn puts its top on the left).
fn clearance_sides(q: &Q, pl: Id<Placement>) -> Option<(Rect, [(Side, i128); 4])> {
    let g = q.get::<PlacementGeometry>(pl);
    let g = g.as_ref().as_ref()?;
    if g.unknown {
        return None;
    }
    let c = g
        .part
        .as_ref()
        .and_then(|p| q.table::<LibCopy<Part>>().get(p.copy))
        .and_then(|c| c.item.mech.as_ref().and_then(|m| m.clearance.clone()))?;
    let mut sides = [
        (Side::Above, 0),
        (Side::Below, 0),
        (Side::Left, 0),
        (Side::Right, 0),
    ];
    for ((dx, dy), n) in [
        ((0, 1), c.top),
        ((0, -1), c.bottom),
        ((-1, 0), c.left),
        ((1, 0), c.right),
    ] {
        let side = match g.turn.rotate((dx, dy)) {
            (0, 1) => Side::Above,
            (0, _) => Side::Below,
            (x, _) if x < 0 => Side::Left,
            _ => Side::Right,
        };
        let n = i128::from(n.0.max(0));
        if let Some(s) = sides.iter_mut().find(|(s, _)| *s == side) {
            s.1 = s.1.max(n);
        }
    }
    sides.iter().any(|(_, n)| *n > 0).then_some((g.footprint, sides))
}

/// How far `other` stands from `fp` on `side`, where it lies within that side's band of width `need` (overlapping the
/// footprint's span across it): `None` where it stands outside the band, or overlaps the footprint itself (EW-LAY-006's).
fn intrusion(fp: Rect, other: Rect, side: Side, need: i128) -> Option<i128> {
    let (x0, x1, y0, y1) = (
        i128::from(fp.min().x.0),
        i128::from(fp.max().x.0),
        i128::from(fp.min().y.0),
        i128::from(fp.max().y.0),
    );
    let (ox0, ox1, oy0, oy1) = (
        i128::from(other.min().x.0),
        i128::from(other.max().x.0),
        i128::from(other.min().y.0),
        i128::from(other.max().y.0),
    );
    let across_x = ox0 < x1 && x0 < ox1;
    let across_y = oy0 < y1 && y0 < oy1;
    let at = match side {
        Side::Above if across_x => oy0 - y1,
        Side::Below if across_x => y0 - oy1,
        Side::Left if across_y => x0 - ox1,
        Side::Right if across_y => ox0 - x1,
        _ => return None,
    };
    (0..need).contains(&at).then_some(at)
}

/// EW-LAY-007: a footprint or a duct of the surface inside the zone a device's part keeps free (its footprint grown by
/// its clearance top, bottom, left and right, turned with the part), one finding per (device, intruder) with the side
/// and the amount of the nearest; not the device's own rail (no rail intrudes), not an end bracket, and no zone of an
/// unknown footprint; a device that is not fitted neither keeps a zone free nor intrudes on one. Targets: the device, its
/// placement and the intruder; discriminator the intruder.
#[derive(Clone, Copy, Debug)]
pub struct Clearance;

impl Rule for Clearance {
    fn meta(&self) -> &'static RuleMeta {
        &CLEARANCE
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        if *scope != Scope::Project {
            return Vec::new();
        }
        let placements = q.table::<Placement>();
        let carriers = q.table::<Carrier>();
        let mut out = Vec::new();
        let fitted = || (placements.iter()).filter(|(_, p)| ew_derive::is_fitted(q, p.device));
        for (id, pl) in fitted() {
            let Some((fp, sides)) = clearance_sides(q, id) else {
                continue;
            };
            let Some(surface) = q
                .get::<PlacementGeometry>(id)
                .as_ref()
                .as_ref()
                .map(|g| g.surface)
            else {
                continue;
            };
            let mut intruders: Vec<(Rect, Target, ew_l10n::TextArg)> = Vec::new();
            for (oid, opl) in fitted() {
                if oid == id {
                    continue;
                }
                if let Some(g) = q.get::<PlacementGeometry>(oid).as_ref()
                    && g.surface == surface
                {
                    intruders.push((
                        g.footprint,
                        Target::new(Kind::Placement, oid),
                        device_name(q, opl.device).into(),
                    ));
                }
            }
            for (cid, c) in carriers.iter() {
                if c.kind != CarrierKind::Duct || c.surface != surface {
                    continue;
                }
                if let Some(g) = q.get::<ew_derive::layout::CarrierGeometry>(cid).as_ref() {
                    if let Some(name) = duct_name(q, cid) {
                        for r in &g.outline {
                            intruders.push((*r, Target::new(Kind::Carrier, cid), name.clone()));
                        }
                    }
                }
            }
            let mut found: BTreeMap<Target, (i128, Side, i128, ew_l10n::TextArg)> = BTreeMap::new();
            for (r, target, name) in intruders {
                for (side, need) in sides {
                    let Some(at) = intrusion(fp, r, side, need) else {
                        continue;
                    };
                    let short = need - at;
                    if found.get(&target).is_none_or(|f| short > f.0) {
                        found.insert(target, (short, side, need, name.clone()));
                    }
                }
            }
            let name = device_name(q, pl.device);
            for (target, (short, side, need, other)) in found {
                let f = Finding::new(
                    &CLEARANCE,
                    [
                        Target::new(Kind::Device, pl.device),
                        Target::new(Kind::Placement, id),
                        target,
                    ],
                    target.id.as_uuid().to_string(),
                    name.clone(),
                )
                .arg("device", name.clone())
                // Written with a point; the message's DECIMAL gives them the project's mark.
                .arg("need", mm_words(need, false))
                .arg("side", side.word())
                .arg("other", other)
                .arg("at", mm_words(need - short, false))
                .arg("short", mm_words(short, false));
                out.push(f);
            }
        }
        out
    }
}

// ---------------------------------------------------------------------------------------------------------
// EW-LAY-008

/// EW-LAY-008 "Duct fill over limit" (doc 15 §4.5.4): conflict, o r, warning, carrier (as built: project)
/// (FR-LAY-049).
pub const FILL_OVER: RuleMeta = RuleMeta {
    id: "EW-LAY-008",
    message: key!("rule-ew-lay-008"),
    code: "130008",
    kind: RuleKind::Conflict,
    modes: Modes::letters("or"),
    severity: Severity::Warning,
    release_severity: None,
    scope: ScopeKind::Project,
    supersedes: &[],
    release: Release::V1_0,
};

/// EW-LAY-008: a duct whose fullest piece, on the stored ways, is over the shop's fill limit (`duct_fill`, doc 12
/// §8.6). Target the duct; discriminator `fill`.
#[derive(Clone, Copy, Debug)]
pub struct FillOver;

impl Rule for FillOver {
    fn meta(&self) -> &'static RuleMeta {
        &FILL_OVER
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        if *scope != Scope::Project {
            return Vec::new();
        }
        let mut out = Vec::new();
        for (id, c) in q.table::<Carrier>().iter() {
            if c.kind != CarrierKind::Duct {
                continue;
            }
            let Some(fill) = q.get::<DuctFill>(id).as_ref().clone() else {
                continue;
            };
            if !fill.over() {
                continue;
            }
            let percent = fill.percent();
            let size = match &c.params {
                ew_schema::CarrierParams::Duct(d) => format!(
                    "{}×{}",
                    ew_derive::mm_exact(i128::from(d.width.0)),
                    ew_derive::mm_exact(i128::from(d.height.0))
                ),
                _ => String::new(),
            };
            let Some(label) = carrier_label(q, id) else {
                continue;
            };
            let label = TextArg::Text(ew_derive::text::carrier_label(label));
            out.push(
                Finding::new(
                    &FILL_OVER,
                    [Target::new(Kind::Carrier, id)],
                    "fill",
                    label.clone(),
                )
                .arg("duct", label)
                .arg("size", size)
                .arg("fill", format!("{percent} %"))
                .arg("limit", format!("{} %", fill.limit)),
            );
        }
        out
    }
}

// ---------------------------------------------------------------------------------------------------------
// EW-LAY-011

/// EW-LAY-011 "Stale way" (doc 15 §4.5.4): completeness, o r, warning (release: error), space (as built: project)
/// (FR-LAY-046).
pub const STALE_WAY: RuleMeta = RuleMeta {
    id: "EW-LAY-011",
    message: key!("rule-ew-lay-011"),
    code: "130011",
    kind: RuleKind::Completeness,
    modes: Modes::letters("or"),
    severity: Severity::Warning,
    release_severity: Some(Severity::Error),
    scope: ScopeKind::Project,
    supersedes: &[],
    release: Release::V1_0,
};

/// EW-LAY-011: the stored ways that no longer valid (doc 12 §8.5), one finding per cause and cabinet: a device that moved
/// or is no longer placed, a duct that changed or is gone, a wire whose end moved to another pin. Its wires are its
/// targets beside the cause, and its fingerprint is keyed on the cause alone (`Finding::keyed_on`), so a wire more or less
/// at the cause keeps the finding; quick fix Route.
#[derive(Clone, Copy, Debug)]
pub struct StaleWay;

fn end_changed_form(
    q: &Q,
    from: (Id<ew_schema::Function>, u16),
    to: (Id<ew_schema::Function>, u16),
) -> (&'static str, String, String) {
    let pin = |(f, i)| ew_derive::cp_label(q, ew_derive::CpRef::new(f, i));
    let (from_s, to_s) = (pin(from), pin(to));
    let form = match (from_s.is_empty(), to_s.is_empty(), from_s == to_s) {
        (false, false, false) => "end",
        (true, false, _) | (false, false, true) => "end_to",
        (false, true, _) => "end_from",
        (true, true, _) => "end_changed",
    };
    (form, from_s, to_s)
}

impl Rule for StaleWay {
    fn meta(&self) -> &'static RuleMeta {
        &STALE_WAY
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        if *scope != Scope::Project {
            return Vec::new();
        }
        let mut out = Vec::new();
        for (space, _) in q.table::<LayoutSpace>().iter() {
            let mut causes: BTreeMap<StaleWhy, Vec<(Id<ew_schema::Connection>, String)>> = BTreeMap::new();
            for (r, kind) in cabinet_wires(q, space) {
                if kind != CabinetWire::Routed {
                    continue;
                }
                if let RouteStatus::Stale { why, .. } = route_status(q, &r.wire) {
                    causes
                        .entry(why)
                        .or_default()
                        .push((r.wire.id, crate::rules::pot::wire_text(q, &r.wire)));
                }
            }
            for (why, wires) in causes {
                let count = i64::try_from(wires.len()).unwrap_or(i64::MAX);
                let wire_targets = wires.iter().map(|(w, _)| Target::new(Kind::Connection, *w));
                let (cause, form, subject): (Target, &str, ew_l10n::TextArg) = match why {
                    StaleWhy::Moved(d) => (Target::new(Kind::Device, d), "moved", device_name(q, d).into()),
                    StaleWhy::Unplaced(d) => {
                        (Target::new(Kind::Device, d), "unplaced", device_name(q, d).into())
                    }
                    StaleWhy::OverFront(d) => {
                        (Target::new(Kind::Device, d), "front", device_name(q, d).into())
                    }
                    StaleWhy::DuctChanged(c) => match duct_name(q, c) {
                        Some(name) => (Target::new(Kind::Carrier, c), "duct", name),
                        None => (
                            Target::new(Kind::Carrier, c),
                            "gone",
                            ew_derive::text::stale_why(q, why, &ew_derive::short_names(q)).into(),
                        ),
                    },
                    StaleWhy::DuctGone(c) => (
                        Target::new(Kind::Carrier, c),
                        "gone",
                        ew_derive::text::stale_why(q, why, &ew_derive::short_names(q)).into(),
                    ),
                    StaleWhy::EndChanged { from, to } => {
                        let (form, _, _) = end_changed_form(q, from, to);
                        let (w, text) = wires[0].clone();
                        (Target::new(Kind::Connection, w), form, text.into())
                    }
                    StaleWhy::PinMoved(cp) => match q.functions().get(cp.0).and_then(|f| f.device) {
                        Some(d) => (
                            Target::new(Kind::Device, d),
                            "pin",
                            ew_derive::cp_label(q, ew_derive::CpRef::new(cp.0, cp.1)).into(),
                        ),
                        None => continue,
                    },
                    StaleWhy::DuctOrDoor { duct, door } => {
                        let Some(name) = duct_name(q, duct) else {
                            continue;
                        };
                        let cause = Target::new(Kind::MountingSurface, door);
                        let f = Finding::new(
                            &STALE_WAY,
                            std::iter::once(cause).chain(wire_targets),
                            door.as_uuid().to_string(),
                            name.clone(),
                        )
                        .keyed_on(&[cause])
                        .arg("form", "door")
                        .arg("count", TextArg::Number(count))
                        .arg("at", name)
                        .arg("door", ew_derive::text::surface_words(q, door))
                        .with_fix(route_fix(space));
                        out.push(f);
                        continue;
                    }
                };
                let mut f = Finding::new(
                    &STALE_WAY,
                    std::iter::once(cause).chain(wire_targets),
                    cause.id.as_uuid().to_string(),
                    subject.clone(),
                )
                .keyed_on(&[cause])
                .arg("form", form)
                .arg("count", TextArg::Number(count))
                .arg("at", subject)
                .with_fix(route_fix(space));
                if let StaleWhy::EndChanged { from, to } = why {
                    let (_, from_s, to_s) = end_changed_form(q, from, to);
                    if !from_s.is_empty() {
                        f = f.arg("from", from_s);
                    }
                    if !to_s.is_empty() {
                        f = f.arg("to", to_s);
                    }
                }
                out.push(f);
            }
        }
        out
    }
}

// ---------------------------------------------------------------------------------------------------------
// EW-MFG-001

/// EW-MFG-001 "Wires without a length" (doc 15 §4.5.5): completeness, o r, info, project (FR-MFG-024).
pub const NO_LENGTH: RuleMeta = RuleMeta {
    id: "EW-MFG-001",
    message: key!("rule-ew-mfg-001"),
    code: "140001",
    kind: RuleKind::Completeness,
    modes: Modes::letters("or"),
    severity: Severity::Info,
    release_severity: None,
    scope: ScopeKind::Project,
    supersedes: &[],
    release: Release::V1_0,
};

/// EW-MFG-001: in a project with a panel layout, one finding per cabinet while wires Route lays (no core, no field wire)
/// have no length (doc 12 §9); none in a project without a layout. Its wires are its targets beside the layout space,
/// its fingerprint the space's; quick fix Route. A stale length is EW-LAY-011's.
#[derive(Clone, Copy, Debug)]
pub struct NoLength;

impl Rule for NoLength {
    fn meta(&self) -> &'static RuleMeta {
        &NO_LENGTH
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        if *scope != Scope::Project {
            return Vec::new();
        }
        let mut out = Vec::new();
        for (space, _) in q.table::<LayoutSpace>().iter() {
            let wires: Vec<Id<ew_schema::Connection>> = cabinet_wires(q, space)
                .into_iter()
                .filter(|(r, k)| *k == CabinetWire::Routed && r.length == ew_derive::WireLength::Missing)
                .map(|(r, _)| r.wire.id)
                .collect();
            if wires.is_empty() {
                continue;
            }
            let cabinet = cabinet_name(q, space);
            let cause = Target::new(Kind::LayoutSpace, space);
            let count = i64::try_from(wires.len()).unwrap_or(i64::MAX);
            let f = Finding::new(
                &NO_LENGTH,
                std::iter::once(cause).chain(wires.into_iter().map(|w| Target::new(Kind::Connection, w))),
                "length",
                cabinet.clone(),
            )
            .keyed_on(&[cause])
            .arg("count", TextArg::Number(count))
            .arg("cabinet", cabinet)
            .with_fix(route_fix(space));
            out.push(f);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn ew_lay_011_end_changed_avoids_double_space_when_from_is_missing_or_equal() {
        let uid = |n: u128| ew_ids::Uuid::from_u128(n).to_string();
        let id = |n: u128| Id::from_uuid(ew_ids::Uuid::from_u128(n));
        let f1: Id<ew_schema::Function> = id(0x501);
        let f_gone: Id<ew_schema::Function> = id(0x599);
        let fndef_doc: ew_schema::LibDocument = serde_json::from_value(json!({
            "$k": "fndef",
            "id": uid(0x50),
            "library_id": uid(0x2),
            "item_id": uid(0x1_0050),
            "version": "1.0.0",
            "sha256": format!("sha256:{}", "00".repeat(32)),
            "meta": {},
            "category": ["Protection", "Overcurrent", "CircuitBreaker"],
            "contact_kind": "pole",
            "cps": [{"idx": 0, "designation": "1"}, {"idx": 1, "designation": "2"}]
        }))
        .unwrap();
        let records = vec![
            json!({"$k": "structure_node", "id": uid(0x10), "aspect": "location", "code": "CAB"}),
            json!({"$k": "page", "id": uid(0x20), "kind": "multi_line", "folio": {"number": 101}, "grid": {"num": 5_000_000, "den": 1}}),
            json!({"$k": "layout_space", "id": uid(0x30), "location": uid(0x10)}),
            json!({"$k": "device", "id": uid(0x40), "tag": {"letter": "K", "counter": 1}}),
            json!({"$k": "function", "id": uid(0x501), "device": uid(0x40), "def": uid(0x50), "role": "main", "cps": [{"idx": 0}, {"idx": 1}]}),
        ];
        let project: ew_schema::Project = serde_json::from_value(json!({
            "id": uid(1),
            "master": {"project_ref": "P", "drawing_id": "D"},
            "settings": {},
            "derivation_profile": "2027.1"
        }))
        .unwrap();
        let recs: Vec<ew_schema::Record> = records
            .into_iter()
            .map(|v| serde_json::from_value(v).unwrap())
            .collect();
        let model = ew_model::Model::from_records(project, recs, vec![fndef_doc]).unwrap();
        let q = Q::new(&model);

        let build_finding = |why: StaleWhy| {
            let StaleWhy::EndChanged { from, to } = why else {
                unreachable!()
            };
            let (form, from_s, to_s) = end_changed_form(&q, from, to);
            let mut f = Finding::new(
                &STALE_WAY,
                [Target::new(Kind::Connection, id(0x90))],
                "end",
                "101.1",
            )
            .arg("form", form)
            .arg("count", TextArg::Number(1))
            .arg("at", "101.1");
            if !from_s.is_empty() {
                f = f.arg("from", from_s);
            }
            if !to_s.is_empty() {
                f = f.arg("to", to_s);
            }
            f
        };

        for why in [
            StaleWhy::EndChanged {
                from: (f_gone, 0),
                to: (f1, 1),
            },
            StaleWhy::EndChanged {
                from: (f1, 0),
                to: (f1, 0),
            },
            StaleWhy::EndChanged {
                from: (f1, 0),
                to: (f_gone, 1),
            },
            StaleWhy::EndChanged {
                from: (f_gone, 0),
                to: (f_gone, 1),
            },
        ] {
            let f = build_finding(why);
            for lang in ["en-GB", "nl-NL"] {
                let msg = crate::messages::render(&f, lang);
                assert!(!msg.contains("from  to"), "{lang}: {msg}");
                assert!(!msg.contains("  "), "{lang}: {msg}");
            }
        }
    }
}
