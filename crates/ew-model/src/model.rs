// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The [`Model`] snapshot (ARCH §4.1): one table per entity kind, the project row, the embedded library
//! copies, unknown records and the base indexes.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ew_ids::Id;
use ew_schema::{
    Bond, Carrier, Channel, CommittedRoute, Conductor, Conflict, Connection, ContactKind, Device, DeviceLink,
    Enclosure, ExchangeRecord, ExternalRef, FnDef, FnRole, ForeignId, Function, FunctionKind, ImportLineage,
    ImportRun, Junction, Kind, KindRegistry, LayoutSpace, LibDocument, LogicalNet, MacroInstance, Medium,
    MediumDef, MountingSurface, Page, PageItem, Part, PhysicalNet, Placement, PlcConfigProject, PotentialDef,
    Project, Record, ReportBlock, Representation, Revision, Section, StructureBox, StructureNode,
    SurfaceFeature, TemplateFn, Waiver, template_entry_of_function,
};

use crate::asset::Asset;
use crate::entity::{AnyKey, AnyRow, Entity, LibraryCopies, get_row, put_row, same_tables};
use crate::error::ModelError;
use crate::index::BaseIndexes;
use crate::invariants::{self, Scope};
use crate::links::{LINKS, LinkDecl, LinkId, Policy, links_to};
use crate::op::Op;
use crate::rev::{Rev, Row, Table};

/// One immutable snapshot of a project in memory. `Clone` is O(1): every table and index is a persistent
/// map, rows are `Arc`s.
///
/// The model changes only through [`Model::apply_with`], the edit path of every command, and
/// [`Model::apply_history`], the history path of undo and redo. Reading is public; the fields are
/// crate-private (ARCH §3 rule 1).
#[derive(Clone, Debug)]
pub struct Model {
    pub(crate) rev: Rev,
    pub(crate) project: Row<Project>,
    pub(crate) plc_config_projects: Table<PlcConfigProject>,
    pub(crate) logical_nets: Table<LogicalNet>,
    pub(crate) physical_nets: Table<PhysicalNet>,
    pub(crate) media: Table<Medium>,
    pub(crate) lineages: Table<ImportLineage>,
    pub(crate) structure: Table<StructureNode>,
    pub(crate) sections: Table<Section>,
    pub(crate) ext_refs: Table<ExternalRef>,
    pub(crate) pages: Table<Page>,
    pub(crate) devices: Table<Device>,
    pub(crate) functions: Table<Function>,
    pub(crate) reps: Table<Representation>,
    pub(crate) connections: Table<Connection>,
    pub(crate) junctions: Table<Junction>,
    pub(crate) conductors: Table<Conductor>,
    pub(crate) channels: Table<Channel>,
    pub(crate) potential_defs: Table<PotentialDef>,
    pub(crate) medium_defs: Table<MediumDef>,
    pub(crate) bonds: Table<Bond>,
    pub(crate) device_links: Table<DeviceLink>,
    pub(crate) page_items: Table<PageItem>,
    pub(crate) structure_boxes: Table<StructureBox>,
    pub(crate) report_blocks: Table<ReportBlock>,
    pub(crate) macro_instances: Table<MacroInstance>,
    pub(crate) layout_spaces: Table<LayoutSpace>,
    pub(crate) enclosures: Table<Enclosure>,
    pub(crate) mounting_surfaces: Table<MountingSurface>,
    pub(crate) carriers: Table<Carrier>,
    pub(crate) placements: Table<Placement>,
    pub(crate) committed_routes: Table<CommittedRoute>,
    pub(crate) surface_features: Table<SurfaceFeature>,
    pub(crate) revisions: Table<Revision>,
    pub(crate) waivers: Table<Waiver>,
    pub(crate) exchange_records: Table<ExchangeRecord>,
    pub(crate) foreign_ids: Table<ForeignId>,
    pub(crate) import_runs: Table<ImportRun>,
    /// The conflict records of a merge, by ID: a record-level conflict shares its target's ID, so this
    /// is the one table whose IDs repeat another table's.
    pub(crate) conflicts: Table<Conflict>,
    pub(crate) lib: LibraryCopies,
    /// Records of unknown or reserved kinds, kept for the writer in the line order of doc 05 §3.3; they
    /// take part in nothing else.
    pub(crate) unknown: Arc<Vec<Record>>,
    /// Library documents of unknown kinds, likewise (by `$k`, then ID).
    pub(crate) unknown_lib: Arc<Vec<LibDocument>>,
    pub(crate) idx: BaseIndexes,
    /// The asset store: content-addressed bytes, by hash (doc 05 §13.3; [`crate::Asset`]).
    pub(crate) assets: imbl::OrdMap<ew_schema::Sha256, Asset>,
}

impl Model {
    /// An empty model holding only the project row, at [`Rev::ZERO`].
    pub fn new(project: Project) -> Model {
        Model {
            rev: Rev::ZERO,
            project: Row::new(Arc::new(project), Rev::ZERO),
            plc_config_projects: Table::default(),
            logical_nets: Table::default(),
            physical_nets: Table::default(),
            media: Table::default(),
            lineages: Table::default(),
            structure: Table::default(),
            sections: Table::default(),
            ext_refs: Table::default(),
            pages: Table::default(),
            devices: Table::default(),
            functions: Table::default(),
            reps: Table::default(),
            connections: Table::default(),
            junctions: Table::default(),
            conductors: Table::default(),
            channels: Table::default(),
            potential_defs: Table::default(),
            medium_defs: Table::default(),
            bonds: Table::default(),
            device_links: Table::default(),
            page_items: Table::default(),
            structure_boxes: Table::default(),
            report_blocks: Table::default(),
            macro_instances: Table::default(),
            layout_spaces: Table::default(),
            enclosures: Table::default(),
            mounting_surfaces: Table::default(),
            carriers: Table::default(),
            placements: Table::default(),
            committed_routes: Table::default(),
            surface_features: Table::default(),
            revisions: Table::default(),
            waivers: Table::default(),
            exchange_records: Table::default(),
            foreign_ids: Table::default(),
            import_runs: Table::default(),
            conflicts: Table::default(),
            lib: LibraryCopies::default(),
            unknown: Arc::new(Vec::new()),
            unknown_lib: Arc::new(Vec::new()),
            idx: BaseIndexes::default(),
            assets: imbl::OrdMap::new(),
        }
    }

    /// Builds a model from loaded records at [`Rev::ZERO`]: fills the tables, rebuilds the indexes and
    /// runs the whole invariant catalogue (the `ew check --integrity` semantics of ADR-0009 decision 5).
    ///
    /// The result does not depend on the order of `records` and `lib` (NFR-REL-07): tables and indexes
    /// are ordered maps, and records and documents of kinds without a table are kept in the line order of
    /// doc 05 §3.3 (kind rank, then the ID's bytes 8–15 big-endian, then the full ID; kinds without a rank
    /// after ranked ones, by `$k` text).
    ///
    /// Two records of one kind with one ID, or a project record among `records`, are
    /// [`ModelError::DuplicateRecord`] (the smallest such key). Two records or documents of a kind without a
    /// table with one `($k, id)` are `DuplicateRecord` too when the registry knows the kind (a reserved
    /// kind), else [`ModelError::DuplicateUnknownRecord`] (EW-CORE-009).
    pub fn from_records(
        project: Project,
        records: impl IntoIterator<Item = Record>,
        lib: impl IntoIterator<Item = LibDocument>,
    ) -> Result<Model, ModelError> {
        Model::from_records_missing(project, records, lib, &BTreeSet::new())
    }

    /// [`Model::from_records`] for a project whose library copies `missing` could not be read: a
    /// record that names one of them is no EW-INV-001 here, so the project opens (read-only, the loader's finding
    /// naming the copy); an edit that touches such a record is still refused by EW-INV-001. Nor is a violation of
    /// another rule whose records include such a referrer ([`unexplained_by_dropped_copies`]): any other
    /// violation is the error.
    ///
    /// [`unexplained_by_dropped_copies`]: crate::unexplained_by_dropped_copies
    pub fn from_records_missing(
        project: Project,
        records: impl IntoIterator<Item = Record>,
        lib: impl IntoIterator<Item = LibDocument>,
        missing: &BTreeSet<AnyKey>,
    ) -> Result<Model, ModelError> {
        let mut m = Model::new(project);
        let mut duplicates = BTreeSet::new();
        let mut unknown = Vec::new();
        let mut unknown_lib = Vec::new();
        let rows = records
            .into_iter()
            .filter_map(|r| match AnyRow::from_record(r) {
                Ok(row) => Some(row),
                Err(other) => {
                    unknown.push(*other);
                    None
                }
            })
            .collect::<Vec<_>>();
        let lib_rows = lib
            .into_iter()
            .filter_map(|d| match AnyRow::from_document(d) {
                Ok(row) => Some(row),
                Err(other) => {
                    unknown_lib.push(*other);
                    None
                }
            })
            .collect::<Vec<_>>();
        for row in rows.iter().chain(lib_rows.iter()) {
            let key = row.key();
            if key.0 == Kind::Project || get_row(&m, &key).is_some() {
                duplicates.insert(key);
                continue;
            }
            put_row(&mut m, &key, Some(row), Rev::ZERO);
        }
        if let Some(key) = duplicates.first() {
            return Err(ModelError::DuplicateRecord { key: *key });
        }
        sort_unknown(&mut unknown, |r| match r {
            Record::Unknown(v) => v,
            _ => unreachable!("only records of unknown kinds are kept aside"),
        })?;
        sort_unknown(&mut unknown_lib, |d| match d {
            LibDocument::Unknown(v) => v,
            _ => unreachable!("only documents of unknown kinds are kept aside"),
        })?;
        m.unknown = Arc::new(unknown);
        m.unknown_lib = Arc::new(unknown_lib);
        m.idx = BaseIndexes::rebuild(&m);
        let scope = Scope::full(&m);
        if missing.is_empty() {
            invariants::check(&m, &scope)?;
        } else if let Some(e) =
            invariants::unexplained_by_dropped_copies(&invariants::check_all(&m, &scope), missing)
        {
            return Err(e.clone());
        }
        Ok(m)
    }

    /// Evaluates every structural invariant on every record; the first violation, in catalogue order and
    /// then key order, is the error.
    pub fn integrity_check(&self) -> Result<(), ModelError> {
        invariants::check(self, &Scope::full(self))
    }

    /// Every violation [`Model::integrity_check`] finds, in its order, the first being its error: each
    /// rule reports every record at fault, EW-INV-024 the first fault of each connection. Empty when it passes.
    pub fn integrity_violations(&self) -> Vec<ModelError> {
        invariants::check_all(self, &Scope::full(self))
    }

    /// The model's revision.
    pub fn rev(&self) -> Rev {
        self.rev
    }

    raw_read! {
        /// The project record.
        fn project(&self) -> &Arc<Project> {
            &self.project.value
        }
    }

    raw_read! {
        /// The project row with its `changed_at`.
        fn project_row(&self) -> &Row<Project> {
            &self.project
        }
    }

    raw_read! {
        /// The table of entity kind `T`.
        fn table<T: Entity>(&self) -> &Table<T> {
            T::table(self)
        }
    }

    raw_read! {
        /// The embedded library copies.
        fn lib(&self) -> &LibraryCopies {
            &self.lib
        }
    }

    raw_read! {
        /// The base indexes.
        fn indexes(&self) -> &BaseIndexes {
            &self.idx
        }
    }

    raw_read! {
        /// Records of unknown or reserved kinds, in the line order of doc 05 §3.3.
        fn unknown_records(&self) -> &[Record] {
            &self.unknown
        }
    }

    raw_read! {
        /// Library documents of unknown kinds, by `$k`, then ID (as records of kinds without a rank).
        fn unknown_lib_documents(&self) -> &[LibDocument] {
            &self.unknown_lib
        }
    }

    raw_read! {
        /// The current row of a key, kind-erased (what a transaction puts into an op's `before`).
        fn row(&self, key: &AnyKey) -> Option<AnyRow> {
            get_row(self, key)
        }
    }

    raw_read! {
        /// The revision that last changed the row of a key; `None` when the row does not exist.
        fn row_changed_at(&self, key: &AnyKey) -> Option<Rev> {
            crate::entity::row_changed_at(self, key)
        }
    }

    raw_read! {
        /// The revision that last changed a kind's table, the project row's for [`Kind::Project`]; a kind without a
        /// table never changes ([`Rev::ZERO`]).
        fn table_changed_at(&self, kind: Kind) -> Rev {
            crate::entity::table_changed_at(self, kind)
        }
    }

    raw_read! {
        /// Whether a row exists under the key.
        fn contains(&self, key: &AnyKey) -> bool {
            get_row(self, key).is_some()
        }
    }

    raw_read! {
        /// Every key the model holds: the project row's first, then every table's rows in kind order (the order of
        /// the `entities!` list), each in ID order. Generated from the entity list, so a new record kind is listed by
        /// construction.
        fn keys(&self) -> Vec<AnyKey> {
            let mut out = Vec::new();
            out.push((Kind::Project, self.project.value.id.cast()));
            out.extend(crate::entity::table_keys(self));
            out
        }
    }

    /// The asset with this hash, if the model holds it. Not a record read: an asset's bytes never change under
    /// its hash, so a reader needs no dependency tracking for it (doc 05 §13.3).
    pub fn asset(&self, sha256: &ew_schema::Sha256) -> Option<&Asset> {
        self.assets.get(sha256)
    }

    /// Every asset the model holds, in hash order.
    pub fn assets(&self) -> impl Iterator<Item = &Asset> + '_ {
        self.assets.values()
    }

    /// The stamp of the asset store for a tracked read of whether an asset is held (`ew-derive`'s `DepKey::Assets`):
    /// the number of assets the model holds. Assets are only ever added ([`Model::put_asset`]; the model keeps every
    /// asset it was given), so the stamp changes exactly when an insert grows the set. An asset can arrive in a
    /// transaction that changes no row a reader read (an image item of another page brings the file as `data`), so
    /// such a reader depends on this stamp and not on the rows.
    pub fn assets_stamp(&self) -> Rev {
        Rev(u64::try_from(self.assets.len()).unwrap_or(u64::MAX))
    }

    /// Puts an asset into the asset store. Its bytes are named by their hash, so this is not a change of the
    /// model: no revision, no op, and putting an asset that is there already does nothing. The callers are the
    /// commit of a transaction whose ops name the asset, the store at open and the journal replay.
    pub fn put_asset(&mut self, asset: Asset) {
        if !self.assets.contains_key(asset.sha256()) {
            self.assets.insert(*asset.sha256(), asset);
        }
    }

    raw_read! {
        /// The assets the records name, by hash: the company logo of the project row
        /// ([`ew_schema::company_logo`]), the project's typeface (`settings.typeface`, doc 09 §4.8), the asset of
        /// every image or underlay page item and every picture a form copy names ([`ew_schema::FormDef::assets`]), each
        /// when the model holds its bytes. The save writes these (doc 05 §13.3),
        /// the journal carries them and the purge keeps them.
        fn referenced_assets(&self) -> std::collections::BTreeMap<ew_schema::Sha256, ew_schema::AssetRef> {
            let held = |sha: &ew_schema::Sha256| self.assets.get(sha).map(|a| *a.reference());
            let mut named: std::collections::BTreeMap<_, _> = ew_schema::company_logo(&self.project.value.extra, held)
                .map(|r| (r.sha256, r))
                .into_iter()
                .collect();
            if let Some(t) = &self.project.value.settings.typeface
                && let Some(asset) = self.assets.get(&t.asset)
            {
                named.insert(t.asset, *asset.reference());
            }
            for (_, item) in self.page_items.iter() {
                // An image's asset, and the embedded source of an underlay.
                let sha = match &item.kind {
                    ew_schema::PageItemKind::Image(image) => image.asset,
                    ew_schema::PageItemKind::Underlay(u) => u.asset,
                    _ => continue,
                };
                if let Some(asset) = self.assets.get(&sha) {
                    named.insert(sha, *asset.reference());
                }
            }
            for (_, form) in self.lib.forms.iter() {
                for (_, sha) in form.item.assets() {
                    if let Some(asset) = self.assets.get(sha) {
                        named.insert(*sha, *asset.reference());
                    }
                }
            }
            named
        }
    }

    /// Whether both models hold the same records, unknown records and index entries (`rev` and
    /// `changed_at` stamps are ignored).
    pub fn content_eq(&self, other: &Model) -> bool {
        (Arc::ptr_eq(&self.project.value, &other.project.value) || self.project.value == other.project.value)
            && same_tables(self, other)
            && self.unknown == other.unknown
            && self.unknown_lib == other.unknown_lib
            && self.idx.same_entries(&other.idx)
    }

    raw_read! {
        /// The records that name `target`, with the link they use, in link order then key order.
        fn referrers(&self, target: &AnyKey) -> Vec<(&'static LinkDecl, AnyKey)> {
            links_to(target.0)
                .flat_map(|(lid, link)| {
                    self.referrers_via(lid, target)
                        .into_iter()
                        .map(move |id| (link, (link.from, id)))
                })
                .collect()
        }
    }

    /// The referrers of `target` through one link, verified against their rows.
    pub(crate) fn referrers_via(&self, link_id: LinkId, target: &AnyKey) -> Vec<ew_schema::AnyId> {
        let link = &LINKS[link_id];
        self.idx
            .candidates(link_id, target)
            .into_iter()
            .filter(|src| {
                get_row(self, &(link.from, *src))
                    .is_some_and(|row| link.targets_of(&row).iter().any(|t| t.id() == target.1))
            })
            .collect()
    }

    raw_read! {
        /// The ops a transaction must contain to remove `key` under the delete policies (doc 03 §4.2,
        /// FR-DEV-030): the removal itself, every `cascade` referrer (transitively), every `unlink` referrer
        /// with its reference cleared (or dropped, for a mandatory field), modifications first, then removals,
        /// each in key order.
        ///
        /// Besides the link policies, the plan applies one ownership rule: some functions are owned by their
        /// representations, so removing the last one removes the function as well, and with it the connections at
        /// its CPs (`connection.a`/`b` cascade) and the definitions and bonds there (unlink, dropped). These are
        /// an interruption-point function (doc 05 §2.2 row 32, EW-INV-013) and a contact its part has no piece for
        /// ([`part_lacks_contact`], not the device's main function; doc 07 §3.3.1 rule 5). And a removed record's
        /// conflict record (the conflict with its ID whose target is of its kind) is removed with it.
        ///
        /// A referrer through a `forbid` link that the plan does not remove itself is
        /// [`ModelError::Referenced`]. The plan covers link policies only: other invariants (one main function
        /// per device, for instance) are the transaction's business and are checked by
        /// [`Model::apply_with`].
        ///
        /// Gated by `raw-read`, like the other untracked readers: the plan carries the current rows of the
        /// removed and modified records in its ops (`before`), so it reads the model. A transaction builder
        /// that holds the feature (`TxBuilder` in `ew-commands`) calls it; [`Model::apply_with`] consumes the
        /// ops.
        fn delete_plan(&self, key: &AnyKey) -> Result<Vec<Op>, ModelError> {
            self.delete_plan_many(std::slice::from_ref(key))
        }
    }

    raw_read! {
        /// The plan of [`Model::delete_plan`] for several roots at once: one plan that removes every key
        /// in `keys` with everything the delete policies take along. The result does not depend on the
        /// order of `keys`, and a root that another root's cascade removes is planned once. Every root
        /// must exist ([`ModelError::NotFound`] for the first missing one, in the order given).
        fn delete_plan_many(&self, keys: &[AnyKey]) -> Result<Vec<Op>, ModelError> {
            for key in keys {
                if key.0 == Kind::Project {
                    return Err(ModelError::Malformed {
                        key: *key,
                        reason: "the project row cannot be removed",
                    });
                }
                if get_row(self, key).is_none() {
                    return Err(ModelError::NotFound { key: *key });
                }
            }
            let mut deleted: BTreeSet<AnyKey> = keys.iter().copied().collect();
            let mut work: Vec<AnyKey> = deleted.iter().copied().collect();
            let mut blockers: BTreeSet<(AnyKey, LinkId, AnyKey)> = BTreeSet::new();
            let mut unlinks: BTreeMap<AnyKey, BTreeSet<LinkId>> = BTreeMap::new();
            loop {
                while let Some(target) = work.pop() {
                    for (lid, link) in links_to(target.0) {
                        for src in self.referrers_via(lid, &target) {
                            let referrer = (link.from, src);
                            let drop = match (link.policy, link.unlink) {
                                (Policy::Cascade, _) => true,
                                (Policy::Forbid, _) => {
                                    blockers.insert((referrer, lid, target));
                                    false
                                }
                                (Policy::Unlink, Some(unlink)) => {
                                    let row = get_row(self, &referrer).expect("verified referrer");
                                    let dropped = unlink(&row, &deleted).is_none();
                                    if !dropped {
                                        unlinks.entry(referrer).or_default().insert(lid);
                                    }
                                    dropped
                                }
                                (Policy::Unlink, None) => {
                                    unreachable!("unlink link {} without unlink fn", link.path())
                                }
                            };
                            if drop && deleted.insert(referrer) {
                                work.push(referrer);
                            }
                        }
                    }
                }
                let orphans = self.orphaned_functions(&deleted);
                if orphans.is_empty() {
                    break;
                }
                for f in orphans {
                    deleted.insert(f);
                    work.push(f);
                }
            }
            // A record's conflict goes with it: it shares the record's ID, and its target's kind varies,
            // so this is a rule of the plan, not a link.
            let conflicts: Vec<AnyKey> = deleted
                .iter()
                .filter(|key| key.0 != Kind::Conflict)
                .filter(|key| {
                    self.conflicts
                        .get(&key.1.cast())
                        .is_some_and(|c| c.target_kind() == Some(key.0.name()))
                })
                .map(|key| (Kind::Conflict, key.1))
                .collect();
            deleted.extend(conflicts);
            if let Some((referrer, lid, target)) = blockers.iter().find(|(r, _, _)| !deleted.contains(r)) {
                return Err(ModelError::Referenced {
                    link: LINKS[*lid].path(),
                    target: *target,
                    referrer: *referrer,
                });
            }
            let mut ops = Vec::new();
            for (referrer, lids) in &unlinks {
                if deleted.contains(referrer) {
                    continue;
                }
                let before = get_row(self, referrer).expect("verified referrer");
                let mut after = before.clone();
                for lid in lids {
                    let unlink = LINKS[*lid].unlink.expect("unlink link");
                    after = unlink(&after, &deleted).expect("a modifying unlink keeps its record");
                }
                ops.push(Op::update(before, after));
            }
            for k in &deleted {
                ops.push(Op::delete(get_row(self, k).expect("planned row exists")));
            }
            Ok(ops)
        }
    }

    /// The functions owned by their representations ([`Model::delete_plan`]) that a planned removal leaves without
    /// one: named by a removed representation, not removed themselves, and every representation of theirs removed.
    fn orphaned_functions(&self, deleted: &BTreeSet<AnyKey>) -> BTreeSet<AnyKey> {
        let mut out = BTreeSet::new();
        let reps = deleted
            .range((Kind::Representation, ew_ids::Id::from_uuid(ew_ids::Uuid::nil()))..)
            .take_while(|k| k.0 == Kind::Representation);
        for key in reps {
            let Some(rep) = self.reps.get(&key.1.cast()) else {
                continue;
            };
            for f in rep
                .functions
                .iter()
                .chain(rep.pin_map.iter().map(|p| &p.function))
            {
                let fkey = (Kind::Function, f.cast());
                if deleted.contains(&fkey) || out.contains(&fkey) {
                    continue;
                }
                let owned = self.functions.get(f).is_some_and(|f| {
                    let lacked = || {
                        (f.device.and_then(|d| self.devices.get(&d))).is_some_and(|d| {
                            let of_device = (self.idx.functions_by_device.get(&d.id))
                                .filter_map(|f| self.functions.get(f).map(|f| &**f));
                            part_lacks_contact(
                                d,
                                f,
                                of_device,
                                |p| self.lib.parts.get(&p).map(|c| &c.item),
                                |n| self.lib.fndefs.get(&n).map(|c| &c.item),
                            )
                        })
                    };
                    matches!(f.kind, FunctionKind::Ip(_)) || f.role != FnRole::Main && lacked()
                });
                let all_reps_removed = self
                    .idx
                    .reps_by_function
                    .get(f)
                    .all(|r| deleted.contains(&(Kind::Representation, r.cast())));
                if owned && all_reps_removed {
                    out.insert(fkey);
                }
            }
        }
        out
    }
}

/// Whether function `f` is a contact without a piece of its device's part: it names none and prints names the program
/// gave (doc 07 §3.3.1 rule 5).
#[must_use]
pub fn left_over(f: &Function) -> bool {
    f.template_entry.is_none() && f.cp_overrides.iter().any(|o| o.by_program)
}

/// Whether function `f` of `device` is a contact its part has no piece for: a contact by its definition, whose use (the
/// device's own parts, or its added part) draws pieces, and which either was kept from another part ([`left_over`]) or
/// has none: the pin derivation gives it none of its own ([`template_entry_of_function`], one function to a piece:
/// [`piece_owners`]) and no free contact of its kind stands for it (a change-over for a normally open or closed one). A
/// part without pieces says nothing of its contacts, and a device without a part neither. `functions` are those of
/// `device`; `part` and `def` read a part copy and a definition copy.
#[must_use]
pub fn part_lacks_contact<'a>(
    device: &Device,
    f: &Function,
    functions: impl IntoIterator<Item = &'a Function>,
    part: impl Fn(Id<Part>) -> Option<&'a Part>,
    def: impl Fn(Id<FnDef>) -> Option<&'a FnDef>,
) -> bool {
    let group = |x: &Function| (x.added).filter(|n| device.parts.iter().any(|u| u.added == Some(*n)));
    let its = group(f);
    let parts: Vec<(Id<Part>, &Part)> = (device.parts.iter())
        .filter(|u| u.added == its)
        .filter_map(|u| part(u.part.copy).map(|p| (u.part.copy, p)))
        .collect();
    let Some(kind) = def(f.def).map(|d| &d.contact_kind).filter(|k| k.is_contact()) else {
        return false;
    };
    if parts.iter().all(|(_, p)| p.function_template.is_empty()) {
        return false;
    }
    if left_over(f) {
        return true;
    }
    let entry_def =
        |t: &TemplateFn| ew_ids::v5::lib_copy_id::<FnDef>(t.fndef.library.as_uuid(), t.fndef.item.as_uuid());
    let rows: Vec<(Id<Part>, Id<Function>, usize, &Function)> = (functions.into_iter())
        .filter(|x| group(x) == its)
        .filter_map(|x| {
            let uses = parts.iter().map(|&(copy, p)| (copy, its, p));
            let names = |t: &TemplateFn| entry_def(t) == x.def;
            let (copy, _, n) = template_entry_of_function(uses, x.added, x.template_entry, names)?;
            Some((copy, x.id, n, x))
        })
        .collect();
    let mut held: BTreeSet<(Id<Part>, usize)> = BTreeSet::new();
    for (copy, _) in &parts {
        let of_copy = rows.iter().filter(|r| r.0 == *copy).map(|r| (r.1, r.2, r.3));
        for (owner, n) in piece_owners(of_copy) {
            if owner == f.id {
                return false;
            }
            held.insert((*copy, n));
        }
    }
    !(parts.iter()).any(|(copy, p)| {
        (p.function_template.iter().enumerate()).any(|(n, t)| {
            !held.contains(&(*copy, n))
                && def(entry_def(t))
                    .is_some_and(|d| d.contact_kind == *kind || d.contact_kind == ContactKind::Co)
        })
    })
}

/// The one function that has each piece, among functions that follow one: of several that follow the same, the one that
/// names it, then the main one, then the first by ID. The others are contacts beyond the part's. Each row: the function,
/// the piece it follows, and its record.
pub fn piece_owners<'a>(
    rows: impl IntoIterator<Item = (Id<Function>, usize, &'a Function)>,
) -> BTreeMap<Id<Function>, usize> {
    let mut rows: Vec<_> = (rows.into_iter())
        .map(|(f, n, func)| {
            let names = func.template_entry.map(usize::from) == Some(n);
            (!names, func.role != FnRole::Main, f, n)
        })
        .collect();
    rows.sort_unstable();
    let mut taken = BTreeSet::new();
    (rows.into_iter())
        .filter(|(.., n)| taken.insert(*n))
        .map(|(_, _, f, n)| (f, n))
        .collect()
}

/// The sort key of a record or library document of a kind without a table: doc 05 §3.3's line order.
///
/// 1. Kinds with a rank in the [`KindRegistry`] (reserved record kinds) come first, by rank; kinds without
///    one (newer kinds, library kinds) follow, by their `$k` text.
/// 2. Then the ID's bytes 8–15 read as a big-endian `u64` (its random bits), then the full ID; a record
///    without a UUID `id` sorts after those with one.
/// 3. Then the canonical compact JSON, so that the order is total and independent of the input order.
type UnknownOrder = ((u8, u8, String), (bool, u64, [u8; 16]), String);

fn unknown_kind_and_id(v: &serde_json::Value) -> (Option<&str>, Option<ew_ids::Uuid>) {
    let k = v.get("$k").and_then(serde_json::Value::as_str);
    let id = v
        .get("id")
        .and_then(serde_json::Value::as_str)
        .and_then(|s| s.parse::<ew_ids::Id<()>>().ok())
        .map(|id| id.as_uuid());
    (k, id)
}

fn unknown_order(v: &serde_json::Value) -> UnknownOrder {
    let (k, id) = unknown_kind_and_id(v);
    let kind = match k.and_then(Kind::from_name).and_then(KindRegistry::rank) {
        Some(rank) => (0, rank, String::new()),
        None => (1, 0, k.unwrap_or_default().to_owned()),
    };
    let id = match id {
        Some(u) => {
            let b = *u.as_bytes();
            let random = u64::from_be_bytes(b[8..16].try_into().expect("eight bytes"));
            (false, random, b)
        }
        None => (true, 0, [0; 16]),
    };
    (kind, id, serde_json::to_string(v).unwrap_or_default())
}

/// Sorts records or documents of unknown kinds into line order and rejects a duplicate `($k, id)`.
fn sort_unknown<T>(items: &mut [T], value: impl Fn(&T) -> &serde_json::Value) -> Result<(), ModelError> {
    items.sort_by_cached_key(|item| unknown_order(value(item)));
    let mut seen: BTreeSet<(&str, ew_ids::Uuid)> = BTreeSet::new();
    let mut duplicates: BTreeSet<(&str, ew_ids::Uuid)> = BTreeSet::new();
    for item in items.iter() {
        if let (Some(k), Some(id)) = unknown_kind_and_id(value(item)) {
            if !seen.insert((k, id)) {
                duplicates.insert((k, id));
            }
        }
    }
    match duplicates.first() {
        None => Ok(()),
        Some((k, id)) => Err(match Kind::from_name(k) {
            Some(kind) => ModelError::DuplicateRecord {
                key: (kind, ew_ids::Id::from_uuid(*id)),
            },
            None => ModelError::DuplicateUnknownRecord {
                kind: (*k).to_owned(),
                id: ew_ids::Id::from_uuid(*id),
            },
        }),
    }
}

#[cfg(test)]
mod tests {
    use ew_ids::{Id, Uuid};
    use ew_schema::{Kind, Record};

    use crate::entity::table_keys;
    use crate::fixture;

    use super::Model;

    /// [`Model::keys`] is the project key first, then every row of every table, and it lists a page item and a
    /// structure box like any other row.
    #[test]
    fn keys_lists_every_row() {
        let (project, mut records, lib) = fixture::mini_project_parts();
        let item: Id<ew_schema::PageItem> = Id::from_uuid(Uuid::from_u128(0x9001));
        let structure_box: Id<ew_schema::StructureBox> = Id::from_uuid(Uuid::from_u128(0x9002));
        records.push(Record::PageItem(fixture::graphic_line(item, fixture::PAGE_101)));
        records.push(Record::StructureBox(fixture::structure_box(
            structure_box,
            fixture::PAGE_101,
            Some(fixture::LOC),
            None,
        )));
        let model = Model::from_records(project, records, lib).expect("the model is valid");
        let mut expected = vec![(Kind::Project, model.project().id.cast())];
        expected.extend(table_keys(&model));
        let keys = model.keys();
        assert_eq!(keys, expected, "project first, then every table in kind order");
        assert!(keys.contains(&(Kind::PageItem, item.cast())));
        assert!(keys.contains(&(Kind::StructureBox, structure_box.cast())));
    }
}
