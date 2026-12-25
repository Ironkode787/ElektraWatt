// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Structure: node paths and the resolved structure of pages and devices (doc 03 §5, §8.1–§8.2 step 5,
//! FR-PRJ-019, FR-NUM-002).

use std::collections::BTreeMap;
use std::sync::Arc;

use ew_ids::Id;
use ew_rds::{Aspect, Designation, RdsSyntax};
use ew_schema::{Device, Open, Page, Slot, StructureAssignment, StructureNode, TagScheme};

use crate::Q;
use crate::query::{Policy, Query};
use crate::tag::MainRep;

/// The aspects a device can be assigned to: every aspect except the product (the device tree itself) and
/// the document kind (pages only, excluded from device numbering; doc 03 §5).
pub const DEVICE_ASPECTS: [Aspect; 6] = [
    Aspect::FunctionalAssignment,
    Aspect::Function,
    Aspect::InstallationSite,
    Aspect::Location,
    Aspect::UserDefined,
    Aspect::Type,
];

/// The aspects a page can be assigned to: every aspect except the product.
pub const PAGE_ASPECTS: [Aspect; 7] = [
    Aspect::FunctionalAssignment,
    Aspect::Function,
    Aspect::InstallationSite,
    Aspect::Location,
    Aspect::DocumentKind,
    Aspect::UserDefined,
    Aspect::Type,
];

/// The slot of `aspect` in an assignment; `None` means inherit (absent).
pub fn slot(assign: &StructureAssignment, aspect: Aspect) -> Option<&Slot> {
    assign.slot(aspect)
}

/// The path of a structure node from its tree's root.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct NodePath {
    /// The aspect of the tree; `None` for a node of an aspect this reader does not know.
    pub aspect: Option<Aspect>,
    /// The nodes, root first, ending with the node itself; empty for a missing node.
    pub nodes: Vec<Id<StructureNode>>,
    /// Their codes, root first: one designation level each.
    pub codes: Vec<String>,
}

impl NodePath {
    /// The node's full designation with its aspect's sign (`=PLANT.P01`, `+J-E-2416`); the codes joined by `/` for a
    /// node of an aspect this reader does not know. Every list that names a node prints this.
    pub fn designation(&self) -> String {
        let Some(aspect) = self.aspect else {
            return self.codes.join("/");
        };
        let mut d = Designation::new();
        for code in &self.codes {
            // A stored code is a non-empty `Ident`, so `push` cannot fail.
            let _ = d.push(aspect, code);
        }
        d.format(&RdsSyntax::default())
    }
}

/// `structure_path(node)`: the node's path from the root of its tree.
///
/// The path is the parent's path plus the node, so a chain of `n` nodes costs `n` evaluations whichever
/// node is asked first. A parent cycle cannot exist (EW-INV-008); on a corrupt snapshot with one, the node
/// whose parent is still being evaluated is taken as a root and the paths stay finite.
#[derive(Debug)]
pub struct StructurePath;

impl Query for StructurePath {
    type Key = Id<StructureNode>;
    type Value = NodePath;
    const FAMILY: &'static str = "structure_path";
    const POLICY: Policy = Policy::Cold;

    fn run(q: &Q, key: &Self::Key) -> Arc<NodePath> {
        let Some(node) = q.structure_nodes().get(*key) else {
            return Arc::new(NodePath {
                aspect: None,
                nodes: Vec::new(),
                codes: Vec::new(),
            });
        };
        let mut path = NodePath {
            aspect: match &node.aspect {
                Open::Known(a) => Some(*a),
                Open::Unknown(_) => None,
            },
            nodes: Vec::new(),
            codes: Vec::new(),
        };
        if let Some(parent) = node.parent {
            if let Ok(above) = q.try_get::<StructurePath>(parent) {
                path.nodes.clone_from(&above.nodes);
                path.codes.clone_from(&above.codes);
            }
        }
        path.nodes.push(*key);
        path.codes.push(node.code.as_str().to_owned());
        Arc::new(path)
    }
}

/// Where a resolved slot came from (doc 03 §5 "Device resolution", FR-PRJ-019).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum SlotSource {
    /// The record's own slot.
    Explicit,
    /// Inherited from the page's section.
    Section,
    /// The parent device (child tags) or the strip (terminals).
    Parent,
    /// The page of the device's main representation.
    MainRepPage,
    /// The structure box around the device's main representation (FR-PRJ-020), or around an
    /// interruption point's representation (`ip_structure`).
    StructureBox,
}

/// One resolved aspect.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ResolvedSlot {
    /// The node.
    pub node: Id<StructureNode>,
    /// The node's path codes, root first.
    pub codes: Vec<String>,
    /// Where it came from.
    pub source: SlotSource,
}

/// The resolved structure of a page or device: one node per assigned aspect, in canonical aspect order.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct ResolvedStructure {
    /// The aspects with a node.
    pub slots: BTreeMap<Aspect, ResolvedSlot>,
}

impl ResolvedStructure {
    /// The node of an aspect.
    pub fn node(&self, aspect: Aspect) -> Option<Id<StructureNode>> {
        self.slots.get(&aspect).map(|s| s.node)
    }

    /// The slot of an aspect as a device takes it from this one, its [`structure_parent`].
    fn inherited(&self, aspect: Aspect) -> Option<ResolvedSlot> {
        self.slots.get(&aspect).map(|s| ResolvedSlot {
            source: SlotSource::Parent,
            ..s.clone()
        })
    }

    /// The designation of the aspects for which `keep` holds.
    pub fn designation(&self, mut keep: impl FnMut(Aspect) -> bool) -> Designation {
        let mut d = Designation::new();
        for (aspect, slot) in &self.slots {
            if !keep(*aspect) {
                continue;
            }
            for code in &slot.codes {
                // A stored code is a non-empty `Ident`, so `push` cannot fail.
                let _ = d.push(*aspect, code);
            }
        }
        d
    }

    /// The rendered structure (`=P01+J-E-2416`), every aspect.
    pub fn render(&self, syntax: &RdsSyntax) -> String {
        self.designation(|_| true).format(syntax)
    }

    /// One aspect rendered (`+J-E-2416`); empty when the aspect has no node.
    pub fn render_aspect(&self, aspect: Aspect, syntax: &RdsSyntax) -> String {
        self.designation(|a| a == aspect).format(syntax)
    }
}

pub(crate) fn resolved_slot(q: &Q, node: Id<StructureNode>, source: SlotSource) -> Option<ResolvedSlot> {
    // A slot naming a missing node, or a node of another aspect's tree, resolves to nothing (the
    // structural invariants rule both out in a valid snapshot).
    q.structure_nodes().get(node)?;
    let path = q.get::<StructurePath>(node);
    Some(ResolvedSlot {
        node,
        codes: path.codes.clone(),
        source,
    })
}

/// `page_structure(page)`: the page's resolved structure. Each slot takes the page's own node when set,
/// blocks inheritance on `none`, and otherwise inherits from its section's `structure`.
#[derive(Debug)]
pub struct PageStructure;

impl Query for PageStructure {
    type Key = Id<Page>;
    type Value = ResolvedStructure;
    const FAMILY: &'static str = "page_structure";
    const POLICY: Policy = Policy::Cold;

    fn run(q: &Q, key: &Self::Key) -> Arc<ResolvedStructure> {
        let mut out = ResolvedStructure::default();
        let Some(page) = q.pages().get(*key) else {
            return Arc::new(out);
        };
        let section = page.folio.section.and_then(|sid| q.sections().get(sid));
        for aspect in PAGE_ASPECTS {
            let resolved =
                match slot(&page.structure, aspect) {
                    Some(Slot::Node(n)) => resolved_slot(q, *n, SlotSource::Explicit),
                    Some(Slot::None) => None,
                    None | Some(Slot::Unknown(_)) => section
                        .and_then(|s| slot(&s.structure, aspect))
                        .and_then(|s| match s {
                            Slot::Node(n) => resolved_slot(q, *n, SlotSource::Section),
                            Slot::None | Slot::Unknown(_) => None,
                        }),
                };
            if let Some(s) = resolved {
                out.slots.insert(aspect, s);
            }
        }
        Arc::new(out)
    }
}

/// `page_assignment(page)`: the structure a page carries when it leaves its section (a copy of pages, a page macro):
/// its own slots as stored, and for each slot it leaves absent, the node its section gives. Read through
/// [`PageStructure`] it gives the same nodes outside the section as the page has inside it. The default for a missing
/// page.
pub fn page_assignment(q: &Q, page: Id<Page>) -> StructureAssignment {
    let Some(p) = q.pages().get(page) else {
        return StructureAssignment::default();
    };
    let mut out = p.structure.clone();
    let Some(section) = p.folio.section.and_then(|s| q.sections().get(s)) else {
        return out;
    };
    for aspect in PAGE_ASPECTS {
        if let (Some(own), Some(Slot::Node(n))) = (out.slot_mut(aspect), section.structure.slot(aspect))
            && own.is_none()
        {
            *own = Some(Slot::Node(*n));
        }
    }
    out
}

/// `structure_order()`: every structure node of the project in the one order every list of nodes shows (the Project
/// structure panel, the structure overview, the pickers of the window), each with its depth (0 for a root). The trees
/// in [`PAGE_ASPECTS`] order (`==`, `=`, `++`, `+`, `&`, `#`, `%`), a node of an aspect this reader does not know last;
/// each tree depth first, siblings by their `order`, then their code in natural order, then their ID. A node whose
/// parent is missing or of another aspect is a root. The nodes of a parent cycle (a corrupt snapshot, EW-INV-008) come
/// after the trees: the first of them in the sibling order as a root, the others under it as its descendants.
pub fn structure_order(q: &Q) -> Vec<(Id<StructureNode>, usize)> {
    let nodes = q.structure_nodes();
    let rank = |aspect: &Open<Aspect>| match aspect {
        Open::Known(a) => PAGE_ASPECTS
            .iter()
            .position(|p| p == a)
            .unwrap_or(PAGE_ASPECTS.len()),
        Open::Unknown(_) => PAGE_ASPECTS.len(),
    };
    let key = |id: Id<StructureNode>| {
        let n = nodes.get(id);
        (
            n.map_or(PAGE_ASPECTS.len(), |n| rank(&n.aspect)),
            n.map_or(0, |n| n.order),
            ew_mltext::natural_key(n.map_or("", |n| n.code.as_str())),
            id,
        )
    };
    let mut children: BTreeMap<Option<Id<StructureNode>>, Vec<Id<StructureNode>>> = BTreeMap::new();
    for (id, node) in nodes.iter() {
        let parent = node
            .parent
            .filter(|p| nodes.get(*p).is_some_and(|pn| pn.aspect == node.aspect));
        children.entry(parent).or_default().push(id);
    }
    for list in children.values_mut() {
        list.sort_by_cached_key(|id| key(*id));
    }
    let mut out = Vec::with_capacity(nodes.len());
    let mut seen = std::collections::BTreeSet::new();
    let mut walk = |root: Id<StructureNode>, out: &mut Vec<(Id<StructureNode>, usize)>| {
        let mut stack = vec![(root, 0)];
        while let Some((id, depth)) = stack.pop() {
            if !seen.insert(id) {
                continue;
            }
            out.push((id, depth));
            if let Some(kids) = children.get(&Some(id)) {
                stack.extend(kids.iter().rev().map(|k| (*k, depth + 1)));
            }
        }
    };
    for root in children.get(&None).cloned().unwrap_or_default() {
        walk(root, &mut out);
    }
    if out.len() < nodes.len() {
        let mut rest: Vec<Id<StructureNode>> = nodes.ids().collect();
        rest.sort_by_cached_key(|id| key(*id));
        for root in rest {
            walk(root, &mut out);
        }
    }
    out
}

/// `page_display_structure(page)`: the structure a page's tags and its title block show against (FR-NUM-002): the
/// page's own slots ([`PageStructure`]), and on a page without a location of its own the location it draws: the
/// cabinet its surface view shows (a panel layout), else the one location the devices drawn on the page have (a
/// card's tag "+CAB1-102A1-A1" ran into the next one). A device without a location does not count (once Give
/// location gave the cabinet's devices theirs, the field devices beside them made every tag of the page print
/// "+Supply-" in front); a page whose devices have no location, or two, takes none. The devices still take their
/// structure from [`PageStructure`] (step 3 of [`StructureOf`]): this is display only.
#[derive(Debug)]
pub struct PageDisplayStructure;

impl Query for PageDisplayStructure {
    type Key = Id<Page>;
    type Value = ResolvedStructure;
    const FAMILY: &'static str = "page_display_structure";
    const POLICY: Policy = Policy::Cold;

    fn run(q: &Q, key: &Self::Key) -> Arc<ResolvedStructure> {
        let own = q.get::<PageStructure>(*key);
        if own.node(Aspect::Location).is_some() {
            return own;
        }
        let shown = crate::layout::shown_location(q, *key).or_else(|| {
            let (reps, functions) = (q.reps(), q.functions());
            let mut common: Option<Id<StructureNode>> = None;
            for r in q.idx().reps_by_page(*key) {
                let Some(rep) = reps.get(r) else { continue };
                for device in rep.functions.iter().filter_map(|f| functions.get(*f)?.device) {
                    let Some(location) = q.get::<StructureOf>(device).node(Aspect::Location) else {
                        continue;
                    };
                    if common.is_some_and(|c| c != location) {
                        return None;
                    }
                    common = Some(location);
                }
            }
            common
        });
        match shown.and_then(|n| resolved_slot(q, n, SlotSource::Explicit)) {
            Some(slot) => {
                let mut out = own.as_ref().clone();
                out.slots.insert(Aspect::Location, slot);
                Arc::new(out)
            }
            None => own,
        }
    }
}

/// The structure a list's page prints its tags against: its own ([`crate::PageRefStructure`], its section's), and where
/// that names no location, the location of the project's one cabinet (its one layout space), as a drawn page takes the
/// location it draws ([`PageDisplayStructure`]): a parts list of a project that lays out +CAB prints +CAB's devices
/// without it and the others with their location ("+FLD-102H1"). A project of no cabinet or of two takes none.
pub fn list_display_structure(q: &Q, page: crate::PageRef) -> ResolvedStructure {
    let own = q.get::<crate::PageRefStructure>(page);
    if own.node(Aspect::Location).is_some() {
        return own.as_ref().clone();
    }
    let cabinets = crate::layout::laid_locations(q);
    let mut out = own.as_ref().clone();
    if let [cabinet] = cabinets.into_iter().collect::<Vec<_>>()[..]
        && let Some(slot) = resolved_slot(q, cabinet, SlotSource::Explicit)
    {
        out.slots.insert(Aspect::Location, slot);
    }
    out
}

/// Whether giving `device` (a strip with its terminals) the location `location` makes its tags print that location on
/// a page that draws them ([`PageDisplayStructure`]): a page whose own or shown location is another, or one that draws
/// a device of another location; a page of `taking` prints against the location it takes ([`pages_to_locate`]). What
/// Give location's preview says before Apply.
pub fn would_print_location(
    q: &Q,
    device: Id<Device>,
    location: Id<StructureNode>,
    taking: &BTreeMap<Id<Page>, Id<StructureNode>>,
) -> bool {
    pages_drawing(q, device).into_iter().any(|page| {
        match taking.get(&page).copied().or_else(|| own_location(q, page)) {
            Some(own) => own != location,
            None => devices_on(q, page)
                .into_iter()
                .filter_map(|d| q.get::<StructureOf>(d).node(Aspect::Location))
                .any(|l| l != location),
        }
    })
}

/// The pages that take a location of their own once `devices` stand at `location`, each with it, so that the tags of
/// the cabinet's devices stay short there whatever else the page draws: a page that draws one of `devices`, has no
/// location, and draws devices of one location in a cabinet; those of the field beside them print theirs. Not a page
/// with a device that has no location then (a cable aside): it would take the page's, and stand in the cabinet.
pub fn pages_to_locate(
    q: &Q,
    devices: &[Id<Device>],
    location: Id<StructureNode>,
) -> BTreeMap<Id<Page>, Id<StructureNode>> {
    // Where a device stands after the step: a terminal with its strip, a child with its parent.
    let after = |d: Id<Device>| {
        let mut at = Some(d);
        for _ in 0..8 {
            let d = at?;
            if devices.contains(&d) {
                return Some(location);
            }
            at = structure_parent(q, d);
        }
        None
    };
    let pages: std::collections::BTreeSet<_> =
        devices.iter().flat_map(|d| pages_drawing(q, *d)).collect();
    let takes = |page: Id<Page>| {
        if own_location(q, page).is_some() {
            return None;
        }
        let mut cabinet = None;
        for d in devices_on(q, page) {
            let stands = after(d).or_else(|| q.get::<StructureOf>(d).node(Aspect::Location));
            let Some(l) = stands else {
                if q.devices().get(d).is_some_and(|d| d.aspects.cable.is_some()) {
                    continue;
                }
                return None;
            };
            if crate::layout::cabinet_of(q, l).is_some() && cabinet.replace(l).is_some_and(|c| c != l) {
                return None;
            }
        }
        cabinet
    };
    pages.into_iter().filter_map(|p| Some((p, takes(p)?))).collect()
}

/// The pages that draw `device`, a strip through its terminals.
fn pages_drawing(q: &Q, device: Id<Device>) -> std::collections::BTreeSet<Id<Page>> {
    let (reps, idx) = (q.reps(), q.idx());
    std::iter::once(device)
        .chain(idx.terminals_of_strip(device))
        .flat_map(|d| idx.functions_of_device(d))
        .flat_map(|f| idx.reps_of_function(f))
        .filter_map(|r| reps.get(r).map(|r| r.page))
        .collect()
}

/// The location of `page` itself or its section, else the one it shows (a layout page's cabinet).
fn own_location(q: &Q, page: Id<Page>) -> Option<Id<StructureNode>> {
    q.get::<PageStructure>(page)
        .node(Aspect::Location)
        .or_else(|| crate::layout::shown_location(q, page))
}

/// The devices `page` draws.
fn devices_on(q: &Q, page: Id<Page>) -> std::collections::BTreeSet<Id<Device>> {
    let (reps, functions) = (q.reps(), q.functions());
    q.idx()
        .reps_by_page(page)
        .filter_map(|r| reps.get(r))
        .flat_map(|r| r.functions.iter().filter_map(|f| functions.get(*f)?.device))
        .collect()
}

/// The device a device inherits its structure from, the one a slot of source [`SlotSource::Parent`] comes from: the
/// actuator of a mounted sensor ([`crate::mount_of`]), whose structure is the sensor's whatever the sensor stores; else,
/// for an aspect without a slot of its own, the strip of a terminal, the parent of a child-tag device or of a device
/// drawn on no page.
pub fn structure_parent(q: &Q, device: Id<Device>) -> Option<Id<Device>> {
    crate::mount_of(q, device)
        .map(|m| m.actuator)
        .or_else(|| unmounted_parent(q, device))
}

/// [`structure_parent`] without a mount.
fn unmounted_parent(q: &Q, device: Id<Device>) -> Option<Id<Device>> {
    let dev = q.devices().get(device)?;
    if let Some(t) = &dev.aspects.terminal {
        return Some(t.strip);
    }
    if dev.tag.scheme == TagScheme::Child {
        return dev.parent;
    }
    let drawn = (*q.get::<MainRep>(device)).is_some_and(|r| q.reps().get(r).is_some());
    if drawn { None } else { dev.parent }
}

/// The slots a sensor stores to stand without its mount where it stood on its actuator, `stood` (doc 11 §3.4 rule 14):
/// one per aspect in which the sensor would stand elsewhere by its page (its strip, its parent), none for the others.
/// What a sensor that loses its mount and stays, or is copied without its actuator, takes along.
pub fn structure_without_mount(q: &Q, sensor: Id<Device>, stood: &ResolvedStructure) -> StructureAssignment {
    let mut out = StructureAssignment::default();
    let given = unmounted_structure(q, sensor, &out);
    for aspect in DEVICE_ASPECTS {
        if let Some(slot) = out.slot_mut(aspect)
            && stood.node(aspect) != given.node(aspect)
        {
            *slot = Some(stood.node(aspect).map_or(Slot::None, Slot::Node));
        }
    }
    out
}

/// The structure of a device that no mount gives one (steps 1 to 4 of [`StructureOf`]), with `own` for its own slots.
fn unmounted_structure(q: &Q, device: Id<Device>, own: &StructureAssignment) -> ResolvedStructure {
    let mut out = ResolvedStructure::default();
    let parent = unmounted_parent(q, device);
    let parent_structure = parent.and_then(|p| q.try_get::<StructureOf>(p).ok());
    let main_rep = if parent.is_some() {
        None
    } else {
        *q.get::<MainRep>(device)
    };
    let page = main_rep.and_then(|r| q.reps().get(r).map(|r| r.page));
    // Step 3's structure box (FR-PRJ-020): only around a main representation that is drawn on a page.
    let around = match (main_rep, page) {
        (Some(r), Some(_)) => crate::items::box_of_rep(q, r),
        _ => None,
    };
    let page_structure = page.map(|p| q.get::<PageStructure>(p));
    for aspect in DEVICE_ASPECTS {
        let resolved = match slot(own, aspect) {
            Some(Slot::Node(n)) => resolved_slot(q, *n, SlotSource::Explicit),
            Some(Slot::None) => None,
            // Absent or a newer form: inherit.
            Some(Slot::Unknown(_)) | None => {
                let boxed = around.as_ref().and_then(|b| crate::items::box_slot(q, b, aspect));
                if let Some(from_box) = boxed {
                    from_box
                } else if let Some(ps) = &page_structure {
                    ps.slots.get(&aspect).map(|s| ResolvedSlot {
                        source: SlotSource::MainRepPage,
                        ..s.clone()
                    })
                } else {
                    parent_structure.as_ref().and_then(|s| s.inherited(aspect))
                }
            }
        };
        if let Some(s) = resolved {
            out.slots.insert(aspect, s);
        }
    }
    out
}

/// `structure_of(device)`: the resolved structure of a device (doc 03 §8.2 step 5, FR-PRJ-019).
///
/// A cylinder sensor mounted on an actuator takes the actuator's resolved structure, every aspect, whatever slots it
/// stores itself (doc 11 §3.4 rule 14). For every other device, per aspect of [`DEVICE_ASPECTS`]:
/// 1. the device's own slot: a node, or `none` (explicitly no node);
/// 2. absent (inherit) on a terminal or a child-tag device: the strip's or the parent's resolved slot, so
///    `-X1031:1` and `-201U3-Q1` are designations inside their parent's structure;
/// 3. absent on any other device: the slot of the structure box around its main representation when the box's
///    `assigns` has a node or `none` for the aspect ([`SlotSource::StructureBox`]; `rep_structure_box`,
///    FR-PRJ-020), else the slot of the page of its main representation;
/// 4. an unplaced device with a parent device: the parent's resolved slot; else no node.
///
/// **Cycles.** The mount and steps 2 and 4 follow the device inheritance graph (sensor → actuator, terminal → strip,
/// device → parent), which EW-INV-015 keeps acyclic. A round through a mount is refused on the edit path alone, since a
/// file may hold one (ADR-0009 amendment 11): [`crate::SensorMounts`] leaves out the mount that closes it, so that none
/// reaches this query. On a snapshot that breaks the invariant otherwise, the edge that closes the cycle reads through
/// [`Q::try_get`] and inherits nothing: no model content makes this query panic.
#[derive(Debug)]
pub struct StructureOf;

impl Query for StructureOf {
    type Key = Id<Device>;
    type Value = ResolvedStructure;
    const FAMILY: &'static str = "structure_of";
    const POLICY: Policy = Policy::Cold;

    fn run(q: &Q, key: &Self::Key) -> Arc<ResolvedStructure> {
        let Some(dev) = q.devices().get(*key) else {
            return Arc::default();
        };
        let Some(mount) = crate::mount_of(q, *key) else {
            return Arc::new(unmounted_structure(q, *key, &dev.structure));
        };
        let mut out = ResolvedStructure::default();
        if let Ok(s) = q.try_get::<StructureOf>(mount.actuator) {
            out.slots = (DEVICE_ASPECTS.into_iter())
                .filter_map(|a| Some((a, s.inherited(a)?)))
                .collect();
        }
        Arc::new(out)
    }
}

/// `devices_by_structure()`: every device under each structure node it resolves to (any aspect), devices
/// in ID order. A request-scoped derived index (no base index holds it).
#[derive(Debug)]
pub struct DevicesByStructure;

impl Query for DevicesByStructure {
    type Key = ();
    type Value = BTreeMap<Id<StructureNode>, Vec<Id<Device>>>;
    const FAMILY: &'static str = "devices_by_structure";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, _key: &()) -> Arc<Self::Value> {
        let mut out: BTreeMap<Id<StructureNode>, Vec<Id<Device>>> = BTreeMap::new();
        for id in q.devices().ids() {
            for slot in q.get::<StructureOf>(id).slots.values() {
                out.entry(slot.node).or_default().push(id);
            }
        }
        Arc::new(out)
    }
}
