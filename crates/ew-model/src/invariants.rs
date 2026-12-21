// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The structural invariants of ADR-0009 decision 2, evaluated on the candidate snapshot at the end of a
//! batch, limited to the touched keys and their index neighbours (decision 1), or on every record for the
//! integrity check (decision 5), and the model's one delete-time rule (EW-INV-021, ADR-0009 amendment 7),
//! evaluated by [`Model::apply_with`] only. The catalogue with its tests is `ew-model/invariants.md`.

use std::collections::{BTreeMap, BTreeSet};

use ew_ids::Id;
use ew_schema::{
    AnyId, Connection, ConnectionKind, Device, Discipline, Endpoint, FnDef, FnRole, Function, FunctionKind,
    Junction, Kind, Open, PageItem, PageItemKind, Representation, Revision, RevisionState, Section, Slot,
    StructureNode, template_entry_of_function,
};

use crate::entity::{AnyKey, AnyRow, get_row, table_keys, typed};
use crate::error::{KeyFmt, ModelError};
use crate::index::EndpointKey;
use crate::links::{LINKS, Policy, links_from, links_to};
use crate::model::Model;

/// The class of a catalogue rule. `ew-model` holds the structural class and one delete-time rule; the
/// configurable prevent rules live in rule packs (ADR-0019) and reach `apply_with` through
/// [`crate::PreventHook`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RuleClass {
    /// Holds in every committed state; always on. A violation rejects the batch, on every path
    /// ([`Model::apply_history`] and [`Model::apply_with`]), and the integrity check of a loaded project
    /// reports it.
    Structural,
    /// A prevent rule of the model about a removal, not about a state (ADR-0009 amendment 7): an edit may
    /// not remove what the rule protects, but a state without it is valid. Evaluated on the edit path
    /// ([`Model::apply_with`], and by the delete plan before the batch is built), always strict, never by
    /// the history path ([`Model::apply_history`]: undo and redo skip prevent rules, ARCH §5.3) and never
    /// by the integrity check.
    DeleteTime,
}

/// One rule of the catalogue: a structural invariant or the delete-time rule.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Rule {
    /// The stable ID.
    pub id: &'static str,
    /// The class.
    pub class: RuleClass,
    /// The statement.
    pub statement: &'static str,
}

/// EW-INV-001: references resolve.
pub const REFS_RESOLVE: &str = "EW-INV-001";
/// EW-INV-002: one main function per device.
pub const ONE_MAIN_FUNCTION: &str = "EW-INV-002";
/// EW-INV-003: `Function.device` is `None` if and only if the kind is `Ip`.
pub const DEVICE_IFF_NOT_IP: &str = "EW-INV-003";
/// CI-01: connection endpoints exist and differ.
pub const ENDPOINTS_DIFFER: &str = "CI-01";
/// EW-INV-004: a representation's functions belong to one device.
pub const REP_ONE_DEVICE: &str = "EW-INV-004";
/// EW-INV-005: each symbol CP maps to at most one function CP.
pub const PIN_MAP_UNIQUE: &str = "EW-INV-005";
/// CI-04: a junction's sequence lists exactly the connections ending at it.
pub const JUNCTION_SEQUENCE: &str = "CI-04";
/// EW-INV-006: a conductor's cable has the cable aspect.
pub const CONDUCTOR_CABLE: &str = "EW-INV-006";
/// EW-INV-007: a terminal's strip has the strip aspect.
pub const TERMINAL_STRIP: &str = "EW-INV-007";
/// EW-INV-008: structure parent chains are acyclic.
pub const STRUCTURE_ACYCLIC: &str = "EW-INV-008";
/// EW-INV-009: device parent chains are acyclic (assembly graph).
pub const DEVICE_ACYCLIC: &str = "EW-INV-009";
/// EW-INV-010: the terminal, strip and cable aspects exclude each other.
pub const EXCLUSIVE_ASPECTS: &str = "EW-INV-010";
/// EW-INV-011: a structure node's parent has the same aspect.
pub const STRUCTURE_SAME_ASPECT: &str = "EW-INV-011";
/// EW-INV-012: a `Report` page is never stored.
pub const NO_STORED_REPORT_PAGE: &str = "EW-INV-012";
/// EW-INV-013: an interruption-point function has exactly one representation.
pub const IP_ONE_REPRESENTATION: &str = "EW-INV-013";
/// EW-INV-014: a page-oriented report block that is no legend list has a first folio.
pub const REPORT_BLOCK_FOLIO: &str = "EW-INV-014";
/// EW-INV-015: the device inheritance graph (terminal → strip, device → parent, mounted sensor → actuator) is acyclic.
pub const INHERITANCE_ACYCLIC: &str = "EW-INV-015";
/// EW-INV-016: at most one revision is open.
pub const ONE_OPEN_REVISION: &str = "EW-INV-016";
/// EW-INV-017: revision labels are unique among the revisions that are not withdrawal records.
pub const REVISION_LABEL_UNIQUE: &str = "EW-INV-017";
/// EW-INV-018: a revision's checker is not its author.
pub const REVISION_FOUR_EYES: &str = "EW-INV-018";
/// EW-INV-019: a revision notes each page at most once.
pub const REVISION_PAGE_NOTE_UNIQUE: &str = "EW-INV-019";
/// EW-INV-020: a released or withdrawn revision is not updated.
pub const REVISION_IMMUTABLE: &str = "EW-INV-020";
/// EW-INV-021 (delete-time): an edit does not remove an embedded library copy that a record names through a
/// `LibRef` link.
pub const LIB_REF_KEEP_ALIVE: &str = "EW-INV-021";
/// EW-INV-022: the page of a page item or a structure box exists (ADR-0009 amendment 8).
pub const ITEM_PAGE_EXISTS: &str = "EW-INV-022";
/// EW-INV-023: every connection a wire marker lists exists and lies on the marker's page
/// (ADR-0009 amendment 8).
pub const MARKER_CONNECTIONS: &str = "EW-INV-023";
/// EW-INV-024: a fluid line joins fluid ports of one medium family only, and no other line ends at a fluid port
/// (ADR-0009 amendment 9).
pub const FLUID_LINES: &str = "EW-INV-024";
/// EW-INV-025 (FI-06, doc 11 §4.1): a `drives` link targets neither its own device nor an ancestor of it; judged on
/// the edit path only.
pub const DRIVES_TARGET: &str = "EW-INV-025";
/// EW-INV-026: every slot of a section's structure names a structure node of that slot's aspect.
pub const SECTION_STRUCTURE_ASPECT: &str = "EW-INV-026";
/// EW-INV-027 (doc 12 §2.3): the part uses of a device are told apart: no two carry one added-part number, and no two
/// without a number use one part copy.
pub const PART_USES_APART: &str = "EW-INV-027";

/// The catalogue in evaluation order: the structural invariants, then the delete-time rule.
pub static RULES: &[Rule] = &[
    Rule {
        id: REFS_RESOLVE,
        class: RuleClass::Structural,
        statement: "Every link field of a record names an existing record of its target kind, and a removed record \
                    has no referrer left; a referrer through a forbid link makes the removal Referenced. A LibRef \
                    link names nothing while its copy is not embedded, so it is not part of either half (its \
                    keep-alive is the delete-time rule EW-INV-021). A load-tolerant link's missing target is judged \
                    on the edit path only, for the targets a batch adds (an older build did not enforce it)",
    },
    Rule {
        id: ONE_MAIN_FUNCTION,
        class: RuleClass::Structural,
        statement: "A device that has functions has exactly one of role Main (a device without functions is allowed \
                    in v0)",
    },
    Rule {
        id: DEVICE_IFF_NOT_IP,
        class: RuleClass::Structural,
        statement: "Function.device is None if and only if the function's kind is Ip",
    },
    Rule {
        id: ENDPOINTS_DIFFER,
        class: RuleClass::Structural,
        statement: "Both endpoints of a connection exist (through EW-INV-001) and differ",
    },
    Rule {
        id: REP_ONE_DEVICE,
        class: RuleClass::Structural,
        statement: "The functions of a representation exist (through EW-INV-001) and belong to one device; \
                    interruption-point functions are excepted",
    },
    Rule {
        id: PIN_MAP_UNIQUE,
        class: RuleClass::Structural,
        statement: "Each symbol CP appears at most once in a representation's pin map",
    },
    Rule {
        id: JUNCTION_SEQUENCE,
        class: RuleClass::Structural,
        statement: "Every connection ending at a junction is in its sequence exactly once, and every sequence entry \
                    is a connection ending at it",
    },
    Rule {
        id: CONDUCTOR_CABLE,
        class: RuleClass::Structural,
        statement: "The cable of a conductor is a device with the cable aspect",
    },
    Rule {
        id: TERMINAL_STRIP,
        class: RuleClass::Structural,
        statement: "The strip of a terminal is a device with the strip aspect",
    },
    Rule {
        id: STRUCTURE_ACYCLIC,
        class: RuleClass::Structural,
        statement: "Structure node parent chains are acyclic",
    },
    Rule {
        id: DEVICE_ACYCLIC,
        class: RuleClass::Structural,
        statement: "Device parent chains are acyclic (the assembly graph)",
    },
    Rule {
        id: EXCLUSIVE_ASPECTS,
        class: RuleClass::Structural,
        statement: "A device carries at most one of the terminal, strip and cable aspects (a terminal is neither a                     strip nor a cable; a strip is neither a terminal nor a cable)",
    },
    Rule {
        id: STRUCTURE_SAME_ASPECT,
        class: RuleClass::Structural,
        statement: "The parent of a structure node has the same aspect",
    },
    Rule {
        id: NO_STORED_REPORT_PAGE,
        class: RuleClass::Structural,
        statement: "A page of kind Report is never stored; report pages are generated from report blocks",
    },
    Rule {
        id: IP_ONE_REPRESENTATION,
        class: RuleClass::Structural,
        statement: "A function of kind Ip has exactly one representation, which owns it: the function lives in the                     page of that representation and is removed with it",
    },
    Rule {
        id: REPORT_BLOCK_FOLIO,
        class: RuleClass::Structural,
        statement: "A page-oriented report block (one without embedded) that is no legend list (one without \
                    layout_page) has a first_folio; a legend list's pages are numbered after its layout page",
    },
    Rule {
        id: INHERITANCE_ACYCLIC,
        class: RuleClass::Structural,
        statement: "The device inheritance graph is acyclic: its edges are terminal to strip (the terminal aspect's \
                    strip) and device to parent, the edges along which designations and structure are inherited, and \
                    sensor to the actuator it is mounted on, along which structure is inherited (judged on edits only)",
    },
    Rule {
        id: ONE_OPEN_REVISION,
        class: RuleClass::Structural,
        statement: "At most one revision is in state Open: the one that collects the current edits",
    },
    Rule {
        id: REVISION_LABEL_UNIQUE,
        class: RuleClass::Structural,
        statement: "Revision labels are unique among the revisions that are not in state Withdrawn: a label names \
                    one revision, its archive and its tag",
    },
    Rule {
        id: REVISION_FOUR_EYES,
        class: RuleClass::Structural,
        statement: "A revision's checker, when set, is not its author (four eyes)",
    },
    Rule {
        id: REVISION_PAGE_NOTE_UNIQUE,
        class: RuleClass::Structural,
        statement: "The page notes of a revision name each page at most once",
    },
    Rule {
        id: REVISION_IMMUTABLE,
        class: RuleClass::Structural,
        statement: "A revision that was Released or Withdrawn before the batch is not updated; it may be removed \
                    (the undo of its creation), and an open revision may become Released",
    },
    Rule {
        id: ITEM_PAGE_EXISTS,
        class: RuleClass::Structural,
        statement: "The page of a page item or a structure box exists: the cascade links page_item.page and \
                    structure_box.page, reported through EW-INV-001; Model::delete_plan deletes a page's items and \
                    boxes with it (FR-PAG-025)",
    },
    Rule {
        id: MARKER_CONNECTIONS,
        class: RuleClass::Structural,
        statement: "Every connection a wire marker lists exists (through EW-INV-001) and lies on the marker's page. \
                    The edit path judges \
                    the entries a batch adds to a marker's list and the markers of a connection whose page a batch \
                    changes; a deleted connection leaves the list (unlink) and a marker left empty is deleted in \
                    the same plan. A loaded file's stale entry is a load finding, not a violation (ADR-0009 \
                    amendment 8), so neither the integrity check nor the history path judges the lists",
    },
    Rule {
        id: FLUID_LINES,
        class: RuleClass::Structural,
        statement: "A fluid connection ends at fluid CPs of one medium family (pneumatic and vacuum together, \
                    hydraulic alone) or at junctions whose every connection is fluid; no other connection except \
                    an overview connection ends at a fluid CP. A connection or a CP discipline of a newer format \
                    is exempt",
    },
    Rule {
        id: DRIVES_TARGET,
        class: RuleClass::Structural,
        statement: "A drives link targets neither the device it comes from nor an ancestor of that device (FI-06: a \
                    valve never drives its module or valve terminal). An older 0.1 build did not enforce it, so a \
                    loaded file is not judged: only the links an edit adds or changes and the links whose device or \
                    an ancestor of it an edit changes, and of those only a link that kept the rule before the edit",
    },
    Rule {
        id: SECTION_STRUCTURE_ASPECT,
        class: RuleClass::Structural,
        statement: "Every slot of a section's structure names a structure node of that slot's aspect",
    },
    Rule {
        id: PART_USES_APART,
        class: RuleClass::Structural,
        statement: "The part uses of a device are told apart by their part copy and their added-part number: no two \
                    carry one number, and no two without a number use one copy. An older build did not enforce it, \
                    so a loaded file is not judged: the step on open numbers what it holds, and the edit path \
                    judges the devices an edit touches",
    },
    Rule {
        id: LIB_REF_KEEP_ALIVE,
        class: RuleClass::DeleteTime,
        statement: "An edit does not remove an embedded library copy that a record still names through a LibRef \
                    link (the removal is Referenced); undo and redo may, because a LibRef to a copy that is not \
                    embedded names nothing and is valid",
    },
];

/// The keys to evaluate and the rows they had before the batch.
#[derive(Default)]
pub(crate) struct Scope {
    /// Every key the batch put, or every key of the model for the integrity check.
    pub(crate) keys: BTreeSet<AnyKey>,
    /// The row of each touched key before the batch (`None`: it did not exist).
    pub(crate) before: BTreeMap<AnyKey, Option<AnyRow>>,
    /// The batch is an edit ([`Model::apply_with`]): the rules that judge what an edit adds (EW-INV-023) run.
    pub(crate) edit: bool,
}

impl Scope {
    /// Records a put; the first `before` of a key wins.
    pub(crate) fn touch(&mut self, key: AnyKey, before: Option<AnyRow>) {
        self.keys.insert(key);
        self.before.entry(key).or_insert(before);
    }

    /// Every key of the model.
    pub(crate) fn full(model: &Model) -> Scope {
        let mut keys: BTreeSet<AnyKey> = table_keys(model).into_iter().collect();
        keys.insert((Kind::Project, model.project.value.id.cast()));
        Scope {
            keys,
            before: BTreeMap::new(),
            edit: false,
        }
    }

    fn of_kind(&self, kind: Kind) -> impl Iterator<Item = &AnyKey> + '_ {
        self.keys
            .range((kind, Id::from_uuid(ew_ids::Uuid::nil()))..)
            .take_while(move |k| k.0 == kind)
    }

    fn before_of<T: crate::Entity>(&self, key: &AnyKey) -> Option<&std::sync::Arc<T>> {
        self.before
            .get(key)
            .and_then(Option::as_ref)
            .and_then(|r| r.get::<T>())
    }
}

fn violation(id: &'static str, message: String, keys: Vec<AnyKey>) -> ModelError {
    ModelError::Invariant { id, message, keys }
}

fn key_of<T>(kind: Kind, id: Id<T>) -> AnyKey {
    (kind, id.cast())
}

/// Evaluates the catalogue in [`RULES`] order; the first violation is the error.
pub(crate) fn check(m: &Model, scope: &Scope) -> Result<(), ModelError> {
    rules(m, scope, &mut Violations(None))
}

/// Every violation of the catalogue, in [`RULES`] order and then the order each rule finds them, the first being
/// [`check`]'s error: a rule reports each record at fault, EW-INV-024 the first fault of each connection.
pub(crate) fn check_all(m: &Model, scope: &Scope) -> Vec<ModelError> {
    let mut out = Violations(Some(Vec::new()));
    let kept = rules(m, scope, &mut out);
    debug_assert!(kept.is_ok(), "a rule keeping every violation returns none");
    out.0.unwrap_or_default()
}

/// The first of `violations`, every violation of a model's integrity check, that a dropped library copy does not
/// explain, `None` when it explains them all: an EW-INV-001 whose keys include a copy in
/// `dropped` (the library copies a load could not read), or a violation whose keys include a record that refers to
/// such a copy, the first key of that EW-INV-001 (EW-INV-024 on a fluid line ending at a function whose definition
/// copy was dropped). The load ([`Model::from_records_missing`]) and the open-path fuzz oracle judge by it; no rule
/// changes its meaning.
pub fn unexplained_by_dropped_copies<'a>(
    violations: &'a [ModelError],
    dropped: &BTreeSet<AnyKey>,
) -> Option<&'a ModelError> {
    let names_dropped = |v: &ModelError| {
        matches!(
            v,
            ModelError::Invariant { id: REFS_RESOLVE, keys, .. } if keys.iter().any(|k| dropped.contains(k))
        )
    };
    // EW-INV-001 lists the referrer first, then the missing copy.
    let referrers: BTreeSet<AnyKey> = violations
        .iter()
        .filter(|v| names_dropped(v))
        .filter_map(|v| match v {
            ModelError::Invariant { keys, .. } => keys.first().copied(),
            _ => None,
        })
        .collect();
    violations.iter().find(|v| {
        !(names_dropped(v)
            || matches!(v, ModelError::Invariant { keys, .. } if keys.iter().any(|k| referrers.contains(k))))
    })
}

/// Where a rule puts a violation: with `None` the first ends the check, else every one is kept.
pub(crate) struct Violations(Option<Vec<ModelError>>);

impl Violations {
    fn report(&mut self, e: ModelError) -> Result<(), ModelError> {
        match &mut self.0 {
            Some(all) => {
                all.push(e);
                Ok(())
            }
            None => Err(e),
        }
    }
}

fn rules(m: &Model, scope: &Scope, out: &mut Violations) -> Result<(), ModelError> {
    refs_resolve(m, scope, out)?;
    one_main_function(m, scope, out)?;
    device_iff_not_ip(m, scope, out)?;
    endpoints_differ(m, scope, out)?;
    rep_one_device(m, scope, out)?;
    pin_map_unique(m, scope, out)?;
    junction_sequence(m, scope, out)?;
    conductor_cable(m, scope, out)?;
    terminal_strip(m, scope, out)?;
    structure_acyclic(m, scope, out)?;
    device_acyclic(m, scope, out)?;
    exclusive_aspects(m, scope, out)?;
    structure_same_aspect(m, scope, out)?;
    no_stored_report_page(m, scope, out)?;
    ip_one_representation(m, scope, out)?;
    report_block_folio(m, scope, out)?;
    inheritance_acyclic(m, scope, out)?;
    mounts_acyclic(m, scope, out)?;
    one_open_revision(m, scope, out)?;
    revision_label_unique(m, scope, out)?;
    revision_four_eyes(m, scope, out)?;
    revision_page_note_unique(m, scope, out)?;
    revision_immutable(m, scope, out)?;
    // EW-INV-022 is the page links' half of EW-INV-001 (above).
    marker_connections(m, scope, out)?;
    fluid_lines(m, scope, out)?;
    drives_target(m, scope, out)?;
    section_structure_aspect(m, scope, out)?;
    part_uses_apart(m, scope, out)
}

/// EW-INV-027, on the edit path only (see [`PART_USES_APART`]): every touched device, its part uses by copy and
/// added-part number.
fn part_uses_apart(m: &Model, scope: &Scope, out: &mut Violations) -> Result<(), ModelError> {
    if !scope.edit {
        return Ok(());
    }
    for key in scope.of_kind(Kind::Device) {
        let Some(d) = m.devices.get(&typed(key)) else {
            continue;
        };
        let mut seen = BTreeSet::new();
        let twice = d.parts.iter().find(|u| !seen.insert(u.added.ok_or(u.part.copy)));
        if let Some(u) = twice {
            let what = match u.added {
                Some(n) => format!("two part uses with the added-part number {n}"),
                None => format!("two part uses of the copy {} without a number", u.part.copy),
            };
            out.report(violation(
                PART_USES_APART,
                format!("device {} has {what}", d.id),
                vec![*key],
            ))?;
        }
    }
    Ok(())
}

/// EW-INV-025, on the edit path only (see [`DRIVES_TARGET`]): a `drives` link the batch touches, or one whose device
/// chain (its device and that device's ancestors) holds a device the batch touches, since a move changes the
/// ancestors of the moved device's descendants. A link that already broke the rule before the batch is a loaded
/// file's (an older build did not enforce it) and is skipped, as EW-INV-023 skips a stale entry.
fn drives_target(m: &Model, scope: &Scope, out: &mut Violations) -> Result<(), ModelError> {
    if !scope.edit {
        return Ok(());
    }
    let touched_link = |l: Id<ew_schema::DeviceLink>| scope.keys.contains(&key_of(Kind::DeviceLink, l));
    let links: Vec<Id<ew_schema::DeviceLink>> = if scope.of_kind(Kind::Device).next().is_some() {
        m.device_links.ids().collect()
    } else {
        scope.of_kind(Kind::DeviceLink).map(typed).collect()
    };
    let parent_now = |d: Id<Device>| m.devices.get(&d).and_then(|x| x.parent);
    let parent_before = |d: Id<Device>| match scope.before.get(&key_of(Kind::Device, d)) {
        Some(row) => row
            .as_ref()
            .and_then(|r| r.get::<Device>())
            .and_then(|x| x.parent),
        None => parent_now(d),
    };
    for l in &links {
        let Some(link) = m.device_links.get(l) else {
            continue;
        };
        if link.kind != ew_schema::DeviceLinkKind::Drives {
            continue;
        }
        let chain = device_chain(link.from, parent_now);
        let judged = touched_link(*l)
            || chain
                .iter()
                .any(|d| scope.keys.contains(&key_of(Kind::Device, *d)));
        if !judged || !chain.contains(&link.to) {
            continue;
        }
        let broke_before = match scope.before.get(&key_of(Kind::DeviceLink, *l)) {
            Some(row) => row
                .as_ref()
                .and_then(|r| r.get::<ew_schema::DeviceLink>())
                .is_some_and(|b| {
                    b.kind == ew_schema::DeviceLinkKind::Drives
                        && device_chain(b.from, parent_before).contains(&b.to)
                }),
            None => device_chain(link.from, parent_before).contains(&link.to),
        };
        if broke_before {
            continue;
        }
        out.report(violation(
            DRIVES_TARGET,
            format!(
                "drives link {} from device {} targets the device or an ancestor of it",
                l, link.from
            ),
            vec![key_of(Kind::DeviceLink, *l), key_of(Kind::Device, link.to)],
        ))?;
    }
    Ok(())
}

/// `from` and its ancestors by `parent`, stopping at a parent cycle (EW-INV-009's).
fn device_chain(from: Id<Device>, parent: impl Fn(Id<Device>) -> Option<Id<Device>>) -> Vec<Id<Device>> {
    let mut chain: Vec<Id<Device>> = Vec::new();
    let mut at = Some(from);
    while let Some(d) = at {
        if chain.contains(&d) {
            break;
        }
        chain.push(d);
        at = parent(d);
    }
    chain
}

/// EW-INV-001 with the forbid policy.
///
/// A `LibRef` link ([`crate::LinkDecl::lib_ref`]) takes part in neither half: its missing target is not
/// dangling (NFR-REL-11), so neither is a referrer left behind by the removal of its copy. Its keep-alive is
/// the delete-time rule EW-INV-021 ([`check_delete_time`]), which the history path does not evaluate: the undo
/// of `library.embed` restores the state before the embedding, where the `LibRef` named nothing.
///
/// A kind-erased link ([`crate::LinkDecl::kind_erased`], `macro_instance.members[][1]`) resolves when a record of
/// any of its kinds has the ID; its removal half is the ordinary one, for each of the kinds.
///
/// A load-tolerant link ([`crate::LinkDecl::load_tolerant`]) is judged on the edit path only, for the targets the
/// batch adds to the record: a target the record named before the batch is a load finding, so an edit that keeps it
/// commits, but no writer (a command, a paste, a macro, an import, a script) commits a new missing one.
fn refs_resolve(m: &Model, scope: &Scope, out: &mut Violations) -> Result<(), ModelError> {
    for key in &scope.keys {
        match get_row(m, key) {
            Some(row) => {
                for (_, link) in links_from(key.0) {
                    if link.lib_ref || (link.load_tolerant && !scope.edit) {
                        continue;
                    }
                    // A load-tolerant link: an edit's added targets only, a loaded file's stale one is a load finding.
                    let kept: BTreeSet<AnyId> = match scope.before.get(key) {
                        Some(Some(b)) if link.load_tolerant => {
                            link.targets_of(b).into_iter().map(|t| t.id()).collect()
                        }
                        _ => BTreeSet::new(),
                    };
                    for t in link
                        .targets_of(&row)
                        .into_iter()
                        .filter(|t| !kept.contains(&t.id()))
                    {
                        let target = (link.to, t.id());
                        let present = if link.kind_erased.is_empty() {
                            get_row(m, &target).is_some()
                        } else {
                            link.kind_erased
                                .iter()
                                .any(|k| get_row(m, &(*k, t.id())).is_some())
                        };
                        if !present {
                            out.report(violation(
                                REFS_RESOLVE,
                                format!(
                                    "{} of {} names missing {}",
                                    link.path(),
                                    KeyFmt(key),
                                    KeyFmt(&target)
                                ),
                                vec![*key, target],
                            ))?;
                        }
                    }
                }
            }
            None => {
                for (lid, link) in links_to(key.0).filter(|(_, l)| !l.lib_ref) {
                    if let Some(src) = m.referrers_via(lid, key).first() {
                        let referrer = (link.from, *src);
                        out.report(if link.policy == Policy::Forbid {
                            ModelError::Referenced {
                                link: LINKS[lid].path(),
                                target: *key,
                                referrer,
                            }
                        } else {
                            violation(
                                REFS_RESOLVE,
                                format!(
                                    "{} was removed but {} still names it through {} (policy {:?}: include the delete \
                                     plan)",
                                    KeyFmt(key),
                                    KeyFmt(&referrer),
                                    link.path(),
                                    link.policy
                                ),
                                vec![referrer, *key],
                            )
                        })?;
                    }
                }
            }
        }
    }
    Ok(())
}

/// Evaluates the delete-time rules of the catalogue (class [`RuleClass::DeleteTime`]) on the candidate of an
/// edit: [`Model::apply_with`] calls it after [`check`]; [`Model::apply_history`] (the history path) and the
/// integrity check never do.
pub(crate) fn check_delete_time(m: &Model, scope: &Scope) -> Result<(), ModelError> {
    lib_ref_keep_alive(m, scope)
}

/// EW-INV-021: every record the batch removed (it existed before the batch and does not exist after it) has no
/// referrer left in the candidate through a `LibRef` link. The first one, in key order, then link order, then
/// referrer order, is the error: [`ModelError::Referenced`], the same refusal as the delete plan's
/// (`Model::delete_plan`), which reports it before a delete command builds its batch.
fn lib_ref_keep_alive(m: &Model, scope: &Scope) -> Result<(), ModelError> {
    for key in &scope.keys {
        let removed = matches!(scope.before.get(key), Some(Some(_))) && get_row(m, key).is_none();
        if !removed {
            continue;
        }
        for (lid, link) in links_to(key.0).filter(|(_, l)| l.lib_ref) {
            if let Some(src) = m.referrers_via(lid, key).first() {
                return Err(ModelError::Referenced {
                    link: link.path(),
                    target: *key,
                    referrer: (link.from, *src),
                });
            }
        }
    }
    Ok(())
}

/// EW-INV-002: touched devices and the old and new devices of touched functions.
fn one_main_function(m: &Model, scope: &Scope, out: &mut Violations) -> Result<(), ModelError> {
    let mut devices: BTreeSet<Id<Device>> = scope.of_kind(Kind::Device).map(typed).collect();
    for key in scope.of_kind(Kind::Function) {
        let id: Id<Function> = typed(key);
        devices.extend(scope.before_of::<Function>(key).and_then(|f| f.device));
        devices.extend(m.functions.get(&id).and_then(|f| f.device));
    }
    for d in devices {
        if !m.devices.contains(&d) {
            continue;
        }
        let fns: Vec<Id<Function>> = m.idx.functions_by_device.get(&d).copied().collect();
        if fns.is_empty() {
            continue;
        }
        let mains = fns
            .iter()
            .filter(|f| m.functions.get(f).is_some_and(|f| f.role == FnRole::Main))
            .count();
        if mains != 1 {
            let mut keys = vec![key_of(Kind::Device, d)];
            keys.extend(fns.iter().map(|f| key_of(Kind::Function, *f)));
            out.report(violation(
                ONE_MAIN_FUNCTION,
                format!(
                    "device {} has {mains} main functions among {} (exactly one required)",
                    d,
                    fns.len()
                ),
                keys,
            ))?;
        }
    }
    Ok(())
}

/// EW-INV-003: touched functions.
fn device_iff_not_ip(m: &Model, scope: &Scope, out: &mut Violations) -> Result<(), ModelError> {
    for key in scope.of_kind(Kind::Function) {
        if let Some(f) = m.functions.get(&typed(key)) {
            let ip = matches!(f.kind, FunctionKind::Ip(_));
            if f.device.is_none() != ip {
                let message = if ip {
                    format!("interruption-point function {} has a device", f.id)
                } else {
                    format!("function {} has no device but is not an interruption point", f.id)
                };
                out.report(violation(DEVICE_IFF_NOT_IP, message, vec![*key]))?;
            }
        }
    }
    Ok(())
}

/// CI-01: touched connections (existence is EW-INV-001's).
fn endpoints_differ(m: &Model, scope: &Scope, out: &mut Violations) -> Result<(), ModelError> {
    for key in scope.of_kind(Kind::Connection) {
        if let Some(c) = m.connections.get(&typed::<Connection>(key)) {
            if c.a == c.b {
                out.report(violation(
                    ENDPOINTS_DIFFER,
                    format!("connection {} starts and ends at the same endpoint", c.id),
                    vec![*key],
                ))?;
            }
        }
    }
    Ok(())
}

/// EW-INV-004: touched representations and the representations of touched functions.
fn rep_one_device(m: &Model, scope: &Scope, out: &mut Violations) -> Result<(), ModelError> {
    let mut reps: BTreeSet<Id<Representation>> = scope.of_kind(Kind::Representation).map(typed).collect();
    for key in scope.of_kind(Kind::Function) {
        reps.extend(m.idx.reps_by_function.get(&typed(key)).copied());
    }
    for r in reps {
        let Some(rep) = m.reps.get(&r) else { continue };
        let devices: BTreeSet<Id<Device>> = rep
            .functions
            .iter()
            .filter_map(|f| m.functions.get(f))
            .filter(|f| !matches!(f.kind, FunctionKind::Ip(_)))
            .filter_map(|f| f.device)
            .collect();
        if devices.len() > 1 {
            let mut keys = vec![key_of(Kind::Representation, r)];
            keys.extend(devices.iter().map(|d| key_of(Kind::Device, *d)));
            out.report(violation(
                REP_ONE_DEVICE,
                format!("representation {r} draws functions of {} devices", devices.len()),
                keys,
            ))?;
        }
    }
    Ok(())
}

/// EW-INV-005: touched representations.
fn pin_map_unique(m: &Model, scope: &Scope, out: &mut Violations) -> Result<(), ModelError> {
    for key in scope.of_kind(Kind::Representation) {
        if let Some(rep) = m.reps.get(&typed(key)) {
            let mut seen = BTreeSet::new();
            if let Some(dup) = rep.pin_map.iter().find(|p| !seen.insert(p.symbol_cp)) {
                out.report(violation(
                    PIN_MAP_UNIQUE,
                    format!(
                        "representation {} maps symbol CP {} more than once",
                        rep.id, dup.symbol_cp
                    ),
                    vec![*key],
                ))?;
            }
        }
    }
    Ok(())
}

fn junctions_of(c: &Connection, out: &mut BTreeSet<Id<Junction>>) {
    for e in [&c.a, &c.b] {
        if let ew_schema::Endpoint::Junction(j) = e {
            out.insert(*j);
        }
    }
}

/// CI-04: touched junctions and the old and new junctions of touched connections.
fn junction_sequence(m: &Model, scope: &Scope, out: &mut Violations) -> Result<(), ModelError> {
    let mut junctions: BTreeSet<Id<Junction>> = scope.of_kind(Kind::Junction).map(typed).collect();
    for key in scope.of_kind(Kind::Connection) {
        if let Some(c) = scope.before_of::<Connection>(key) {
            junctions_of(c, &mut junctions);
        }
        if let Some(c) = m.connections.get(&typed(key)) {
            junctions_of(c, &mut junctions);
        }
    }
    for j in junctions {
        let Some(junction) = m.junctions.get(&j) else {
            continue;
        };
        let ending: BTreeSet<Id<Connection>> = m
            .idx
            .connections_by_endpoint
            .get(&EndpointKey::Junction(j))
            .copied()
            .collect();
        let mut listed = BTreeSet::new();
        let duplicate = junction.sequence.iter().find(|c| !listed.insert(**c));
        if duplicate.is_some() || listed != ending {
            let mut keys = vec![key_of(Kind::Junction, j)];
            keys.extend(
                listed
                    .symmetric_difference(&ending)
                    .map(|c| key_of(Kind::Connection, *c)),
            );
            let message = match duplicate {
                Some(c) => format!("junction {j} lists connection {c} twice"),
                None => format!(
                    "junction {j} lists {} connections in its sequence but {} end at it",
                    listed.len(),
                    ending.len()
                ),
            };
            out.report(violation(JUNCTION_SEQUENCE, message, keys))?;
        }
    }
    Ok(())
}

/// EW-INV-006: touched conductors and the conductors of touched devices.
fn conductor_cable(m: &Model, scope: &Scope, out: &mut Violations) -> Result<(), ModelError> {
    let mut conductors: BTreeSet<Id<ew_schema::Conductor>> =
        scope.of_kind(Kind::Conductor).map(typed).collect();
    for key in scope.of_kind(Kind::Device) {
        conductors.extend(m.idx.conductors_by_cable.get(&typed(key)).copied());
    }
    for c in conductors {
        let Some(conductor) = m.conductors.get(&c) else {
            continue;
        };
        if let Some(cable) = m.devices.get(&conductor.cable) {
            if cable.aspects.cable.is_none() {
                out.report(violation(
                    CONDUCTOR_CABLE,
                    format!("the cable {} of conductor {c} has no cable aspect", cable.id),
                    vec![key_of(Kind::Conductor, c), key_of(Kind::Device, cable.id)],
                ))?;
            }
        }
    }
    Ok(())
}

/// EW-INV-007: touched terminals and the terminals of touched devices.
fn terminal_strip(m: &Model, scope: &Scope, out: &mut Violations) -> Result<(), ModelError> {
    let mut terminals: BTreeSet<Id<Device>> = BTreeSet::new();
    for key in scope.of_kind(Kind::Device) {
        let d: Id<Device> = typed(key);
        terminals.insert(d);
        terminals.extend(m.idx.terminals_by_strip.get(&d).copied());
    }
    for t in terminals {
        let Some(strip_id) = m
            .devices
            .get(&t)
            .and_then(|d| d.aspects.terminal.as_ref())
            .map(|a| a.strip)
        else {
            continue;
        };
        if let Some(strip) = m.devices.get(&strip_id) {
            if strip.aspects.strip.is_none() {
                out.report(violation(
                    TERMINAL_STRIP,
                    format!("the strip {strip_id} of terminal {t} has no strip aspect"),
                    vec![key_of(Kind::Device, t), key_of(Kind::Device, strip_id)],
                ))?;
            }
        }
    }
    Ok(())
}

/// Follows `parent` from `start`; returns the cycle if the walk revisits a node.
fn find_cycle<T>(start: Id<T>, parent: impl Fn(Id<T>) -> Option<Id<T>>) -> Option<Vec<Id<T>>> {
    let mut path = vec![start];
    let mut seen = BTreeSet::from([start]);
    let mut at = start;
    while let Some(p) = parent(at) {
        if !seen.insert(p) {
            let from = path.iter().position(|x| *x == p).unwrap_or(0);
            return Some(path.split_off(from));
        }
        path.push(p);
        at = p;
    }
    None
}

/// EW-INV-008: walks up from every touched node.
fn structure_acyclic(m: &Model, scope: &Scope, out: &mut Violations) -> Result<(), ModelError> {
    for key in scope.of_kind(Kind::StructureNode) {
        let start: Id<StructureNode> = typed(key);
        if !m.structure.contains(&start) {
            continue;
        }
        if let Some(cycle) = find_cycle(start, |n| m.structure.get(&n).and_then(|n| n.parent)) {
            out.report(violation(
                STRUCTURE_ACYCLIC,
                format!(
                    "structure node {start} is on a parent cycle of {} nodes",
                    cycle.len()
                ),
                cycle
                    .into_iter()
                    .map(|n| key_of(Kind::StructureNode, n))
                    .collect(),
            ))?;
        }
    }
    Ok(())
}

/// EW-INV-009: walks up from every touched device.
fn device_acyclic(m: &Model, scope: &Scope, out: &mut Violations) -> Result<(), ModelError> {
    for key in scope.of_kind(Kind::Device) {
        let start: Id<Device> = typed(key);
        if !m.devices.contains(&start) {
            continue;
        }
        if let Some(cycle) = find_cycle(start, |d| m.devices.get(&d).and_then(|d| d.parent)) {
            out.report(violation(
                DEVICE_ACYCLIC,
                format!("device {start} is on a parent cycle of {} devices", cycle.len()),
                cycle.into_iter().map(|d| key_of(Kind::Device, d)).collect(),
            ))?;
        }
    }
    Ok(())
}

/// EW-INV-010: touched devices.
fn exclusive_aspects(m: &Model, scope: &Scope, out: &mut Violations) -> Result<(), ModelError> {
    for key in scope.of_kind(Kind::Device) {
        if let Some(d) = m.devices.get(&typed(key)) {
            let a = &d.aspects;
            let present: Vec<&str> = [
                ("terminal", a.terminal.is_some()),
                ("strip", a.strip.is_some()),
                ("cable", a.cable.is_some()),
            ]
            .into_iter()
            .filter_map(|(name, on)| on.then_some(name))
            .collect();
            if present.len() > 1 {
                out.report(violation(
                    EXCLUSIVE_ASPECTS,
                    format!(
                        "device {} carries the {} aspects, which exclude each other",
                        d.id,
                        present.join(" and ")
                    ),
                    vec![*key],
                ))?;
            }
        }
    }
    Ok(())
}

/// EW-INV-011: touched nodes and the children of touched nodes.
fn structure_same_aspect(m: &Model, scope: &Scope, out: &mut Violations) -> Result<(), ModelError> {
    let mut nodes: BTreeSet<Id<StructureNode>> = BTreeSet::new();
    for key in scope.of_kind(Kind::StructureNode) {
        let n: Id<StructureNode> = typed(key);
        nodes.insert(n);
        nodes.extend(m.idx.structure_children.get(&n).copied());
    }
    for n in nodes {
        let Some(node) = m.structure.get(&n) else { continue };
        let Some(parent) = node.parent.and_then(|p| m.structure.get(&p)) else {
            continue;
        };
        if parent.aspect != node.aspect {
            out.report(violation(
                STRUCTURE_SAME_ASPECT,
                format!(
                    "structure node {n} and its parent {} have different aspects",
                    parent.id
                ),
                vec![
                    key_of(Kind::StructureNode, n),
                    key_of(Kind::StructureNode, parent.id),
                ],
            ))?;
        }
    }
    Ok(())
}

/// EW-INV-026: touched sections and sections referring to touched structure nodes.
fn section_structure_aspect(m: &Model, scope: &Scope, out: &mut Violations) -> Result<(), ModelError> {
    let mut sections: BTreeSet<Id<Section>> = scope.of_kind(Kind::Section).map(typed).collect();
    if scope.of_kind(Kind::StructureNode).next().is_some() {
        let node_links: Vec<_> = links_to(Kind::StructureNode)
            .filter(|(_, l)| l.from == Kind::Section)
            .map(|(lid, _)| lid)
            .collect();
        for key in scope.of_kind(Kind::StructureNode) {
            for lid in &node_links {
                for src in m.referrers_via(*lid, key) {
                    sections.insert(src.cast());
                }
            }
        }
    }
    for sid in sections {
        let Some(section) = m.sections.get(&sid) else {
            continue;
        };
        for (aspect, field, slot) in section.structure.slots() {
            let Some(Slot::Node(nid)) = slot else { continue };
            let Some(node) = m.structure.get(nid) else {
                continue;
            };
            if node.aspect != Open::Known(aspect) {
                out.report(violation(
                    SECTION_STRUCTURE_ASPECT,
                    format!(
                        "section {sid} slot structure.{field} names structure node {nid} with wrong aspect"
                    ),
                    vec![key_of(Kind::Section, sid), key_of(Kind::StructureNode, *nid)],
                ))?;
            }
        }
    }
    Ok(())
}

/// EW-INV-012: touched pages.
fn no_stored_report_page(m: &Model, scope: &Scope, out: &mut Violations) -> Result<(), ModelError> {
    for key in scope.of_kind(Kind::Page) {
        if let Some(p) = m.pages.get(&typed(key)) {
            if p.kind == ew_schema::PageType::Report {
                out.report(violation(
                    NO_STORED_REPORT_PAGE,
                    format!(
                        "page {} is of kind Report; report pages are generated, never stored",
                        p.id
                    ),
                    vec![*key],
                ))?;
            }
        }
    }
    Ok(())
}

/// The functions a representation names (drawn functions and pin-map targets).
fn rep_functions(rep: &Representation, out: &mut BTreeSet<Id<Function>>) {
    out.extend(rep.functions.iter().copied());
    out.extend(rep.pin_map.iter().map(|p| p.function));
}

/// EW-INV-013: touched functions and the functions named by touched representations, before and after.
fn ip_one_representation(m: &Model, scope: &Scope, out: &mut Violations) -> Result<(), ModelError> {
    let mut fns: BTreeSet<Id<Function>> = scope.of_kind(Kind::Function).map(typed).collect();
    for key in scope.of_kind(Kind::Representation) {
        if let Some(r) = scope.before_of::<Representation>(key) {
            rep_functions(r, &mut fns);
        }
        if let Some(r) = m.reps.get(&typed(key)) {
            rep_functions(r, &mut fns);
        }
    }
    for f in fns {
        let Some(function) = m.functions.get(&f) else {
            continue;
        };
        if !matches!(function.kind, FunctionKind::Ip(_)) {
            continue;
        }
        let reps: Vec<Id<Representation>> = m.idx.reps_by_function.get(&f).copied().collect();
        if reps.len() != 1 {
            let mut keys = vec![key_of(Kind::Function, f)];
            keys.extend(reps.iter().map(|r| key_of(Kind::Representation, *r)));
            out.report(violation(
                IP_ONE_REPRESENTATION,
                format!(
                    "interruption-point function {f} has {} representations (exactly one required: it owns the                      function)",
                    reps.len()
                ),
                keys,
            ))?;
        }
    }
    Ok(())
}

/// EW-INV-014: touched report blocks. A legend list (`layout_page`) is asked for none: its pages follow its layout page.
fn report_block_folio(m: &Model, scope: &Scope, out: &mut Violations) -> Result<(), ModelError> {
    for key in scope.of_kind(Kind::ReportBlock) {
        if let Some(b) = m.report_blocks.get(&typed(key)) {
            if b.embedded.is_none() && b.layout_page.is_none() && b.first_folio.is_none() {
                out.report(violation(
                    REPORT_BLOCK_FOLIO,
                    format!(
                        "report block {} is page-oriented (no embedded, no layout_page) but has no first_folio",
                        b.id
                    ),
                    vec![*key],
                ))?;
            }
        }
    }
    Ok(())
}

/// The devices a device inherits its designation or structure from (EW-INV-015): its terminal aspect's strip
/// and its parent, in that order. Missing targets are EW-INV-001's.
fn inheritance_successors(m: &Model, d: Id<Device>) -> [Option<Id<Device>>; 2] {
    match m.devices.get(&d) {
        Some(dev) => [dev.aspects.terminal.as_ref().map(|t| t.strip), dev.parent],
        None => [None, None],
    }
}

/// EW-INV-015: a depth-first walk from every touched device over the inheritance edges. A cycle that a
/// batch closes contains an edge the batch changed, whose source is a touched device, so walking from the
/// touched devices finds it. Devices already walked are not walked again, so the check is linear in the
/// devices reached.
fn inheritance_acyclic(m: &Model, scope: &Scope, out: &mut Violations) -> Result<(), ModelError> {
    let mut done: BTreeSet<Id<Device>> = BTreeSet::new();
    for key in scope.of_kind(Kind::Device) {
        let start: Id<Device> = typed(key);
        if done.contains(&start) || !m.devices.contains(&start) {
            continue;
        }
        // The current path and, per entry, the next successor slot to visit.
        let mut path: Vec<(Id<Device>, usize)> = vec![(start, 0)];
        let mut on_path: BTreeSet<Id<Device>> = BTreeSet::from([start]);
        while let Some((at, next)) = path.last_mut() {
            let succ = inheritance_successors(m, *at);
            let Some(slot) = succ.get(*next) else {
                let (at, _) = path.pop().expect("non-empty path");
                on_path.remove(&at);
                done.insert(at);
                continue;
            };
            *next += 1;
            let Some(to) = *slot else { continue };
            if on_path.contains(&to) {
                let from = path.iter().position(|(d, _)| *d == to).unwrap_or(0);
                let cycle: Vec<AnyKey> = path[from..]
                    .iter()
                    .map(|(d, _)| key_of(Kind::Device, *d))
                    .collect();
                out.report(violation(
                    INHERITANCE_ACYCLIC,
                    format!(
                        "device {to} is on a cycle of {} devices of the inheritance graph (terminal to strip, \
                         device to parent)",
                        cycle.len()
                    ),
                    cycle,
                ))?;
                continue;
            }
            if done.contains(&to) || !m.devices.contains(&to) {
                continue;
            }
            on_path.insert(to);
            path.push((to, 0));
        }
    }
    Ok(())
}

/// EW-INV-015's edge from a mounted sensor to its actuator (a `senses` link; ADR-0009 amendment 11), on the edit path
/// only: a round through a mount is refused where the batch closes it, by a `senses` link it adds or points elsewhere,
/// or a parent or strip it changes. A round a loaded file holds already stays, since an older build did not refuse it;
/// the derivation cuts it.
fn mounts_acyclic(m: &Model, scope: &Scope, out: &mut Violations) -> Result<(), ModelError> {
    if !scope.edit {
        return Ok(());
    }
    let mount =
        |l: &ew_schema::DeviceLink| (l.kind == ew_schema::DeviceLinkKind::Senses).then_some((l.from, l.to));
    let above = |d: &Device| [d.aspects.terminal.as_ref().map(|t| t.strip), d.parent];
    // The edges the batch adds.
    let mut added: Vec<(Id<Device>, Id<Device>)> = Vec::new();
    for key in scope.of_kind(Kind::DeviceLink) {
        let before = (scope.before.get(key).and_then(Option::as_ref))
            .and_then(|r| r.get::<ew_schema::DeviceLink>().and_then(|l| mount(l)));
        let now = m.device_links.get(&typed(key)).and_then(|l| mount(l));
        added.extend(now.filter(|_| now != before));
    }
    for key in scope.of_kind(Kind::Device) {
        let before = (scope.before.get(key).and_then(Option::as_ref))
            .and_then(|r| r.get::<Device>().map(|d| above(d)))
            .unwrap_or_default();
        if let Some(d) = m.devices.get(&typed(key)) {
            added.extend(
                (above(d)
                    .into_iter()
                    .flatten()
                    .filter(|to| !before.contains(&Some(*to))))
                .map(|to| (d.id, to)),
            );
        }
    }
    if added.is_empty() {
        return Ok(());
    }
    let mut actuators: BTreeMap<Id<Device>, Vec<Id<Device>>> = BTreeMap::new();
    for (sensor, actuator) in m.device_links.iter().filter_map(|(_, l)| mount(l)) {
        actuators.entry(sensor).or_default().push(actuator);
    }
    for (from, to) in added {
        let mut seen: BTreeSet<Id<Device>> = BTreeSet::new();
        let mut open = vec![to];
        while let Some(d) = open.pop() {
            if !seen.insert(d) {
                continue;
            }
            open.extend(inheritance_successors(m, d).into_iter().flatten());
            open.extend(actuators.get(&d).into_iter().flatten().copied());
        }
        if seen.contains(&from) {
            out.report(violation(
                INHERITANCE_ACYCLIC,
                format!("device {from} takes its structure from device {to}, which takes it from {from} through a mount"),
                vec![key_of(Kind::Device, from), key_of(Kind::Device, to)],
            ))?;
        }
    }
    Ok(())
}

/// EW-INV-016: when a batch touches a revision, every revision (a project has a handful, so the table is
/// scanned rather than indexed).
fn one_open_revision(m: &Model, scope: &Scope, out: &mut Violations) -> Result<(), ModelError> {
    if scope.of_kind(Kind::Revision).next().is_none() {
        return Ok(());
    }
    let open: Vec<&Revision> = m
        .revisions
        .iter()
        .map(|(_, r)| &**r)
        .filter(|r| r.is_open())
        .collect();
    if open.len() > 1 {
        let labels: Vec<&str> = open.iter().map(|r| r.label.as_str()).collect();
        out.report(violation(
            ONE_OPEN_REVISION,
            format!(
                "{} revisions are open ({}); at most one revision collects the current edits",
                open.len(),
                labels.join(", ")
            ),
            open.iter().map(|r| key_of(Kind::Revision, r.id)).collect(),
        ))?;
    }
    Ok(())
}

/// EW-INV-017: the label of every touched revision that is not a withdrawal record, against the other
/// revisions of the table.
fn revision_label_unique(m: &Model, scope: &Scope, out: &mut Violations) -> Result<(), ModelError> {
    for key in scope.of_kind(Kind::Revision) {
        let Some(r) = m.revisions.get(&typed(key)) else {
            continue;
        };
        if r.state == RevisionState::Withdrawn {
            continue;
        }
        let twin = m
            .revisions
            .iter()
            .map(|(_, o)| o)
            .find(|o| o.id != r.id && o.state != RevisionState::Withdrawn && o.label == r.label);
        if let Some(o) = twin {
            out.report(violation(
                REVISION_LABEL_UNIQUE,
                format!(
                    "revisions {} and {} both have the label {}; a label names one revision",
                    r.id, o.id, r.label
                ),
                vec![*key, key_of(Kind::Revision, o.id)],
            ))?;
        }
    }
    Ok(())
}

/// EW-INV-018: touched revisions.
fn revision_four_eyes(m: &Model, scope: &Scope, out: &mut Violations) -> Result<(), ModelError> {
    for key in scope.of_kind(Kind::Revision) {
        let Some(r) = m.revisions.get(&typed(key)) else {
            continue;
        };
        if let (Some(author), Some(checker)) = (&r.author, &r.checker) {
            if author == checker {
                out.report(violation(
                    REVISION_FOUR_EYES,
                    format!(
                        "revision {} ({}) has the same party as author and checker; the checker must be \
                         another party (four eyes)",
                        r.id, r.label
                    ),
                    vec![*key],
                ))?;
            }
        }
    }
    Ok(())
}

/// EW-INV-019: touched revisions.
fn revision_page_note_unique(m: &Model, scope: &Scope, out: &mut Violations) -> Result<(), ModelError> {
    for key in scope.of_kind(Kind::Revision) {
        let Some(r) = m.revisions.get(&typed(key)) else {
            continue;
        };
        let mut seen = BTreeSet::new();
        if let Some(twice) = r.page_notes.iter().find(|n| !seen.insert(n.page)) {
            out.report(violation(
                REVISION_PAGE_NOTE_UNIQUE,
                format!(
                    "revision {} ({}) has two page notes for page {}; one note per page",
                    r.id, r.label, twice.page
                ),
                vec![*key],
            ))?;
        }
    }
    Ok(())
}

/// EW-INV-020: every touched revision whose row before the batch was released or withdrawn, and which the
/// batch did not remove, is unchanged. The integrity check has no rows before it, so it never reports this.
fn revision_immutable(m: &Model, scope: &Scope, out: &mut Violations) -> Result<(), ModelError> {
    for key in scope.of_kind(Kind::Revision) {
        let Some(before) = scope.before_of::<Revision>(key) else {
            continue;
        };
        if !matches!(before.state, RevisionState::Released | RevisionState::Withdrawn) {
            continue;
        }
        if let Some(after) = m.revisions.get(&typed(key)) {
            if **after != **before {
                out.report(violation(
                    REVISION_IMMUTABLE,
                    format!(
                        "revision {} ({}) is not open; a released or withdrawn revision is never changed \
                         (FR-REV-009): later edits belong to the next revision, a withdrawal is a new record",
                        before.id, before.label
                    ),
                    vec![*key],
                ))?;
            }
        }
    }
    Ok(())
}

/// The connections a page item lists, when it is a wire marker.
fn marker_list(item: &PageItem) -> Option<&[Id<Connection>]> {
    match &item.kind {
        PageItemKind::WireMarker(m) => Some(&m.connections),
        _ => None,
    }
}

/// EW-INV-023, on the edit path only (see [`MARKER_CONNECTIONS`]): for every touched wire marker, each entry the
/// batch added (absent from the marker's row before the batch) names a connection on the marker's page (that it
/// exists is EW-INV-001's);
/// for every touched connection whose page the batch changed, every marker listing it is on its new page.
fn marker_connections(m: &Model, scope: &Scope, out: &mut Violations) -> Result<(), ModelError> {
    if !scope.edit {
        return Ok(());
    }
    for key in scope.of_kind(Kind::PageItem) {
        let Some(item) = m.page_items.get(&typed(key)) else {
            continue;
        };
        let Some(list) = marker_list(item) else {
            continue;
        };
        let before: BTreeSet<Id<Connection>> = scope
            .before_of::<PageItem>(key)
            .and_then(|b| marker_list(b))
            .map(|l| l.iter().copied().collect())
            .unwrap_or_default();
        // A missing added entry is EW-INV-001's (its edit half of a load-tolerant link).
        for c in list.iter().filter(|c| !before.contains(c)) {
            if let Some(conn) = m.connections.get(c)
                && conn.page != Some(item.page)
            {
                out.report(violation(
                    MARKER_CONNECTIONS,
                    format!(
                        "wire marker {} on page {} lists connection {c}, which is not drawn on that page",
                        item.id, item.page
                    ),
                    vec![*key, key_of(Kind::Connection, *c)],
                ))?;
            }
        }
    }
    let Some(link) = LINKS
        .iter()
        .position(|l| l.from == Kind::PageItem && l.to == Kind::Connection)
    else {
        return Ok(());
    };
    for key in scope.of_kind(Kind::Connection) {
        let Some(conn) = m.connections.get(&typed(key)) else {
            continue;
        };
        let moved = scope
            .before_of::<Connection>(key)
            .is_some_and(|b| b.page != conn.page);
        if !moved {
            continue;
        }
        for src in m.referrers_via(link, key) {
            let Some(item) = m.page_items.get(&src.cast()) else {
                continue;
            };
            if conn.page != Some(item.page) {
                out.report(violation(
                    MARKER_CONNECTIONS,
                    format!(
                        "connection {} moved off page {}, where wire marker {} lists it",
                        conn.id, item.page, item.id
                    ),
                    vec![*key, key_of(Kind::PageItem, item.id)],
                ))?;
            }
        }
    }
    Ok(())
}

/// The medium family of a fluid port: pneumatic and vacuum are one family, hydraulic another.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FluidMedium {
    /// Pneumatic or vacuum.
    Air,
    /// Hydraulic.
    Hydraulic,
}

/// What a CP is for EW-INV-024 and the refusals of `connection.draw`: a fluid port of a medium, an electrical (or
/// bus) point, or exempt (a discipline of a newer format).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FluidPortClass {
    /// A fluid port (discipline pneumatic, vacuum or hydraulic).
    Fluid(FluidMedium),
    /// An electrical or bus point, or no CP.
    Other,
    /// A discipline of a newer format.
    Exempt,
}

/// The class of CP `idx` of `function`, by the discipline `ew-derive`'s `function_cps` gives it: the CP of the same
/// index of its FnDef copy `def` (a template-origin CP keeps its FnDef CP's index,
/// `ew_schema::TemplateFn::function_cps`), except for a black box drawn from its device's part pattern (`parts`, the
/// added-part number and copy of each of its device's part uses in order), whose CPs are electrical. A missing FnDef copy is
/// [`FluidPortClass::Exempt`]: the port cannot be judged without it (EW-INV-001 judges the reference; a copy dropped
/// as damaged at an open must not make every other copy's update a misfit). One rule for EW-INV-024 and the
/// commands' refusals.
pub fn fluid_port_class(
    function: &Function,
    def: Option<&FnDef>,
    parts: &[(Option<u16>, &ew_schema::Part)],
    idx: u16,
) -> FluidPortClass {
    let Some(def) = def else {
        return FluidPortClass::Exempt;
    };
    if matches!(function.kind, FunctionKind::BlackBox) && black_box_from_pattern(function, parts) {
        return FluidPortClass::Other;
    }
    match def.cps.iter().find(|c| c.idx == idx).map(|c| &c.discipline) {
        Some(Discipline::Pneumatic | Discipline::Vacuum) => FluidPortClass::Fluid(FluidMedium::Air),
        Some(Discipline::Hydraulic) => FluidPortClass::Fluid(FluidMedium::Hydraulic),
        Some(Discipline::Unknown(_)) => FluidPortClass::Exempt,
        Some(Discipline::Electrical | Discipline::Bus) | None => FluidPortClass::Other,
    }
}

/// [`fluid_port_class`] of CP `idx` of function `f` in `m`; a missing function is [`FluidPortClass::Other`].
fn port_class_in(m: &Model, f: Id<Function>, idx: u16) -> FluidPortClass {
    let Some(function) = m.functions.get(&f) else {
        return FluidPortClass::Other;
    };
    let parts: Vec<(Option<u16>, &ew_schema::Part)> = function
        .device
        .and_then(|d| m.devices.get(&d))
        .map(|d| {
            d.parts
                .iter()
                .filter_map(|u| m.lib.parts.get(&u.part.copy).map(|p| (u.added, &p.item)))
                .collect()
        })
        .unwrap_or_default();
    let def = m.lib.fndefs.get(&function.def).map(|d| &d.item);
    fluid_port_class(function, def, &parts, idx)
}

/// Whether a black box takes its CPs from its device's part pattern: no template entry of its device's parts names
/// its FnDef copy and one of the device's own part uses (without an added-part number) has a CP pattern (the rule of
/// `function_cps`).
fn black_box_from_pattern(function: &Function, parts: &[(Option<u16>, &ew_schema::Part)]) -> bool {
    let names_def = |t: &ew_schema::TemplateFn| {
        let copy: Id<FnDef> = ew_ids::v5::lib_copy_id(t.fndef.library.as_uuid(), t.fndef.item.as_uuid());
        copy == function.def
    };
    let uses = parts.iter().map(|(added, p)| ((), *added, *p));
    template_entry_of_function(uses, function.added, function.template_entry, names_def).is_none()
        && parts
            .iter()
            .any(|(added, p)| added.is_none() && !p.cp_pattern.is_empty())
}

/// EW-INV-024: the touched connections, the connections at the CPs of touched functions and of the
/// functions of touched devices, and every connection at a junction one of them ends at. A batch that touches a
/// FnDef or part copy checks every connection, since a copy changes the disciplines of every function using it.
fn fluid_lines(m: &Model, scope: &Scope, out: &mut Violations) -> Result<(), ModelError> {
    let mut connections: BTreeSet<Id<Connection>> = BTreeSet::new();
    if scope.of_kind(Kind::Fndef).next().is_some() || scope.of_kind(Kind::Part).next().is_some() {
        connections.extend(m.connections.ids());
    } else {
        connections.extend(scope.of_kind(Kind::Connection).map(typed));
        let mut functions: BTreeSet<Id<Function>> = scope.of_kind(Kind::Function).map(typed).collect();
        for key in scope.of_kind(Kind::Device) {
            functions.extend(m.idx.functions_by_device.get(&typed(key)).copied());
        }
        let by_end = &m.idx.connections_by_endpoint;
        for f in functions {
            for (k, _) in by_end.range(EndpointKey::Cp(f, 0)..=EndpointKey::Cp(f, u16::MAX)) {
                connections.extend(by_end.get(k).copied());
            }
        }
        let mut junctions: BTreeSet<Id<Junction>> = scope.of_kind(Kind::Junction).map(typed).collect();
        for c in &connections {
            if let Some(c) = m.connections.get(c) {
                junctions_of(c, &mut junctions);
            }
        }
        for j in junctions {
            connections.extend(by_end.get(&EndpointKey::Junction(j)).copied());
        }
    }
    for c in connections {
        let Some(conn) = m.connections.get(&c) else {
            continue;
        };
        if let Err(e) = fluid_line_ok(m, conn) {
            out.report(e)?;
        }
    }
    Ok(())
}

/// EW-INV-024 for one connection.
fn fluid_line_ok(m: &Model, conn: &Connection) -> Result<(), ModelError> {
    let key = key_of(Kind::Connection, conn.id);
    let fluid = match &conn.kind {
        ConnectionKind::Fluid(_) => true,
        ConnectionKind::Overview | ConnectionKind::Unknown(_) => return Ok(()),
        _ => false,
    };
    let mut media: Vec<(FluidMedium, Id<Function>, u16)> = Vec::new();
    // The junctions the line ends at; the media are collected across every junction the fluid lines reach.
    let mut todo: Vec<Id<Junction>> = Vec::new();
    for end in [&conn.a, &conn.b] {
        match end {
            Endpoint::Cp(f, idx) => match port_class_in(m, *f, *idx) {
                FluidPortClass::Fluid(medium) if fluid => media.push((medium, *f, *idx)),
                FluidPortClass::Fluid(_) => {
                    return Err(violation(
                        FLUID_LINES,
                        format!(
                            "connection {} is no fluid line but ends at fluid port {f}:{idx}",
                            conn.id
                        ),
                        vec![key, key_of(Kind::Function, *f)],
                    ));
                }
                FluidPortClass::Other if fluid => {
                    return Err(violation(
                        FLUID_LINES,
                        format!(
                            "fluid line {} ends at {f}:{idx}, which is not a fluid port",
                            conn.id
                        ),
                        vec![key, key_of(Kind::Function, *f)],
                    ));
                }
                FluidPortClass::Other | FluidPortClass::Exempt => {}
            },
            Endpoint::Junction(j) if fluid => {
                for other in m.idx.connections_by_endpoint.get(&EndpointKey::Junction(*j)) {
                    let Some(o) = m.connections.get(other) else {
                        continue;
                    };
                    if !matches!(o.kind, ConnectionKind::Fluid(_) | ConnectionKind::Unknown(_)) {
                        return Err(violation(
                            FLUID_LINES,
                            format!(
                                "fluid line {} ends at junction {j}, where connection {other} is no fluid line",
                                conn.id
                            ),
                            vec![key, key_of(Kind::Junction, *j), key_of(Kind::Connection, *other)],
                        ));
                    }
                }
                todo.push(*j);
            }
            _ => {}
        }
    }
    let mut seen: BTreeSet<Id<Junction>> = BTreeSet::new();
    while let Some(j) = todo.pop() {
        if !seen.insert(j) {
            continue;
        }
        for other in m.idx.connections_by_endpoint.get(&EndpointKey::Junction(j)) {
            let Some(o) = m.connections.get(other) else {
                continue;
            };
            if !matches!(o.kind, ConnectionKind::Fluid(_) | ConnectionKind::Unknown(_)) {
                continue;
            }
            for e in [&o.a, &o.b] {
                match e {
                    Endpoint::Cp(f, idx) => {
                        if let FluidPortClass::Fluid(medium) = port_class_in(m, *f, *idx) {
                            media.push((medium, *f, *idx));
                        }
                    }
                    Endpoint::Junction(k) => todo.push(*k),
                    Endpoint::Unknown(_) => {}
                }
            }
        }
    }
    if let Some(((_, f1, i1), (_, f2, i2))) = media
        .iter()
        .find_map(|a| media.iter().find(|b| b.0 != a.0).map(|b| (a, b)))
    {
        return Err(violation(
            FLUID_LINES,
            format!(
                "fluid line {} joins a hydraulic port to a pneumatic or vacuum port: {f1}:{i1}, {f2}:{i2}",
                conn.id
            ),
            vec![key, key_of(Kind::Function, *f1), key_of(Kind::Function, *f2)],
        ));
    }
    Ok(())
}
