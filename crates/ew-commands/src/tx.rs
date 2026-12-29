// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! [`TxBuilder`]: the scratch snapshot with read-your-writes that a command and the normalisers write
//! through (ADR-0008, ARCH §5.2), and the [`ReadSet`] it records for the optimistic rebase of previews.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ew_derive::CpRef;
use ew_ids::{EntropyError, Id, IdSource, UnixTime, Uuid, V7Generator};
use ew_model::{AnyKey, AnyRow, Asset, EndpointKey, Entity, Model, Op, Rev, RowId};
use ew_schema::{
    AnyId, AssetError, AssetRef, Bond, Channel, Conductor, Connection, Device, Endpoint, Function, Junction,
    Kind, MacroInstance, MediumDef, Page, PotentialDef, Project, Representation, Section, Sha256,
};
use sha2::Digest;

use crate::error::CmdError;
use crate::kept::PointPlaces;
use ew_l10n::Text;

/// An index read of a transaction: which base index was asked for which key. The read set stores the
/// IDs the base index answered, and the rebase check asks again.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum IndexRead {
    /// `Function.device` → functions.
    FunctionsByDevice(Id<Device>),
    /// `Representation.functions` / `pin_map[].function` → representations.
    RepsByFunction(Id<Function>),
    /// `Representation.page` → representations.
    RepsByPage(Id<Page>),
    /// `Connection.a`/`b` at one endpoint → connections.
    ConnectionsAt(EndpointKey),
    /// `Connection.a`/`b` at any CP of a function → connections.
    ConnectionsOfFunction(Id<Function>),
    /// `Connection.page` → connections.
    ConnectionsByPage(Id<Page>),
    /// `Junction.page` → junctions.
    JunctionsByPage(Id<Page>),
    /// `Terminal.strip` → terminal devices.
    TerminalsByStrip(Id<Device>),
    /// `Conductor.cable` → conductors.
    ConductorsByCable(Id<Device>),
    /// `Page.folio.section` → pages.
    PagesBySection(Id<Section>),
    /// `PotentialDef.at` → potential definitions.
    PotentialDefsAt(EndpointKey),
    /// `Bond.a`/`b` → bonds.
    BondsAt(EndpointKey),
    /// `Channel.module` → channels (the generic referrer index of the link).
    ChannelsOfModule(Id<Device>),
    /// `Channel.binding` at any CP of a function → channels (the generic referrer index of the link).
    ChannelsAtFunction(Id<Function>),
    /// `PageItem.page` → page items.
    PageItemsByPage(Id<Page>),
    /// `StructureBox.page` → structure boxes.
    StructureBoxesByPage(Id<Page>),
    /// `PageItem.kind.wire_marker.connections[]` → the wire markers listing a connection (the generic referrer
    /// index of the link).
    MarkersOfConnection(Id<Connection>),
    /// `MacroInstance.members[][1]` → the macro instances listing a record as a member (the generic referrer index
    /// of the kind-erased link, keyed under its nominal kind `Page`).
    MacroInstancesOfMember(AnyId),
    /// `Placement.device` → placements.
    PlacementsOfDevice(Id<Device>),
    /// `Placement.carrier` (a carrier) → placements.
    PlacementsOnCarrier(Id<ew_schema::Carrier>),
    /// `Placement.carrier` (a surface itself) → placements.
    PlacementsOnSurface(Id<ew_schema::MountingSurface>),
    /// `Carrier.surface` → carriers.
    CarriersOfSurface(Id<ew_schema::MountingSurface>),
    /// `Device.parent` → child devices.
    DeviceChildren(Id<Device>),
}

/// The referrers of `target` through the link `from.field`, in ID order (the generic referrer index serves
/// the links that have no named index of their own).
fn referrers_through(idx: &ew_model::BaseIndexes, from: Kind, field: &str, target: AnyKey) -> Vec<AnyId> {
    let link = ew_model::LINKS
        .iter()
        .position(|l| l.from == from && l.field == field);
    // a misspelt field name would answer nothing, silently: the tests below name every link this file reads
    debug_assert!(
        link.is_some(),
        "the link {from:?}.{field} is not declared in ew_model::LINKS"
    );
    let Some(link) = link else {
        return Vec::new();
    };
    idx.referrers()
        .get(&target)
        .filter(|(l, _)| *l == link)
        .map(|(_, src)| *src)
        .collect()
}

impl IndexRead {
    /// What the base index of `model` answers, in ID order.
    fn base_ids(self, model: &Model) -> Vec<AnyId> {
        let idx = model.indexes();
        let ids: Vec<AnyId> = match self {
            IndexRead::FunctionsByDevice(d) => idx.functions_by_device().get(&d).map(|v| v.cast()).collect(),
            IndexRead::RepsByFunction(f) => idx.reps_by_function().get(&f).map(|v| v.cast()).collect(),
            IndexRead::RepsByPage(p) => idx.reps_by_page().get(&p).map(|v| v.cast()).collect(),
            IndexRead::ConnectionsAt(e) => idx.connections_by_endpoint().get(&e).map(|v| v.cast()).collect(),
            IndexRead::ConnectionsOfFunction(f) => {
                let set: BTreeSet<AnyId> = idx
                    .connections_by_endpoint()
                    .range(EndpointKey::cps_of(f))
                    .flat_map(|(_, b)| b.values().map(|v| v.cast()))
                    .collect();
                set.into_iter().collect()
            }
            IndexRead::ConnectionsByPage(p) => idx.connections_by_page().get(&p).map(|v| v.cast()).collect(),
            IndexRead::JunctionsByPage(p) => idx.junctions_by_page().get(&p).map(|v| v.cast()).collect(),
            IndexRead::TerminalsByStrip(d) => idx.terminals_by_strip().get(&d).map(|v| v.cast()).collect(),
            IndexRead::ConductorsByCable(d) => idx.conductors_by_cable().get(&d).map(|v| v.cast()).collect(),
            IndexRead::PagesBySection(s) => idx.pages_by_section().get(&s).map(|v| v.cast()).collect(),
            IndexRead::PotentialDefsAt(e) => idx
                .potential_defs_by_endpoint()
                .get(&e)
                .map(|v| v.cast())
                .collect(),
            IndexRead::BondsAt(e) => idx.bonds_by_endpoint().get(&e).map(|v| v.cast()).collect(),
            IndexRead::ChannelsOfModule(m) => {
                referrers_through(idx, Kind::Channel, "module", (Kind::Device, m.cast()))
            }
            IndexRead::ChannelsAtFunction(f) => {
                referrers_through(idx, Kind::Channel, "binding.cp[0]", (Kind::Function, f.cast()))
            }
            IndexRead::PageItemsByPage(p) => idx.page_items_by_page().get(&p).map(|v| v.cast()).collect(),
            IndexRead::StructureBoxesByPage(p) => {
                idx.structure_boxes_by_page().get(&p).map(|v| v.cast()).collect()
            }
            IndexRead::MarkersOfConnection(c) => referrers_through(
                idx,
                Kind::PageItem,
                "kind.wire_marker.connections[]",
                (Kind::Connection, c.cast()),
            ),
            IndexRead::MacroInstancesOfMember(m) => {
                referrers_through(idx, Kind::MacroInstance, "members[][1]", (Kind::Page, m))
            }
            IndexRead::PlacementsOfDevice(d) => {
                idx.placements_by_device().get(&d).map(|v| v.cast()).collect()
            }
            IndexRead::PlacementsOnCarrier(c) => {
                idx.placements_by_carrier().get(&c).map(|v| v.cast()).collect()
            }
            IndexRead::PlacementsOnSurface(s) => {
                idx.placements_by_surface().get(&s).map(|v| v.cast()).collect()
            }
            IndexRead::CarriersOfSurface(s) => idx.carriers_by_surface().get(&s).map(|v| v.cast()).collect(),
            IndexRead::DeviceChildren(d) => idx.device_children().get(&d).map(|v| v.cast()).collect(),
        };
        ids
    }
}

/// The base reads of a transaction (ADR-0008 "jobs return prepared transactions with their read set"):
/// rows, index lookups and whole-table scans. A prepared transaction may be applied to a later snapshot
/// only if none of them changed in between ([`ReadSet::unchanged_since`]).
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct ReadSet {
    /// Row keys, with whether the row existed in the base.
    rows: BTreeMap<AnyKey, bool>,
    /// Index lookups with the IDs the base index answered.
    indexes: BTreeMap<IndexRead, Vec<AnyId>>,
    /// Kinds whose whole table was scanned.
    tables: BTreeSet<Kind>,
}

impl ReadSet {
    /// Whether nothing was read.
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty() && self.indexes.is_empty() && self.tables.is_empty()
    }

    /// The number of recorded reads.
    pub fn len(&self) -> usize {
        self.rows.len() + self.indexes.len() + self.tables.len()
    }

    /// The row keys read, in key order.
    pub fn rows(&self) -> impl Iterator<Item = &AnyKey> + '_ {
        self.rows.keys()
    }

    /// Whether every read gives the same answer on `model` as on the snapshot of revision `since` the
    /// reads were made on: no read row was inserted, changed or removed after `since`, every index lookup
    /// answers the same IDs, and no scanned table changed after `since`.
    pub fn unchanged_since(&self, model: &Model, since: Rev) -> bool {
        self.rows
            .iter()
            .all(|(key, present)| match model.row_changed_at(key) {
                Some(rev) => *present && rev <= since,
                None => !*present,
            })
            && self
                .indexes
                .iter()
                .all(|(read, ids)| read.base_ids(model) == *ids)
            && self
                .tables
                .iter()
                .all(|kind| model.table_changed_at(*kind) <= since)
    }
}

/// A notice of a transaction, worded on its state once the normalisers are done ([`TxBuilder::notice_named`]).
type Said = Box<dyn Fn(&TxBuilder<'_>) -> Option<Text>>;

/// Lends a `&mut dyn IdSource` to a [`V7Generator`].
struct ByRef<'s>(&'s mut dyn IdSource);

impl IdSource for ByRef<'_> {
    fn now(&mut self) -> UnixTime {
        self.0.now()
    }

    fn fill(&mut self, buf: &mut [u8]) -> Result<(), EntropyError> {
        self.0.fill(buf)
    }
}

/// The first key of a kind in key order.
fn first_key(kind: Kind) -> AnyKey {
    (kind, Id::from_uuid(Uuid::nil()))
}

/// Where a transaction moved what stood at connection points ([`TxBuilder::move_cps`]): how a wire is known whose clamp
/// moved, each end by itself, also where its two clamps changed places.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct MovedCps {
    /// The point before the transaction and the point now; one nothing was moved from is left out.
    to: BTreeMap<CpRef, CpRef>,
    /// The wires that stayed at their points while the rest moved.
    stayed: BTreeSet<Id<Connection>>,
}

impl MovedCps {
    /// Where the end of `wire` that stood at `cp` before the transaction was moved to; `cp` where nothing moved it.
    pub fn now(&self, wire: Id<Connection>, cp: CpRef) -> CpRef {
        let there = self.to.get(&cp).filter(|_| !self.stayed.contains(&wire));
        there.copied().unwrap_or(cp)
    }

    /// Notes a further move, `asked` the points that had something at them with where it went.
    fn then(&mut self, asked: BTreeMap<CpRef, CpRef>) {
        let known: BTreeSet<CpRef> = self.to.keys().copied().collect();
        for there in self.to.values_mut() {
            *there = asked.get(there).copied().unwrap_or(*there);
        }
        (self.to).extend(asked.into_iter().filter(|(from, _)| !known.contains(from)));
    }
}

/// The scratch snapshot of one transaction: a base [`Model`] plus pending row puts, with read-your-writes.
///
/// - Reads (`get`, `iter`, the index lookups) see the pending puts and record what they read from the base
///   in the [`ReadSet`].
/// - Writes (`put`, `insert`, `update`, `delete`) go to the pending map; `delete` includes the cascade and
///   unlink ops of the delete policies (`Model::delete_plan`).
/// - New IDs come from [`TxBuilder::mint`], which draws on the session's injected [`IdSource`], so a
///   seeded source makes a command sequence reproducible (ADR-0008).
/// - [`TxBuilder::ops`] turns the pending puts into one `Op` per changed key, in key order, with `before`
///   taken from the base.
///
/// Only the session's commit pipeline constructs one ([`crate::Engine`]).
pub struct TxBuilder<'a> {
    base: &'a Model,
    pending: BTreeMap<AnyKey, Option<AnyRow>>,
    inserted: Vec<AnyKey>,
    ids: &'a mut dyn IdSource,
    reads: RefCell<ReadSet>,
    source: &'static str,
    /// The planning snapshot of [`TxBuilder::delete_many`]: the base with the pending puts applied
    /// without invariants (`Model::apply_unchecked`), kept up to date incrementally.
    scratch: Option<Model>,
    /// The keys written since `scratch` was last brought up to date.
    stale: BTreeSet<AnyKey>,
    /// The notices of the command and the normalisers ([`TxBuilder::notice`], [`TxBuilder::notice_named`]), in
    /// emission order, worded when the transaction is done ([`TxBuilder::take_notices`]).
    notices: Vec<Said>,
    /// What to do next, said after every notice ([`TxBuilder::advise`]).
    advice: Vec<Said>,
    /// The assets this transaction brings ([`TxBuilder::put_asset`]), by hash.
    assets: BTreeMap<Sha256, Asset>,
    /// The representations whose texts are placed anew ([`TxBuilder::place_texts_anew`]).
    texts_anew: BTreeSet<Id<Representation>>,
    /// The pages of the moves to another page that keep wires as pairs ([`TxBuilder::moved_between`]).
    moved_pages: BTreeSet<Id<Page>>,
    /// The interruption points those moves made, in the planner's order ([`TxBuilder::may_stand`]).
    points: Vec<PointPlaces>,
    /// The connections reported by moves and pastes ([`TxBuilder::wire_moved`]), with the displacement of a wire whose
    /// two ends moved together (`None` when pulled along, cut or pasted).
    moved_wires: BTreeMap<Id<Connection>, Option<ew_units::Pt2>>,
    /// Where what stood at a connection point went ([`TxBuilder::move_cps`]).
    moved_cps: MovedCps,
    /// Box functions whose pins were already mapped onto their new part in this transaction
    /// (`normalise::part_functions`), so a later normaliser pass does not map them again.
    settled_boxes: BTreeSet<Id<Function>>,
}

impl std::fmt::Debug for TxBuilder<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TxBuilder")
            .field("base_rev", &self.base.rev())
            .field("pending", &self.pending.len())
            .field("source", &self.source)
            .finish_non_exhaustive()
    }
}

impl<'a> TxBuilder<'a> {
    /// A builder over `base` drawing new IDs from `ids`.
    pub(crate) fn new(base: &'a Model, ids: &'a mut dyn IdSource) -> TxBuilder<'a> {
        TxBuilder {
            base,
            pending: BTreeMap::new(),
            inserted: Vec::new(),
            ids,
            reads: RefCell::new(ReadSet::default()),
            source: "",
            scratch: None,
            stale: BTreeSet::new(),
            notices: Vec::new(),
            advice: Vec::new(),
            assets: BTreeMap::new(),
            texts_anew: BTreeSet::new(),
            moved_pages: BTreeSet::new(),
            points: Vec::new(),
            moved_wires: BTreeMap::new(),
            moved_cps: MovedCps::default(),
            settled_boxes: BTreeSet::new(),
        }
    }

    /// Says that a move that keeps wires as pairs took symbols from page `from` to page `to`: both are read as they
    /// print (doc 06a §6.1).
    pub(crate) fn moved_between(&mut self, from: Id<Page>, to: Id<Page>) {
        self.moved_pages.extend([from, to]);
    }

    /// The pages of the transaction's moves ([`Self::moved_between`]).
    pub(crate) fn moved_pages(&self) -> &BTreeSet<Id<Page>> {
        &self.moved_pages
    }

    /// Says where else a point a move made may stand.
    pub(crate) fn may_stand(&mut self, point: PointPlaces) {
        self.points.push(point);
    }

    /// Whether `wire` has an interruption point waiting for [`crate::commands::move_keep::settle`].
    pub(crate) fn has_pending_point(&self, wire: Id<Connection>) -> bool {
        self.points.iter().any(|p| p.wire == wire)
    }

    /// Takes the points of [`Self::may_stand`].
    pub(crate) fn take_points(&mut self) -> Vec<PointPlaces> {
        std::mem::take(&mut self.points)
    }

    /// Reports a wire written by a move or a paste (doc 06 §3.6 "What goes with what moves"): `by` is the displacement
    /// of a wire whose two ends moved together, `None` when pulled along, cut or pasted.
    pub(crate) fn wire_moved(&mut self, wire: Id<Connection>, by: Option<ew_units::Pt2>) {
        self.moved_wires
            .entry(wire)
            .and_modify(|prev| {
                if *prev != by {
                    *prev = None;
                }
            })
            .or_insert(by);
    }

    /// Takes the connections of [`Self::wire_moved`].
    pub(crate) fn take_moved_wires(&mut self) -> BTreeMap<Id<Connection>, Option<ew_units::Pt2>> {
        std::mem::take(&mut self.moved_wires)
    }

    /// Records that the transaction read the whole project: what a page prints follows from records of every kind.
    pub(crate) fn read_everything(&self) {
        self.reads.borrow_mut().tables.extend(Kind::ALL);
    }

    /// Has the texts of `rep` placed anew (doc 06a §5.5 rule 4): the program holds none of them where it stood, and the
    /// normaliser `kept_texts` empties their kept places. Only a command knows its own move from a hand's, which takes
    /// the texts along: both change nothing but the position.
    pub(crate) fn place_texts_anew(&mut self, rep: Id<Representation>) {
        self.texts_anew.insert(rep);
    }

    /// The representations whose texts are placed anew.
    pub(crate) fn texts_anew(&self) -> &BTreeSet<Id<Representation>> {
        &self.texts_anew
    }

    /// Marks box function `f` as having had its pins mapped onto its new part in this transaction.
    pub(crate) fn settle_box(&mut self, f: Id<Function>) {
        self.settled_boxes.insert(f);
    }

    /// Whether function `f` already had its pins mapped onto its new part, or took its piece of it, in this
    /// transaction.
    pub(crate) fn box_settled(&self, f: Id<Function>) -> bool {
        self.settled_boxes.contains(&f)
    }

    /// Records a notice for the command's outcome (`Outcome::notices`) whose words name nothing the transaction makes
    /// or numbers (a page's folio, a wire it removes, a count): what a normaliser left undone and why (surplus channels
    /// kept). A notice that names a record of the transaction is [`TxBuilder::notice_named`]. A notice equal to one
    /// recorded already is dropped, so a normaliser that runs in several passes reports a condition once.
    pub fn notice(&mut self, text: Text) {
        self.notices.push(Box::new(move |_| Some(text.clone())));
    }

    /// Records a notice worded from the records as the transaction leaves them: `said` runs once the normalisers are
    /// done, on the transaction's state, so a record the transaction makes or renumbers is named as its page shows it
    /// (a pasted device by the tag online numbering gave it, `-106A1`, never its source's `-201K1` or a bare `-K`);
    /// `None` where what it reports no longer holds.
    pub fn notice_named(&mut self, said: impl Fn(&TxBuilder<'_>) -> Option<Text> + 'static) {
        self.notices.push(Box::new(said));
    }

    /// Records what a person does next, worded as [`TxBuilder::notice_named`]: it stands after every notice, a
    /// normaliser's too, so what the change took away is read first.
    pub(crate) fn advise(&mut self, said: impl Fn(&TxBuilder<'_>) -> Option<Text> + 'static) {
        self.advice.push(Box::new(said));
    }

    /// Records a notice that names the device `device` by its tag as the transaction leaves it ([`notice_named`]):
    /// `said` words the notice with that tag.
    ///
    /// [`notice_named`]: TxBuilder::notice_named
    pub(crate) fn notice_naming(
        &mut self,
        device: Id<Device>,
        said: impl Fn(ew_l10n::TextArg) -> Text + 'static,
    ) {
        self.notice_named(move |tx| Some(said(crate::words::device(tx, device))));
    }

    /// Records a notice that `channel` is unbound, dropped when the channel is bound again before the transaction
    /// ends (a normaliser later in the pipeline may bind it in the same step); worded as [`TxBuilder::notice_named`].
    pub fn notice_while_unbound(
        &mut self,
        channel: Id<Channel>,
        said: impl Fn(&TxBuilder<'_>) -> Text + 'static,
    ) {
        self.notice_named(move |tx| {
            let bound = tx.get::<Channel>(channel).is_some_and(|c| c.binding.is_some());
            (!bound).then(|| said(tx))
        });
    }

    /// The recorded notices, each worded on the transaction's state as the normalisers left it, in their order, the
    /// advice last, without repeats.
    ///
    /// # Errors
    ///
    /// [`CmdError::Internal`] where that state cannot be built.
    pub(crate) fn take_notices(&mut self) -> Result<Vec<Text>, CmdError> {
        let mut notices = std::mem::take(&mut self.notices);
        notices.append(&mut self.advice);
        if notices.is_empty() {
            return Ok(Vec::new());
        }
        let done = self.planning_model()?.clone();
        // mint: a transaction that only reads (the notices' words); it makes no new ID.
        let mut ids = ew_ids::SystemSource;
        let view = TxBuilder::new(&done, &mut ids);
        let mut out: Vec<Text> = Vec::new();
        for said in &notices {
            if let Some(text) = said(&view)
                && !out.contains(&text)
            {
                out.push(text);
            }
        }
        Ok(out)
    }

    /// Names the command or normaliser now writing, for [`TxBuilder::reject`].
    pub(crate) fn set_source(&mut self, source: &'static str) {
        self.source = source;
    }

    /// The command or normaliser now writing.
    pub fn source(&self) -> &'static str {
        self.source
    }

    /// The base snapshot's revision.
    pub fn base_rev(&self) -> Rev {
        self.base.rev()
    }

    /// The base snapshot itself, for comparisons with the state before the transaction (online numbering
    /// compares base and candidate collisions). Reads through it are **not** recorded in the read set:
    /// use it only for facts that the transaction's recorded reads also depend on.
    pub(crate) fn base_model(&self) -> &'a Model {
        self.base
    }

    // -----------------------------------------------------------------------------------------------------
    // Reads

    fn note_row(&self, key: AnyKey, present: bool) {
        self.reads.borrow_mut().rows.entry(key).or_insert(present);
    }

    /// The current row of a key (pending put, else base), kind-erased; a connection or a junction as read
    /// ([`TxBuilder::as_read`]).
    pub fn row(&self, key: &AnyKey) -> Option<AnyRow> {
        if let Some(p) = self.pending.get(key) {
            return p.clone().map(|r| self.as_read(r));
        }
        let row = self.base.row(key);
        self.note_row(*key, row.is_some());
        row.map(|r| self.as_read(r))
    }

    /// The base row of a key, ignoring pending puts (normalisers compare old and new endpoints); a connection or a
    /// junction as read.
    pub fn base_row(&self, key: &AnyKey) -> Option<AnyRow> {
        let row = self.base.row(key);
        self.note_row(*key, row.is_some());
        row.map(|r| self.as_read(r))
    }

    /// A connection's or a junction's row as the commands read it: its route's vertices and its point on the grid's
    /// own number where they lie within 1 nm of a position of its page's grid (`ew_derive::read_connection`,
    /// `ew_derive::read_junction`, docs/design/06a-drafting.md §2.1), so that a drawing of an older build compares
    /// with its pins by equal numbers. A command that writes the record writes it as read; any other row as it is.
    fn as_read(&self, row: AnyRow) -> AnyRow {
        let page = match &row {
            AnyRow::Connection(c) => c.page,
            AnyRow::Junction(j) => Some(j.page),
            _ => return row,
        };
        let Some(page) = page else { return row };
        let key: AnyKey = (Kind::Page, page.cast());
        let page_row = match self.pending.get(&key) {
            Some(p) => p.clone(),
            None => self.base.row(&key),
        };
        let Some(grid) = page_row.as_ref().and_then(|r| r.get::<Page>()).map(|p| p.grid) else {
            return row;
        };
        match row {
            AnyRow::Connection(c) => AnyRow::Connection(ew_derive::read_connection(&c, grid)),
            AnyRow::Junction(j) => AnyRow::Junction(ew_derive::read_junction(&j, grid)),
            other => other,
        }
    }

    /// The current record of kind `T` with this ID.
    pub fn get<T: Entity>(&self, id: RowId<T>) -> Option<Arc<T>> {
        self.row(&T::key(id)).and_then(|r| r.get::<T>().cloned())
    }

    /// The current record, or [`CmdError::NotFound`].
    pub fn require<T: Entity>(&self, id: RowId<T>) -> Result<Arc<T>, CmdError> {
        self.get(id).ok_or(CmdError::NotFound { key: T::key(id) })
    }

    /// Whether a record of kind `T` with this ID exists.
    pub fn exists<T: Entity>(&self, id: RowId<T>) -> bool {
        self.row(&T::key(id)).is_some()
    }

    /// The project record, with read-your-writes over [`TxBuilder::set_project`].
    pub fn project(&self) -> Arc<Project> {
        let key = (Kind::Project, self.base.project().id.cast::<()>());
        if let Some(Some(AnyRow::Project(p))) = self.pending.get(&key) {
            return Arc::clone(p);
        }
        self.note_row(key, true);
        Arc::clone(self.base.project())
    }

    /// Replaces the project record (an update of the project row: its ID never changes, it is never
    /// inserted or removed). A record equal to the current one puts nothing.
    pub fn set_project(&mut self, project: Project) -> Result<(), CmdError> {
        let current = self.project();
        if project.id != current.id {
            return Err(CmdError::internal(format!(
                "{}: the project record cannot be re-keyed",
                self.source
            )));
        }
        if project != *current {
            self.put_row(AnyRow::Project(Arc::new(project)));
        }
        Ok(())
    }

    /// Records a read of every table, for a command whose plan is derived from the whole project through a query
    /// over the base snapshot (Route's: the wire records read the wiring, the potentials, the pages and their order,
    /// the parts and the layout): a prepared transaction of it applies to no later snapshot that changed any of them.
    pub fn read_every_table(&self) {
        self.reads
            .borrow_mut()
            .tables
            .extend(ew_model::TABLE_KINDS.iter().copied());
    }

    /// Every current record of kind `T`, in ID order. Records a whole-table read.
    pub fn iter<T: Entity>(&self) -> Vec<Arc<T>> {
        self.reads.borrow_mut().tables.insert(T::KIND);
        let mut out: BTreeMap<RowId<T>, Arc<T>> = self
            .base
            .table::<T>()
            .iter()
            .filter(|(id, _)| !self.pending.contains_key(&T::key(**id)))
            .map(|(id, row)| (*id, Arc::clone(row)))
            .collect();
        for (key, row) in self.pending_of(T::KIND) {
            if let Some(r) = row.as_ref().and_then(|r| r.get::<T>()) {
                out.insert(key.1.cast(), Arc::clone(r));
            }
        }
        out.into_values().collect()
    }

    fn pending_of(&self, kind: Kind) -> impl Iterator<Item = (&AnyKey, &Option<AnyRow>)> + '_ {
        self.pending
            .range(first_key(kind)..)
            .take_while(move |(k, _)| k.0 == kind)
    }

    /// An index lookup with read-your-writes: the base index's answer for base rows without a pending put,
    /// plus every pending row of kind `T` that satisfies `pred`.
    fn indexed<T: Entity>(&self, read: IndexRead, pred: impl Fn(&T) -> bool) -> Vec<RowId<T>> {
        let base = read.base_ids(self.base);
        let mut out: BTreeSet<RowId<T>> = base
            .iter()
            .filter(|id| !self.pending.contains_key(&(T::KIND, **id)))
            .map(|id| id.cast())
            .collect();
        self.reads.borrow_mut().indexes.entry(read).or_insert(base);
        for (key, row) in self.pending_of(T::KIND) {
            if let Some(r) = row.as_ref().and_then(|r| r.get::<T>()) {
                if pred(r) {
                    out.insert(key.1.cast());
                }
            }
        }
        out.into_iter().collect()
    }

    /// The functions of a device.
    pub fn functions_of_device(&self, device: Id<Device>) -> Vec<Id<Function>> {
        self.indexed::<Function>(IndexRead::FunctionsByDevice(device), |f| f.device == Some(device))
    }

    /// The representations that draw a function.
    pub fn reps_of_function(&self, function: Id<Function>) -> Vec<Id<Representation>> {
        self.indexed::<Representation>(IndexRead::RepsByFunction(function), |r| {
            r.functions.contains(&function) || r.pin_map.as_slice().iter().any(|p| p.function == function)
        })
    }

    /// The representations on a page.
    pub fn reps_on_page(&self, page: Id<Page>) -> Vec<Id<Representation>> {
        self.indexed::<Representation>(IndexRead::RepsByPage(page), |r| r.page == page)
    }

    /// The connections ending at an endpoint, in ID order.
    pub fn connections_at(&self, at: EndpointKey) -> Vec<Id<Connection>> {
        self.indexed::<Connection>(IndexRead::ConnectionsAt(at), |c| {
            EndpointKey::of(&c.a) == Some(at) || EndpointKey::of(&c.b) == Some(at)
        })
    }

    /// The connections ending at any CP of a function.
    pub fn connections_of_function(&self, function: Id<Function>) -> Vec<Id<Connection>> {
        self.indexed::<Connection>(IndexRead::ConnectionsOfFunction(function), |c| {
            c.a.function() == Some(function) || c.b.function() == Some(function)
        })
    }

    /// The connections drawn on a page.
    pub fn connections_on_page(&self, page: Id<Page>) -> Vec<Id<Connection>> {
        self.indexed::<Connection>(IndexRead::ConnectionsByPage(page), |c| c.page == Some(page))
    }

    /// The junctions on a page.
    pub fn junctions_on_page(&self, page: Id<Page>) -> Vec<Id<Junction>> {
        self.indexed::<Junction>(IndexRead::JunctionsByPage(page), |j| j.page == page)
    }

    /// The terminal devices of a strip.
    pub fn terminals_of_strip(&self, strip: Id<Device>) -> Vec<Id<Device>> {
        self.indexed::<Device>(IndexRead::TerminalsByStrip(strip), |d| {
            d.aspects.terminal.as_ref().is_some_and(|t| t.strip == strip)
        })
    }

    /// The conductors of a cable.
    pub fn conductors_of_cable(&self, cable: Id<Device>) -> Vec<Id<Conductor>> {
        self.indexed::<Conductor>(IndexRead::ConductorsByCable(cable), |c| c.cable == cable)
    }

    /// The pages of a section.
    pub fn pages_in_section(&self, section: Id<Section>) -> Vec<Id<Page>> {
        self.indexed::<Page>(IndexRead::PagesBySection(section), |p| {
            p.folio.section == Some(section)
        })
    }

    /// The potential definitions at an endpoint.
    pub fn potential_defs_at(&self, at: EndpointKey) -> Vec<Id<PotentialDef>> {
        self.indexed::<PotentialDef>(IndexRead::PotentialDefsAt(at), |d| {
            EndpointKey::of(&d.at) == Some(at)
        })
    }

    /// The medium definitions at an endpoint: a project holds a few, so a look through them all.
    pub fn medium_defs_at(&self, at: EndpointKey) -> Vec<Id<MediumDef>> {
        let defs = self.iter::<MediumDef>().into_iter();
        defs.filter(|d| EndpointKey::of(&d.at) == Some(at))
            .map(|d| d.id)
            .collect()
    }

    /// The bonds at an endpoint.
    pub fn bonds_at(&self, at: EndpointKey) -> Vec<Id<Bond>> {
        self.indexed::<Bond>(IndexRead::BondsAt(at), |b| {
            EndpointKey::of(&b.a) == Some(at) || EndpointKey::of(&b.b) == Some(at)
        })
    }

    /// The child devices of a device (`Device.parent`), in ID order (an index lookup, not a scan of the device
    /// table).
    pub fn children_of(&self, device: Id<Device>) -> Vec<Id<Device>> {
        self.indexed::<Device>(IndexRead::DeviceChildren(device), |d| d.parent == Some(device))
    }

    /// The channels of a module, in ID order (an index lookup, not a scan of the channel table).
    pub fn channels_of_module(&self, module: Id<Device>) -> Vec<Id<Channel>> {
        self.indexed::<Channel>(IndexRead::ChannelsOfModule(module), |c| c.module == module)
    }

    /// The channels bound to CP `idx` of `function`, in ID order (an index lookup, not a scan).
    pub fn channels_at_cp(&self, function: Id<Function>, idx: u16) -> Vec<Id<Channel>> {
        self.indexed::<Channel>(
            IndexRead::ChannelsAtFunction(function),
            |c| matches!(c.binding, Some(Endpoint::Cp(f, _)) if f == function),
        )
        .into_iter()
        .filter(|id| {
            self.get::<Channel>(*id)
                .is_some_and(|c| c.binding == Some(Endpoint::Cp(function, idx)))
        })
        .collect()
    }

    /// The page items of a page, in ID order.
    pub fn page_items_on_page(&self, page: Id<Page>) -> Vec<Id<ew_schema::PageItem>> {
        self.indexed::<ew_schema::PageItem>(IndexRead::PageItemsByPage(page), |i| i.page == page)
    }

    /// The structure boxes of a page, in ID order.
    pub fn structure_boxes_on_page(&self, page: Id<Page>) -> Vec<Id<ew_schema::StructureBox>> {
        self.indexed::<ew_schema::StructureBox>(IndexRead::StructureBoxesByPage(page), |b| b.page == page)
    }

    /// The wire markers that list a connection, in ID order.
    pub fn markers_of_connection(&self, connection: Id<Connection>) -> Vec<Id<ew_schema::PageItem>> {
        self.indexed::<ew_schema::PageItem>(IndexRead::MarkersOfConnection(connection), |i| {
            i.kind
                .wire_marker()
                .is_some_and(|m| m.connections.contains(&connection))
        })
    }

    /// The macro instances that list `member` (a record of a kind of [`ew_model::MACRO_MEMBER_KINDS`]) among their
    /// members, in ID order.
    pub fn macro_instances_of_member(&self, member: AnyId) -> Vec<Id<MacroInstance>> {
        self.indexed::<MacroInstance>(IndexRead::MacroInstancesOfMember(member), |mi| {
            mi.members.iter().any(|(_, created)| *created == member)
        })
    }

    /// The placements of a device, in ID order.
    pub fn placements_of_device(&self, device: Id<Device>) -> Vec<Id<ew_schema::Placement>> {
        self.indexed::<ew_schema::Placement>(IndexRead::PlacementsOfDevice(device), |p| p.device == device)
    }

    /// The placements on a carrier, in ID order.
    pub fn placements_on_carrier(&self, carrier: Id<ew_schema::Carrier>) -> Vec<Id<ew_schema::Placement>> {
        self.indexed::<ew_schema::Placement>(IndexRead::PlacementsOnCarrier(carrier), |p| {
            p.carrier == ew_schema::CarrierRef::Carrier(carrier)
        })
    }

    /// The placements on a mounting surface itself (not on one of its carriers), in ID order.
    pub fn placements_on_surface(
        &self,
        surface: Id<ew_schema::MountingSurface>,
    ) -> Vec<Id<ew_schema::Placement>> {
        self.indexed::<ew_schema::Placement>(IndexRead::PlacementsOnSurface(surface), |p| {
            p.carrier == ew_schema::CarrierRef::Surface(surface)
        })
    }

    /// The carriers of a mounting surface, in ID order.
    pub fn carriers_of_surface(
        &self,
        surface: Id<ew_schema::MountingSurface>,
    ) -> Vec<Id<ew_schema::Carrier>> {
        self.indexed::<ew_schema::Carrier>(IndexRead::CarriersOfSurface(surface), |c| c.surface == surface)
    }

    /// The next free counter for `letter` in `scope` (FR-NUM-007); see [`crate::numbering`].
    pub fn next_free_counter(&self, letter: &ew_mltext::Ident, scope: crate::numbering::CounterScope) -> u32 {
        crate::numbering::next_free_counter(self, letter, scope, None)
    }

    // -----------------------------------------------------------------------------------------------------
    // Writes

    /// A new UUIDv7 from the session's ID source.
    pub fn mint<T>(&mut self) -> Id<T> {
        V7Generator::new(ByRef(&mut *self.ids)).next()
    }

    /// Puts a kind-erased row under its key (insert or replace).
    pub fn put_row(&mut self, row: AnyRow) {
        let key = row.key();
        if !self.pending.contains_key(&key) {
            let present = self.base.row(&key).is_some();
            self.note_row(key, present);
        }
        self.stale.insert(key);
        self.pending.insert(key, Some(row));
    }

    /// Puts a record under its ID (insert or replace).
    pub fn put<T: Entity>(&mut self, record: T) {
        self.put_row(T::wrap(Arc::new(record)));
    }

    /// Inserts a new record; its ID must be free.
    pub fn insert<T: Entity>(&mut self, record: T) -> Result<RowId<T>, CmdError> {
        let id = record.id();
        self.insert_row(T::wrap(Arc::new(record)))?;
        Ok(id)
    }

    /// Inserts a new kind-erased row; its key must be free.
    pub fn insert_row(&mut self, row: AnyRow) -> Result<AnyKey, CmdError> {
        let key = row.key();
        if self.row(&key).is_some() {
            return Err(CmdError::internal(format!(
                "{}: insert of an existing record {}:{}",
                self.source, key.0, key.1
            )));
        }
        self.put_row(row);
        self.inserted.push(key);
        Ok(key)
    }

    /// Changes a record in place.
    pub fn update<T: Entity>(&mut self, id: RowId<T>, f: impl FnOnce(&mut T)) -> Result<(), CmdError> {
        let current = self.require::<T>(id)?;
        let mut next = (*current).clone();
        f(&mut next);
        if next != *current {
            self.put(next);
        }
        Ok(())
    }

    /// Moves every record that names a connection point of one of `functions` to where `to` says it goes, each record
    /// once (a swap maps both its ends from the state before): the wires, the definitions, the bonds, the channels, a
    /// net's master and whatever else the schema puts at a connection point. The records are the ones the link table
    /// ([`ew_model::LINKS`]) finds at a CP, and in each the points are found by their form (`{"cp": [function, idx]}`),
    /// so a new kind of record at a connection point follows without a word here. A representation's pin map and a
    /// function's own CP data say what a point is, not that something is at it: they stay the caller's.
    ///
    /// The wires `stay` are left at their points. [`Self::moved_cps`] then tells where a point's records went, by which
    /// a wire is known after its clamp moved.
    pub(crate) fn move_cps(
        &mut self,
        functions: &BTreeSet<Id<Function>>,
        stay: &BTreeSet<Id<Connection>>,
        to: &dyn Fn(Id<Function>, u16) -> (Id<Function>, u16),
    ) -> Result<(), CmdError> {
        let model = self.planning_snapshot()?;
        let at: BTreeSet<AnyKey> = functions
            .iter()
            .flat_map(|f| model.referrers(&(Kind::Function, f.cast())))
            .filter(|(link, _)| link.field.ends_with("cp[0]"))
            .map(|(_, key)| key)
            .filter(|(kind, id)| *kind != Kind::Connection || !stay.contains(&id.cast()))
            .collect();
        let asked = RefCell::new(BTreeMap::new());
        let noted = |f, i| {
            let there = to(f, i);
            asked
                .borrow_mut()
                .insert(CpRef::new(f, i), CpRef::new(there.0, there.1));
            there
        };
        for key in at {
            let Some(row) = self.row(&key) else { continue };
            let wrong =
                |e: &dyn std::fmt::Display| CmdError::internal(format!("the record at a moved CP: {e}"));
            let record = row.to_record().ok_or_else(|| wrong(&"no record"))?;
            let mut json = serde_json::to_value(&record).map_err(|e| wrong(&e))?;
            move_cps_in(&mut json, functions, &noted);
            let moved = serde_json::from_value(json).map_err(|e| wrong(&e))?;
            let moved = AnyRow::from_record(moved).map_err(|_| wrong(&"a kind without a table"))?;
            if !moved.same(&row) {
                self.put_row(moved);
            }
        }
        self.moved_cps.then(asked.into_inner());
        self.moved_cps.stayed.extend(stay);
        Ok(())
    }

    /// Where what stood at a connection point of the base went ([`Self::move_cps`]).
    pub(crate) fn moved_cps(&self) -> &MovedCps {
        &self.moved_cps
    }

    /// Removes a row without consulting the delete policies. The caller guarantees that nothing still
    /// names it at the end of the transaction (the structural invariants check it anyway, and so does the
    /// delete-time rule EW-INV-021 for a library copy named through a `LibRef`), with one exception it takes care
    /// of itself: a record of a kind of [`ew_model::MACRO_MEMBER_KINDS`] leaves every macro instance that lists it
    /// (the unlink policy of `macro_instance.members[][1]`), so the normalisers' direct removals
    /// (a dissolved junction, a merged connection, an emptied wire marker) do not each need to know the link.
    pub fn remove_row(&mut self, key: AnyKey) {
        if !self.pending.contains_key(&key) {
            let present = self.base.row(&key).is_some();
            self.note_row(key, present);
        }
        self.stale.insert(key);
        self.pending.insert(key, None);
        if ew_model::MACRO_MEMBER_KINDS.contains(&key.0) {
            self.unlink_macro_member(key.1);
        }
    }

    /// Takes `member` out of every macro instance that lists it; the instance stays, even when left empty.
    fn unlink_macro_member(&mut self, member: AnyId) {
        for mi in self.macro_instances_of_member(member) {
            let Some(row) = self.get::<MacroInstance>(mi) else {
                continue;
            };
            let mut next = (*row).clone();
            next.members.retain(|(_, created)| *created != member);
            if next != *row {
                self.put(next);
            }
        }
    }

    /// Takes `connection` out of the wire markers that list it, except those on `keep_on` (the page it lies on
    /// now). With `carrier` (the connection that carries the wire on, e.g. a dissolved junction's kept member), a
    /// marker on the carrier's page lists the carrier in its place unless it lists it already. A marker left empty
    /// is removed: the unlink policy of the marker list (EW-INV-023).
    pub(crate) fn unlink_markers(
        &mut self,
        connection: Id<Connection>,
        carrier: Option<Id<Connection>>,
        keep_on: Option<Id<Page>>,
    ) {
        for m in self.markers_of_connection(connection) {
            let Some(item) = self.get::<ew_schema::PageItem>(m) else {
                continue;
            };
            if keep_on == Some(item.page) {
                continue;
            }
            let carrier = carrier.filter(|k| {
                self.get::<Connection>(*k)
                    .is_some_and(|k| k.page == Some(item.page))
            });
            let mut next = (*item).clone();
            if let ew_schema::PageItemKind::WireMarker(w) = &mut next.kind {
                let at = w.connections.iter().position(|c| *c == connection);
                w.connections.retain(|c| *c != connection);
                if let (Some(k), Some(at)) = (carrier, at) {
                    if !w.connections.contains(&k) {
                        w.connections.insert(at, k);
                    }
                }
                if w.connections.is_empty() {
                    self.remove_row((Kind::PageItem, m.cast()));
                    continue;
                }
            }
            self.put(next);
        }
    }

    /// Removes a record with everything the delete policies take along (doc 03 §4.2): the ops of
    /// `Model::delete_plan`, computed on the current state of the transaction. See
    /// [`TxBuilder::delete_many`].
    pub fn delete(&mut self, key: AnyKey) -> Result<(), CmdError> {
        self.delete_many(&[key])
    }

    /// Removes several records in **one** delete plan (`Model::delete_plan_many`), so the result does not
    /// depend on their order and a record that another one's cascade removes is planned once.
    ///
    /// The plan is computed on the current state of the transaction: the base with the pending puts
    /// applied **without** the structural invariants (`Model::apply_unchecked`), because transient states
    /// inside a transaction are legal (ADR-0009 decision 1). The candidate is validated once, at the end
    /// of the transaction, by `Model::apply_with`. The planning snapshot is kept and brought up to date
    /// with only the keys written since the previous plan. Every key must exist now
    /// ([`CmdError::NotFound`]).
    pub fn delete_many(&mut self, keys: &[AnyKey]) -> Result<(), CmdError> {
        for key in keys {
            if self.row(key).is_none() {
                return Err(CmdError::NotFound { key: *key });
            }
        }
        if keys.is_empty() {
            return Ok(());
        }
        self.release_bus_symbols(keys)?;
        // A record a forbid link still names, in words.
        let planned = self.planning_snapshot()?.delete_plan_many(keys);
        let plan = match planned {
            Ok(plan) => plan,
            Err(e) => return Err(crate::error::worded(e, self)),
        };
        for op in plan {
            let k = op.key();
            if !self.pending.contains_key(&k) {
                let present = self.base.row(&k).is_some();
                self.note_row(k, present);
            }
            self.stale.insert(k);
            self.pending.insert(k, op.after().cloned());
        }
        Ok(())
    }

    /// A bus symbol drawing a function among `keys` and others besides (doc 10 §2.7) lets it go before the delete plan
    /// cascades: the function leaves the representation's `functions`, and the symbol draws the others.
    fn release_bus_symbols(&mut self, keys: &[AnyKey]) -> Result<(), CmdError> {
        let gone: std::collections::BTreeSet<Id<Function>> = keys
            .iter()
            .filter(|k| k.0 == Kind::Function)
            .map(|k| k.1.cast())
            .collect();
        for f in &gone {
            for r in self.reps_of_function(*f) {
                let Some(rep) = self.get::<Representation>(r) else {
                    continue;
                };
                let bus = self
                    .get::<ew_schema::LibCopy<ew_schema::SymbolDef>>(rep.symbol)
                    .is_some_and(|s| ew_derive::is_bus_copy(&s.item));
                let kept: Vec<Id<Function>> = rep
                    .functions
                    .iter()
                    .copied()
                    .filter(|g| !gone.contains(g))
                    .collect();
                if bus && !kept.is_empty() && kept.len() < rep.functions.len() {
                    self.update::<Representation>(r, |x| x.functions = kept)?;
                }
            }
        }
        Ok(())
    }

    /// The base with every pending put applied, without invariants, for reading what the transaction has made so far
    /// (`page.copy` reads its copies' tags on it, doc 06 §3.6); it is never committed.
    pub(crate) fn planning_model(&mut self) -> Result<&Model, CmdError> {
        self.planning_snapshot()
    }

    /// The base with every pending put applied, without invariants; brought up to date incrementally.
    fn planning_snapshot(&mut self) -> Result<&Model, CmdError> {
        let scratch = match self.scratch.take() {
            None if self.pending.is_empty() => self.base.clone(),
            None => {
                let ops = self.ops();
                self.base
                    .apply_unchecked(&ops, self.base.rev().next())
                    .map_err(|e| self.planning_error(&e))?
            }
            Some(scratch) => {
                let ops: Vec<Op> = self
                    .stale
                    .iter()
                    .filter_map(|key| {
                        let before = scratch.row(key);
                        let after = self.pending.get(key).cloned().flatten();
                        (!same_opt(before.as_ref(), after.as_ref())).then_some(Op::Put {
                            key: *key,
                            before,
                            after,
                        })
                    })
                    .collect();
                if ops.is_empty() {
                    scratch
                } else {
                    scratch
                        .apply_unchecked(&ops, scratch.rev().next())
                        .map_err(|e| self.planning_error(&e))?
                }
            }
        };
        self.stale.clear();
        Ok(self.scratch.insert(scratch))
    }

    fn planning_error(&self, e: &ew_model::ModelError) -> CmdError {
        CmdError::internal(format!(
            "{}: the planning snapshot of the transaction cannot be built ({e})",
            self.source
        ))
    }

    /// Removes a record if it still exists ([`TxBuilder::delete`]); a record already removed in this
    /// transaction is skipped.
    pub fn delete_if_exists(&mut self, key: AnyKey) -> Result<(), CmdError> {
        if self.row(&key).is_none() {
            return Ok(());
        }
        self.delete(key)
    }

    /// A refusal by the current command or normaliser, by key: `return tx.reject(text!("refusal-…", …))`.
    pub fn reject<T>(&self, text: ew_l10n::Text) -> Result<T, CmdError> {
        Err(CmdError::rejected(self.source, text))
    }

    /// A refusal by the current command for a part's missing datum `lack`, a plain refusal where it is `None`.
    pub fn reject_lacking<T>(
        &self,
        text: ew_l10n::Text,
        lack: Option<ew_derive::part_fields::PartLack>,
    ) -> Result<T, CmdError> {
        Err(match lack {
            Some(lack) => CmdError::lacking(self.source, text, lack),
            None => CmdError::rejected(self.source, text),
        })
    }

    // -----------------------------------------------------------------------------------------------------
    // State

    /// The keys whose current row differs from the base, in key order.
    pub fn changed_keys(&self) -> Vec<AnyKey> {
        self.pending
            .iter()
            .filter(|(key, after)| {
                let before = self.base.row(key);
                !same_opt(before.as_ref(), after.as_ref())
            })
            .map(|(key, _)| *key)
            .collect()
    }

    /// The changed keys of one kind.
    pub fn changed_of(&self, kind: Kind) -> Vec<AnyKey> {
        self.pending_of(kind)
            .filter(|(key, after)| !same_opt(self.base.row(key).as_ref(), after.as_ref()))
            .map(|(key, _)| *key)
            .collect()
    }

    /// Whether the key names a row that this transaction created (absent in the base, present now).
    pub fn is_new(&self, key: &AnyKey) -> bool {
        matches!(self.pending.get(key), Some(Some(_))) && self.base.row(key).is_none()
    }

    /// The keys inserted with [`TxBuilder::insert`], in insertion order, that still exist.
    pub fn inserted(&self) -> Vec<AnyKey> {
        self.inserted
            .iter()
            .filter(|k| matches!(self.pending.get(*k), Some(Some(_))))
            .copied()
            .collect()
    }

    /// The pending puts as ops: one per changed key, in key order, `before` from the base.
    pub fn ops(&self) -> Vec<Op> {
        self.pending
            .iter()
            .filter_map(|(key, after)| {
                let before = self.base.row(key);
                if same_opt(before.as_ref(), after.as_ref()) {
                    return None;
                }
                Some(Op::Put {
                    key: *key,
                    before,
                    after: after.clone(),
                })
            })
            .collect()
    }

    // -----------------------------------------------------------------------------------------------------
    // Assets

    /// Brings image bytes into the project's asset store (doc 05 §13.3): sniffs their format and intrinsic
    /// size, applies the size limits ([`ew_schema::sniff`]) and hashes them. The reference it returns is what a
    /// record stores; the bytes join the model with this transaction's ops (an asset is not an op: undo keeps
    /// it, and the save writes the assets that records name). The pixel limit of a raster image is the gates' that
    /// bring an image in (`store_image`, [`ew_schema::pixel_limit`]), not this one's: `external.apply` takes
    /// the assets another build saved as they are.
    ///
    /// # Errors
    ///
    /// The [`AssetError`] of bytes that are no SVG, PNG or JPEG file, or exceed a limit.
    pub fn put_asset(&mut self, bytes: Vec<u8>) -> Result<AssetRef, AssetError> {
        let (format, size) = ew_schema::sniff(&bytes)?;
        let reference = AssetRef {
            sha256: Sha256(sha2::Sha256::digest(&bytes).into()),
            format,
            size,
        };
        self.assets
            .entry(reference.sha256)
            .or_insert_with(|| Asset::new(reference, bytes));
        Ok(reference)
    }

    /// The asset with this hash, brought by this transaction or held by the base (a structural lookup: asset
    /// bytes never change under their hash, so it is not recorded in the read set).
    pub fn asset(&self, sha256: &Sha256) -> Option<AssetRef> {
        self.assets
            .get(sha256)
            .or_else(|| self.base.asset(sha256))
            .map(|a| *a.reference())
    }

    /// Ends the transaction: its ops, its read set, the keys it inserted and the assets it brings.
    pub fn finish(self) -> (Vec<Op>, ReadSet, Vec<AnyKey>, Vec<Asset>) {
        let ops = self.ops();
        let inserted = self.inserted();
        (
            ops,
            self.reads.into_inner(),
            inserted,
            self.assets.into_values().collect(),
        )
    }
}

/// Every connection point of `functions` in `value`, a record's JSON, replaced by the one `to` gives.
fn move_cps_in(
    value: &mut serde_json::Value,
    functions: &BTreeSet<Id<Function>>,
    to: &dyn Fn(Id<Function>, u16) -> (Id<Function>, u16),
) {
    match value {
        serde_json::Value::Object(map) => {
            if map.len() == 1
                && map.contains_key("cp")
                && let Ok(Endpoint::Cp(f, idx)) =
                    serde_json::from_value::<Endpoint>(serde_json::Value::Object(map.clone()))
            {
                if functions.contains(&f) {
                    let (f, idx) = to(f, idx);
                    map.insert("cp".to_owned(), serde_json::json!([f, idx]));
                }
                return;
            }
            for v in map.values_mut() {
                move_cps_in(v, functions, to);
            }
        }
        serde_json::Value::Array(items) => {
            for v in items {
                move_cps_in(v, functions, to);
            }
        }
        _ => {}
    }
}

/// Whether two optional rows are the same record (both absent, or pointer- or value-equal).
fn same_opt(a: Option<&AnyRow>, b: Option<&AnyRow>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => a.same(b),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The links that `IndexRead` reads through the generic referrer index (the channel reads, the macro-member
    /// read) are declared, with the target kind the lookup keys on (a misspelt
    /// name would make the index answer nothing).
    #[test]
    fn the_referrer_links_of_the_index_reads_exist() {
        for (from, field, to) in [
            (Kind::Channel, "module", Kind::Device),
            (Kind::Channel, "binding.cp[0]", Kind::Function),
            (Kind::MacroInstance, "members[][1]", Kind::Page),
        ] {
            let link = ew_model::LINKS
                .iter()
                .find(|l| l.from == from && l.field == field)
                .unwrap_or_else(|| panic!("{from:?}.{field} is not a declared link"));
            assert_eq!(link.to, to, "{from:?}.{field}");
            assert!(
                !link.indexed(),
                "{from:?}.{field} is served by the generic referrer index"
            );
            if from == Kind::MacroInstance {
                assert_eq!(link.kind_erased, ew_model::MACRO_MEMBER_KINDS);
            }
        }
    }

    /// A read set notices a change of every table kind's rows and tables, the media and the exchange records
    /// as well as the rest.
    #[test]
    fn a_read_set_stamps_every_table_kind() {
        let project = serde_json::from_str(
            r#"{"id":"7f0c2a91-5d3e-7b48-9a61-0e2f4c8d1b37","derivation_profile":"2027.1"}"#,
        )
        .expect("project");
        let model = Model::new(project);
        // An op that removes no row still stamps its table: every table changes at revision 1.
        let touch_every_table: Vec<Op> = ew_model::TABLE_KINDS
            .iter()
            .map(|kind| Op::Put {
                key: first_key(*kind),
                before: None,
                after: None,
            })
            .collect();
        let changed = model
            .apply_history(&touch_every_table, Rev(1))
            .expect("touch every table");
        let unnoticed: Vec<Kind> = ew_model::TABLE_KINDS
            .iter()
            .copied()
            .filter(|kind| {
                let reads = ReadSet {
                    tables: BTreeSet::from([*kind]),
                    ..ReadSet::default()
                };
                reads.unchanged_since(&changed, Rev::ZERO)
            })
            .collect();
        assert_eq!(unnoticed, Vec::<Kind>::new());

        // Rows: an unchanged medium reads as unchanged, a changed one as changed.
        let medium: ew_schema::Record = serde_json::from_str(
            r#"{"$k":"medium","id":"019a4f00-0000-7000-8000-000000000002","name":{"en-GB":"air"},"p_nom":"6"}"#,
        )
        .expect("medium");
        let row = AnyRow::from_record(medium).expect("a record with a table");
        let with_row = changed
            .apply_history(&[Op::insert(row.clone())], Rev(2))
            .expect("insert the medium");
        let read = ReadSet {
            rows: BTreeMap::from([(row.key(), true)]),
            ..ReadSet::default()
        };
        assert!(read.unchanged_since(&with_row, Rev(2)));
        assert!(!read.unchanged_since(&with_row, Rev(1)));
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "is not declared in ew_model::LINKS")]
    fn a_link_name_that_does_not_exist_is_caught_in_debug_builds() {
        let nowhere: AnyKey = (Kind::Device, Id::<()>::from_uuid(Uuid::nil()));
        let _ = referrers_through(&ew_model::BaseIndexes::default(), Kind::Channel, "modul", nowhere);
    }
}
