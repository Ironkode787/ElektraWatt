// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where a device stands (doc 13 §6.1): per rail what stands on it in mounting order ([`rail_assembly`]), per duct
//! where it lies and how it stands ([`duct_assembly`]), a mounting plate in its enclosure ([`plate_in_enclosure`]), per
//! surface the devices placed on it without a rail with the holes they sit in ([`surface_items`]), the devices that
//! mount on another ([`on_what`], [`on_parents`]), and every place of one device ([`device_places`]), which the rework
//! list and the device labels name.
//!
//! Every position is the layout's own: a rail's items are `rail_occupancy`'s intervals with the end brackets the rail
//! gives a strip (`group_accessories`), a device on a surface its `placement_geometry` footprint, its holes
//! `surface_features`'. Each is measured as the hole table measures, from the surface's datum corner; a rail's
//! positions from its start, the end nearest that corner ([`RailStart`]).

use ew_ids::Id;
use ew_mltext::{NaturalKey, natural_key};
use ew_schema::{
    Carrier, CarrierKind, CarrierRef, Corner, Device, Enclosure, MountingSurface, PartRef, Placement,
    SurfaceFeature,
};

use super::accessories::GroupAccessories;
use super::carrier::RailAxis;
use super::glands::{CableGlands, gland_nut, gland_section, hole_nut};
use super::holes::{Owner, SurfaceFeatures};
use super::legend::{CarrierLabelKind, carrier_label, carrier_length};
use super::pose::Quarter;
use super::queries::{Occupied, PlacementGeometry, RailOccupancy};
use super::surfaces::{from_datum, surface_datum};
use crate::Q;
use crate::cut_list::cut_to;

/// The end of a rail its positions are measured from: the end nearest its surface's datum corner, as the surface's
/// page shows it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RailStart {
    /// The left end of a rail that runs across.
    Left,
    /// The right end of a rail that runs across.
    Right,
    /// The lower end of a rail that runs up.
    Bottom,
    /// The upper end of a rail that runs up.
    Top,
}

/// How a rail is measured: its axis, the end its positions start from, and whether that end is its path's last point.
struct Measure {
    axis: RailAxis,
    start: RailStart,
    flipped: bool,
}

impl Measure {
    /// The rail `rail` of the surface `s`; `None` for a rail without a straight axis.
    fn of(q: &Q, rail: &Carrier, s: &MountingSurface) -> Option<Measure> {
        let axis = RailAxis::of(&rail.path)?;
        let across = axis.dir.k() % 2 == 0;
        let (left, bottom) = match surface_datum(q, s) {
            Corner::BottomLeft | Corner::Unknown(_) => (true, true),
            Corner::BottomRight => (false, true),
            Corner::TopLeft => (true, false),
            Corner::TopRight => (false, false),
        };
        let start = match (across, left, bottom) {
            (true, true, _) => RailStart::Left,
            (true, false, _) => RailStart::Right,
            (false, _, true) => RailStart::Bottom,
            (false, _, false) => RailStart::Top,
        };
        // The end `path[0]` is, by the direction to `path[1]`.
        let first = match axis.dir.k() {
            0 => RailStart::Left,
            1 => RailStart::Bottom,
            2 => RailStart::Right,
            _ => RailStart::Top,
        };
        Some(Measure {
            axis,
            start,
            flipped: first != start,
        })
    }

    /// An interval `[s0, s1]` along the path from `path[0]` as from–to from the rail's start.
    fn span(&self, s0: i128, s1: i128) -> (i128, i128) {
        if self.flipped {
            (self.axis.length - s1, self.axis.length - s0)
        } else {
            (s0, s1)
        }
    }
}

/// One thing that stands on a rail ([`RailAssembly::items`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Mounted {
    /// The device: a strip stands as one item.
    pub device: Id<Device>,
    /// Its placement.
    pub placement: Id<Placement>,
    /// The part it realises; `None` for a strip and a device without parts.
    pub part: Option<PartRef>,
    /// Where it starts, in nanometres from the rail's start; a strip with its end brackets.
    pub from: i128,
    /// Where it ends.
    pub to: i128,
    /// Where it starts and ends without end brackets, in nanometres from the rail's start.
    pub(crate) bare: (i128, i128),
    /// Where its clip point (or a strip's stored start) stands, in nanometres from the rail's start.
    pub clip: i128,
    /// Whether the interval holds end brackets beside the terminals.
    pub brackets: bool,
    /// Its footprint is unknown (its part has no width): the interval is the placeholder's, not the device's.
    pub unknown: bool,
    /// Whether this item is a terminal strip's own placement (its stored point is its start, not its centre).
    pub strip: bool,
}

/// Space on a rail kept for a placement whose device is not fitted ([`RailAssembly::kept`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RailKept {
    /// The device that is not fitted.
    pub device: Id<Device>,
    /// Its placement.
    pub placement: Id<Placement>,
    /// Where it starts, in nanometres from the rail's start.
    pub from: i128,
    /// Where it ends.
    pub to: i128,
}

/// What the assembly list prints of one rail (doc 13 §6.1): where it lies on its surface and everything on it from its
/// start.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RailAssembly {
    /// The rail.
    pub rail: Id<Carrier>,
    /// Its surface.
    pub surface: Id<MountingSurface>,
    /// Its number among its surface's rails ("Rail 1").
    pub number: u32,
    /// Its part.
    pub part: Option<PartRef>,
    /// What its part brings with it per unit.
    pub with: Vec<crate::DerivedAccessory>,
    /// Its cut length, its path rounded up to the project's cut increment.
    pub cut: Option<i128>,
    /// Its length along its path, in nanometres.
    pub length: i128,
    /// The end its positions start from.
    pub start: RailStart,
    /// Its centre line from the datum corner's edge it runs along: `y` of a rail that runs across, `x` of one that
    /// runs up.
    pub across: i128,
    /// Its two ends from the datum corner along it, the smaller first.
    pub ends: (i128, i128),
    /// What stands on it, by where it starts, then its placement.
    pub items: Vec<Mounted>,
    /// Spaces on the rail kept for placements whose devices are not fitted, by where each starts, then its placement;
    /// none for a device without a width, whose square on the page is a placeholder.
    pub kept: Vec<RailKept>,
}

/// The interval `o` with the end brackets the rail gives its placement: what a strip takes on its rail.
fn with_brackets(q: &Q, rail: Id<Carrier>, o: &Occupied) -> (i128, i128) {
    let brackets = q.get::<GroupAccessories>(rail);
    brackets
        .iter()
        .filter(|b| b.placement == o.placement)
        .fold((o.s0, o.s1), |(a, b), x| (a.min(x.s0), b.max(x.s1)))
}

/// The interval `[s0, s1]` along `rail`'s path as from–to from its start ([`RailStart`]); unchanged for a rail without
/// a straight axis.
pub(crate) fn from_rail_start(q: &Q, rail: Id<Carrier>, (s0, s1): (i128, i128)) -> (i128, i128) {
    let carriers = q.table::<Carrier>();
    let surfaces = q.table::<MountingSurface>();
    carriers
        .get(rail)
        .and_then(|c| Measure::of(q, c, surfaces.get(c.surface)?))
        .map_or((s0, s1), |m| m.span(s0, s1))
}

/// Whether `rail` is measured from the far end of its path ([`from_rail_start`]): its start, the end nearest its
/// surface's datum corner, is its last point.
pub(crate) fn rail_measured_back(q: &Q, rail: Id<Carrier>) -> bool {
    let surfaces = q.table::<MountingSurface>();
    q.table::<Carrier>()
        .get(rail)
        .and_then(|c| Measure::of(q, c, surfaces.get(c.surface)?))
        .is_some_and(|m| m.flipped)
}

/// Where a straight carrier lies on its surface `s` measured by `m`: its centre line from the datum corner's edge it
/// runs along, and its two ends from the datum corner along it, the smaller first.
fn lies(q: &Q, carrier: &Carrier, s: &MountingSurface, m: &Measure) -> Option<(i128, (i128, i128))> {
    let ends = carrier
        .path
        .iter()
        .map(|p| from_datum(q, s, (i128::from(p.x.0), i128::from(p.y.0))))
        .collect::<Vec<_>>();
    let (along, across): (Vec<i128>, i128) = if m.axis.dir.k() % 2 == 0 {
        (ends.iter().map(|e| e.0).collect(), ends.first()?.1)
    } else {
        (ends.iter().map(|e| e.1).collect(), ends.first()?.0)
    };
    Some((across, (*along.iter().min()?, *along.iter().max()?)))
}

/// `rail_assembly(rail)`: where `rail` lies and what stands on it (see the module documentation); `None` for a missing
/// carrier, a duct and a rail without a straight axis.
pub fn rail_assembly(q: &Q, rail: Id<Carrier>) -> Option<RailAssembly> {
    let carrier = q.table::<Carrier>().get(rail).cloned()?;
    if carrier.kind != CarrierKind::Rail {
        return None;
    }
    let surface = q.table::<MountingSurface>().get(carrier.surface).cloned()?;
    let m = Measure::of(q, &carrier, &surface)?;
    let (across, (lo, hi)) = lies(q, &carrier, &surface, &m)?;
    let number = carrier_label(q, rail)
        .filter(|l| l.kind == CarrierLabelKind::Rail)
        .map_or(0, |l| l.n);
    Some(RailAssembly {
        rail,
        surface: surface.id,
        number,
        part: carrier.part.clone(),
        with: crate::cut_list::carrier_brings(q, &[rail]),
        cut: carrier_length(q, rail).map(|l| cut_to(q, l)),
        length: m.axis.length,
        start: m.start,
        across,
        ends: (lo, hi),
        items: mounted(q, rail, &m),
        kept: rail_kept(q, rail, &m),
    })
}

/// [`RailAssembly::kept`] of the rail `rail`, measured by `m`.
fn rail_kept(q: &Q, rail: Id<Carrier>, m: &Measure) -> Vec<RailKept> {
    let mut out: Vec<RailKept> = q
        .get::<RailOccupancy>(rail)
        .iter()
        .filter(|o| !o.unknown && !crate::is_fitted(q, o.device))
        .map(|o| {
            let (from, to) = m.span(o.s0, o.s1);
            RailKept {
                device: o.device,
                placement: o.placement,
                from,
                to,
            }
        })
        .collect();
    out.sort_by_key(|k| (k.from, k.to, k.placement));
    out
}

/// What stands on the rail `rail` measured from its end `start` ([`RailAssembly::items`]), whatever corner its surface is
/// measured from in `q`: how the rework list compares a rail of the release with the rail of now. A rail that runs the
/// other way has no such end and is measured from its own. Empty for a rail without a straight axis.
pub(crate) fn mounted_from(q: &Q, rail: Id<Carrier>, start: RailStart) -> Vec<Mounted> {
    let carriers = q.table::<Carrier>();
    let surfaces = q.table::<MountingSurface>();
    let Some(mut m) = (carriers.get(rail)).and_then(|c| Measure::of(q, c, surfaces.get(c.surface)?)) else {
        return Vec::new();
    };
    let across = |s: RailStart| matches!(s, RailStart::Left | RailStart::Right);
    if across(m.start) == across(start) && m.start != start {
        m.start = start;
        m.flipped = !m.flipped;
    }
    mounted(q, rail, &m)
}

/// What is mounted on the rail `rail` measured by `m`, by where it starts, then its placement.
fn mounted(q: &Q, rail: Id<Carrier>, m: &Measure) -> Vec<Mounted> {
    let geometry = |p: Id<Placement>| q.get::<PlacementGeometry>(p);
    let placements = q.table::<Placement>();
    let mut items: Vec<Mounted> = q
        .get::<RailOccupancy>(rail)
        .iter()
        .filter(|o| crate::is_fitted(q, o.device))
        .map(|o| {
            let (s0, s1) = with_brackets(q, rail, o);
            let (from, to) = m.span(s0, s1);
            let bare = m.span(o.s0, o.s1);
            let s_clip = placements
                .get(o.placement)
                .map_or(s0, |p| i128::from(p.pose.t[0].0));
            let clip = m.span(s_clip, s_clip).0;
            let strip = q.devices().get(o.device).is_some_and(|d| {
                d.aspects.strip.is_some() && placements.get(o.placement).is_none_or(|p| p.part.is_none())
            });
            Mounted {
                device: o.device,
                placement: o.placement,
                part: geometry(o.placement)
                    .as_ref()
                    .as_ref()
                    .and_then(|g| g.part.clone()),
                from,
                to,
                bare,
                clip,
                brackets: (s0, s1) != (o.s0, o.s1),
                unknown: o.unknown,
                strip,
            }
        })
        .collect();
    items.sort_by_key(|i| (i.from, i.to, i.placement));
    items
}

/// What the assembly list prints of one duct (doc 13 §6.1): where it lies, measured as a rail is, how it stands on the
/// plate, what comes with it and the holes it is fixed in.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DuctAssembly {
    /// The duct.
    pub duct: Id<Carrier>,
    /// Its surface.
    pub surface: Id<MountingSurface>,
    /// Its number among its surface's ducts ("Duct 1").
    pub number: u32,
    /// Its part.
    pub part: Option<PartRef>,
    /// What its part brings with it per unit (its cover).
    pub with: Vec<crate::DerivedAccessory>,
    /// What it is cut to ([`crate::carrier_cuts`]).
    pub cuts: Vec<(i128, u32)>,
    /// Its centre line from the datum corner's edge it runs along ([`RailAssembly::across`]).
    pub across: i128,
    /// Its two ends from the datum corner along it, the smaller first.
    pub ends: (i128, i128),
    /// Whether it runs across (else up).
    pub runs_across: bool,
    /// Its width on the plate and its height out of it, as drawn.
    pub size: (i128, i128),
    /// The numbers of the holes it is fixed in (H5 is 5), in the hole table's order.
    pub holes: Vec<u32>,
}

/// `duct_assembly(duct)`: where `duct` lies and how it stands (see [`DuctAssembly`]); `None` for a missing carrier, a
/// rail and a duct without a straight axis.
pub fn duct_assembly(q: &Q, duct: Id<Carrier>) -> Option<DuctAssembly> {
    let carrier = q.table::<Carrier>().get(duct).cloned()?;
    if carrier.kind != CarrierKind::Duct {
        return None;
    }
    let surface = q.table::<MountingSurface>().get(carrier.surface).cloned()?;
    let m = Measure::of(q, &carrier, &surface)?;
    let (across, ends) = lies(q, &carrier, &surface, &m)?;
    let size = match &carrier.params {
        ew_schema::CarrierParams::Duct(d) => (i128::from(d.width.0), i128::from(d.height.0)),
        _ => (0, 0),
    };
    let mut holes: Vec<u32> = q
        .get::<SurfaceFeatures>(surface.id)
        .iter()
        .filter(|f| {
            f.owners
                .iter()
                .any(|o| matches!(o, Owner::Carrier { c, .. } if *c == duct))
        })
        .map(|f| f.no)
        .collect();
    holes.sort_unstable();
    Some(DuctAssembly {
        duct,
        surface: surface.id,
        number: carrier_label(q, duct)
            .filter(|l| l.kind == CarrierLabelKind::Duct)
            .map_or(0, |l| l.n),
        part: carrier.part.clone(),
        with: crate::cut_list::carrier_brings(q, &[duct]),
        cuts: crate::carrier_cuts(q, duct),
        across,
        ends,
        runs_across: m.axis.dir.k() % 2 == 0,
        size,
        holes,
    })
}

/// A mounting plate in its enclosure (doc 13 §6.1): what the assembly list prints before the rails of a cabinet.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PlateInEnclosure {
    /// The enclosure's device (-UC1).
    pub enclosure: Id<Device>,
    /// The plate's surface.
    pub surface: Id<MountingSurface>,
    /// The plate's device (-UC1-U1), when it has one.
    pub plate: Option<Id<Device>>,
    /// The enclosure's width, as the cabinet was set with it ([`enclosure_section`](super::enclosure_section)).
    pub enclosure_width: Option<i128>,
    /// The plate's width.
    pub width: i128,
    /// Its sides from the enclosure's corner the plate's holes are measured from (seen from the front): from–to across,
    /// from–to up; `None` when the cabinet's own section gives no width or no height, as the plate's frame then stands
    /// at the enclosure's origin by default (`plate_frame`) and the corner on the far side is not known.
    pub span: Option<((i128, i128), (i128, i128))>,
}

/// `plate_in_enclosure(surface)`: where the mounting plate `surface` sits in its enclosure (see [`PlateInEnclosure`]),
/// from the plate's frame; `None` for a surface that is no plate or an enclosure without its device.
pub fn plate_in_enclosure(q: &Q, surface: Id<MountingSurface>) -> Option<PlateInEnclosure> {
    let s = q.table::<MountingSurface>().get(surface).cloned()?;
    if s.kind != ew_schema::SurfaceKind::Plate {
        return None;
    }
    let enclosure = q.table::<ew_schema::Enclosure>().get(s.enclosure)?.device;
    let section = super::surfaces::enclosure_section(q, s.enclosure).unwrap_or_default();
    let nm = |n: Option<ew_units::Nm>| n.map(|n| i128::from(n.0));
    let (w, h) = super::surfaces::sheet_size(&s).map_or((0, 0), |(w, h)| (i128::from(w.0), i128::from(h.0)));
    let (x, y) = (i128::from(s.frame.t[0].0), i128::from(s.frame.t[1].0));
    let (ew, eh) = (nm(section.width), nm(section.height));
    let (left, bottom) = match surface_datum(q, &s) {
        Corner::BottomLeft | Corner::Unknown(_) => (true, true),
        Corner::BottomRight => (false, true),
        Corner::TopLeft => (true, false),
        Corner::TopRight => (false, false),
    };
    let side = |from: i128, size: i128, outer: i128, near: bool| {
        if near {
            (from, from + size)
        } else {
            (outer - from - size, outer - from)
        }
    };
    Some(PlateInEnclosure {
        enclosure,
        surface,
        plate: s.device,
        enclosure_width: ew,
        width: w,
        span: ew
            .zip(eh)
            .map(|(ew, eh)| (side(x, w, ew, left), side(y, h, eh, bottom))),
    })
}

/// What a device that mounts on another stands on ([`DevicePlace::OnDevice`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum OnWhat {
    /// Its parent (a valve on its valve terminal) at its position there.
    Parent(Id<Device>, Option<u32>),
    /// The end of its tube: a silencer, a fitting on a tube from that end.
    Tube(crate::TubeEnd),
    /// The port it stands in (`port_mounted`): a silencer in a valve's exhaust, a flow control in a cylinder's port.
    Port(crate::TubeEnd),
    /// Nothing the project says.
    Unknown,
}

/// What a device that another one holds stands on (doc 13 §6.1). One whose every part mounts on its parent: its parent,
/// else the port it is screwed or pushed into, else the far end of its tube. Any other that stands in a port and has no
/// place of its own: that port, whatever tube its other port takes. `None` for a device that mounts in its own right or
/// is in no cabinet's layout.
pub fn on_what(q: &Q, device: Id<Device>) -> Option<OnWhat> {
    use super::queries::{Exempt, Mountability, Mountable};
    let with_parent = match *q.get::<Mountable>(device) {
        Mountability::Exempt(Exempt::WithParent) => true,
        Mountability::Exempt(Exempt::InPort) => false,
        _ => return None,
    };
    let d = q.devices().get(device)?.clone();
    if let Some(parent) = d.parent.filter(|_| with_parent) {
        return Some(OnWhat::Parent(parent, d.position));
    }
    if let Some(port) = crate::mounted_port(q, device) {
        return Some(OnWhat::Port(crate::fluid_rows::tube_end(q, port.key(), None)));
    }
    let tubes = q.get::<crate::TubeRows>(());
    let far = tubes.iter().find_map(|t| {
        if t.from.device == Some(device) {
            Some(t.to.clone())
        } else if t.to.device == Some(device) {
            Some(t.from.clone())
        } else {
            None
        }
    });
    Some(far.map_or(OnWhat::Unknown, OnWhat::Tube))
}

/// `on_parents(space)`: the devices of the cabinet `space` that another device holds ([`on_what`]), in
/// natural order of their tags.
pub fn on_parents(q: &Q, space: Id<ew_schema::LayoutSpace>) -> Vec<(Id<Device>, Option<PartRef>, OnWhat)> {
    let Some(location) = q.table::<ew_schema::LayoutSpace>().get(space).map(|s| s.location) else {
        return Vec::new();
    };
    let mut out: Vec<(NaturalKey, Id<Device>, Option<PartRef>, OnWhat)> = q
        .devices()
        .iter()
        .filter(|(id, _)| super::device_place(q, Some(*id), Some(location)) == super::EndPlace::Inside)
        .filter_map(|(id, d)| {
            let on = on_what(q, id)?;
            Some((
                natural_key(&crate::short_tag(q, id)),
                id,
                d.own_part().map(|u| u.part.clone()),
                on,
            ))
        })
        .collect();
    out.sort_by(|a, b| (&a.0, a.1).cmp(&(&b.0, b.1)));
    out.into_iter().map(|(_, id, part, on)| (id, part, on)).collect()
}

/// A device placed on a surface itself, without a rail ([`surface_items`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct OnSurface {
    /// The device.
    pub device: Id<Device>,
    /// Its placement.
    pub placement: Id<Placement>,
    /// The part it realises.
    pub part: Option<PartRef>,
    /// Its footprint's centre from the datum corner, `(x, y)` in nanometres.
    pub at: (i128, i128),
    /// Its footprint's width and height; `None` when it is unknown.
    pub size: Option<(i128, i128)>,
    /// The numbers of the holes it sits in (H5 is 5), in the hole table's order.
    pub holes: Vec<u32>,
}

/// The device placed by `p` on the surface `s` with the surface's holes `features`; `None` without geometry.
fn on_surface(
    q: &Q,
    s: &MountingSurface,
    p: Id<Placement>,
    features: &[super::holes::Feature],
) -> Option<OnSurface> {
    let placement = q.table::<Placement>().get(p).cloned()?;
    let geom = q.get::<PlacementGeometry>(p);
    let g = geom.as_ref().as_ref()?;
    let (min, max) = (g.footprint.min(), g.footprint.max());
    let mut holes: Vec<u32> = features
        .iter()
        .filter(|f| {
            f.owners
                .iter()
                .any(|o| matches!(o, Owner::Placement { p: x, .. } if *x == p))
        })
        .map(|f| f.no)
        .collect();
    holes.sort_unstable();
    Some(OnSurface {
        device: placement.device,
        placement: p,
        part: g.part.clone(),
        at: super::things::centre_from_datum(q, s, g.footprint),
        size: (!g.unknown).then(|| {
            (
                i128::from(max.x.0) - i128::from(min.x.0),
                i128::from(max.y.0) - i128::from(min.y.0),
            )
        }),
        holes,
    })
}

/// `surface_items(surface)`: the fitted devices placed on `surface` itself, without a rail, in natural order of their
/// tags, then by placement; empty for a missing surface.
pub fn surface_items(q: &Q, surface: Id<MountingSurface>) -> Vec<OnSurface> {
    let Some(s) = q.table::<MountingSurface>().get(surface).cloned() else {
        return Vec::new();
    };
    let features = q.get::<SurfaceFeatures>(surface);
    let mut out: Vec<(NaturalKey, OnSurface)> = q
        .idx()
        .placements_on_surface(surface)
        .filter_map(|p| on_surface(q, &s, p, &features))
        .filter(|i| crate::is_fitted(q, i.device))
        .map(|i| (natural_key(&crate::short_tag(q, i.device)), i))
        .collect();
    out.sort_by(|a, b| (&a.0, a.1.placement).cmp(&(&b.0, b.1.placement)));
    out.into_iter().map(|(_, i)| i).collect()
}

/// A cable gland placed on a surface itself ([`surface_glands`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct OnSurfaceGland {
    /// The cable the gland seals.
    pub cable: Id<Device>,
    /// The surface feature that holds the gland.
    pub feature: Id<SurfaceFeature>,
    /// The gland part it takes, if resolved.
    pub part: Option<PartRef>,
    /// Its hole's centre from the datum corner, `(x, y)` in nanometres.
    pub at: (i128, i128),
    /// Its width across flats (nut width, else part width, else `hole_nut`); `None` when unknown.
    pub width: Option<i128>,
    /// The numbers of the holes it sits in (H6 is 6), in the hole table's order.
    pub holes: Vec<u32>,
}

/// `surface_glands(surface)`: the placed cable glands of `surface`, in their cables' tag order; empty for a missing
/// surface or an enclosure without a space.
pub fn surface_glands(q: &Q, surface: Id<MountingSurface>) -> Vec<OnSurfaceGland> {
    let Some(s) = q.table::<MountingSurface>().get(surface).cloned() else {
        return Vec::new();
    };
    let Some(space) = q.table::<Enclosure>().get(s.enclosure).map(|e| e.space) else {
        return Vec::new();
    };
    let features = q.get::<SurfaceFeatures>(surface);
    let feature_table = q.table::<SurfaceFeature>();
    let mut out = Vec::new();
    for g in q.get::<CableGlands>(space).iter() {
        let Some(feature) = g
            .placed
            .filter(|f| q.idx().features_of_surface(surface).any(|x| x == *f))
        else {
            continue;
        };
        let Some(record) = feature_table.get(feature) else {
            continue;
        };
        let part = g.part.clone().ok();
        let width = part
            .as_ref()
            .and_then(|p| {
                gland_section(q, p)
                    .map(|sec| i128::from(gland_nut(&sec).0))
                    .or_else(|| {
                        crate::printed_part(q, p)
                            .and_then(|c| c.item.mech.as_ref()?.width)
                            .map(|w| i128::from(w.0))
                    })
            })
            .or_else(|| hole_nut(&record.hole, std::iter::empty()).map(|n| i128::from(n.0)));
        let mut holes: Vec<u32> = features
            .iter()
            .filter(|h| {
                h.owners
                    .iter()
                    .any(|o| matches!(o, Owner::ByHand { feature: x } if *x == feature))
            })
            .map(|h| h.no)
            .collect();
        holes.sort_unstable();
        out.push(OnSurfaceGland {
            cable: g.cable,
            feature,
            part,
            at: from_datum(q, &s, (i128::from(record.at.x.0), i128::from(record.at.y.0))),
            width,
            holes,
        });
    }
    out
}

/// The middle of a footprint rectangle in surface nanometres, exact to the nanometre (`div_euclid(2)`).
fn footprint_middle(r: ew_units::Rect) -> (i128, i128) {
    let (min, max) = (r.min(), r.max());
    (
        (i128::from(min.x.0) + i128::from(max.x.0)).div_euclid(2),
        (i128::from(min.y.0) + i128::from(max.y.0)).div_euclid(2),
    )
}

/// The start point of a strip placement in its surface's frame (mid-height of its start edge when sized, else its
/// stored point): identical whether the strip sits on a rail or was rehomed onto the surface.
fn strip_start(g: &super::queries::PlacementGeom) -> (i128, i128) {
    if g.unknown {
        return g.point;
    }
    let (min, max) = (g.footprint.min(), g.footprint.max());
    let (mid_x, mid_y) = footprint_middle(g.footprint);
    match g.turn.k() {
        0 => (i128::from(min.x.0), mid_y),
        1 => (mid_x, i128::from(min.y.0)),
        2 => (i128::from(max.x.0), mid_y),
        _ => (mid_x, i128::from(max.y.0)),
    }
}

/// Whether `pl` is a terminal strip's own placement.
fn is_strip_placement(q: &Q, pl: &Placement) -> bool {
    q.devices()
        .get(pl.device)
        .is_some_and(|d| d.aspects.strip.is_some() && pl.part.is_none())
}

/// The point of `placement` in its surface's frame that the layout keeps when its part changes (doc 12 §3.5):
///
/// - on a rail: the edge towards the rail path's start (`s0` on the rail axis); for a strip, for one turned 180° on
///   its rail, and where `sized` is false (a size unknown in either state, or turned between the two), the clip point;
/// - on a face (in a door too): the footprint's middle; of a strip its stored start.
///
/// The one answer shared by Replace part… and the rework list; `None` for a placement without geometry.
pub fn kept_point(q: &Q, placement: Id<Placement>, sized: bool) -> Option<(i128, i128)> {
    let pl = q.table::<Placement>().get(placement)?;
    let geom = q.get::<PlacementGeometry>(placement);
    let g = geom.as_ref().as_ref()?;
    let strip = is_strip_placement(q, pl);
    match pl.carrier {
        CarrierRef::Carrier(c) => {
            if !sized || g.unknown || strip || Quarter::of(pl.pose.q) != Some(Quarter::NONE) {
                return Some(g.point);
            }
            let carrier = q.table::<Carrier>().get(c)?;
            let axis = RailAxis::of(&carrier.path)?;
            let s0 = q
                .get::<RailOccupancy>(c)
                .iter()
                .find(|o| o.placement == placement)?
                .s0;
            Some(axis.point_at(s0))
        }
        CarrierRef::Surface(_) => {
            if strip {
                Some(g.point)
            } else {
                Some(footprint_middle(g.footprint))
            }
        }
        CarrierRef::Unknown(_) => None,
    }
}

/// The face-frame point of `placement` regardless of whether it stands on a rail or on a face: the footprint's middle
/// (of a strip, its start). Used by the rework list when one state sits on a rail and the other on a face so both
/// states are compared by the same point (doc 13-rework-cabinet rule 5).
pub(crate) fn kept_point_on_face(q: &Q, placement: Id<Placement>) -> Option<(i128, i128)> {
    let pl = q.table::<Placement>().get(placement)?;
    let geom = q.get::<PlacementGeometry>(placement);
    let g = geom.as_ref().as_ref()?;
    if is_strip_placement(q, pl) {
        Some(strip_start(g))
    } else {
        Some(footprint_middle(g.footprint))
    }
}

/// Distance of a surface point `point` along `rail` from its end `start`, in nanometres; `None` without a straight
/// rail axis.
pub(crate) fn along_from(q: &Q, rail: Id<Carrier>, start: RailStart, point: (i128, i128)) -> Option<i128> {
    let carrier = q.table::<Carrier>().get(rail)?;
    let surface = q.table::<MountingSurface>().get(carrier.surface)?;
    let mut m = Measure::of(q, carrier, surface)?;
    let across = |s: RailStart| matches!(s, RailStart::Left | RailStart::Right);
    if across(m.start) == across(start) && m.start != start {
        m.start = start;
        m.flipped = !m.flipped;
    }
    let (du, dv) = m.axis.dir.rotate((1, 0));
    let s = (point.0 - i128::from(m.axis.start.x.0)) * du + (point.1 - i128::from(m.axis.start.y.0)) * dv;
    Some(if m.flipped { m.axis.length - s } else { s })
}

/// One place of a device ([`device_places`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum DevicePlace {
    /// On a rail: the rail's surface and number, the end it is measured from, and from–to from it (or its centre
    /// when `unknown` is true).
    Rail {
        /// The rail's surface.
        surface: Id<MountingSurface>,
        /// The rail's number ("Rail 1").
        number: u32,
        /// The end the positions start from.
        start: RailStart,
        /// Where the device starts.
        from: i128,
        /// Where it ends.
        to: i128,
        /// Its footprint is unknown (its part has no width): `from..to` is the placeholder's, and its centre (or a
        /// strip's start) is where it stands.
        unknown: bool,
        /// Whether this placement is a terminal strip's own placement (its stored point is its start, not its centre).
        strip: bool,
    },
    /// On a surface itself: its centre from the datum corner and the holes it sits in.
    Surface {
        /// The surface.
        surface: Id<MountingSurface>,
        /// Its centre, `(x, y)`.
        at: (i128, i128),
        /// The numbers of its holes.
        holes: Vec<u32>,
    },
    /// On another device: a device whose every part mounts on its parent ([`on_what`]).
    OnDevice(OnWhat),
}

/// `device_places(device)`: every place of `device` in the layout, by placement; a device whose every part mounts on
/// its parent the device it stands on ([`on_what`]); empty for a device not placed. A placement on a duct or on a
/// carrier of a kind a newer format added is no place.
pub fn device_places(q: &Q, device: Id<Device>) -> Vec<DevicePlace> {
    let mut ids: Vec<Id<Placement>> = q.idx().placements_of_device(device).collect();
    ids.sort();
    if ids.is_empty() {
        return on_what(q, device)
            .map(DevicePlace::OnDevice)
            .into_iter()
            .collect();
    }
    ids.into_iter().filter_map(|p| place_of(q, p)).collect()
}

/// `label_place(device)`: where a device's label goes (doc 13 §5.3): the place of the device's place
/// ([`super::device_placement`]: the main switch, not its door handle, whose door cut-out carries the device's plate), else
/// its first place; `None` for a device without a place.
pub fn label_place(q: &Q, device: Id<Device>) -> Option<DevicePlace> {
    (q.devices().get(device))
        .and_then(|d| super::device_placement(q, d))
        .and_then(|p| place_of(q, p))
        .or_else(|| device_places(q, device).into_iter().next())
}

/// Where a device stands that no cabinet of the layout holds ([`fitted_elsewhere`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Elsewhere {
    /// In a location no cabinet holds ([`super::cabinet_of`]): a field device of +FLD.
    In(Id<ew_schema::StructureNode>),
    /// On the machine, under a cabinet's own location or under none: its location does not say where it stands.
    OnMachine,
}

/// `fitted_elsewhere(device)`: where a device stands that no cabinet of the project's layout holds
/// ([`super::device_place`]), which the cabinet's fitter does not fit; `None` for a device of a cabinet, one without a
/// location that does not stand on the machine and every device of a project without a layout.
pub fn fitted_elsewhere(q: &Q, device: Id<Device>) -> Option<Elsewhere> {
    let laid = super::laid_locations(q);
    match super::device_place(q, Some(device), Some(*laid.first()?)) {
        super::EndPlace::Outside(Some(node)) | super::EndPlace::OnMachine(Some(node))
            if super::cabinet_of(q, node).is_none() =>
        {
            Some(Elsewhere::In(node))
        }
        super::EndPlace::OnMachine(_) => Some(Elsewhere::OnMachine),
        super::EndPlace::Outside(_) | super::EndPlace::Inside | super::EndPlace::Unknown => None,
    }
}

/// The place of the placement `p`; `None` for a placement on a duct, on a carrier of a newer kind or without geometry.
pub(crate) fn place_of(q: &Q, p: Id<Placement>) -> Option<DevicePlace> {
    match q.table::<Placement>().get(p)?.carrier {
        CarrierRef::Carrier(c) => {
            let rail = rail_assembly(q, c)?;
            let item = rail.items.iter().find(|i| i.placement == p)?;
            let (from, to) = if item.unknown {
                item.bare
            } else {
                (item.from, item.to)
            };
            Some(DevicePlace::Rail {
                surface: rail.surface,
                number: rail.number,
                start: rail.start,
                from,
                to,
                unknown: item.unknown,
                strip: item.strip,
            })
        }
        CarrierRef::Surface(s) => {
            let surface = q.table::<MountingSurface>().get(s).cloned()?;
            let features = q.get::<SurfaceFeatures>(s);
            let item = on_surface(q, &surface, p, &features)?;
            Some(DevicePlace::Surface {
                surface: s,
                at: item.at,
                holes: item.holes,
            })
        }
        CarrierRef::Unknown(_) => None,
    }
}
