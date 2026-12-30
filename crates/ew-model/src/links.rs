// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The link table: every ID-valued field of every record that names another record, with its target
//! kind, its delete policy (doc 03 §4.2) and the base index that reverse-maps it (ARCH §4.1, ADR-0001
//! decision 5).
//!
//! [`LINKS`] is the single source of truth for
//! - the base indexes ([`crate::BaseIndexes`]): a link with an [`IndexName`] feeds that named index, every
//!   other link feeds the generic referrer index, so every link can be followed backwards;
//! - the structural invariant "references resolve" (EW-INV-001): after every batch each touched record's
//!   links name live records, and a removed record has no referrer left (`LibRef` links aside, below);
//! - the delete policies: [`Policy::Forbid`] makes `Model::delete_plan` refuse the removal and
//!   [`Model::apply_with`](crate::Model::apply_with) reject a batch that removes the target anyway
//!   ([`ModelError::Referenced`](crate::ModelError::Referenced)); [`Policy::Cascade`] and
//!   [`Policy::Unlink`] are computed by `Model::delete_plan` (behind `raw-read`), which a transaction
//!   includes, and `apply` only verifies the result.
//!
//! Some link fields are **`LibRef` links** ([`LinkDecl::lib_ref`]): `symbol.fndef` and
//! `part.function_template[].fndef` name a library item by `{library, item}`, and within a project such a
//! reference resolves to the embedded copy of `(library, item)` (doc 07 §3.1), whose ID is
//! `v5(NS_LIBCOPY, library ‖ item)` (doc 05 §13.2); `device.accessory_choices[].of` stores that ID of the accessory a
//! part declares, the key its choices are matched by. The target ID is therefore a pure function of the
//! referring row (or of the declaration it names), and the field is a link exactly while that copy is embedded.
//! Keep in my parts alone re-points one (`part.keep`, doc 07 §5.8): the part it names is the same item in another
//! library then, and the declaration and its choices move together. A reference to an item the
//! project does not carry (an external library item, a provisional built-in item) names nothing and is not
//! dangling, so a project still opens without its libraries (NFR-REL-11). The keep-alive of an embedded
//! copy ([`Policy::Forbid`]) is therefore a **delete-time** rule, not a structural one (EW-INV-021,
//! ADR-0009 amendment 7): an edit (`edit.delete`, the purge, any command; `Model::delete_plan` and
//! [`Model::apply_with`](crate::Model::apply_with)) cannot remove an FnDef copy that an embedded symbol or
//! part names, while undo and redo ([`Model::apply_history`](crate::Model::apply_history)) may, because the
//! state they restore is valid: the undo of `library.embed` leaves the `LibRef` naming nothing, as before
//! the embedding. Every other forbid link stores the target's ID and is structural: its missing target
//! is a dangling reference in any state, so no committed state, and no undo, can leave one. Other `LibRef`s
//! (successors, manufacturers) are not links; see [`NOT_LINKS`].
//!
//! The fluid 1.0 links (the tube, fitting and tee parts, a medium's and the project's tube parts, a medium definition's
//! point and medium) are load-tolerant as well, for the same reason: an older 0.1 build kept them unenforced,
//! and every reader takes a missing target as absent.
//!
//! One link is **load-tolerant** ([`LinkDecl::load_tolerant`]): `page_item.kind.wire_marker.connections[]`, the
//! connections a wire marker lists (EW-INV-023, ADR-0009 amendment 8). An older build kept
//! page items verbatim and did not enforce the link, so a loaded project can hold a marker that lists a deleted
//! connection or one on another page: that is a load finding, not a refusal (doc 05 §2.2). Its missing target is
//! therefore judged only for the entries an edit adds: by EW-INV-001 when missing (as for every load-tolerant link), by
//! EW-INV-023 when on another page. Its removal half is an ordinary
//! unlink link: a deleted connection leaves the list, and a marker left empty is deleted in the same plan.
//!
//! One link is **kind-erased** ([`LinkDecl::kind_erased`]): `macro_instance.members[][1]`, the records a placed
//! macro created (doc 03 §7). A member is stored as a bare ID, so the link names a record of any
//! kind of [`MACRO_MEMBER_KINDS`]: it resolves when a record of one of those kinds has the ID, its reverse map is
//! keyed by the ID under the link's nominal `to` kind (the first of the list), and the removal of a record of any
//! of the kinds consults it. Its policy is unlink: a deleted member leaves the instance, which stays (an instance
//! without members is still the record of the placement).
//!
//! [`NOT_LINKS`] lists every other ID-valued member of the persisted schema with the reason it is not a
//! link. The field-mask test checks `LINKS ∪ NOT_LINKS ∪ {every kind's own id}` against the JSON Schemas
//! in `schemas/0.1`, so adding an ID field to a record without declaring it fails CI.

use std::collections::BTreeSet;
use std::sync::{Arc, LazyLock};

use ew_ids::Id;
use ew_schema::{
    AnyId, CarrierRef, ConnectionKind, Endpoint, FileRule, FunctionKind, Kind, LibRef, PageItemKind, Slot,
    SourceRef,
};

use crate::entity::{AnyKey, AnyRow};

/// What happens to a referrer when the record it links to is removed (doc 03 §4.2).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Policy {
    /// The referrer is removed as well.
    Cascade,
    /// The reference is cleared: an optional field becomes `None`, a list loses the entry, a cable core
    /// reverts to a plain wire. A mandatory field that cannot be cleared drops its record ("definition
    /// dropped", doc 03 §4.2).
    Unlink,
    /// The removal is rejected while a referrer exists. For a stored ID this is structural (the referrer
    /// would dangle); for a `LibRef` link ([`LinkDecl::lib_ref`]) it is the delete-time rule EW-INV-021,
    /// which only edits obey.
    Forbid,
}

/// The named base indexes (ARCH §4.1). Links without one are served by the generic referrer index.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum IndexName {
    /// `Function.device` → functions.
    FunctionsByDevice,
    /// `Representation.page` → representations.
    RepsByPage,
    /// `Representation.functions` and `pin_map[].function` → representations.
    RepsByFunction,
    /// `Connection.page` → connections.
    ConnectionsByPage,
    /// `Connection.a`/`b` → connections, keyed by CP `(function, idx)` or junction.
    ConnectionsByEndpoint,
    /// `Junction.page` → junctions.
    JunctionsByPage,
    /// `Terminal.strip` → terminal devices.
    TerminalsByStrip,
    /// `Conductor.cable` → conductors.
    ConductorsByCable,
    /// `StructureNode.parent` → child nodes (`children_by_parent`, structure tree).
    StructureChildren,
    /// `Device.parent` → child devices (`children_by_parent`, assembly graph).
    DeviceChildren,
    /// `Page.folio.section` → pages.
    PagesBySection,
    /// `PotentialDef.at` → potential definitions, keyed by endpoint.
    PotentialDefsByEndpoint,
    /// `Bond.a`/`b` → bonds, keyed by endpoint.
    BondsByEndpoint,
    /// `PageItem.page` → page items.
    PageItemsByPage,
    /// `StructureBox.page` → structure boxes.
    StructureBoxesByPage,
    /// `Placement.device` → placements.
    PlacementsByDevice,
    /// `Placement.carrier` (a carrier) → placements; a placement on the surface itself is found through the
    /// generic referrer index.
    PlacementsByCarrier,
    /// `Carrier.surface` → carriers.
    CarriersBySurface,
    /// `Placement.carrier` (the surface itself) → placements.
    PlacementsBySurface,
    /// `SurfaceFeature.surface` → the holes added to a surface.
    FeaturesBySurface,
}

/// One link occurrence in a record: the target ID, and for a CP endpoint the CP index.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum Target {
    /// A record ID of the link's target kind.
    Id(AnyId),
    /// A connection point `(function, idx)`; the target record is the function.
    Cp(AnyId, u16),
}

impl Target {
    /// The ID of the target record.
    pub(crate) fn id(self) -> AnyId {
        match self {
            Target::Id(id) | Target::Cp(id, _) => id,
        }
    }
}

/// Extracts the link occurrences of one link from a row of the link's kind (other kinds yield nothing).
pub(crate) type TargetsFn = fn(&AnyRow, &mut Vec<Target>);

/// Clears every reference of one link that names a removed key; `None` drops the referrer.
pub(crate) type UnlinkFn = fn(&AnyRow, &BTreeSet<AnyKey>) -> Option<AnyRow>;

/// One declared link field.
#[derive(Clone, Copy)]
pub struct LinkDecl {
    /// The kind holding the field.
    pub from: Kind,
    /// The field path in the kind's JSON Schema (`terminal.strip`, `parts[].part.copy`, `a.cp[0]`).
    pub field: &'static str,
    /// The kind it names.
    pub to: Kind,
    /// The delete policy.
    pub policy: Policy,
    /// The named base index fed by this link, if any.
    pub index: Option<IndexName>,
    /// A `LibRef` link (module documentation): the target is the embedded copy
    /// `v5(NS_LIBCOPY, library ‖ item)`, and the field is a link only while that copy exists. A missing
    /// target is not a violation of EW-INV-001, and neither is a referrer that the removal of its copy
    /// leaves behind; an **edit** that removes an existing target that is still named is
    /// [`ModelError::Referenced`](crate::ModelError::Referenced) (the delete-time rule EW-INV-021, which
    /// undo and redo skip).
    pub lib_ref: bool,
    /// A load-tolerant link (module documentation): a listed target that does not exist is a violation of EW-INV-001
    /// only when an edit adds it (a loaded file's stale entry is a load finding, which undo may restore); a removed
    /// target with a referrer left is, as for every unlink link.
    pub load_tolerant: bool,
    /// The kinds of a kind-erased link (module documentation), `to` first; empty for every other link. The
    /// target is a record of any of these kinds with the stored ID: EW-INV-001 looks the ID up in each, the
    /// generic referrer index keys it under `to`, and `links_to` lists the link for each of the kinds.
    pub kind_erased: &'static [Kind],
    pub(crate) targets: TargetsFn,
    pub(crate) unlink: Option<UnlinkFn>,
}

impl LinkDecl {
    /// Whether a named base index serves this link (every link is reverse-mapped; the others by the
    /// generic referrer index).
    pub fn indexed(&self) -> bool {
        self.index.is_some()
    }

    /// `kind.field`, the path used in errors and in the field-mask test.
    pub fn path(&self) -> String {
        format!("{}.{}", self.from.name(), self.field)
    }

    pub(crate) fn targets_of(&self, row: &AnyRow) -> Vec<Target> {
        let mut out = Vec::new();
        (self.targets)(row, &mut out);
        out
    }
}

impl std::fmt::Debug for LinkDecl {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LinkDecl")
            .field("from", &self.from)
            .field("field", &self.field)
            .field("to", &self.to)
            .field("policy", &self.policy)
            .field("index", &self.index)
            .field("lib_ref", &self.lib_ref)
            .field("load_tolerant", &self.load_tolerant)
            .field("kind_erased", &self.kind_erased)
            .finish()
    }
}

/// The position of a link in [`LINKS`].
pub type LinkId = usize;

// ---------------------------------------------------------------------------------------------------------
// Extraction helpers

fn id<T>(id: Id<T>, out: &mut Vec<Target>) {
    out.push(Target::Id(id.cast()));
}

fn opt<T>(v: Option<Id<T>>, out: &mut Vec<Target>) {
    if let Some(v) = v {
        id(v, out);
    }
}

fn slot(s: &Option<Slot>, out: &mut Vec<Target>) {
    if let Some(Slot::Node(n)) = s {
        id(*n, out);
    }
}

fn lineage(s: &Option<SourceRef>, out: &mut Vec<Target>) {
    if let Some(s) = s {
        id(s.lineage, out);
    }
}

fn cp(e: &Endpoint, out: &mut Vec<Target>) {
    if let Endpoint::Cp(f, idx) = e {
        out.push(Target::Cp(f.cast(), *idx));
    }
}

fn junction(e: &Endpoint, out: &mut Vec<Target>) {
    if let Endpoint::Junction(j) = e {
        id(*j, out);
    }
}

fn opt_cp(e: &Option<Endpoint>, out: &mut Vec<Target>) {
    if let Some(e) = e {
        cp(e, out);
    }
}

fn opt_junction(e: &Option<Endpoint>, out: &mut Vec<Target>) {
    if let Some(e) = e {
        junction(e, out);
    }
}

/// The embedded copy a `LibRef` resolves to: `v5(NS_LIBCOPY, library ‖ item)` (doc 05 §13.2). A second copy
/// minted by "keep both" (`‖ version`) is never the resolution of a `LibRef`.
fn lib_ref(r: &LibRef, out: &mut Vec<Target>) {
    out.push(Target::Id(ew_ids::v5::lib_copy_id(
        r.library.as_uuid(),
        r.item.as_uuid(),
    )));
}

fn gone<T>(del: &BTreeSet<AnyKey>, kind: Kind, id: Id<T>) -> bool {
    del.contains(&(kind, id.cast()))
}

/// Declares one link. `$v` binds the typed record of kind `$from`.
macro_rules! link {
    ($from:ident . $field:literal -> $to:ident, $policy:ident, $index:expr, |$v:ident, $out:ident| $body:expr) => {
        link!($from . $field -> $to, $policy, $index, |$v, $out| $body, None)
    };
    ($from:ident . $field:literal -> $to:ident, $policy:ident, $index:expr, |$v:ident, $out:ident| $body:expr, $unlink:expr) => {
        LinkDecl {
            from: Kind::$from,
            field: $field,
            to: Kind::$to,
            policy: Policy::$policy,
            index: $index,
            lib_ref: false,
            load_tolerant: false,
            kind_erased: &[],
            targets: |row, $out| {
                if let AnyRow::$from($v) = row {
                    $body
                }
            },
            unlink: $unlink,
        }
    };
}

/// A `LibRef` link to a library copy: forbid at delete time (EW-INV-021), served by the generic referrer
/// index, conditional on the copy being embedded ([`LinkDecl::lib_ref`]).
macro_rules! lib_ref_link {
    ($from:ident . $field:literal -> $to:ident, |$v:ident, $out:ident| $body:expr) => {
        LinkDecl {
            from: Kind::$from,
            field: $field,
            to: Kind::$to,
            policy: Policy::Forbid,
            index: None,
            lib_ref: true,
            load_tolerant: false,
            kind_erased: &[],
            targets: |row, $out| {
                if let AnyRow::$from($v) = row {
                    $body
                }
            },
            unlink: None,
        }
    };
}

/// The `source_ref.lineage` link of a kind: forbid (a lineage anchors the identity of its records).
macro_rules! lineage_link {
    ($from:ident) => {
        link!($from."source_ref.lineage" -> ImportLineage, Forbid, None, |v, out| lineage(&v.source_ref, out))
    };
}

/// The seven structure slots of a `StructureAssignment` member: forbid (doc 03 §4.2: a structure node
/// referenced by pages or devices is merged, never deleted under them).
macro_rules! slot_links {
    ($from:ident) => {
        [
            link!($from."structure.functional_assignment" -> StructureNode, Forbid, None,
                |v, out| slot(&v.structure.functional_assignment, out)),
            link!($from."structure.function" -> StructureNode, Forbid, None, |v, out| slot(&v.structure.function, out)),
            link!($from."structure.installation_site" -> StructureNode, Forbid, None,
                |v, out| slot(&v.structure.installation_site, out)),
            link!($from."structure.location" -> StructureNode, Forbid, None, |v, out| slot(&v.structure.location, out)),
            link!($from."structure.document_kind" -> StructureNode, Forbid, None,
                |v, out| slot(&v.structure.document_kind, out)),
            link!($from."structure.user_defined" -> StructureNode, Forbid, None,
                |v, out| slot(&v.structure.user_defined, out)),
            link!($from."structure.type" -> StructureNode, Forbid, None, |v, out| slot(&v.structure.type_, out)),
        ]
    };
}

const fn load_tolerant_slot(mut d: LinkDecl) -> LinkDecl {
    d.load_tolerant = true;
    d
}

const SECTION_SLOTS_RAW: [LinkDecl; 7] = slot_links!(Section);
const SECTION_SLOTS: [LinkDecl; 7] = [
    load_tolerant_slot(SECTION_SLOTS_RAW[0]),
    load_tolerant_slot(SECTION_SLOTS_RAW[1]),
    load_tolerant_slot(SECTION_SLOTS_RAW[2]),
    load_tolerant_slot(SECTION_SLOTS_RAW[3]),
    load_tolerant_slot(SECTION_SLOTS_RAW[4]),
    load_tolerant_slot(SECTION_SLOTS_RAW[5]),
    load_tolerant_slot(SECTION_SLOTS_RAW[6]),
];
const PAGE_SLOTS: [LinkDecl; 7] = slot_links!(Page);
const DEVICE_SLOTS: [LinkDecl; 7] = slot_links!(Device);

/// The seven slots of a structure box's `assigns`: forbid, as the structure slots of pages and devices.
const BOX_SLOTS: [LinkDecl; 7] = [
    link!(StructureBox."assigns.functional_assignment" -> StructureNode, Forbid, None,
        |v, out| slot(&v.assigns.functional_assignment, out)),
    link!(StructureBox."assigns.function" -> StructureNode, Forbid, None, |v, out| slot(&v.assigns.function, out)),
    link!(StructureBox."assigns.installation_site" -> StructureNode, Forbid, None,
        |v, out| slot(&v.assigns.installation_site, out)),
    link!(StructureBox."assigns.location" -> StructureNode, Forbid, None, |v, out| slot(&v.assigns.location, out)),
    link!(StructureBox."assigns.document_kind" -> StructureNode, Forbid, None,
        |v, out| slot(&v.assigns.document_kind, out)),
    link!(StructureBox."assigns.user_defined" -> StructureNode, Forbid, None,
        |v, out| slot(&v.assigns.user_defined, out)),
    link!(StructureBox."assigns.type" -> StructureNode, Forbid, None, |v, out| slot(&v.assigns.type_, out)),
];

/// `page_item.kind.wire_marker.connections[]` (EW-INV-023): unlink, load-tolerant; a marker left without
/// connections is dropped (deleted in the same plan).
const MARKER_LIST_LINK: LinkDecl = LinkDecl {
    load_tolerant: true,
    ..link!(PageItem."kind.wire_marker.connections[]" -> Connection, Unlink, None,
    |v, out| {
        if let PageItemKind::WireMarker(m) = &v.kind {
            for c in &m.connections {
                id(*c, out);
            }
        }
    },
    Some(|row, del| {
        let AnyRow::PageItem(item) = row else { return Some(row.clone()) };
        let mut item = (**item).clone();
        if let PageItemKind::WireMarker(m) = &mut item.kind {
            m.connections.retain(|c| !gone(del, Kind::Connection, *c));
            if m.connections.is_empty() {
                return None;
            }
        }
        Some(AnyRow::PageItem(Arc::new(item)))
    }))
};

/// The kinds of the records a placed macro creates and its `macro_instance` lists as members (doc 07 §4.6):
/// the kinds a fragment carries, the pages of a page macro and the records that live in them or in the
/// device shards. The order is [`Kind`]'s; the first is the nominal `to` of the kind-erased link.
pub const MACRO_MEMBER_KINDS: &[Kind] = &[
    Kind::Page,
    Kind::Device,
    Kind::Function,
    Kind::Representation,
    Kind::Connection,
    Kind::Junction,
    Kind::Conductor,
    Kind::Channel,
    Kind::PotentialDef,
    Kind::MediumDef,
    Kind::Bond,
    Kind::DeviceLink,
    Kind::PageItem,
    Kind::StructureBox,
    Kind::ReportBlock,
];

/// `macro_instance.members[][1]`: unlink, kind-erased; a deleted member leaves the instance.
const MACRO_MEMBERS_LINK: LinkDecl = LinkDecl {
    kind_erased: MACRO_MEMBER_KINDS,
    ..link!(MacroInstance."members[][1]" -> Page, Unlink, None,
    |v, out| {
        for (_, created) in &v.members {
            out.push(Target::Id(*created));
        }
    },
    Some(|row, del| {
        let AnyRow::MacroInstance(mi) = row else { return Some(row.clone()) };
        let mut mi = (**mi).clone();
        mi.members
            .retain(|(_, created)| !MACRO_MEMBER_KINDS.iter().any(|k| del.contains(&(*k, *created))));
        Some(AnyRow::MacroInstance(Arc::new(mi)))
    }))
};

/// Drops the referrer (a definition or bond at a removed endpoint, a bond whose wire is removed).
const DROP: Option<UnlinkFn> = Some(|_, _| None);

use IndexName as I;

/// Every link field of the persisted v0 schema. See the module documentation; `invariants.md` §4 explains the
/// policies and keeps no copy of this table.
pub static LINKS: &[LinkDecl] = &[
    // project
    lineage_link!(Project),
    // The project's default tube part: load-tolerant, as the fluid line's parts.
    LinkDecl {
        load_tolerant: true,
        ..link!(Project."settings.fluid.default_tube.part.copy" -> Part, Forbid, None,
            |v, out| opt(v.settings.fluid.default_tube.part.as_ref().map(|p| p.copy), out))
    },
    // The workshop stock (doc 07 §2.5): its parts are kept alive like part uses.
    link!(Project."settings.workshop.stock[].copy" -> Part, Forbid, None, |v, out| {
        for p in &v.settings.workshop.stock {
            id(p.copy, out);
        }
    }),
    link!(Project."supply.origin.source" -> ExternalRef, Unlink, None,
    |v, out| opt(v.supply.as_ref().and_then(|s| s.origin.as_ref()).and_then(|o| o.source), out),
    Some(|row, del| {
        let AnyRow::Project(p) = row else { return Some(row.clone()) };
        let mut p = (**p).clone();
        if let Some(o) = p.supply.as_mut().and_then(|s| s.origin.as_mut()) {
            if o.source.is_some_and(|s| gone(del, Kind::ExternalRef, s)) {
                o.source = None;
            }
        }
        Some(AnyRow::Project(Arc::new(p)))
    })),
    // plc_config_project
    link!(PlcConfigProject."cpu" -> Device, Unlink, None, |v, out| opt(v.cpu, out),
    Some(|row, del| {
        let AnyRow::PlcConfigProject(p) = row else { return Some(row.clone()) };
        let mut p = (**p).clone();
        if p.cpu.is_some_and(|d| gone(del, Kind::Device, d)) {
            p.cpu = None;
        }
        Some(AnyRow::PlcConfigProject(Arc::new(p)))
    })),
    lineage_link!(PlcConfigProject),
    // structure_node
    link!(StructureNode."parent" -> StructureNode, Forbid, Some(I::StructureChildren), |v, out| opt(v.parent, out)),
    lineage_link!(StructureNode),
    // section
    SECTION_SLOTS[0],
    SECTION_SLOTS[1],
    SECTION_SLOTS[2],
    SECTION_SLOTS[3],
    SECTION_SLOTS[4],
    SECTION_SLOTS[5],
    SECTION_SLOTS[6],
    lineage_link!(Section),
    // external_ref
    link!(ExternalRef."location" -> StructureNode, Forbid, None, |v, out| opt(v.location, out)),
    lineage_link!(ExternalRef),
    // page
    link!(Page."folio.section" -> Section, Forbid, Some(I::PagesBySection), |v, out| opt(v.folio.section, out)),
    link!(Page."form" -> Form, Forbid, None, |v, out| opt(v.form, out)),
    PAGE_SLOTS[0],
    PAGE_SLOTS[1],
    PAGE_SLOTS[2],
    PAGE_SLOTS[3],
    PAGE_SLOTS[4],
    PAGE_SLOTS[5],
    PAGE_SLOTS[6],
    lineage_link!(Page),
    // device
    link!(Device."parent" -> Device, Forbid, Some(I::DeviceChildren), |v, out| opt(v.parent, out)),
    link!(Device."parts[].part.copy" -> Part, Forbid, None, |v, out| {
        for p in &v.parts {
            id(p.part.copy, out);
        }
    }),
    link!(Device."strip.accessories[].part.copy" -> Part, Forbid, None, |v, out| {
        if let Some(s) = &v.aspects.strip {
            for a in &s.accessories {
                id(a.part.copy, out);
            }
        }
    }),
    // A device's accessory choices (doc 07 §2.5): the accessory copy a declaration names, as the declaring part names
    // it (`v5(NS_LIBCOPY, library ‖ item)` of its `LibRef`), and the part it is taken as. The first is the key a
    // declaration and its choices are matched by, so it is a `LibRef` link: kept alive, and moved with the declaration
    // alone.
    lib_ref_link!(Device."accessory_choices[].of" -> Part, |v, out| {
        for c in &v.accessory_choices {
            id(c.of, out);
        }
    }),
    link!(Device."accessory_choices[].part.copy" -> Part, Forbid, None, |v, out| {
        for c in &v.accessory_choices {
            opt(c.part.as_ref().map(|p| p.copy), out);
        }
    }),
    // A cable's chosen gland (doc 12 §3.9).
    link!(Device."gland.copy" -> Part, Forbid, None, |v, out| opt(v.gland.as_ref().map(|p| p.copy), out)),
    DEVICE_SLOTS[0],
    DEVICE_SLOTS[1],
    DEVICE_SLOTS[2],
    DEVICE_SLOTS[3],
    DEVICE_SLOTS[4],
    DEVICE_SLOTS[5],
    DEVICE_SLOTS[6],
    link!(Device."terminal.strip" -> Device, Forbid, Some(I::TerminalsByStrip),
        |v, out| opt(v.aspects.terminal.as_ref().map(|t| t.strip), out)),
    // The assembly aspect (doc 03 §7, D-41): a configured part copy is kept alive like a part use; a covered
    // device that is removed leaves the cover list (additive within the unreleased 0.1).
    link!(Device."assembly.configs[].part.copy" -> Part, Forbid, None, |v, out| {
        if let Some(a) = &v.aspects.assembly {
            for c in &a.configs {
                if let Some(p) = &c.part {
                    id(p.copy, out);
                }
            }
        }
    }),
    link!(Device."assembly.configs[].covers[]" -> Device, Unlink, None, |v, out| {
        if let Some(a) = &v.aspects.assembly {
            for c in &a.configs {
                for d in c.covers.iter() {
                    id(*d, out);
                }
            }
        }
    },
    Some(|row, del| {
        let AnyRow::Device(d) = row else { return Some(row.clone()) };
        let mut d = (**d).clone();
        if let Some(a) = d.aspects.assembly.as_mut() {
            for c in &mut a.configs {
                if c.covers.iter().any(|x| gone(del, Kind::Device, *x)) {
                    c.covers = c.covers.iter().copied().filter(|x| !gone(del, Kind::Device, *x)).collect();
                }
            }
        }
        Some(AnyRow::Device(Arc::new(d)))
    })),
    link!(Device."plc_station.config_project" -> PlcConfigProject, Forbid, None,
        |v, out| opt(v.aspects.plc_station.as_ref().map(|s| s.config_project), out)),
    lineage_link!(Device),
    // function
    link!(Function."device" -> Device, Cascade, Some(I::FunctionsByDevice), |v, out| opt(v.device, out)),
    link!(Function."def" -> Fndef, Forbid, None, |v, out| id(v.def, out)),
    link!(Function."kind.ip.external" -> ExternalRef, Unlink, None,
    |v, out| if let FunctionKind::Ip(ip) = &v.kind { opt(ip.external, out) },
    Some(|row, del| {
        let AnyRow::Function(f) = row else { return Some(row.clone()) };
        let mut f = (**f).clone();
        if let FunctionKind::Ip(ip) = &mut f.kind {
            if ip.external.is_some_and(|e| gone(del, Kind::ExternalRef, e)) {
                ip.external = None;
            }
        }
        Some(AnyRow::Function(Arc::new(f)))
    })),
    // The bus port: a port whose net is removed leaves the net, as a channel's binding does.
    link!(Function."bus_port.logical_net" -> LogicalNet, Unlink, None,
    |v, out| opt(v.bus_port.as_ref().and_then(|p| p.logical_net), out),
    Some(|row, del| {
        let AnyRow::Function(f) = row else { return Some(row.clone()) };
        let mut f = (**f).clone();
        if let Some(p) = f.bus_port.as_mut() {
            if p.logical_net.is_some_and(|n| gone(del, Kind::LogicalNet, n)) {
                p.logical_net = None;
            }
        }
        Some(AnyRow::Function(Arc::new(f)))
    })),
    link!(Function."bus_port.physical_net" -> PhysicalNet, Unlink, None,
    |v, out| opt(v.bus_port.as_ref().and_then(|p| p.physical_net), out),
    Some(|row, del| {
        let AnyRow::Function(f) = row else { return Some(row.clone()) };
        let mut f = (**f).clone();
        if let Some(p) = f.bus_port.as_mut() {
            if p.physical_net.is_some_and(|n| gone(del, Kind::PhysicalNet, n)) {
                p.physical_net = None;
            }
        }
        Some(AnyRow::Function(Arc::new(f)))
    })),
    // A fluid port's closure: its part copy is kept alive like a part use.
    link!(Function."cp_overrides[].closure.part.copy" -> Part, Forbid, None, |v, out| {
        for o in &v.cp_overrides {
            if let Some(p) = o.closure.as_ref().and_then(|c| c.part.as_ref()) {
                id(p.copy, out);
            }
        }
    }),
    lineage_link!(Function),
    // representation
    link!(Representation."functions[]" -> Function, Cascade, Some(I::RepsByFunction), |v, out| {
        for f in &v.functions {
            id(*f, out);
        }
    }),
    link!(Representation."pin_map[].function" -> Function, Cascade, Some(I::RepsByFunction), |v, out| {
        for p in &v.pin_map {
            id(p.function, out);
        }
    }),
    link!(Representation."page" -> Page, Cascade, Some(I::RepsByPage), |v, out| id(v.page, out)),
    link!(Representation."symbol" -> Symbol, Forbid, None, |v, out| id(v.symbol, out)),
    lineage_link!(Representation),
    // connection
    link!(Connection."a.cp[0]" -> Function, Cascade, Some(I::ConnectionsByEndpoint), |v, out| cp(&v.a, out)),
    link!(Connection."a.junction" -> Junction, Cascade, Some(I::ConnectionsByEndpoint), |v, out| junction(&v.a, out)),
    link!(Connection."b.cp[0]" -> Function, Cascade, Some(I::ConnectionsByEndpoint), |v, out| cp(&v.b, out)),
    link!(Connection."b.junction" -> Junction, Cascade, Some(I::ConnectionsByEndpoint), |v, out| junction(&v.b, out)),
    link!(Connection."page" -> Page, Cascade, Some(I::ConnectionsByPage), |v, out| opt(v.page, out)),
    link!(Connection."kind.core" -> Conductor, Unlink, None,
    |v, out| if let ConnectionKind::Core(c) = &v.kind { id(*c, out) },
    Some(|row, del| {
        let AnyRow::Connection(c) = row else { return Some(row.clone()) };
        let mut c = (**c).clone();
        if matches!(c.kind, ConnectionKind::Core(core) if gone(del, Kind::Conductor, core)) {
            c.kind = ConnectionKind::Wire;
        }
        Some(AnyRow::Connection(Arc::new(c)))
    })),
    link!(Connection."kind.bus.cable" -> Device, Unlink, None,
    |v, out| if let ConnectionKind::Bus(b) = &v.kind { opt(b.cable, out) },
    Some(|row, del| {
        let AnyRow::Connection(c) = row else { return Some(row.clone()) };
        let mut c = (**c).clone();
        if let ConnectionKind::Bus(b) = &mut c.kind {
            if b.cable.is_some_and(|d| gone(del, Kind::Device, d)) {
                b.cable = None;
            }
        }
        Some(AnyRow::Connection(Arc::new(c)))
    })),
    link!(Connection."overrides.wire_part.copy" -> Part, Forbid, None,
        |v, out| opt(v.overrides.wire_part.as_ref().map(|p| p.copy), out)),
    // The part of a wire's end set by hand (doc 13 §4.4); load-tolerant, as a fluid line's parts are.
    LinkDecl {
        load_tolerant: true,
        ..link!(Connection."overrides.end_a.part.copy" -> Part, Forbid, None,
            |v, out| opt(v.overrides.end_a.as_ref().and_then(|e| e.part.as_ref()).map(|p| p.copy), out))
    },
    LinkDecl {
        load_tolerant: true,
        ..link!(Connection."overrides.end_b.part.copy" -> Part, Forbid, None,
            |v, out| opt(v.overrides.end_b.as_ref().and_then(|e| e.part.as_ref()).map(|p| p.copy), out))
    },
    // A fluid line's tube and fitting parts, kept alive like part uses; load-tolerant, because an older 0.1
    // build kept the members in `extra` and did not enforce them (ADR-0011 amendment 6).
    LinkDecl {
        load_tolerant: true,
        ..link!(Connection."kind.fluid.tube.part.copy" -> Part, Forbid, None, |v, out| {
            if let ConnectionKind::Fluid(l) = &v.kind {
                opt(l.tube.part.as_ref().map(|p| p.copy), out);
            }
        })
    },
    LinkDecl {
        load_tolerant: true,
        ..link!(Connection."kind.fluid.fitting_a.copy" -> Part, Forbid, None, |v, out| {
            if let ConnectionKind::Fluid(l) = &v.kind {
                opt(l.fitting_a.as_ref().map(|p| p.copy), out);
            }
        })
    },
    LinkDecl {
        load_tolerant: true,
        ..link!(Connection."kind.fluid.fitting_b.copy" -> Part, Forbid, None, |v, out| {
            if let ConnectionKind::Fluid(l) = &v.kind {
                opt(l.fitting_b.as_ref().map(|p| p.copy), out);
            }
        })
    },
    // A bus line's plug parts (doc 10 §2.7), load-tolerant for the same reason.
    LinkDecl {
        load_tolerant: true,
        ..link!(Connection."kind.bus.plug_a.part.copy" -> Part, Forbid, None, |v, out| {
            if let ConnectionKind::Bus(b) = &v.kind {
                opt(b.plug_a.as_ref().map(|p| p.part.copy), out);
            }
        })
    },
    LinkDecl {
        load_tolerant: true,
        ..link!(Connection."kind.bus.plug_b.part.copy" -> Part, Forbid, None, |v, out| {
            if let ConnectionKind::Bus(b) = &v.kind {
                opt(b.plug_b.as_ref().map(|p| p.part.copy), out);
            }
        })
    },
    lineage_link!(Connection),
    // junction
    link!(Junction."page" -> Page, Cascade, Some(I::JunctionsByPage), |v, out| id(v.page, out)),
    link!(Junction."sequence[]" -> Connection, Unlink, None,
    |v, out| {
        for c in &v.sequence {
            id(*c, out);
        }
    },
    Some(|row, del| {
        let AnyRow::Junction(j) = row else { return Some(row.clone()) };
        let mut j = (**j).clone();
        j.sequence.retain(|c| !gone(del, Kind::Connection, *c));
        Some(AnyRow::Junction(Arc::new(j)))
    })),
    // A fluid tee's part: load-tolerant, as the fluid line's parts.
    LinkDecl {
        load_tolerant: true,
        ..link!(Junction."fitting.copy" -> Part, Forbid, None, |v, out| opt(v.fitting.as_ref().map(|p| p.copy), out))
    },
    lineage_link!(Junction),
    // conductor
    link!(Conductor."cable" -> Device, Cascade, Some(I::ConductorsByCable), |v, out| id(v.cable, out)),
    lineage_link!(Conductor),
    // channel
    link!(Channel."module" -> Device, Cascade, None, |v, out| id(v.module, out)),
    link!(Channel."binding.cp[0]" -> Function, Unlink, None, |v, out| opt_cp(&v.binding, out),
    Some(|row, del| {
        let AnyRow::Channel(c) = row else { return Some(row.clone()) };
        let mut c = (**c).clone();
        if matches!(c.binding, Some(Endpoint::Cp(f, _)) if gone(del, Kind::Function, f)) {
            c.binding = None;
        }
        Some(AnyRow::Channel(Arc::new(c)))
    })),
    link!(Channel."binding.junction" -> Junction, Unlink, None, |v, out| opt_junction(&v.binding, out),
    Some(|row, del| {
        let AnyRow::Channel(c) = row else { return Some(row.clone()) };
        let mut c = (**c).clone();
        if matches!(c.binding, Some(Endpoint::Junction(j)) if gone(del, Kind::Junction, j)) {
            c.binding = None;
        }
        Some(AnyRow::Channel(Arc::new(c)))
    })),
    link!(Channel."target" -> Function, Unlink, None, |v, out| opt(v.target, out),
    Some(|row, del| {
        let AnyRow::Channel(c) = row else { return Some(row.clone()) };
        let mut c = (**c).clone();
        if c.target.is_some_and(|f| gone(del, Kind::Function, f)) {
            c.target = None;
        }
        Some(AnyRow::Channel(Arc::new(c)))
    })),
    // A safety channel's 1oo2 partner and its test-pulse pin: cleared when their target goes; load-tolerant,
    // because an older 0.1 build kept `safety` in `extra` and did not maintain them (ADR-0011 amendment 6).
    LinkDecl {
        load_tolerant: true,
        ..link!(Channel."safety.pair" -> Channel, Unlink, None,
            |v, out| opt(v.safety.as_ref().and_then(|s| s.pair), out),
        Some(|row, del| {
            let AnyRow::Channel(c) = row else { return Some(row.clone()) };
            let mut c = (**c).clone();
            if let Some(s) = &mut c.safety
                && s.pair.is_some_and(|p| gone(del, Kind::Channel, p))
            {
                s.pair = None;
            }
            Some(AnyRow::Channel(Arc::new(c)))
        }))
    },
    LinkDecl {
        load_tolerant: true,
        ..link!(Channel."safety.test_pulse.cp[0]" -> Function, Unlink, None,
            |v, out| if let Some(s) = &v.safety { opt_cp(&s.test_pulse, out) },
        Some(|row, del| {
            let AnyRow::Channel(c) = row else { return Some(row.clone()) };
            let mut c = (**c).clone();
            if let Some(s) = &mut c.safety
                && matches!(s.test_pulse, Some(Endpoint::Cp(f, _)) if gone(del, Kind::Function, f))
            {
                s.test_pulse = None;
            }
            Some(AnyRow::Channel(Arc::new(c)))
        }))
    },
    LinkDecl {
        load_tolerant: true,
        ..link!(Channel."safety.test_pulse.junction" -> Junction, Unlink, None,
            |v, out| if let Some(s) = &v.safety { opt_junction(&s.test_pulse, out) },
        Some(|row, del| {
            let AnyRow::Channel(c) = row else { return Some(row.clone()) };
            let mut c = (**c).clone();
            if let Some(s) = &mut c.safety
                && matches!(s.test_pulse, Some(Endpoint::Junction(j)) if gone(del, Kind::Junction, j))
            {
                s.test_pulse = None;
            }
            Some(AnyRow::Channel(Arc::new(c)))
        }))
    },
    lineage_link!(Channel),
    // potential_def
    link!(PotentialDef."at.cp[0]" -> Function, Unlink, Some(I::PotentialDefsByEndpoint), |v, out| cp(&v.at, out), DROP),
    link!(PotentialDef."at.junction" -> Junction, Unlink, Some(I::PotentialDefsByEndpoint),
        |v, out| junction(&v.at, out), DROP),
    link!(PotentialDef."props.wire_part.copy" -> Part, Forbid, None,
        |v, out| opt(v.props.wire_part.as_ref().map(|p| p.copy), out)),
    lineage_link!(PotentialDef),
    // bond
    link!(Bond."a.cp[0]" -> Function, Unlink, Some(I::BondsByEndpoint), |v, out| cp(&v.a, out), DROP),
    link!(Bond."a.junction" -> Junction, Unlink, Some(I::BondsByEndpoint), |v, out| junction(&v.a, out), DROP),
    link!(Bond."b.cp[0]" -> Function, Unlink, Some(I::BondsByEndpoint), |v, out| cp(&v.b, out), DROP),
    link!(Bond."b.junction" -> Junction, Unlink, Some(I::BondsByEndpoint), |v, out| junction(&v.b, out), DROP),
    link!(Bond."via" -> Connection, Unlink, None, |v, out| opt(v.via, out), DROP),
    lineage_link!(Bond),
    // device_link
    link!(DeviceLink."from" -> Device, Cascade, None, |v, out| id(v.from, out)),
    link!(DeviceLink."to" -> Device, Cascade, None, |v, out| id(v.to, out)),
    lineage_link!(DeviceLink),
    // logical_net and physical_net: a removed master or ordered member leaves the net
    link!(LogicalNet."master.cp[0]" -> Function, Unlink, None, |v, out| opt_cp(&v.master, out),
    Some(|row, del| {
        let AnyRow::LogicalNet(n) = row else { return Some(row.clone()) };
        let mut n = (**n).clone();
        if matches!(n.master, Some(Endpoint::Cp(f, _)) if gone(del, Kind::Function, f)) {
            n.master = None;
        }
        Some(AnyRow::LogicalNet(Arc::new(n)))
    })),
    link!(LogicalNet."master.junction" -> Junction, Unlink, None, |v, out| opt_junction(&v.master, out),
    Some(|row, del| {
        let AnyRow::LogicalNet(n) = row else { return Some(row.clone()) };
        let mut n = (**n).clone();
        if matches!(n.master, Some(Endpoint::Junction(j)) if gone(del, Kind::Junction, j)) {
            n.master = None;
        }
        Some(AnyRow::LogicalNet(Arc::new(n)))
    })),
    lineage_link!(LogicalNet),
    link!(PhysicalNet."order_hint[]" -> Function, Unlink, None,
    |v, out| {
        for f in &v.order_hint {
            id(*f, out);
        }
    },
    Some(|row, del| {
        let AnyRow::PhysicalNet(n) = row else { return Some(row.clone()) };
        let mut n = (**n).clone();
        n.order_hint.retain(|f| !gone(del, Kind::Function, *f));
        Some(AnyRow::PhysicalNet(Arc::new(n)))
    })),
    lineage_link!(PhysicalNet),
    // medium and medium_def: every link load-tolerant, because an older 0.1 build kept both kinds verbatim and
    // did not apply them (ADR-0011 amendment 6); a definition whose CP or medium is gone seeds nothing (doc 11 §5.3).
    LinkDecl {
        load_tolerant: true,
        ..link!(Medium."default_tube.part.copy" -> Part, Forbid, None,
            |v, out| opt(v.default_tube.part.as_ref().map(|p| p.copy), out))
    },
    LinkDecl {
        load_tolerant: true,
        ..link!(Medium."line_kind_tubes[].tube.part.copy" -> Part, Forbid, None, |v, out| {
            for t in &v.line_kind_tubes {
                opt(t.tube.part.as_ref().map(|p| p.copy), out);
            }
        })
    },
    lineage_link!(Medium),
    LinkDecl {
        load_tolerant: true,
        ..link!(MediumDef."at.cp[0]" -> Function, Unlink, None, |v, out| cp(&v.at, out), DROP)
    },
    LinkDecl {
        load_tolerant: true,
        ..link!(MediumDef."at.junction" -> Junction, Unlink, None, |v, out| junction(&v.at, out), DROP)
    },
    LinkDecl {
        load_tolerant: true,
        ..link!(MediumDef."medium" -> Medium, Cascade, None, |v, out| id(v.medium, out))
    },
    lineage_link!(MediumDef),
    // page_item (EW-INV-022, EW-INV-023)
    link!(PageItem."page" -> Page, Cascade, Some(I::PageItemsByPage), |v, out| id(v.page, out)),
    MARKER_LIST_LINK,
    // A text of a symbol (doc 06 §3.8) goes with the symbol. Load-tolerant: an older build keeps `of` in `extra`
    // and leaves the text when it deletes the symbol; the text then stands alone, a symbol's `bind` printing nothing.
    LinkDecl {
        load_tolerant: true,
        ..link!(PageItem."kind.free_text.of" -> Representation, Cascade, None, |v, out| {
            if let PageItemKind::FreeText(t) = &v.kind {
                opt(t.of, out);
            }
        })
    },
    // A surface view shows nothing without its surface, so it goes with it.
    link!(PageItem."kind.surface_view.surface" -> MountingSurface, Cascade, None, |v, out| {
        if let PageItemKind::SurfaceView(sv) = &v.kind {
            id(sv.surface, out);
        }
    }),
    // structure_box (EW-INV-022)
    link!(StructureBox."page" -> Page, Cascade, Some(I::StructureBoxesByPage), |v, out| id(v.page, out)),
    BOX_SLOTS[0],
    BOX_SLOTS[1],
    BOX_SLOTS[2],
    BOX_SLOTS[3],
    BOX_SLOTS[4],
    BOX_SLOTS[5],
    BOX_SLOTS[6],
    link!(StructureBox."external" -> ExternalRef, Unlink, None, |v, out| opt(v.external, out),
    Some(|row, del| {
        let AnyRow::StructureBox(b) = row else { return Some(row.clone()) };
        let mut b = (**b).clone();
        if b.external.is_some_and(|e| gone(del, Kind::ExternalRef, e)) {
            b.external = None;
        }
        Some(AnyRow::StructureBox(Arc::new(b)))
    })),
    // report_block
    link!(ReportBlock."form" -> Form, Forbid, None, |v, out| id(v.form, out)),
    link!(ReportBlock."section" -> Section, Forbid, None, |v, out| opt(v.section, out)),
    link!(ReportBlock."embedded.page" -> Page, Cascade, None, |v, out| opt(v.embedded.as_ref().map(|e| e.page), out)),
    // A legend list's layout page goes with it. Load-tolerant: an older build keeps `layout_page` in `extra` and may
    // delete the page, leaving the block; the block then has no layout page and lists none.
    LinkDecl {
        load_tolerant: true,
        ..link!(ReportBlock."layout_page" -> Page, Cascade, None, |v, out| opt(v.layout_page, out))
    },
    lineage_link!(ReportBlock),
    // macro_instance (doc 03 §7): the macro copy is a stored copy ID (structural forbid, as
    // `representation.symbol`), the members a kind-erased unlink, the anchor page a cascade
    link!(MacroInstance."macro" -> Macro, Forbid, None, |v, out| id(v.macro_copy, out)),
    MACRO_MEMBERS_LINK,
    link!(MacroInstance."page" -> Page, Cascade, None, |v, out| id(v.page, out)),
    // layout (doc 03 §16): the containment chain space ← enclosure ← surface ← carrier cascades; a
    // placement cannot outlive its device or function (EW-LAY-002) and keeps its carrier, so an occupied carrier
    // leaves only through `layout.carrier.delete` (doc 12 §3.6); an enclosure keeps its device; a separate surface
    // part's device may go (the surface stays without one); `placement.part` is not a link (NOT_LINKS)
    link!(LayoutSpace."location" -> StructureNode, Forbid, None, |v, out| id(v.location, out)),
    link!(Enclosure."space" -> LayoutSpace, Cascade, None, |v, out| id(v.space, out)),
    link!(Enclosure."device" -> Device, Forbid, None, |v, out| id(v.device, out)),
    link!(MountingSurface."enclosure" -> Enclosure, Cascade, None, |v, out| id(v.enclosure, out)),
    link!(MountingSurface."device" -> Device, Unlink, None, |v, out| opt(v.device, out),
    Some(|row, del| {
        let AnyRow::MountingSurface(s) = row else { return Some(row.clone()) };
        let mut s = (**s).clone();
        if s.device.is_some_and(|d| gone(del, Kind::Device, d)) {
            s.device = None;
        }
        Some(AnyRow::MountingSurface(Arc::new(s)))
    })),
    link!(Carrier."surface" -> MountingSurface, Cascade, Some(I::CarriersBySurface), |v, out| id(v.surface, out)),
    link!(Carrier."part.copy" -> Part, Forbid, None, |v, out| opt(v.part.as_ref().map(|p| p.copy), out)),
    link!(Placement."device" -> Device, Cascade, Some(I::PlacementsByDevice), |v, out| id(v.device, out)),
    link!(Placement."function" -> Function, Cascade, None, |v, out| opt(v.function, out)),
    link!(Placement."carrier.carrier" -> Carrier, Forbid, Some(I::PlacementsByCarrier), |v, out| {
        if let CarrierRef::Carrier(c) = v.carrier {
            id(c, out);
        }
    }),
    link!(Placement."carrier.surface" -> MountingSurface, Forbid, Some(I::PlacementsBySurface), |v, out| {
        if let CarrierRef::Surface(s) = v.carrier {
            id(s, out);
        }
    }),
    // a hole by hand or a cable's gland goes with its surface; its cable may go (the hole stays, doc 12 §3.9)
    link!(SurfaceFeature."surface" -> MountingSurface, Cascade, Some(I::FeaturesBySurface), |v, out| id(v.surface, out)),
    link!(SurfaceFeature."cable" -> Device, Unlink, None, |v, out| opt(v.cable, out),
    Some(|row, del| {
        let AnyRow::SurfaceFeature(f) = row else { return Some(row.clone()) };
        let mut f = (**f).clone();
        if f.cable.is_some_and(|d| gone(del, Kind::Device, d)) {
            f.cable = None;
        }
        Some(AnyRow::SurfaceFeature(Arc::new(f)))
    })),
    // committed_route (doc 12 §8.5): the way goes with its space and with its wire. Load-tolerant: an older build
    // keeps the kind verbatim and does not delete it, and this build reads a record whose wire or space is gone as
    // none; the next Route removes it. Its ends and steps are the inputs it was laid from (NOT_LINKS).
    LinkDecl {
        load_tolerant: true,
        ..link!(CommittedRoute."space" -> LayoutSpace, Cascade, None, |v, out| id(v.space, out))
    },
    LinkDecl {
        load_tolerant: true,
        ..link!(CommittedRoute."wire" -> Connection, Cascade, None, |v, out| id(v.wire, out))
    },
    // revision (`page_notes[].page` is not a link: NOT_LINKS)
    link!(Revision."withdraws" -> Revision, Forbid, None, |v, out| opt(v.withdraws, out)),
    // The exchange snapshot of a configuration project goes with it; load-tolerant, because an older
    // 0.1 build kept the kinds verbatim and could delete the configuration project (ADR-0011 amendment 6).
    LinkDecl {
        load_tolerant: true,
        ..link!(ExchangeRecord."config_project" -> PlcConfigProject, Cascade, None,
            |v, out| id(v.config_project, out))
    },
    LinkDecl {
        load_tolerant: true,
        ..link!(ForeignId."config_project" -> PlcConfigProject, Cascade, None,
            |v, out| id(v.config_project, out))
    },
    // import run: the lineage and its last run name each other, neither cascades
    link!(ImportRun."lineage" -> ImportLineage, Forbid, None, |v, out| id(v.lineage, out)),
    link!(ImportLineage."last_run" -> ImportRun, Forbid, None, |v, out| opt(v.last_run, out)),
    lineage_link!(Revision),
    // waiver: no links (it names a finding by fingerprint, which an unmatched waiver keeps naming, EW-CORE-081)
    // library copies
    link!(Form."title_block" -> Form, Forbid, None, |v, out| opt(v.item.title_block, out)),
    link!(Form."continuation" -> Form, Forbid, None, |v, out| opt(v.item.continuation, out)),
    lib_ref_link!(Symbol."fndef.item" -> Fndef, |v, out| lib_ref(&v.item.fndef, out)),
    lib_ref_link!(Part."function_template[].fndef.item" -> Fndef, |v, out| {
        for t in &v.item.function_template {
            lib_ref(&t.fndef, out);
        }
    }),
    // The symbol a part's piece is drawn with (doc 07 §2.5): the part that names it keeps it in the project.
    lib_ref_link!(Part."function_template[].symbol.item" -> Symbol, |v, out| {
        for t in &v.item.function_template {
            if let Some(s) = &t.symbol {
                lib_ref(s, out);
            }
        }
    }),
    // His own bus symbol (doc 10 §2.7): the part that names it keeps it in the project.
    lib_ref_link!(Part."bus_symbol.item" -> Symbol, |v, out| {
        if let Some(s) = &v.item.bus_symbol {
            lib_ref(s, out);
        }
    }),
    // An accessory a part declares (doc 07 §2.5): the part that names it keeps it in the project.
    lib_ref_link!(Part."accessories[].part.item" -> Part, |v, out| {
        for a in &v.item.accessories {
            lib_ref(&a.part, out);
        }
    }),
    // The mounting plate a cabinet comes with (doc 12 §2.8): the cabinet that names it keeps it in the project.
    lib_ref_link!(Part."sections.enclosure.plate.item" -> Part, |v, out| {
        if let Some(plate) = v.item.sections.enclosure.as_ref().and_then(|e| e.plate.as_ref()) {
            lib_ref(plate, out);
        }
    }),
];

/// Every ID-valued schema member that is **not** a link, as `(kind name, field path, reason)`: the members of a
/// library copy's envelope for each library kind, then the members of one kind. Each kind's own `id` is identity and
/// not listed.
pub static NOT_LINKS: LazyLock<Vec<(&str, &str, &str)>> = LazyLock::new(|| {
    Kind::ALL
        .into_iter()
        .filter(|k| matches!(k.file_rule(), FileRule::LibraryDocument(_)))
        .flat_map(|k| ENVELOPE_NOT_LINKS.map(|(field, reason)| (k.name(), field, reason)))
        .chain(OWN_NOT_LINKS.iter().copied())
        .collect()
});

/// The ID-valued members of a library copy's envelope, which no library kind links by.
const ENVELOPE_NOT_LINKS: [(&str, &str); 4] = [
    ("library_id", "library identity of the copy, not a reference"),
    ("item_id", "library identity of the copy, not a reference"),
    (
        "meta.status.deprecated.successor.library",
        "LibRef to a library item offered by update from library, never resolved to an embedded copy",
    ),
    (
        "meta.status.deprecated.successor.item",
        "LibRef to a library item offered by update from library, never resolved to an embedded copy",
    ),
];

/// The members of [`NOT_LINKS`] that belong to one kind.
const OWN_NOT_LINKS: &[(&str, &str, &str)] = &[
    (
        "import_lineage",
        "namespace",
        "the computed v5 namespace of the lineage (doc 05 §3.2a), not a record",
    ),
    (
        "import_lineage",
        "anchor.qet_project_uuid",
        "a foreign project UUID",
    ),
    (
        "import_lineage",
        "anchor.copy.of",
        "the namespace of the original lineage (`ImportLineage.namespace`), not a record ID",
    ),
    (
        "exchange_record",
        "target",
        "history: the record an exchanged object was (a device, a channel, a function); a record deleted since \
         snapshots nothing, and the next import parks its object",
    ),
    (
        "foreign_id",
        "target",
        "history: the record a foreign ID was given to; a record deleted since matches nothing",
    ),
    (
        "import_run",
        "entries[].targets[].id",
        "history: the records an import finding was about; a record deleted since names nothing",
    ),
    (
        "report_block",
        "manual.include[]",
        "a kind-erased selection; a stale ID selects nothing",
    ),
    (
        "report_block",
        "manual.exclude[]",
        "a kind-erased selection; a stale ID selects nothing",
    ),
    (
        "report_block",
        "source.sql_query.file",
        "the asset ID of a query file, not a record",
    ),
    (
        "revision",
        "page_notes[].page",
        "history: a released revision is immutable (FR-REV-009), so its notes keep naming a page that a later \
         revision deletes; a note on a page that does not exist selects nothing",
    ),
    // The typed sign-off and release record are history, like the page notes.
    (
        "revision",
        "release.approval.waivers_ack[]",
        "history: the sign-off copied at release names the waivers the checker acknowledged then; a released \
         revision is immutable (FR-REV-009)",
    ),
    (
        "revision",
        "release.changed_pages[]",
        "history: the frozen changed pages of a release keep naming a page that a later revision deletes \
         (FR-REV-009, FR-REV-022)",
    ),
    // The numbered wires and tubes of a release are read for one that was deleted and drawn again, so each of their
    // IDs names something that may be gone by design.
    (
        "revision",
        "release.tubes[].page",
        "history: the page a released tube's number was on; a page deleted since matches no tube drawn again \
         (FR-REV-009)",
    ),
    (
        "revision",
        "release.tubes[].ports[].function",
        "history: the connection points a released tube ended at; a function deleted since is the case the record \
         is kept for, and a port that names none matches no tube drawn again (FR-REV-009)",
    ),
    (
        "revision",
        "release.wires[].ends[].function",
        "history: the two ends a released wire had; a function deleted since is the case the record is kept \
         for, and an end that names none matches no wire drawn again (FR-REV-009)",
    ),
    (
        "revision",
        "release.wires[].page",
        "history: the page a released wire was on; a page deleted since matches no wire drawn again \
         (FR-REV-009)",
    ),
    (
        "revision",
        "release.wires[].wire",
        "history: the ID the wire had at the release; the wire deleted since is the case the record is kept \
         for (FR-REV-009)",
    ),
    (
        "revision",
        "sign_off.waivers_ack[]",
        "history: the waivers the checker acknowledged; removing one changes `waivers.jsonl`, so the content \
         digest and the sign-off no longer match (doc 15 §5.4)",
    ),
    (
        "part",
        "manufacturer.library",
        "LibRef to a manufacturer item; its resolution to the embedded manufacturer copy is the library embedding's",
    ),
    (
        "part",
        "manufacturer.item",
        "LibRef to a manufacturer item; its resolution to the embedded manufacturer copy is the library embedding's",
    ),
    (
        "part",
        "alternatives[].part.library",
        "LibRef to an alternative part offered from the library (FR-PRT-004), never resolved to an embedded copy",
    ),
    (
        "part",
        "alternatives[].part.item",
        "LibRef to an alternative part offered from the library (FR-PRT-004), never resolved to an embedded copy",
    ),
    (
        "part",
        "accessories[].part.library",
        "the library half of the LibRef link part.accessories[].part.item (the copy ID is v5(NS_LIBCOPY, library ‖ item))",
    ),
    (
        "part",
        "configured.components[].part.library",
        "LibRef to a component part of a configured product (FR-PRT-006), resolved by the library, not in the project",
    ),
    (
        "part",
        "configured.components[].part.item",
        "LibRef to a component part of a configured product (FR-PRT-006), resolved by the library, not in the project",
    ),
    (
        "part",
        "macros[].macro.library",
        "LibRef to a macro offered with the part (FR-PRT-027), resolved by the library, not in the project",
    ),
    (
        "part",
        "macros[].macro.item",
        "LibRef to a macro offered with the part (FR-PRT-027), resolved by the library, not in the project",
    ),
    (
        "part",
        "sections.enclosure.plate.library",
        "LibRef to an enclosure's mounting plate part, resolved by the library, not in the project",
    ),
    (
        "enclosure",
        "section.plate.library",
        "never written: a cabinet's own section holds no plate (the plate surface's device holds it, doc 12 §2.8)",
    ),
    (
        "enclosure",
        "section.plate.item",
        "never written: a cabinet's own section holds no plate (the plate surface's device holds it, doc 12 §2.8)",
    ),
    (
        "part",
        "function_template[].fndef.library",
        "the library half of the LibRef link part.function_template[].fndef.item (the copy ID is v5(NS_LIBCOPY, library ‖ item))",
    ),
    (
        "part",
        "as_read.pieces[].fndef.library",
        "LibRef a part remembers of its maker's file (doc 14 §5.2.3): compared, never resolved to an embedded copy; the piece it was taken as may be gone",
    ),
    (
        "part",
        "as_read.pieces[].fndef.item",
        "LibRef a part remembers of its maker's file (doc 14 §5.2.3): compared, never resolved to an embedded copy; the piece it was taken as may be gone",
    ),
    (
        "part",
        "function_template[].symbol.library",
        "the library half of the LibRef link part.function_template[].symbol.item (the copy ID is v5(NS_LIBCOPY, library ‖ item))",
    ),
    (
        "part",
        "bus_symbol.library",
        "the library half of the LibRef link part.bus_symbol.item (the copy ID is v5(NS_LIBCOPY, library ‖ item))",
    ),
    (
        "symbol",
        "fndef.library",
        "the library half of the LibRef link symbol.fndef.item (the copy ID is v5(NS_LIBCOPY, library ‖ item))",
    ),
    (
        "macro",
        "variables[].bindings[].record",
        "a fragment-local ID of the macro's own fragment (doc 07 §4.6), not a record of the project",
    ),
    (
        "macro",
        "groups[].members[]",
        "fragment-local IDs of the macro's own fragment (doc 07 §4.6), not records of the project",
    ),
    (
        "macro_instance",
        "members[][0]",
        "the fragment-local ID of a member in the macro's fragment; the created record is `members[][1]`",
    ),
    (
        "placement",
        "part.copy",
        "the part use a placement realises (no delete policy): a placement whose part use left its          device keeps naming the copy, which EW-LAY-003 reports and `part.assign` replace follows (D7); the copy          itself is kept alive by the device's part uses, never by the placement",
    ),
    (
        "committed_route",
        "ends[].cp[0]",
        "the inputs a way was laid from, compared as they are now (ADR-0003 amendment 4): a pin that is gone stales \
         the way, it never deletes it",
    ),
    (
        "committed_route",
        "ends[].surface",
        "the inputs a way was laid from, compared as they are now (ADR-0003 amendment 4): a surface that is gone \
         stales the way, it never deletes it",
    ),
    (
        "committed_route",
        "way[].duct.carrier",
        "the inputs a way was laid from, compared as they are now (ADR-0003 amendment 4): a duct that is gone stales \
         the way, it never deletes it",
    ),
    (
        "committed_route",
        "way[].door",
        "the inputs a way was laid from, compared as they are now (ADR-0003 amendment 4): a door that is gone stales \
         the way, it never deletes it",
    ),
    (
        "project",
        "basic_project.id",
        "the ID of the basic project this project was created from (D14), another project, not a record",
    ),
    // An estimate's locations are no link: every policy leaves no referrer of a removed record (forbid refuses the
    // delete, unlink drops the row), and the design keeps the row (doc 11 §2.4). A merge of locations (and a delete
    // that reassigns) moves them itself: `move_estimates` in ew-commands' `structure.rs`.
    (
        "project",
        "settings.fluid.estimates[].a",
        "a location of an estimate (doc 11 §2.4): a location removed leaves the row as it was, which matches no tube \
         and reads \"(location removed)\" in Fluid settings… for the person to delete; nothing looks an estimate up \
         by its location, so no index",
    ),
    (
        "project",
        "settings.fluid.estimates[].b",
        "the other location of an estimate, as `settings.fluid.estimates[].a`",
    ),
];

/// The links whose target is `kind`, with their positions: a kind-erased link is listed for each of its kinds.
pub(crate) fn links_to(kind: Kind) -> impl Iterator<Item = (LinkId, &'static LinkDecl)> {
    LINKS
        .iter()
        .enumerate()
        .filter(move |(_, l)| l.to == kind || l.kind_erased.contains(&kind))
}

/// The links held by records of `kind`, with their positions.
pub(crate) fn links_from(kind: Kind) -> impl Iterator<Item = (LinkId, &'static LinkDecl)> {
    LINKS.iter().enumerate().filter(move |(_, l)| l.from == kind)
}
