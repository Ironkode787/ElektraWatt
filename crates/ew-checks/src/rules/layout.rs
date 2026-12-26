// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The MVP rules of the EW-LAYOUT pack (doc 15 §4.5.4): EW-LAY-001, -003, -004, -006 (2D), -010
//! and -016. EW-LAY-002 is the structural invariant (a placement cannot outlive its device) and has no rule run.
//!
//! # Scope
//!
//! Doc 15 gives these rules the scopes `space`, `surface` and `carrier`, which the engine does not have. As built they
//! run at the **project** scope until space and surface scope kinds exist:
//! each `run` enumerates the layout spaces, surfaces, carriers and placements through the layout queries of
//! `ew_derive::layout` (none of them stores a value), and each finding names its own object as a target (the device,
//! placement, carrier, layout space or enclosure), shown on the panel-layout page whose surface view shows it.
//!
//! # Texts
//!
//! Devices print by their full designation; parts by their part number; a carrier by its kind and its path's first and
//! last points in millimetres with one decimal (`the rail at (40.0, 740.0)–(610.0, 740.0) mm`: carriers have no
//! designation member); a location by its `+` designation. IDs enter only targets and fingerprints.
//! EW-LAY-010's end-bracket cases name a rail by its derived label in a sentence ("rail 2")
//! and print a length in millimetres without a trailing ".0" ("by 10 mm").
//! Every finding carries its message arguments; the en-GB patterns of `texts/en-GB/rules.ftl` render the messages
//! byte for byte.
//!
//! # Geometry
//!
//! Every comparison is exact in integer nanometres (i128): carriers are axis-parallel and turns are quarter turns at
//! the MVP, so footprints and carrier outlines are axis-parallel rectangles. An overlap is a positive-area
//! intersection: rectangles that only touch do not overlap.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};

use ew_derive::Q;
use ew_derive::StructureOf;
use ew_derive::layout::{
    Bracket, BracketRole, CarrierGeometry, Fit, GroupAccessories, PlacementGeometry, PoseError, PoseOn,
    Profile, RailAxis, RailOccupancy, Unplaced, carrier_label, check_pose, fits_rail, fits_surface,
    member_order, primary_part, primary_use, surface_pages,
};
use ew_derive::part_confidence;
use ew_derive::part_fields::{Feature as PartFeature, PartLack};
use ew_ids::Id;
use ew_rds::Aspect;
use ew_schema::{
    Carrier, CarrierKind, CarrierParams, CarrierRef, Device, Enclosure, Kind, LayoutSpace, LibCopy,
    MountKind, MountingSurface, Part, PartRef, Placement, StructureNode, SurfaceKind,
};
use ew_units::{Pt2, Rect};

use crate::finding::{Finding, QuickFix, Severity, Target};
use crate::rule::{Modes, Need, Release, Rule, RuleKind, RuleMeta, Scope, ScopeKind};
use crate::rules::Named;
use crate::rules::term::{full_tag, location_text};
use ew_derive::text::mm_words;

// ---------------------------------------------------------------------------------------------------------
// Shared helpers

/// A point of the surface frame as printed: `(40.0, 740.0)`.
fn point(p: Pt2) -> String {
    format!(
        "({}, {})",
        ew_derive::mm_tenth(i128::from(p.x.0)),
        ew_derive::mm_tenth(i128::from(p.y.0))
    )
}

/// Where a carrier lies, as printed: its path's first and last points in millimetres (`(40.0, 740.0)–(610.0, 740.0)
/// mm`), one point for a one-point path, `()` for an empty one. Bounded: only two points print whatever the path's
/// length.
fn carrier_at(c: &Carrier) -> String {
    match (c.path.first(), c.path.last()) {
        (Some(a), Some(b)) if c.path.len() > 1 => format!("{}–{} mm", point(*a), point(*b)),
        (Some(a), _) => format!("{} mm", point(*a)),
        _ => "() mm".to_owned(),
    }
}

/// The selector word of a carrier's kind in the patterns: `rail`, `duct`, or `other` (a kind of a newer format).
fn carrier_word(kind: &CarrierKind) -> &'static str {
    match kind {
        CarrierKind::Rail => "rail",
        CarrierKind::Duct => "duct",
        CarrierKind::Unknown(_) => "other",
    }
}

/// A rail profile as printed (`TS 35×7.5`, `ew_derive::layout::mount_label`), a profile of a newer format in the
/// reader's words.
fn profile_text(kind: &MountKind) -> ew_l10n::TextArg {
    match Profile::of(kind) {
        Some(_) => ew_derive::text::mount_kind(kind).into(),
        None => text!("word-an-unknown-profile").into(),
    }
}

/// The device's own location node (its resolved `+` aspect); `None` without one or on a structure cycle.
fn location_of(q: &Q, device: Id<Device>) -> Option<Id<StructureNode>> {
    q.try_get::<StructureOf>(device).ok()?.node(Aspect::Location)
}

/// A device as printed: its full designation.
pub(super) fn device_name(q: &Q, device: Id<Device>) -> Named {
    full_tag(q, device, text!("word-a-device-without-designation"))
}

/// A part as printed: the part number its use prints (`ew_derive::printed_part`).
pub(super) fn part_name(q: &Q, part: &PartRef) -> Named {
    ew_derive::printed_part(q, part).map_or_else(
        || text!("word-a-missing-part").into(),
        |c| c.item.part_number.to_string().into(),
    )
}

/// A part use of `device` as a finding names it: [`ew_derive::layout::use_name`] (an added part of a copy the device
/// uses more than once with its number), "a missing part" without its copy.
pub(super) fn use_named(q: &Q, device: &Device, part: &PartRef, added: Option<u16>) -> Named {
    if q.table::<LibCopy<Part>>().get(part.copy).is_none() {
        return part_name(q, part);
    }
    ew_derive::layout::use_name(q, device, part, added).into()
}

/// A surface after its cabinet's tag ("-UC1 door"), as a finding names it; "a surface" without one.
pub(super) fn surface_words(q: &Q, surface: Option<Id<MountingSurface>>) -> ew_l10n::TextArg {
    let face = surface.and_then(|s| ew_derive::layout::face_of(q, s));
    let tag = surface
        .and_then(|s| q.table::<MountingSurface>().get(s))
        .and_then(|s| q.table::<Enclosure>().get(s.enclosure))
        .map(|e| device_name(q, e.device));
    match (face, tag) {
        (Some(f), Some(t)) => ew_derive::text::surface_of(t, &f.kind, f.door, f.doors).into(),
        _ => text!("word-a-surface").into(),
    }
}

/// The mounting surface a placement sits on: its carrier's surface, or the surface itself.
pub(super) fn placement_surface(q: &Q, pl: &Placement) -> Option<Id<MountingSurface>> {
    match &pl.carrier {
        CarrierRef::Carrier(c) => q.table::<Carrier>().get(*c).map(|c| c.surface),
        CarrierRef::Surface(s) => Some(*s),
        CarrierRef::Unknown(_) => None,
    }
}

/// The finding shown on the first panel-layout page whose surface view shows `surface`, when there is one.
pub(super) fn shown(f: Finding, q: &Q, surface: Option<Id<MountingSurface>>) -> Finding {
    match surface.and_then(|s| surface_pages(q, s).into_iter().next()) {
        Some(page) => f.on_page(page),
        None => f,
    }
}

/// The targets of a finding about a placement: its device (the subject) and the placement.
fn placement_targets(pl: &Placement) -> [Target; 2] {
    [
        Target::new(Kind::Device, pl.device),
        Target::new(Kind::Placement, pl.id),
    ]
}

/// The part a placement stands for (`ew_derive::layout::realisation`): the use it realises; `None` for a strip and the
/// device's own place without a part; the part it names where it realises nothing.
pub(super) fn realised_part(q: &Q, pl: &Placement) -> Option<PartRef> {
    let device = q.devices().get(pl.device)?;
    ew_derive::layout::realisation(q, device, pl).part
}

/// The mount kind of a part use (`None`: no copy, no `mech` or no mount kind), with the copy for its confidence.
pub(super) fn mount_of(
    q: &Q,
    part: Option<&PartRef>,
) -> (Option<MountKind>, Option<std::sync::Arc<LibCopy<Part>>>) {
    let Some(part) = part else {
        return (None, None);
    };
    let copy = q.table::<LibCopy<Part>>().get(part.copy).cloned();
    let mount = copy
        .as_ref()
        .and_then(|c| c.item.mech.as_ref())
        .and_then(|m| m.mount_kind.clone());
    (mount, copy)
}

/// Whether two closed rectangles intersect with a positive area: touching edges do not, nor does a rectangle without
/// area (a zero width or height) lying inside another.
fn overlaps(a: Rect, b: Rect) -> bool {
    a.min().x.max(b.min().x) < a.max().x.min(b.max().x) && a.min().y.max(b.min().y) < a.max().y.min(b.max().y)
}

/// `(u, v)` of a point as i128.
fn xy(p: Pt2) -> (i128, i128) {
    (i128::from(p.x.0), i128::from(p.y.0))
}

/// Whether the rectangle `r` lies inside the usable polygon `usable` (its boundary included): its four corners inside,
/// no vertex of the polygon strictly inside the rectangle, and no axis-parallel edge of the polygon through its open
/// interior. Exact for the orthogonal polygons of the MVP (the plate rectangle); a polygon with a diagonal edge is
/// judged by the corners and vertices only. `None` for a polygon of fewer than three points (an unknown usable area:
/// nothing to judge).
fn inside_usable(usable: &[Pt2], r: Rect) -> Option<bool> {
    if usable.len() < 3 {
        return None;
    }
    let (min, max) = (r.min(), r.max());
    let corners = [min, Pt2::new(max.x, min.y), max, Pt2::new(min.x, max.y)];
    if !corners.iter().all(|c| ew_derive::outline_contains(usable, *c)) {
        return Some(false);
    }
    let (lo, hi) = (xy(min), xy(max));
    let strictly_in = |p: (i128, i128)| p.0 > lo.0 && p.0 < hi.0 && p.1 > lo.1 && p.1 < hi.1;
    let n = usable.len();
    for i in 0..n {
        let (a, b) = (xy(usable[i]), xy(usable[(i + 1) % n]));
        if strictly_in(a) {
            return Some(false);
        }
        let through = if a.1 == b.1 {
            a.1 > lo.1 && a.1 < hi.1 && a.0.max(b.0) > lo.0 && a.0.min(b.0) < hi.0
        } else if a.0 == b.0 {
            a.0 > lo.0 && a.0 < hi.0 && a.1.max(b.1) > lo.1 && a.1.min(b.1) < hi.1
        } else {
            false
        };
        if through {
            return Some(false);
        }
    }
    Some(true)
}

// ---------------------------------------------------------------------------------------------------------
// EW-LAY-001

/// EW-LAY-001 "Unplaced device" (doc 15 §4.5.4): completeness, o r, warning/error, space (as built: project)
/// (FR-LAY-017, FR-CHK-039; EF-05).
pub const UNPLACED_DEVICE: RuleMeta = RuleMeta {
    id: "EW-LAY-001",
    message: key!("rule-ew-lay-001"),
    code: "130001",
    kind: RuleKind::Completeness,
    modes: Modes::letters("or"),
    severity: Severity::Warning,
    release_severity: Some(Severity::Error),
    scope: ScopeKind::Project,
    supersedes: &[],
    release: Release::Mvp,
};

/// EW-LAY-001: a mountable device of a location that has a layout space, without a place there, and a part use to place
/// that no placement realises (`unplaced(space)` of every layout space: the device that waits by its name, a part use
/// with its part). A device whose part names no mount kind, or that has none, may as well stand outside the cabinet: its
/// sentence says what to do then. Target the device, discriminator `unplaced` (a part use: with its copy and number), no page (the
/// device is drawn on no layout page).
///
/// "Counts at error only where a layout space exists" (doc 05 §14.1, LC-7) is a filter in this run, not a scheme
/// condition: `unplaced` lists only the devices of a location with a layout space, so a project without one reports
/// nothing and the release severity error applies to what is reported.
#[derive(Clone, Copy, Debug)]
pub struct UnplacedDevice;

impl Rule for UnplacedDevice {
    fn meta(&self) -> &'static RuleMeta {
        &UNPLACED_DEVICE
    }

    /// A device without a location belongs to no layout space, so it is never unplaced.
    fn needs(&self) -> &'static [Need] {
        &[Need::Location]
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        if *scope != Scope::Project {
            return Vec::new();
        }
        let mut out = Vec::new();
        for (space_id, space) in q.table::<LayoutSpace>().iter() {
            let location = location_text(q, space.location);
            for waiting in q.get::<Unplaced>(space_id).iter() {
                let device = &waiting.device;
                let name = device_name(q, *device);
                // A part use beside the device's place, or beside the device that waits as well (a door coupling handle,
                // an added block), is reported for itself; an added part by its copy and number, so that two identical
                // blocks are two findings.
                let dev = q.devices().get(*device);
                let second = waiting.part.as_ref().filter(|_| !waiting.device_waits);
                let (discriminator, form) = match second {
                    Some(u) => match u.added {
                        Some(n) => (format!("unplaced:{}:{n}", u.part.copy.as_uuid()), "part"),
                        None => (format!("unplaced:{}", u.part.copy.as_uuid()), "part"),
                    },
                    // Nothing says that it goes on a rail or a plate: no part, or one without a mount kind.
                    None => {
                        let mounts = match &waiting.part {
                            Some(u) => (q.parts().get(u.part.copy)).is_some_and(|c| {
                                c.item.mech.as_ref().is_some_and(|m| m.mount_kind.is_some())
                            }),
                            None => dev.is_some_and(|d| d.aspects.strip.is_some()),
                        };
                        ("unplaced".to_owned(), if mounts { "device" } else { "loose" })
                    }
                };
                let mut f = Finding::new(
                    &UNPLACED_DEVICE,
                    [Target::new(Kind::Device, *device)],
                    &discriminator,
                    name.clone(),
                )
                .arg("form", form)
                .arg("device", name)
                .arg("location", location.clone());
                // A further part is a warning in release too: a project made before a door could hold it (its
                // device placed once) releases as it did. A device with no placement keeps its release error.
                if let (Some(u), Some(d)) = (second, dev) {
                    f = f
                        .arg("part", use_named(q, d, &u.part, u.added))
                        .at_release(Severity::Warning);
                }
                out.push(f);
            }
        }
        out
    }
}

// ---------------------------------------------------------------------------------------------------------
// EW-LAY-003

/// EW-LAY-003 "Part use not on the device" (doc 15 §4.5.4): conflict, o r, error, space (as built: project)
/// (FR-LAY-017, FR-LAY-059).
pub const PART_NOT_ON_DEVICE: RuleMeta = RuleMeta {
    id: "EW-LAY-003",
    message: key!("rule-ew-lay-003"),
    code: "130003",
    kind: RuleKind::Conflict,
    modes: Modes::letters("or"),
    severity: Severity::Error,
    release_severity: None,
    scope: ScopeKind::Project,
    supersedes: &[],
    release: Release::Mvp,
};

/// EW-LAY-003: a placement left without a part use of its device (`ew_derive::layout::realises_nothing`: the one
/// assignment of the device's placements to its part uses, `Device::realised_uses`, gives it none): it names a use the
/// device does not have, or one another placement realises. The commands make a placement follow its part use and take
/// it along when the use leaves, so a file edited by hand or written before that shows it. It is named by the part it
/// stands for (`ew_derive::layout::realisation`: the one it names); one without a part, a second own place of its
/// device, says so (form `place`). Targets the device and the placement, discriminator `part`.
#[derive(Clone, Copy, Debug)]
pub struct PartNotOnDevice;

impl Rule for PartNotOnDevice {
    fn meta(&self) -> &'static RuleMeta {
        &PART_NOT_ON_DEVICE
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        if *scope != Scope::Project {
            return Vec::new();
        }
        let devices = q.devices();
        let mut out = Vec::new();
        for (_, pl) in q.table::<Placement>().iter() {
            let Some(device) = devices.get(pl.device) else {
                continue;
            };
            let stands = ew_derive::layout::realisation(q, device, pl);
            if stands.realised != ew_schema::Realised::Nothing {
                continue;
            }
            let name = device_name(q, pl.device);
            let f = Finding::new(&PART_NOT_ON_DEVICE, placement_targets(pl), "part", name.clone())
                .arg("device", name);
            let f = match &stands.part {
                Some(part) => f
                    .arg("form", "part")
                    .arg("part", use_named(q, device, part, stands.added)),
                None => f.arg("form", "place"),
            };
            // Realise the device's primary part use again (`layout.move {part, added}`) at the same pose, offered only
            // where the device waits ([`primary_unplaced`]).
            let f = match primary_unplaced(q, device) {
                Some(primary) => f.with_fix(QuickFix {
                    label: text!("fix-realise-primary-part"),
                    command: "layout.move".to_owned(),
                    params: match primary.added {
                        Some(n) => serde_json::json!({
                            "placement": pl.id.to_string(),
                            "pose": pl.pose,
                            "part": primary.part.copy.to_string(),
                            "added": n,
                        }),
                        None => serde_json::json!({
                            "placement": pl.id.to_string(),
                            "pose": pl.pose,
                            "part": primary.part.copy.to_string(),
                        }),
                    },
                }),
                None => f,
            };
            out.push(shown(f, q, placement_surface(q, pl)));
        }
        out
    }
}

/// The primary part use of `device` (`primary_use`) where the device waits: no placement of it is its place
/// (`ew_derive::layout::device_placement`), so no placement realises that use and `layout.move {part, added}` takes
/// exactly it (by its number, else as the first use of its copy without one). `None` otherwise, or for a device without a
/// primary part.
fn primary_unplaced(q: &Q, device: &Device) -> Option<ew_schema::PartUse> {
    ew_derive::layout::device_placement(q, device)
        .is_none()
        .then(|| primary_use(q, device))
        .flatten()
}

// ---------------------------------------------------------------------------------------------------------
// EW-LAY-004

/// EW-LAY-004 "Location mismatch" (doc 15 §4.5.4): conflict, o r, warning, space (as built: project) (FR-LAY-018).
pub const LOCATION_MISMATCH: RuleMeta = RuleMeta {
    id: "EW-LAY-004",
    message: key!("rule-ew-lay-004"),
    code: "130004",
    kind: RuleKind::Conflict,
    modes: Modes::letters("or"),
    severity: Severity::Warning,
    release_severity: None,
    scope: ScopeKind::Project,
    supersedes: &[],
    release: Release::Mvp,
};

/// EW-LAY-004: a placed device whose own location (its resolved `+` aspect) is not the location of the layout space
/// it is placed in (placement → carrier → surface → enclosure → space), a device without a location included. Targets
/// the device and the placement, discriminator `location`.
#[derive(Clone, Copy, Debug)]
pub struct LocationMismatch;

impl Rule for LocationMismatch {
    fn meta(&self) -> &'static RuleMeta {
        &LOCATION_MISMATCH
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        if *scope != Scope::Project {
            return Vec::new();
        }
        let (surfaces, enclosures, spaces) = (
            q.table::<MountingSurface>(),
            q.table::<Enclosure>(),
            q.table::<LayoutSpace>(),
        );
        let mut out = Vec::new();
        for (_, pl) in q.table::<Placement>().iter() {
            let surface = placement_surface(q, pl);
            let Some(space) = surface
                .and_then(|s| surfaces.get(s))
                .and_then(|s| enclosures.get(s.enclosure))
                .and_then(|e| spaces.get(e.space))
            else {
                continue;
            };
            let own = location_of(q, pl.device);
            if own.is_some_and(|own| !ew_derive::layout::apart(q, own, space.location)) {
                continue;
            }
            let name = device_name(q, pl.device);
            let space_text = location_text(q, space.location);
            let own_text = match own {
                Some(node) => location_text(q, node),
                None => Named::from("none"),
            };
            let f = Finding::new(
                &LOCATION_MISMATCH,
                placement_targets(pl),
                "location",
                name.clone(),
            )
            .arg("device", name)
            .arg("location", own_text)
            .arg("space", space_text);
            out.push(shown(f, q, surface));
        }
        out
    }
}

// ---------------------------------------------------------------------------------------------------------
// EW-LAY-006

/// EW-LAY-006 "Collision" (doc 15 §4.5.4): conflict, o r, error, surface (as built: project; the 2D half of the MVP,
/// so the catalogue's offline mode, the 3D half of 1.0, is not set) (FR-LAY-018).
pub const COLLISION: RuleMeta = RuleMeta {
    id: "EW-LAY-006",
    message: key!("rule-ew-lay-006"),
    code: "130006",
    kind: RuleKind::Conflict,
    modes: Modes::letters("or"),
    severity: Severity::Error,
    release_severity: None,
    scope: ScopeKind::Project,
    supersedes: &[],
    release: Release::Mvp,
};

/// One footprint of the overlap sweep.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Item {
    /// A placement's footprint.
    Placement(Id<Placement>),
    /// A segment rectangle of a rail's outline.
    Rail(Id<Carrier>),
    /// A segment rectangle of a duct's outline.
    Duct(Id<Carrier>),
}

/// Whether two items are a pair EW-LAY-006 judges: two placements, a placement and a duct, a rail and a duct;
/// never a placement and a rail (a placement sits on its own rail and may overhang another's outline), never two
/// rails, never two ducts (joints are by design).
fn judged(a: Item, b: Item) -> bool {
    match (a, b) {
        (Item::Placement(x), Item::Placement(y)) => x != y,
        (Item::Placement(_), Item::Duct(_))
        | (Item::Duct(_), Item::Placement(_))
        | (Item::Rail(_), Item::Duct(_))
        | (Item::Duct(_), Item::Rail(_)) => true,
        _ => false,
    }
}

/// The most overlap findings EW-LAY-006 lists per surface; past it one summary finding names the surface: at
/// most 64 overlap findings per surface; when a 65th pair is found, the rule stops collecting pairs for that
/// surface and adds one summary finding on the surface.
pub const OVERLAPS_PER_SURFACE: usize = 64;

/// The active set an item of the sweep joins.
#[derive(Clone, Copy)]
enum Class {
    Placement = 0,
    Rail = 1,
    Duct = 2,
}

impl Item {
    fn class(self) -> Class {
        match self {
            Item::Placement(_) => Class::Placement,
            Item::Rail(_) => Class::Rail,
            Item::Duct(_) => Class::Duct,
        }
    }
}

/// The classes an item of `class` is compared with: only judged pairs are visited (two placements, a placement and a
/// duct, a rail and a duct), so the sweep's work follows the judged overlaps it finds, not the rail under every
/// placement.
fn partners(class: Class) -> &'static [Class] {
    match class {
        Class::Placement => &[Class::Placement, Class::Duct],
        Class::Rail => &[Class::Duct],
        Class::Duct => &[Class::Placement, Class::Rail],
    }
}

/// The active rectangles of one class during the sweep, ordered by y so that a query visits only the rectangles whose
/// y interval really overlaps (the active set is kept ordered by y so only real
/// y-overlaps are visited, O(n log n + k)). An interval `[a0, a1)` overlaps `[b0, b1)` exactly when `a0`
/// lies in `[b0, b1)` (the range query on `by_min`) or `b0` lies in `(a0, a1)` (the stabbing query on
/// `tree`, a segment tree over the surface's y slots whose nodes hold the intervals they cover).
struct Active {
    /// `(min y, index)` of each active rectangle.
    by_min: BTreeSet<(i128, usize)>,
    /// The segment tree's nodes (root 1), each with the indices of the intervals it covers.
    tree: Vec<BTreeSet<usize>>,
}

impl Active {
    fn new(slots: usize) -> Active {
        Active {
            by_min: BTreeSet::new(),
            tree: vec![BTreeSet::new(); 4 * slots.max(1)],
        }
    }

    /// Adds (`add`) or removes `id` over the slots `lo..hi` in the subtree of `node`, which spans the slots `l..r`.
    fn cover(&mut self, node: usize, (l, r): (usize, usize), (lo, hi): (usize, usize), id: usize, add: bool) {
        if hi <= l || r <= lo {
            return;
        }
        if lo <= l && r <= hi {
            if add {
                self.tree[node].insert(id);
            } else {
                self.tree[node].remove(&id);
            }
            return;
        }
        let mid = l + (r - l) / 2;
        self.cover(2 * node, (l, mid), (lo, hi), id, add);
        self.cover(2 * node + 1, (mid, r), (lo, hi), id, add);
    }

    /// The intervals that cover `slot` (the nodes on the path from the root to its leaf; `n` slots in all).
    fn stab(&self, slot: usize, n: usize, out: &mut Vec<usize>) {
        let (mut node, mut l, mut r) = (1, 0, n);
        loop {
            out.extend(self.tree[node].iter().copied());
            if r - l <= 1 {
                return;
            }
            let mid = l + (r - l) / 2;
            if slot < mid {
                (node, r) = (2 * node, mid);
            } else {
                (node, l) = (2 * node + 1, mid);
            }
        }
    }
}

/// The overlapping judged pairs of one surface's rectangles, each once, in the order the sweep meets them, at most
/// [`OVERLAPS_PER_SURFACE`] of them; `true` when a further pair exists (the sweep stops at it). A sweep in x over the
/// rectangles sorted by their lower left corner: a rectangle leaves the active sets when the sweep reaches its right
/// edge (touching is not overlapping), and each new rectangle is compared only with the active rectangles of its
/// partner classes whose y interval overlaps its own, so the work is O(n log n) plus the overlaps visited.
fn surface_overlaps(items: Vec<(Rect, Item)>) -> (Vec<(Item, Item)>, bool) {
    let lo = |r: &Rect| xy(r.min());
    let hi = |r: &Rect| xy(r.max());
    // a rectangle without area overlaps nothing
    let mut items: Vec<(Rect, Item)> = items
        .into_iter()
        .filter(|(r, _)| lo(r).0 < hi(r).0 && lo(r).1 < hi(r).1)
        .collect();
    items.sort_by_key(|(r, item)| (lo(r).0, lo(r).1, hi(r).0, hi(r).1, *item));
    let mut ys: Vec<i128> = items.iter().flat_map(|(r, _)| [lo(r).1, hi(r).1]).collect();
    ys.sort_unstable();
    ys.dedup();
    // slot j is [ys[j], ys[j + 1])
    let slot = |y: i128| ys.partition_point(|v| *v < y);
    let n = ys.len().saturating_sub(1);
    let span = |r: &Rect| (slot(lo(r).1), slot(hi(r).1));
    let mut active = [Active::new(n), Active::new(n), Active::new(n)];
    let mut ends: BinaryHeap<Reverse<(i128, usize)>> = BinaryHeap::new();
    let mut found: Vec<(Item, Item)> = Vec::new();
    let mut seen: BTreeSet<(Item, Item)> = BTreeSet::new();
    let mut hits: Vec<usize> = Vec::new();
    for (b, (rb, ib)) in items.iter().enumerate() {
        let x = lo(rb).0;
        while let Some(&Reverse((end, a))) = ends.peek() {
            if end > x {
                break;
            }
            ends.pop();
            let (ra, ia) = &items[a];
            let set = &mut active[ia.class() as usize];
            set.by_min.remove(&(lo(ra).1, a));
            set.cover(1, (0, n), span(ra), a, false);
        }
        let (y0, y1) = (lo(rb).1, hi(rb).1);
        for class in partners(ib.class()) {
            let set = &active[*class as usize];
            hits.clear();
            hits.extend(set.by_min.range((y0, 0)..(y1, 0)).map(|(_, a)| *a));
            let from = hits.len();
            set.stab(slot(y0), n, &mut hits);
            // the intervals that start at y0 came from the range query
            let mut k = from;
            for i in from..hits.len() {
                if lo(&items[hits[i]].0).1 < y0 {
                    hits[k] = hits[i];
                    k += 1;
                }
            }
            hits.truncate(k);
            hits.sort_unstable();
            for a in &hits {
                let (ra, ia) = items[*a];
                debug_assert!(overlaps(ra, *rb), "the sweep visits real overlaps only");
                if !judged(ia, *ib) {
                    continue;
                }
                let key = if ia <= *ib { (ia, *ib) } else { (*ib, ia) };
                if seen.contains(&key) {
                    continue;
                }
                if found.len() == OVERLAPS_PER_SURFACE {
                    return (found, true);
                }
                seen.insert(key);
                found.push(key);
            }
        }
        let set = &mut active[ib.class() as usize];
        set.by_min.insert((y0, b));
        set.cover(1, (0, n), span(rb), b, true);
        ends.push(Reverse((hi(rb).0, b)));
    }
    (found, false)
}

/// The summary finding of a surface with more than [`OVERLAPS_PER_SURFACE`] overlaps: no count,
/// so the sweep stops at the first pair past the cap.
fn crowded_finding(q: &Q, surface: Id<MountingSurface>) -> Finding {
    let enclosure = q
        .table::<MountingSurface>()
        .get(surface)
        .and_then(|s| {
            q.table::<Enclosure>()
                .get(s.enclosure)
                .map(|e| device_name(q, e.device))
        })
        .unwrap_or_else(|| "a missing enclosure".into());
    let f = Finding::new(
        &COLLISION,
        [Target::new(Kind::MountingSurface, surface)],
        "overlap_limit",
        enclosure.clone(),
    )
    .arg("form", "limit")
    .arg("enclosure", enclosure)
    .arg("listed", OVERLAPS_PER_SURFACE.to_string());
    shown(f, q, Some(surface))
}

/// EW-LAY-006 (2D): a positive-area intersection, on one surface, of two placement footprints, of a footprint and a
/// duct's outline, or of a rail's outline and a duct's, a device that is not fitted left out: found by a sweep over each
/// surface's rectangles whose active sets are ordered by y (see `surface_overlaps`). One finding per pair, whatever the number of segment
/// rectangles that overlap; at most [`OVERLAPS_PER_SURFACE`] per surface, then one summary finding on the surface
/// (`limit`). Two placements of one device read as such (`same`), and a device whose size is not known names that
/// (`unknown_size`). Targets: the two placements' devices and
/// placements, or the placement's device and placement and the duct, or the two carriers, or the surface;
/// discriminator `overlap` (`overlap_limit` for the summary).
#[derive(Clone, Copy, Debug)]
pub struct Collision;

impl Rule for Collision {
    fn meta(&self) -> &'static RuleMeta {
        &COLLISION
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        if *scope != Scope::Project {
            return Vec::new();
        }
        let placements = q.table::<Placement>();
        let carriers = q.table::<Carrier>();
        let mut by_surface: BTreeMap<Id<MountingSurface>, Vec<(Rect, Item)>> = BTreeMap::new();
        for (id, _) in (placements.iter()).filter(|(_, p)| ew_derive::is_fitted(q, p.device)) {
            if let Some(g) = q.get::<PlacementGeometry>(id).as_ref() {
                by_surface
                    .entry(g.surface)
                    .or_default()
                    .push((g.footprint, Item::Placement(id)));
            }
        }
        for (id, c) in carriers.iter() {
            let item = match c.kind {
                CarrierKind::Rail => Item::Rail(id),
                CarrierKind::Duct => Item::Duct(id),
                CarrierKind::Unknown(_) => continue,
            };
            if let Some(g) = q.get::<CarrierGeometry>(id).as_ref() {
                for r in &g.outline {
                    by_surface.entry(g.surface).or_default().push((*r, item));
                }
            }
        }
        let mut pairs: BTreeSet<(Item, Item)> = BTreeSet::new();
        let mut surface_of: BTreeMap<(Item, Item), Id<MountingSurface>> = BTreeMap::new();
        let mut crowded: Vec<Id<MountingSurface>> = Vec::new();
        for (surface, items) in by_surface {
            let (found, more) = surface_overlaps(items);
            for key in found {
                pairs.insert(key);
                surface_of.insert(key, surface);
            }
            if more {
                crowded.push(surface);
            }
        }
        let mut out = Vec::new();
        for surface in crowded {
            out.push(crowded_finding(q, surface));
        }
        for pair in pairs {
            let surface = surface_of.get(&pair).copied();
            let f = match pair {
                (Item::Placement(x), Item::Placement(y)) => {
                    let (Some(px), Some(py)) = (placements.get(x), placements.get(y)) else {
                        continue;
                    };
                    if px.device == py.device {
                        // two placements of one device (one per part)
                        let name = device_name(q, px.device);
                        let f = Finding::new(
                            &COLLISION,
                            placement_targets(px)
                                .into_iter()
                                .chain([Target::new(Kind::Placement, py.id)]),
                            "overlap",
                            name.clone(),
                        )
                        .arg("form", "same")
                        .arg("device", name);
                        out.push(shown(f, q, surface));
                        continue;
                    }
                    let (mut nx, mut ny) = (device_name(q, px.device), device_name(q, py.device));
                    let (mut x, mut y) = (x, y);
                    if nx.order(&ny).is_gt() {
                        std::mem::swap(&mut nx, &mut ny);
                        std::mem::swap(&mut x, &mut y);
                    }
                    // A thing whose part has no size overlaps by its stand-in alone: its size is what to give, and
                    // no move of it helps between two neighbours that stand closer than the stand-in is wide.
                    let sizeless = |p| {
                        (q.get::<PlacementGeometry>(p).as_ref())
                            .as_ref()
                            .is_some_and(|g| g.unknown)
                    };
                    let form = if sizeless(x) || sizeless(y) {
                        if !sizeless(x) {
                            std::mem::swap(&mut nx, &mut ny);
                        }
                        "unknown_size"
                    } else {
                        "placements"
                    };
                    Finding::new(
                        &COLLISION,
                        placement_targets(px).into_iter().chain(placement_targets(py)),
                        "overlap",
                        nx.clone(),
                    )
                    .arg("form", form)
                    .arg("device", nx)
                    .arg("other", ny)
                }
                (Item::Placement(x), Item::Duct(d)) => {
                    let (Some(px), Some(cd)) = (placements.get(x), carriers.get(d)) else {
                        continue;
                    };
                    let name = device_name(q, px.device);
                    let at = carrier_at(cd);
                    Finding::new(
                        &COLLISION,
                        placement_targets(px)
                            .into_iter()
                            .chain([Target::new(Kind::Carrier, d)]),
                        "overlap",
                        name.clone(),
                    )
                    .arg("form", "duct")
                    .arg("device", name)
                    .arg("duct", at)
                }
                (Item::Rail(r), Item::Duct(d)) => {
                    let (Some(cr), Some(cd)) = (carriers.get(r), carriers.get(d)) else {
                        continue;
                    };
                    let (rail, duct) = (carrier_at(cr), carrier_at(cd));
                    let subject = text!("subject-rail-at", rail.clone());
                    Finding::new(
                        &COLLISION,
                        [Target::new(Kind::Carrier, r), Target::new(Kind::Carrier, d)],
                        "overlap",
                        subject,
                    )
                    .arg("form", "rail")
                    .arg("rail", rail)
                    .arg("duct", duct)
                }
                _ => continue,
            };
            out.push(shown(f, q, surface));
        }
        out.extend(closed_door(q).0);
        out
    }
}

/// A rectangle of `surface` in its enclosure's front view (`to_enclosure`); `None` for a face that is no plate or door.
fn in_front(q: &Q, surface: Id<MountingSurface>, r: Rect) -> Option<Rect> {
    let to = |p| ew_derive::layout::to_enclosure(q, surface, p);
    Some(Rect::from_points(to(r.min())?, to(r.max())?))
}

/// What stands on the plate and what it takes out of it: its targets, its name, its surface, its footprint, its take.
type OnPlate = (Vec<Target>, Named, Id<MountingSurface>, Rect, ew_units::Nm);

/// What the closed-door check judged of one cabinet with a door (doc 12 §7): whether its own section gives the room
/// between the plate and the closed door, the devices it could not judge for want of a depth (of the plate and of its
/// doors, in placement order), the part datum the first of what it could not judge lacks, and how many collisions it
/// found. The check's findings and the door's page read the one judgement ([`door_verdicts`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DoorVerdict {
    /// The cabinet's enclosure.
    pub enclosure: Id<Enclosure>,
    /// Its doors.
    pub doors: Vec<Id<MountingSurface>>,
    /// Whether its own section gives the room between the plate and the closed door: without it nothing is judged.
    pub room: bool,
    /// The devices not judged: they have no depth.
    pub unjudged: Vec<Id<Device>>,
    /// The datum the first of what is not judged lacks, where a part names it: without the room, the datum the
    /// cabinet's part lacks too (it then gives the cabinet none on Change its cabinet…; `None` where the part has it
    /// and only the cabinet's own section lacks it); else the first device's part.
    pub lack: Option<PartLack>,
    /// How many collisions with the closed door it found.
    pub hits: usize,
    /// The smallest room it found left between what stands behind the door and the closed door, over what it judged
    /// (a device or duct of the plate alone, and with a door's device in front of it); `None` where it judged nothing.
    pub least_room: Option<ew_units::Nm>,
}

impl DoorVerdict {
    /// Whether the door closes over what stands behind it: judged whole, and nothing is hit.
    pub fn closes(&self) -> bool {
        self.room && self.unjudged.is_empty() && self.hits == 0
    }
}

/// The closed-door check's judgement of every cabinet that has a door ([`DoorVerdict`]).
pub fn door_verdicts(q: &Q) -> Vec<DoorVerdict> {
    closed_door(q).1
}

/// The datum `part` lacks that the depth behind the door reads (`Feature::DoorReach`).
fn door_lack(q: &Q, part: Option<&PartRef>) -> Option<PartLack> {
    let part = part?;
    let copy = q.parts().get(part.copy)?;
    PartLack::of(part.copy, &copy.item, PartFeature::DoorReach)
}

/// EW-LAY-006, the closed door (doc 12 §7): per cabinet whose own section gives the room between the plate and the
/// closed door (`usable_depth`), a device or a duct of the plate that takes more than that room (`door_reach`: a
/// device its rail's height, its depth and its front clearance, `reach`; a duct its height), and a device or a duct of
/// the plate and a device of a door whose footprints overlap seen from the front and which together take more than
/// the room (`door_meet`; the door's device what it reaches behind the door, `behind_door`). A device without a depth
/// is not judged, and is counted in the cabinet's [`DoorVerdict`]. Targets: the device and its placement (or the
/// duct), and the door's device and placement; discriminators `door_reach` and `door_meet`.
fn closed_door(q: &Q) -> (Vec<Finding>, Vec<DoorVerdict>) {
    let placements = q.table::<Placement>();
    let carriers = q.table::<Carrier>();
    let surfaces = q.table::<MountingSurface>();
    let mut out = Vec::new();
    let mut verdicts = Vec::new();
    for (enclosure, e) in q.table::<Enclosure>().iter() {
        let of_kind = |kind: SurfaceKind| -> Vec<Id<MountingSurface>> {
            surfaces
                .iter()
                .filter(|(_, s)| s.enclosure == enclosure && s.kind == kind)
                .map(|(id, _)| id)
                .collect()
        };
        let doors = of_kind(SurfaceKind::Door);
        let Some(room) = ew_derive::layout::enclosure_section(q, enclosure).and_then(|s| s.usable_depth)
        else {
            if !doors.is_empty() {
                verdicts.push(DoorVerdict {
                    enclosure,
                    doors,
                    room: false,
                    unjudged: Vec::new(),
                    lack: door_lack(
                        q,
                        q.devices()
                            .get(e.device)
                            .and_then(|d| primary_part(q, d))
                            .as_ref(),
                    ),
                    hits: 0,
                    least_room: None,
                });
            }
            continue;
        };
        let mut unjudged: Vec<(Id<Device>, Option<PartLack>)> = Vec::new();
        let mut plate: Vec<OnPlate> = Vec::new();
        for s in of_kind(SurfaceKind::Plate) {
            for (id, pl) in placements
                .iter()
                .filter(|(_, p)| ew_derive::is_fitted(q, p.device))
            {
                let Some(g) = q.get::<PlacementGeometry>(id).as_ref().clone() else {
                    continue;
                };
                if g.surface != s {
                    continue;
                }
                match ew_derive::layout::reach(q, id) {
                    Some(take) => plate.push((
                        placement_targets(pl).to_vec(),
                        device_name(q, pl.device),
                        s,
                        g.footprint,
                        take,
                    )),
                    None => unjudged.push((pl.device, door_lack(q, g.part.as_ref()))),
                }
            }
            for (id, c) in carriers.iter() {
                let (CarrierKind::Duct, CarrierParams::Duct(d)) = (&c.kind, &c.params) else {
                    continue;
                };
                let (Some(g), Some(label)) = (
                    q.get::<CarrierGeometry>(id).as_ref().clone(),
                    carrier_label(q, id),
                ) else {
                    continue;
                };
                if g.surface != s {
                    continue;
                }
                let name: Named = ew_derive::text::carrier_label(label).into();
                for r in &g.outline {
                    plate.push((
                        vec![Target::new(Kind::Carrier, id)],
                        name.clone(),
                        s,
                        *r,
                        d.height,
                    ));
                }
            }
        }
        // The room left to the closed door, at its least: of what stands on the plate alone, and with a door's device.
        let mut least: Option<i64> = None;
        let mut left = |free: i64| least = Some(least.map_or(free, |l| l.min(free)));
        let mut reached: BTreeSet<Vec<Target>> = BTreeSet::new();
        for (targets, name, s, _, take) in &plate {
            left(room.0.saturating_sub(take.0));
            if take.0 > room.0 && reached.insert(targets.clone()) {
                let f = Finding::new(&COLLISION, targets.clone(), "door_reach", name.clone())
                    .arg("form", "door_reach")
                    .arg("device", name.clone())
                    // Written with a point; the message's DECIMAL gives them the project's mark.
                    .arg("take", mm_words(i128::from(take.0), false))
                    .arg("room", mm_words(i128::from(room.0), false));
                out.push(shown(f, q, Some(*s)));
            }
        }
        let mut met: BTreeSet<(Vec<Target>, Id<Placement>)> = BTreeSet::new();
        for door in doors.iter().copied() {
            for (id, pl) in placements
                .iter()
                .filter(|(_, p)| ew_derive::is_fitted(q, p.device))
            {
                let Some(g) = q.get::<PlacementGeometry>(id).as_ref().clone() else {
                    continue;
                };
                if g.surface != door {
                    continue;
                }
                let Some(behind) = ew_derive::layout::behind_door(q, id) else {
                    unjudged.push((pl.device, door_lack(q, g.part.as_ref())));
                    continue;
                };
                let Some(front) = in_front(q, door, g.footprint) else {
                    continue;
                };
                for (targets, name, s, r, take) in &plate {
                    let meets = in_front(q, *s, *r).is_some_and(|p| overlaps(p, front));
                    if meets {
                        left(room.0.saturating_sub(take.0.saturating_add(behind.0)));
                    }
                    if !meets
                        || take.0.saturating_add(behind.0) <= room.0
                        || !met.insert((targets.clone(), id))
                    {
                        continue;
                    }
                    let other = device_name(q, pl.device);
                    let f = Finding::new(
                        &COLLISION,
                        targets.iter().copied().chain(placement_targets(pl)),
                        "door_meet",
                        name.clone(),
                    )
                    .arg("form", "door_meet")
                    .arg("device", name.clone())
                    .arg("other", other)
                    .arg("a", mm_words(i128::from(take.0), false))
                    .arg("b", mm_words(i128::from(behind.0), false))
                    .arg("room", mm_words(i128::from(room.0), false));
                    out.push(shown(f, q, Some(*s)));
                }
            }
        }
        if !doors.is_empty() {
            let mut seen = BTreeSet::new();
            unjudged.retain(|(d, _)| seen.insert(*d));
            verdicts.push(DoorVerdict {
                enclosure,
                doors,
                room: true,
                lack: unjudged.first().and_then(|(_, lack)| *lack),
                unjudged: unjudged.into_iter().map(|(d, _)| d).collect(),
                hits: reached.len() + met.len(),
                least_room: least.map(ew_units::Nm),
            });
        }
    }
    (out, verdicts)
}

// ---------------------------------------------------------------------------------------------------------
// EW-LAY-010

/// EW-LAY-010 "Carrier incompatible" (doc 15 §4.5.4): conflict, o r, error, carrier (as built: project) (FR-LAY-014).
pub const CARRIER_INCOMPATIBLE: RuleMeta = RuleMeta {
    id: "EW-LAY-010",
    message: key!("rule-ew-lay-010"),
    code: "130010",
    kind: RuleKind::Conflict,
    modes: Modes::letters("or"),
    severity: Severity::Error,
    release_severity: None,
    scope: ScopeKind::Project,
    supersedes: &[],
    release: Release::Mvp,
};

/// EW-LAY-010, one finding per case, each with its discriminator (the `form` argument):
///
/// - per placement, the first of: on a duct (`on_duct`: a duct carries no placements); a rail pose beside the rail's
///   axis (`off_axis`), turned other than 0° or 180° (`rail_turn`), or with `s` outside `[0, L]` (`off_rail`); a
///   surface pose off the plate's plane (`off_surface`) or turned other than `k · 90°` (`surface_turn`); and when the
///   pose is valid, each of: a part whose mount kind does not fit the rail's profile (`profile`, doc 12 §3.3's table)
///   or does not mount on the surface itself (`surface`, a rail part on the plate); a footprint whose interval on its
///   rail leaves `[0, L]` (`overflow`: a strip grown by added terminals); a footprint outside the surface's usable
///   polygon (`outside`). A placement on a rail whose path is invalid is left to the rail's own finding;
/// - per carrier: an invalid path (`path`: a rail that is not two points on one horizontal or vertical line, a
///   duct that is not an orthogonal polyline; such a carrier has no length), or an outline outside the usable
///   polygon (`outside`);
/// - The MVP limits: a second layout space of one location (`spaces`), a second enclosure in one layout space
///   (`enclosures`), a second plate surface of one enclosure (`plates`); the record with the smallest ID is the one
///   the layout uses, every other is reported;
/// - per derived end bracket of a rail (`group_accessories`): one that overlaps
///   another placement's footprint or a later bracket (`bracket_overlap`, naming the first of them in rail order; a
///   touch is no overlap), and one that leaves `[0, L]` (`bracket_outside`, its start before 0 first). Each targets
///   the strip it is attributed to and the strip's placement, its subject the strip, its discriminator the form and
///   the bracket's start on the rail in nanometres (`bracket_overlap:58600000`), so that two brackets of one strip
///   stay apart.
///
/// Placement and bracket findings target the device and the placement; carrier findings the carrier; limit findings
/// the extra layout space, enclosure or surface. A device that is not fitted has none and is in no bracket's way.
#[derive(Clone, Copy, Debug)]
pub struct CarrierIncompatible;

impl Rule for CarrierIncompatible {
    fn meta(&self) -> &'static RuleMeta {
        &CARRIER_INCOMPATIBLE
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        if *scope != Scope::Project {
            return Vec::new();
        }
        let mut out = Vec::new();
        for (_, pl) in (q.table::<Placement>().iter()).filter(|(_, p)| ew_derive::is_fitted(q, p.device)) {
            placement_cases(q, pl, &mut out);
        }
        for (id, c) in q.table::<Carrier>().iter() {
            carrier_cases(q, id, c, &mut out);
            bracket_cases(q, id, c, &mut out);
        }
        limit_cases(q, &mut out);
        out
    }
}

/// A placement finding of EW-LAY-010 with its form and arguments.
fn lay010(q: &Q, pl: &Placement, form: &'static str) -> Finding {
    let name = device_name(q, pl.device);
    let f = Finding::new(&CARRIER_INCOMPATIBLE, placement_targets(pl), form, name.clone())
        .arg("form", form)
        .arg("device", name);
    shown(f, q, placement_surface(q, pl))
}

/// The placement cases of EW-LAY-010.
fn placement_cases(q: &Q, pl: &Placement, out: &mut Vec<Finding>) {
    let part = realised_part(q, pl);
    let (mount, copy) = mount_of(q, part.as_ref());
    let confidence = copy.as_ref().map(|c| part_confidence(c, "mech"));
    let part_text = part
        .as_ref()
        .map_or_else(|| text!("word-none").into(), |p| part_name(q, p));
    let mark = |f: Finding| match &confidence {
        Some(c) => f.reading(c),
        None => f,
    };
    let rail = match &pl.carrier {
        CarrierRef::Carrier(c) => {
            let Some(carrier) = q.table::<Carrier>().get(*c) else {
                return;
            };
            match carrier.kind {
                CarrierKind::Duct => {
                    let at = carrier_at(carrier);
                    out.push(lay010(q, pl, "on_duct").arg("duct", at));
                    return;
                }
                CarrierKind::Unknown(_) => return,
                CarrierKind::Rail => {}
            }
            // a rail whose path is invalid has no axis: its own `path` finding reports it
            let Some(axis) = RailAxis::of(&carrier.path) else {
                return;
            };
            let at = carrier_at(carrier);
            if let Err(e) = check_pose(PoseOn::Rail(axis), &pl.pose) {
                let f = match e {
                    PoseError::OffRail(s, l) => lay010(q, pl, "off_rail")
                        .arg("rail", at)
                        .arg("s", ew_derive::mm_tenth(s))
                        .arg("length", ew_derive::mm_tenth(l)),
                    PoseError::RailTurn => lay010(q, pl, "rail_turn").arg("rail", at),
                    _ => lay010(q, pl, "off_axis").arg("rail", at),
                };
                out.push(f);
                return;
            }
            let CarrierParams::Rail(params) = &carrier.params else {
                return;
            };
            if mount == Some(MountKind::DoorCutout) {
                out.push(mark(lay010(q, pl, "cutout").arg("part", part_text.clone())));
            } else if fits_rail(mount.as_ref(), &params.profile) == Fit::DoesNotFit {
                let profile = profile_text(&params.profile);
                out.push(mark(
                    lay010(q, pl, "profile")
                        .arg("part", part_text.clone())
                        .arg("rail", at.clone())
                        .arg("profile", profile),
                ));
            }
            Some((*c, axis, at))
        }
        CarrierRef::Surface(_) => {
            if let Err(e) = check_pose(PoseOn::Surface, &pl.pose) {
                let f = match e {
                    PoseError::SurfaceTurn => lay010(q, pl, "surface_turn"),
                    _ => lay010(q, pl, "off_surface"),
                };
                out.push(f);
                return;
            }
            let kind = placement_surface(q, pl)
                .and_then(|s| q.table::<MountingSurface>().get(s))
                .map(|s| s.kind.clone());
            if let Some(kind) = kind
                && fits_surface(mount.as_ref(), &kind) == Fit::DoesNotFit
            {
                let form = match (&mount, &kind) {
                    (Some(MountKind::DoorCutout), _) => "cutout",
                    (_, SurfaceKind::Plate) => "surface",
                    _ => "surface_face",
                };
                let mut f = lay010(q, pl, form).arg("part", part_text.clone());
                if form == "surface_face" {
                    f = f.arg("surface", surface_words(q, placement_surface(q, pl)));
                }
                out.push(mark(f));
            }
            None
        }
        CarrierRef::Unknown(_) => return,
    };
    let geometry = q.get::<PlacementGeometry>(pl.id);
    let Some(geom) = geometry.as_ref() else {
        return;
    };
    if let Some((carrier, axis, at)) = rail
        && let Some(o) = q
            .get::<RailOccupancy>(carrier)
            .iter()
            .find(|o| o.placement == pl.id)
        && (o.s0 < 0 || o.s1 > axis.length)
    {
        out.push(
            lay010(q, pl, "overflow")
                .arg("rail", at)
                .arg("from", ew_derive::mm_tenth(o.s0))
                .arg("to", ew_derive::mm_tenth(o.s1))
                .arg("length", ew_derive::mm_tenth(axis.length)),
        );
    }
    // borrowed, not cloned per placement
    let surface = q.table::<MountingSurface>().get(geom.surface);
    let usable: &[Pt2] = surface.map_or(&[], |s| s.usable.as_slice());
    // A door's or a wall's usable area is its sheet less its edge margin (doc 12 §2.8).
    let margin = surface
        .filter(|s| s.kind != SurfaceKind::Plate)
        .and_then(|s| s.edge_margin)
        .filter(|m| m.0 > 0);
    match margin {
        None if inside_usable(usable, geom.footprint) == Some(false) => {
            out.push(lay010(q, pl, "outside"));
        }
        Some(m) => {
            let inner = ew_derive::layout::sheet_size(surface.expect("a margin is a surface's"))
                .map(|(w, h)| Rect::from_points(Pt2::new(m, m), Pt2::new(w - m, h - m)));
            let fp = geom.footprint;
            if inner.is_some_and(|r| {
                fp.min().x < r.min().x
                    || fp.min().y < r.min().y
                    || fp.max().x > r.max().x
                    || fp.max().y > r.max().y
            }) {
                out.push(
                    lay010(q, pl, "outside_margin")
                        .arg("surface", surface_words(q, Some(geom.surface)))
                        .arg("margin", ew_derive::mm_tenth(i128::from(m.0))),
                );
            }
        }
        None => {}
    }
}

/// What a bracket overlaps first (EW-LAY-010's `bracket_overlap`).
enum Overlapped<'b> {
    /// Another placement's footprint.
    Placement(Id<Placement>),
    /// A later bracket, with its index in the rail's list.
    Bracket(usize, &'b Bracket),
}

/// The end-bracket cases of EW-LAY-010 on one rail: a bracket that overlaps another
/// placement's footprint or a later bracket, a bracket outside `[0, L]`. A rail without a valid axis has no brackets.
///
/// The work is O((P + B) log P) per rail, P placements and B brackets: both lists are in rail
/// order, so one sweep drops the placements that end at or before a bracket's start and a binary search bounds those
/// that start before its end; the later bracket it may overlap is the next one of non-zero length. A bracket of zero
/// length overlaps nothing and still counts in the overflow case. No cap: at most two findings per bracket.
fn bracket_cases(q: &Q, id: Id<Carrier>, c: &Carrier, out: &mut Vec<Finding>) {
    if c.kind != CarrierKind::Rail {
        return;
    }
    let Some(axis) = RailAxis::of(&c.path) else {
        return;
    };
    let brackets = q.get::<GroupAccessories>(id);
    if brackets.is_empty() {
        return;
    }
    let mut occupancy = q.get::<RailOccupancy>(id).as_ref().clone();
    occupancy.retain(|o| ew_derive::is_fitted(q, o.device));
    let placements = q.table::<Placement>();
    let rail: ew_l10n::TextArg = carrier_label(q, id).map_or_else(
        || text!("word-the-rail-at", carrier_at(c)).into(),
        |l| ew_derive::text::carrier_in_sentence(l).into(),
    );
    // A bracket is "before" its strip when it is that strip's start bracket, as `brackets` made it, zero-length ones
    // included: two zero-length brackets at one point read, and fingerprint, apart.
    let side = |i: usize| match brackets.get(i).map(|b| b.role) {
        Some(BracketRole::Before) => "before",
        _ => "after",
    };
    // The next bracket of non-zero length after each, from one pass from the end.
    let mut next_long: Vec<Option<usize>> = vec![None; brackets.len()];
    let mut seen = None;
    for (i, b) in brackets.iter().enumerate().rev() {
        next_long[i] = seen;
        if b.s1 > b.s0 {
            seen = Some(i);
        }
    }
    // The sweep over the occupancy: `alive` holds, in rail order, the placements that end after the current bracket's
    // start; they leave in the order of their ends as the brackets' starts (non-decreasing) pass them.
    let mut by_end: Vec<usize> = (0..occupancy.len()).collect();
    by_end.sort_by_key(|&k| occupancy[k].s1);
    let mut alive: BTreeSet<usize> = (0..occupancy.len()).collect();
    let mut ended = by_end.iter().peekable();
    for (i, b) in brackets.iter().enumerate() {
        while let Some(&&k) = ended.peek() {
            if occupancy[k].s1 > b.s0 {
                break;
            }
            alive.remove(&k);
            ended.next();
        }
        let Some(pl) = placements.get(b.placement) else {
            continue;
        };
        let name = device_name(q, b.strip);
        let finding = |form: &'static str| {
            let f = Finding::new(
                &CARRIER_INCOMPATIBLE,
                placement_targets(pl),
                format!("{form}:{}:{}", side(i), b.s0),
                name.clone(),
            )
            .arg("form", form)
            .arg("device", name.clone())
            .arg("side", side(i))
            .arg("rail", rail.clone());
            shown(f, q, Some(c.surface))
        };
        // The first placement or later bracket it overlaps, in rail order; a bracket of zero length overlaps nothing. Its
        // own strip only touches it, unless the strip stands too close to the one before it to hold its start bracket,
        // which stands where the strip before it ends.
        let first = if b.s1 > b.s0 {
            // A placement overlaps when it is alive (it ends after the bracket starts) and starts before it ends.
            let starting = occupancy.partition_point(|o| o.s0 < b.s1);
            let placement = alive
                .range(..starting)
                .map(|&k| &occupancy[k])
                .next()
                .map(|o| ((o.s0, o.s1), Overlapped::Placement(o.placement)));
            // A later bracket starts at or after this one's start: the next of non-zero length overlaps when it starts
            // before this one ends, and when it does not, none after it does.
            let bracket = next_long[i]
                .and_then(|j| Some((j, brackets.get(j)?)))
                .filter(|(_, x)| x.s0 < b.s1)
                .map(|(j, x)| ((x.s0, x.s1), Overlapped::Bracket(j, x)));
            match (placement, bracket) {
                (Some(p), Some(x)) => Some(if x.0 < p.0 { x.1 } else { p.1 }),
                (p, x) => p.or(x).map(|o| o.1),
            }
        } else {
            None
        };
        match first {
            Some(Overlapped::Bracket(j, x)) => {
                let other = device_name(q, x.strip);
                let other_side = side(j);
                out.push(
                    finding("bracket_overlap")
                        .arg("other_kind", "bracket")
                        .arg("other_side", other_side)
                        .arg("other", other),
                );
            }
            Some(Overlapped::Placement(p)) => {
                let other = placements.get(p).map_or_else(
                    || ew_derive::text::record(ew_schema::Kind::Placement).into(),
                    |o| device_name(q, o.device),
                );
                out.push(
                    finding("bracket_overlap")
                        .arg("other_kind", "placement")
                        .arg("other_side", "after")
                        .arg("other", other),
                );
            }
            None => {}
        }
        let outside = if b.s0 < 0 {
            Some(("start", 0i128.saturating_sub(b.s0)))
        } else if b.s1 > axis.length {
            Some(("end", b.s1.saturating_sub(axis.length)))
        } else {
            None
        };
        if let Some((edge, by)) = outside {
            let by = ew_derive::mm_tenth_short(by);
            out.push(finding("bracket_outside").arg("edge", edge).arg("by", by));
        }
    }
}

/// The carrier cases of EW-LAY-010: an invalid path, an outline outside the usable polygon.
fn carrier_cases(q: &Q, id: Id<Carrier>, c: &Carrier, out: &mut Vec<Finding>) {
    let geometry = q.get::<CarrierGeometry>(id);
    let Some(geom) = geometry.as_ref() else {
        return;
    };
    let word = carrier_word(&c.kind);
    let at = carrier_at(c);
    let subject = match c.kind {
        CarrierKind::Rail => text!("subject-rail-at", at.clone()),
        CarrierKind::Duct => text!("subject-duct-at", at.clone()),
        CarrierKind::Unknown(_) => text!("subject-carrier-at", at.clone()),
    };
    let target = [Target::new(Kind::Carrier, id)];
    if geom.path_error.is_some() {
        let f = Finding::new(&CARRIER_INCOMPATIBLE, target, "path", subject)
            .arg("form", "path")
            .arg("carrier", word)
            .arg("at", at);
        out.push(shown(f, q, Some(c.surface)));
        return;
    }
    // borrowed, not cloned per carrier
    let usable: &[Pt2] = q
        .table::<MountingSurface>()
        .get(c.surface)
        .map_or(&[], |s| s.usable.as_slice());
    if geom
        .outline
        .iter()
        .any(|r| inside_usable(usable, *r) == Some(false))
    {
        let f = Finding::new(&CARRIER_INCOMPATIBLE, target, "outside", subject)
            .arg("form", "carrier_outside")
            .arg("carrier", word)
            .arg("at", at);
        out.push(shown(f, q, Some(c.surface)));
    }
}

/// The MVP limits: one layout space per location, one enclosure per space, one plate surface per enclosure.
fn limit_cases(q: &Q, out: &mut Vec<Finding>) {
    let devices_tag = |d: Id<Device>| device_name(q, d);
    // `iter` is in ID order: the first record of each owner is the one the layout uses, every later one is extra
    let mut seen_location: BTreeSet<Id<StructureNode>> = BTreeSet::new();
    for (id, s) in q.table::<LayoutSpace>().iter() {
        if seen_location.insert(s.location) {
            continue;
        }
        let location = location_text(q, s.location);
        out.push(
            Finding::new(
                &CARRIER_INCOMPATIBLE,
                [Target::new(Kind::LayoutSpace, id)],
                "spaces",
                location.clone(),
            )
            .arg("form", "spaces")
            .arg("location", location),
        );
    }
    let spaces = q.table::<LayoutSpace>();
    let mut seen_space: BTreeSet<Id<LayoutSpace>> = BTreeSet::new();
    for (id, e) in q.table::<Enclosure>().iter() {
        if seen_space.insert(e.space) {
            continue;
        }
        let location = spaces.get(e.space).map_or_else(
            || text!("word-a-location").into(),
            |s| location_text(q, s.location),
        );
        let enclosure = devices_tag(e.device);
        out.push(
            Finding::new(
                &CARRIER_INCOMPATIBLE,
                [Target::new(Kind::Enclosure, id)],
                "enclosures",
                enclosure.clone(),
            )
            .arg("form", "enclosures")
            .arg("location", location)
            .arg("enclosure", enclosure),
        );
    }
    let enclosures = q.table::<Enclosure>();
    let mut seen_enclosure: BTreeSet<Id<Enclosure>> = BTreeSet::new();
    for (id, s) in q.table::<MountingSurface>().iter() {
        if s.kind != SurfaceKind::Plate || seen_enclosure.insert(s.enclosure) {
            continue;
        }
        let enclosure = enclosures
            .get(s.enclosure)
            .map_or_else(|| "a missing enclosure".into(), |e| devices_tag(e.device));
        let f = Finding::new(
            &CARRIER_INCOMPATIBLE,
            [Target::new(Kind::MountingSurface, id)],
            "plates",
            enclosure.clone(),
        )
        .arg("form", "plates")
        .arg("enclosure", enclosure);
        out.push(shown(f, q, Some(id)));
    }
}

// ---------------------------------------------------------------------------------------------------------
// EW-LAY-016

/// EW-LAY-016 "Assembly order" (doc 15 §4.5.4): hygiene, o r, warning, carrier (as built: project) (FR-LAY-061).
pub const ASSEMBLY_ORDER: RuleMeta = RuleMeta {
    id: "EW-LAY-016",
    message: key!("rule-ew-lay-016"),
    code: "130016",
    kind: RuleKind::Hygiene,
    modes: Modes::letters("or"),
    severity: Severity::Warning,
    release_severity: None,
    scope: ScopeKind::Project,
    supersedes: &[],
    release: Release::Mvp,
};

/// An assembly member placed on the rail: its full designation (for the texts) and its device. The wanted order is
/// `ew_derive::layout::member_order`: the parent first, then `Device.position` (a PLC module's slot under
/// its station is its position), then the full designation in natural order, then the ID.
type MemberKey = (Named, Id<Device>);

/// EW-LAY-016: on each rail, the placed members of one assembly or PLC station (the parent device and its children,
/// `Device.parent`; a station's modules are its children) out of their order along the rail (`order`: the parent
/// first, then by position), else with another device's placement between two members (`between`). Unplaced members
/// are skipped (-201U9 is EW-LAY-001's). One finding per group and rail, naming the first pair out of order or the
/// first device between members; targets the parent device and the rail.
#[derive(Clone, Copy, Debug)]
pub struct AssemblyOrder;

impl Rule for AssemblyOrder {
    fn meta(&self) -> &'static RuleMeta {
        &ASSEMBLY_ORDER
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        if *scope != Scope::Project {
            return Vec::new();
        }
        let devices = q.devices();
        let mut out = Vec::new();
        for (cid, c) in q.table::<Carrier>().iter() {
            if c.kind != CarrierKind::Rail {
                continue;
            }
            let mut occ = q.get::<RailOccupancy>(cid).as_ref().clone();
            occ.retain(|o| ew_derive::is_fitted(q, o.device));
            // group root → (member key, index along the rail)
            let mut groups: BTreeMap<Id<Device>, Vec<(MemberKey, usize)>> = BTreeMap::new();
            for (i, o) in occ.iter().enumerate() {
                let Some(d) = devices.get(o.device) else {
                    continue;
                };
                let key = || (device_name(q, d.id), d.id);
                if let Some(parent) = d.parent {
                    groups.entry(parent).or_default().push((key(), i));
                }
                if q.idx().device_children(d.id).next().is_some() {
                    groups.entry(d.id).or_default().push((key(), i));
                }
            }
            let at = carrier_at(c);
            for (root, mut members) in groups {
                if members.len() < 2 {
                    continue;
                }
                // The one member order of `ew_derive::layout`, which `layout.place_assembly` places by.
                let rank: BTreeMap<Id<Device>, usize> = member_order(q, root)
                    .into_iter()
                    .enumerate()
                    .map(|(n, d)| (d, n))
                    .collect();
                members.sort_by_key(|(k, _)| rank.get(&k.1).copied().unwrap_or(usize::MAX));
                let assembly = device_name(q, root);
                let targets = [Target::new(Kind::Device, root), Target::new(Kind::Carrier, cid)];
                // the first member (in the wanted order) placed after a later one along the rail
                let mut along: Vec<(usize, usize)> =
                    members.iter().enumerate().map(|(w, (_, i))| (*i, w)).collect();
                along.sort();
                let wrong = along.windows(2).find(|p| p[0].1 > p[1].1);
                let f = if let Some(p) = wrong {
                    let (late, early) = (&members[p[0].1].0, &members[p[1].1].0);
                    let (early, late) = (early.0.clone(), late.0.clone());
                    Finding::new(&ASSEMBLY_ORDER, targets, "order", assembly.clone())
                        .arg("form", "order")
                        .arg("assembly", assembly)
                        .arg("rail", at.clone())
                        .arg("early", early)
                        .arg("late", late)
                } else {
                    let (lo, hi) = (along[0].0, along[along.len() - 1].0);
                    let inside: BTreeSet<usize> = along.iter().map(|(i, _)| *i).collect();
                    let Some(intruder) = (lo..=hi).find(|i| !inside.contains(i)) else {
                        continue;
                    };
                    let other = device_name(q, occ[intruder].device);
                    Finding::new(&ASSEMBLY_ORDER, targets, "between", assembly.clone())
                        .arg("form", "between")
                        .arg("assembly", assembly)
                        .arg("rail", at.clone())
                        .arg("other", other)
                };
                out.push(shown(f, q, Some(c.surface)));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ew_units::Nm;

    fn p(u: i64, v: i64) -> Pt2 {
        Pt2::new(Nm(u), Nm(v))
    }

    fn r(a: (i64, i64), b: (i64, i64)) -> Rect {
        Rect::from_points(p(a.0, a.1), p(b.0, b.1))
    }

    /// The sweep against the brute-force oracle (every pair compared) on seeded random layouts on a coarse grid, so
    /// that shared and touching edges, nested rectangles and empty rectangles are common: the same set of pairs
    /// below the cap, and the cap reported exactly when the oracle has more pairs.
    #[test]
    fn the_sweep_finds_the_pairs_the_oracle_finds() {
        let id = |n: u128| Id::from_uuid(ew_ids::Uuid::from_u128(n));
        let mut seed: u64 = 0x2545_f491_4f6c_dd1d;
        let mut next = |m: u64| {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) % m
        };
        for round in 0..400 {
            let count = 1 + next(if round % 10 == 0 { 60 } else { 14 });
            let items: Vec<(Rect, Item)> = (0..count)
                .map(|i| {
                    let (u, v) = (next(12) as i64, next(12) as i64);
                    let (w, h) = (next(6) as i64, next(6) as i64);
                    // odd rounds repeat IDs: one carrier with several segment rectangles
                    let n = if round % 2 == 0 {
                        u128::from(i)
                    } else {
                        u128::from(next(8))
                    } + 1;
                    let item = match next(3) {
                        0 => Item::Placement(id(n)),
                        1 => Item::Rail(id(n).cast()),
                        _ => Item::Duct(id(n).cast()),
                    };
                    (r((u, v), (u + w, v + h)), item)
                })
                .collect();
            let mut oracle: BTreeSet<(Item, Item)> = BTreeSet::new();
            for (i, (a, ia)) in items.iter().enumerate() {
                for (b, ib) in &items[i + 1..] {
                    if judged(*ia, *ib) && overlaps(*a, *b) {
                        oracle.insert(if ia <= ib { (*ia, *ib) } else { (*ib, *ia) });
                    }
                }
            }
            let (found, more) = surface_overlaps(items.clone());
            let found_set: BTreeSet<(Item, Item)> = found.iter().copied().collect();
            assert_eq!(found_set.len(), found.len(), "round {round}: each pair once");
            assert_eq!(
                more,
                oracle.len() > OVERLAPS_PER_SURFACE,
                "round {round}: the cap"
            );
            if more {
                assert_eq!(found.len(), OVERLAPS_PER_SURFACE, "round {round}");
                assert!(found_set.is_subset(&oracle), "round {round}");
            } else {
                assert!(
                    found_set == oracle,
                    "round {round}: missed {:?}, extra {:?}",
                    oracle.difference(&found_set).collect::<Vec<_>>(),
                    found_set.difference(&oracle).collect::<Vec<_>>()
                );
            }
        }
    }

    #[test]
    fn millimetres_print_with_one_decimal_rounded_half_away_from_zero() {
        assert_eq!(ew_derive::mm_tenth(0), "0.0");
        assert_eq!(ew_derive::mm_tenth(40_000_000), "40.0");
        assert_eq!(ew_derive::mm_tenth(58_600_000), "58.6");
        assert_eq!(ew_derive::mm_tenth(149_950_000), "150.0");
        assert_eq!(ew_derive::mm_tenth(-500_000), "-0.5");
        assert_eq!(ew_derive::mm_tenth(-40_000), "0.0", "no negative zero");
    }

    #[test]
    fn rectangles_that_touch_do_not_overlap() {
        assert!(overlaps(r((0, 0), (10, 10)), r((5, 5), (15, 15))));
        assert!(!overlaps(r((0, 0), (10, 10)), r((10, 0), (20, 10))));
        assert!(!overlaps(r((0, 0), (10, 10)), r((0, 10), (10, 20))));
        assert!(
            !overlaps(r((0, 0), (10, 10)), r((5, 2), (5, 8))),
            "no area inside"
        );
        assert!(
            !overlaps(r((0, 0), (10, 10)), r((2, 5), (8, 5))),
            "no area inside"
        );
    }

    #[test]
    fn a_rectangle_inside_an_orthogonal_polygon_and_one_across_a_notch() {
        let plate = [p(0, 0), p(100, 0), p(100, 100), p(0, 100)];
        assert_eq!(
            inside_usable(&plate, r((0, 0), (100, 100))),
            Some(true),
            "the boundary counts"
        );
        assert_eq!(inside_usable(&plate, r((90, 10), (101, 20))), Some(false));
        // an L: the notch (50..100, 50..100) is outside
        let l = [p(0, 0), p(100, 0), p(100, 50), p(50, 50), p(50, 100), p(0, 100)];
        assert_eq!(inside_usable(&l, r((10, 10), (40, 90))), Some(true));
        assert_eq!(
            inside_usable(&l, r((40, 40), (60, 60))),
            Some(false),
            "a vertex inside"
        );
        assert_eq!(
            inside_usable(&l, r((60, 60), (90, 90))),
            Some(false),
            "in the notch"
        );
        assert_eq!(
            inside_usable(&[], r((0, 0), (1, 1))),
            None,
            "no usable area: nothing to judge"
        );
    }

    /// A rectangle whose four corners lie inside is still outside where an edge of the polygon runs through it (a slot
    /// from the top, a slot from the side) or a vertex lies inside it (the tip of a V-shaped notch, whose slanted edges
    /// run through no corner).
    #[test]
    fn a_rectangle_across_a_slot_or_round_a_notch_tip_is_outside() {
        let from_top = [
            p(0, 0),
            p(100, 0),
            p(100, 100),
            p(60, 100),
            p(60, 40),
            p(40, 40),
            p(40, 100),
            p(0, 100),
        ];
        assert_eq!(inside_usable(&from_top, r((10, 50), (90, 90))), Some(false));
        assert_eq!(inside_usable(&from_top, r((10, 10), (90, 30))), Some(true));
        let from_side = [
            p(0, 0),
            p(100, 0),
            p(100, 40),
            p(40, 40),
            p(40, 60),
            p(100, 60),
            p(100, 100),
            p(0, 100),
        ];
        assert_eq!(inside_usable(&from_side, r((50, 10), (90, 90))), Some(false));
        assert_eq!(inside_usable(&from_side, r((10, 10), (30, 90))), Some(true));
        let v = [
            p(0, 0),
            p(100, 0),
            p(100, 100),
            p(60, 100),
            p(50, 50),
            p(40, 100),
            p(0, 100),
        ];
        assert_eq!(inside_usable(&v, r((10, 20), (90, 90))), Some(false));
        assert_eq!(inside_usable(&v, r((10, 10), (90, 40))), Some(true));
    }

    /// A point on a slanted edge or at a vertex is inside; beside a slanted edge it is inside or outside by its side.
    #[test]
    fn a_point_on_or_beside_a_slanted_edge() {
        let v = [
            p(0, 0),
            p(100, 0),
            p(100, 100),
            p(60, 100),
            p(50, 50),
            p(40, 100),
            p(0, 100),
        ];
        let at = |x: i64, y: i64| ew_derive::outline_contains(&v, p(x, y));
        // On the edge from (40, 100) to (50, 50), at its tip, and at a corner of the plate.
        assert!(at(44, 80) && at(50, 50) && at(100, 100));
        // Inside the notch, and on either side of its left edge at y 80.
        assert!(!at(50, 80) && !at(45, 80) && at(43, 80));
        // And beside its right edge, which runs down the other way.
        assert!(!at(55, 80) && at(57, 80));
        // Outside the plate.
        assert!(!at(101, 50) && !at(50, -1));
    }
}
