// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The insertion engine of `edit.paste`, `macro.insert` and `page.copy` (effects 1 to 7 of `PasteFragment`).

use super::*;

/// How one reference of a fragment record resolves.
pub(super) enum Resolved {
    /// It names this ID now.
    To(Uuid),
    /// It stays as it is.
    Keep,
    /// It names nothing; when it is cleared, the notice names the structure this project lacks by its path, else the
    /// record it named.
    Nothing(Option<String>),
}

/// Library copies by (kind, copy ID).
pub(super) type CopySet = BTreeSet<(Kind, Uuid)>;

/// What an insertion learned about the fragment before it writes anything.
pub(super) struct Plan {
    /// The new ID of every fragment record, by (kind, source ID).
    ids: BTreeMap<(Kind, Uuid), Uuid>,
    /// The library copies the insertion may name: held ones and those it embeds, by (kind, copy ID).
    copies: BTreeSet<(Kind, Uuid)>,
    /// The rebound node of every fragment node (`None`: not in this project), with its printed path.
    nodes: BTreeMap<Uuid, (Option<Uuid>, String)>,
    /// Whether the fragment comes from the target project.
    same_project: bool,
}

/// A fragment record to insert: its index in [`Insertion::all`], its kind and its source ID.
pub(super) type RecordAt = (usize, Kind, Uuid);

/// How the insertion engine makes the records' new IDs; either way they are handed out in the order of the records'
/// own IDs (`ew_ids::v5::in_order`), so a copy keeps the order its original's records were made in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum NewIds {
    /// `edit.paste` and `page.copy`: a minted UUIDv7 per record, and a PLC channel `plc_channel_id(new module,
    /// number)`.
    Mint,
    /// `macro.insert`: the set of `v5(instance, local ID)`, and a PLC channel `plc_channel_id(new module, number)`
    /// (ADR-0004 amendment 2), so a replay reproduces every ID.
    Instance(Uuid),
}

impl NewIds {
    /// A new ID for a non-channel record of local ID `local`, before the hand-out.
    fn of(self, tx: &mut TxBuilder<'_>, local: Uuid) -> Uuid {
        match self {
            NewIds::Mint => tx.mint::<()>().as_uuid(),
            NewIds::Instance(instance) => ew_ids::v5::instance_member_id(instance, local),
        }
    }
}

/// The insertion engine of `edit.paste`, `macro.insert` and `page.copy`: the effects 1 to 7 of
/// [`PasteFragment`] on one fragment, with the differences a macro and a copy of pages need.
pub(crate) struct Insertion<'f> {
    /// The command, for its errors.
    pub(crate) name: &'static str,
    /// The JSON Pointer of the fragment in the command's parameters (`/fragment`), for the errors.
    pub(crate) prefix: &'static str,
    /// The target page, or for a fragment with page records the page after which the new pages go.
    pub(crate) page: Id<Page>,
    /// The new position of the fragment's anchor (ignored for a fragment with page records).
    pub(crate) at: Pt2,
    /// The orientation about the anchor, applied before the move to `at` (`macro.insert`); `R0` for a paste
    /// and for a fragment with page records.
    pub(crate) orient: Orient2,
    /// The fragment.
    pub(crate) fragment: &'f Fragment,
    /// The record kinds it may hold.
    pub(crate) kinds: &'static [Kind],
    /// Their refusal text: `is not pasted (only devices, …)`.
    pub(crate) kinds_refusal: Text,
    /// How the records get their IDs.
    pub(crate) ids: NewIds,
    /// The held copies of another version the insertion reuses instead of refusing (`edit.paste`'s `adapt`; empty
    /// for a macro).
    pub(crate) adapt: &'f [Id<()>],
    /// Whether frozen tags stay (a macro clears them when it is saved, unless marked keep).
    pub(crate) keep_frozen: bool,
    /// The devices (source IDs) whose tag counter stays (set by a macro variable), and the wires whose number the
    /// program gave stays (a copy of pages: `wire_numbering` keeps it where it is free on the new page).
    pub(crate) keep_counter: BTreeSet<Uuid>,
    /// Project records a reference to which stays when the project holds them (the devices a macro's `device_ref`
    /// variables name); any other reference outside the fragment resolves as effect 3 says.
    pub(crate) keep_refs: BTreeSet<Uuid>,
    /// Whether a device the project still holds comes back itself where the fragment's symbols drew it and none of
    /// them is drawn any more ([`Insertion::unplaced_devices`]: a cut left it so), its functions and a strip it
    /// belongs to with it (`edit.paste`); a macro and a copy of pages make every device anew.
    pub(crate) keep_unplaced: bool,
    /// The folio of each page record by its source ID (`page.copy` with an offset); `None` proposes the folios after
    /// [`Insertion::page`] (a page macro, `page.copy` with `after`).
    pub(crate) folios: Option<&'f BTreeMap<Uuid, ew_schema::Folio>>,
    /// Whether the fragment is bounded by [`PASTE_MAX_RECORDS`]: clipboard text and a library's macro are untrusted
    /// input; a copy of the project's own pages is as large as the pages are.
    pub(crate) bounded: bool,
}

/// What an insertion wrote.
#[derive(Default)]
pub(crate) struct Inserted {
    /// Every inserted record: its local ID and its new ID, in insertion order.
    pub(crate) members: Vec<(Uuid, Uuid)>,
    /// The first inserted device.
    pub(crate) first_device: Option<ew_model::AnyKey>,
    /// The first inserted representation.
    pub(crate) first_rep: Option<ew_model::AnyKey>,
    /// The new pages, in insertion order.
    pub(crate) pages: Vec<Id<Page>>,
}

/// A page item a copy leaves out, with the page of the copy it stood on ([`Insertion::records`]).
#[derive(Clone, Copy)]
enum LeftOut {
    /// Of a kind this version does not know.
    Unknown,
    /// An image: a copy does not carry its picture.
    Image,
    /// A panel page's surface view.
    SurfaceView,
    /// An underlay, which an import places.
    Underlay,
}

/// The page items a copy leaves out, each with the source page it stood on.
type LeftOutItems = Vec<(LeftOut, Uuid)>;

/// The end of a reference the copy cleared: what it named, by its source ID, and the words the fragment carries for it
/// (a paste into another project names it so, as its source project names it); worded by [`end_words`].
#[derive(Clone)]
struct End {
    /// Its kind.
    kind: Kind,
    /// Its ID where it lives.
    id: Uuid,
    /// The fragment's words for it (`FragmentName`), where it carries them.
    carried: Option<String>,
}

/// A notice of the insertion, worded once the transaction is done ([`TxBuilder::notice_named`]).
type Said = Box<dyn Fn(&TxBuilder<'_>) -> Option<Text>>;

impl Insertion<'_> {
    fn invalid(&self, at: impl Into<String>, message: Text) -> CmdError {
        CmdError::invalid_params(self.name, at, message)
    }

    /// The fragment's records, then its page records.
    fn all(&self) -> impl Iterator<Item = &Value> {
        self.fragment.records.iter().chain(&self.fragment.pages)
    }

    /// The JSON Pointer of record `i` of [`Insertion::all`].
    fn pointer(&self, i: usize) -> String {
        let n = self.fragment.records.len();
        if i < n {
            format!("{}/records/{i}", self.prefix)
        } else {
            format!("{}/pages/{}", self.prefix, i - n)
        }
    }

    /// Record `i` of [`Insertion::all`].
    fn record_value(&self, i: usize) -> &Value {
        let n = self.fragment.records.len();
        if i < n {
            &self.fragment.records[i]
        } else {
            &self.fragment.pages[i - n]
        }
    }

    /// Whether the fragment brings its own pages (a page macro).
    fn has_pages(&self) -> bool {
        !self.fragment.pages.is_empty()
    }

    /// The target of one reference of a record (see [`Resolved`]).
    fn resolve(&self, tx: &TxBuilder<'_>, plan: &Plan, decl: &LinkDecl, old: Uuid) -> Resolved {
        if let Some(new) = plan.ids.get(&(decl.to, old)) {
            return Resolved::To(*new);
        }
        if self.keep_refs.contains(&old) && tx.row(&(decl.to, Id::from_uuid(old))).is_some() {
            return Resolved::Keep;
        }
        match decl.to {
            Kind::Page => Resolved::To(self.page.as_uuid()),
            Kind::Part | Kind::Symbol | Kind::Fndef | Kind::Form => {
                if plan.copies.contains(&(decl.to, old)) || tx.row(&(decl.to, Id::from_uuid(old))).is_some() {
                    Resolved::Keep
                } else {
                    Resolved::Nothing(None)
                }
            }
            // A node the project lacks leaves the slot empty: a page then follows its section, anything else its page.
            Kind::StructureNode => match plan.nodes.get(&old) {
                Some((Some(node), _)) => Resolved::To(*node),
                Some((None, path)) => Resolved::Nothing(Some(path.to_string())),
                None => Resolved::Nothing(None),
            },
            Kind::ExternalRef
                if plan.same_project && tx.row(&(Kind::ExternalRef, Id::from_uuid(old))).is_some() =>
            {
                Resolved::Keep
            }
            _ => Resolved::Nothing(None),
        }
    }

    /// Effect 5 by grid steps (turned about the anchor first for a macro inserted with an orientation): the
    /// representations, junctions, page items and structure boxes move; routes follow their ends.
    fn move_by_steps(
        &self,
        tx: &TxBuilder<'_>,
        typed: &mut [(usize, Uuid, Record)],
        grid: Grid,
        steps: [i64; 2],
    ) -> Result<(), CmdError> {
        let too_far = |i: usize| self.invalid(self.pointer(i), text!("refusal-paste-out-of-range"));
        let motion = if self.has_pages() {
            Motion::steps(grid, steps)
        } else {
            Motion::turned(grid, steps, self.orient, self.fragment.anchor, self.at)
        };
        let mut moved_reps: Vec<(Representation, Representation)> = Vec::new();
        let mut moved_junctions: BTreeMap<Id<Junction>, (Pt2, Pt2)> = BTreeMap::new();
        for (i, _, record) in typed.iter_mut() {
            match record {
                Record::Representation(r) => {
                    let before = r.clone();
                    r.pos = grid.settle_point(r.pos);
                    // A fitted symbol (its position between grid points) steps by its first pin.
                    let anchor = crate::geometry::grid_anchor(tx, r, grid)
                        .filter(|a| *a == r.pos || !motion.turns())
                        .ok_or_else(|| self.invalid(self.pointer(*i), text!("refusal-paste-rep-off-grid")))?;
                    let to = motion.point(anchor).map_err(|_| too_far(*i))?;
                    r.pos = sub(to, anchor)
                        .and_then(|d| crate::geometry::add(r.pos, d))
                        .map_err(|_| too_far(*i))?;
                    r.orient = motion.orient(r.orient);
                    if rep_cps_checked(tx, r).is_err() {
                        return Err(too_far(*i));
                    }
                    moved_reps.push((before, r.clone()));
                }
                Record::Junction(j) => {
                    let before = j.at;
                    j.at = motion.point(j.at).map_err(|_| too_far(*i))?;
                    moved_junctions.insert(j.id, (before, j.at));
                }
                Record::PageItem(item) => match &mut item.kind {
                    PageItemKind::Graphic(g) => {
                        motion.shape(&mut g.shape).map_err(|_| too_far(*i))?;
                    }
                    PageItemKind::FreeText(t) => {
                        t.at = motion.point(t.at).map_err(|_| too_far(*i))?;
                        t.angle = motion.angle(t.angle);
                    }
                    PageItemKind::WireMarker(m) => {
                        m.at = motion.point(m.at).map_err(|_| too_far(*i))?;
                        // a marker lies along its wire: 0 or 90°
                        m.angle = Angle2(motion.angle(m.angle).0 % 180_000);
                    }
                    PageItemKind::Image(_)
                    | PageItemKind::SurfaceView(_)
                    | PageItemKind::Underlay(_)
                    | PageItemKind::Unknown(_) => {
                        unreachable!(
                            "images, surface views, underlays and unknown page item kinds are left out"
                        )
                    }
                },
                Record::StructureBox(b) => {
                    for p in &mut b.outline {
                        *p = motion.point(*p).map_err(|_| too_far(*i))?;
                    }
                }
                _ => {}
            }
        }
        // The displacement and old point of a connection's end, drawn by a pasted representation or a pasted junction.
        let end_of = |tx: &TxBuilder<'_>, e: &Endpoint| -> Option<(Pt2, Pt2)> {
            match e {
                Endpoint::Cp(f, idx) => moved_reps.iter().find_map(|(old, new)| {
                    let find = |r: &Representation| {
                        crate::geometry::rep_cps(tx, r)
                            .into_iter()
                            .find(|c| c.function == *f && c.idx == *idx)
                            .map(|c| c.pos)
                    };
                    let (a, b) = (find(old)?, find(new)?);
                    Some((sub(b, a).ok()?, a))
                }),
                Endpoint::Junction(j) => {
                    let (a, b) = moved_junctions.get(j)?;
                    Some((sub(*b, *a).ok()?, *a))
                }
                Endpoint::Unknown(_) => None,
            }
        };
        for (i, _, record) in typed.iter_mut() {
            let Record::Connection(c) = record else { continue };
            if c.route.is_empty() {
                continue;
            }
            let first = c.route[0];
            let last = c.route[c.route.len() - 1];
            if motion.turns() {
                // Every vertex turns with the fragment; an end at its CP's or junction's old point then follows the
                // CP's new point (the two can part by the rounding of a fractional grid), keeping the axes.
                let turned: Result<Vec<Pt2>, OutOfRange> = c.route.iter().map(|p| motion.point(*p)).collect();
                let mut route = turned.map_err(|_| too_far(*i))?;
                let n = route.len();
                let follow = |e: &Endpoint, old: Pt2, now: Pt2| -> Result<Option<Pt2>, OutOfRange> {
                    match end_of(tx, e) {
                        Some((d, at)) if at == old => {
                            let d = sub(crate::geometry::add(at, d)?, now)?;
                            Ok((d != Pt2::ORIGIN).then_some(d))
                        }
                        _ => Ok(None),
                    }
                };
                let da = follow(&c.a, first, route[0]).map_err(|_| too_far(*i))?;
                let db = follow(&c.b, last, route[n - 1]).map_err(|_| too_far(*i))?;
                crate::geometry::follow_ends(&mut route, grid, da, db).map_err(|_| too_far(*i))?;
                c.route = route;
                continue;
            }
            let own = |p: Pt2| -> Result<(Pt2, Pt2), OutOfRange> { Ok((sub(motion.point(p)?, p)?, p)) };
            let a = match end_of(tx, &c.a) {
                Some(a) => a,
                None => own(first).map_err(|_| too_far(*i))?,
            };
            let b = match end_of(tx, &c.b) {
                Some(b) => b,
                None => own(last).map_err(|_| too_far(*i))?,
            };
            step_route(&mut c.route, grid, steps, a, b).map_err(|_| too_far(*i))?;
        }
        Ok(())
    }

    /// Checks the page, the grid, the anchor and the point; the page, the grid, the steps `Δk` and, for a fragment of
    /// another grid that is fitted to the page's (effect 5), the fragment's grid. A fragment with page records keeps
    /// its positions (no steps) on pages of its own grid after the page `page`.
    fn place(&self, tx: &TxBuilder<'_>) -> Result<Placed, CmdError> {
        let Some(page) = tx.get::<Page>(self.page) else {
            return Err(self.invalid("/page", text!("refusal-params-page-gone")));
        };
        if self.has_pages() {
            let [num, den] = self.fragment.grid;
            let grid = Grid::new(num, den).map_err(|_| {
                self.invalid(format!("{}/grid", self.prefix), text!("refusal-paste-grid-form"))
            })?;
            return Ok((page, grid, [0, 0], None));
        }
        match &page.kind {
            PageType::Report | PageType::TableOfContents | PageType::SectionDivider => {
                return Err(self.invalid("/page", text!("refusal-paste-generated-page")));
            }
            kind if allowed_rep_types(kind).is_some_and(<[_]>::is_empty) => {
                return Err(self.invalid("/page", text!("refusal-paste-page-type")));
            }
            _ => {}
        }
        let grid = page.grid;
        // A fragment of another grid is fitted (effect 5); a macro inserted turned is not.
        let fit = self.fragment.grid != [grid.num(), grid.den()];
        if fit && !self.orient.is_default() {
            let size = if grid.den() == 1 {
                format!("{} nm", grid.num())
            } else {
                format!("{}/{} nm", grid.num(), grid.den())
            };
            return Err(self.invalid(
                format!("{}/grid", self.prefix),
                text!(
                    "refusal-paste-grid",
                    self.fragment.grid[0].to_string(),
                    self.fragment.grid[1].to_string(),
                    size.to_string()
                ),
            ));
        }
        if !point_in_range(self.at) || !point_on_grid(grid, self.at) {
            return Err(self.invalid(
                "/at",
                text!(
                    "refusal-paste-off-grid",
                    crate::geometry::off_grid(tx, text!("refusal-paste-the-paste-point"), self.page, self.at)
                ),
            ));
        }
        let anchor = self.fragment.anchor;
        let source = if fit {
            let [num, den] = self.fragment.grid;
            Some(Grid::new(num, den).map_err(|_| {
                self.invalid(format!("{}/grid", self.prefix), text!("refusal-paste-grid-form"))
            })?)
        } else {
            None
        };
        if !point_in_range(anchor) || !point_on_grid(source.unwrap_or(grid), anchor) {
            return Err(self.invalid(
                format!("{}/anchor", self.prefix),
                text!("refusal-paste-anchor-off-grid"),
            ));
        }
        if source.is_some() {
            return Ok((page, grid, [0, 0], source));
        }
        let steps = [
            grid.snap(self.at.x).checked_sub(grid.snap(anchor.x)),
            grid.snap(self.at.y).checked_sub(grid.snap(anchor.y)),
        ];
        let [Some(kx), Some(ky)] = steps else {
            return Err(self.invalid("/at", text!("refusal-paste-far-from-anchor")));
        };
        Ok((page, grid, [kx, ky], None))
    }

    /// Reads the records: kind, schema version, distinct IDs. Returns each record's index in [`Insertion::all`],
    /// kind and source ID; a page item of a kind this version does not know is left out here (before any ID is
    /// minted), with its notice.
    fn records(&self) -> Result<(Vec<RecordAt>, LeftOutItems), CmdError> {
        let records = &self.fragment.records;
        if records.is_empty() && !self.has_pages() {
            return Err(self.invalid(format!("{}/records", self.prefix), text!("refusal-paste-empty")));
        }
        let total = records.len() + self.fragment.pages.len();
        if self.bounded && total > PASTE_MAX_RECORDS {
            return Err(self.invalid(
                format!("{}/records", self.prefix),
                text!(
                    "refusal-paste-too-many",
                    total.to_string(),
                    PASTE_MAX_RECORDS.to_string()
                ),
            ));
        }
        let n = records.len();
        let mut out = Vec::with_capacity(total);
        let mut notices = Vec::new();
        let mut seen = BTreeSet::new();
        for (i, v) in self.all().enumerate() {
            let at = self.pointer(i);
            let record = Record::from_value(v.clone()).map_err(|e| {
                self.invalid(
                    &at,
                    text!("refusal-params-detail", crate::error::schema_error_text(&e)),
                )
            })?;
            let kind = if i < n {
                record.kind().filter(|k| self.kinds.contains(k)).ok_or_else(|| {
                    self.invalid(
                        &at,
                        text!(
                            "refusal-paste-kind",
                            record.kind_name().unwrap_or("?"),
                            self.kinds_refusal.clone()
                        ),
                    )
                })?
            } else {
                match &record {
                    Record::Page(p) => {
                        if matches!(
                            p.kind,
                            PageType::Report | PageType::TableOfContents | PageType::SectionDivider
                        ) {
                            return Err(self.invalid(&at, text!("refusal-paste-generated-page-inserted")));
                        }
                        if p.grid.num() != self.fragment.grid[0] || p.grid.den() != self.fragment.grid[1] {
                            return Err(self.invalid(&at, text!("refusal-paste-grid-differs")));
                        }
                        Kind::Page
                    }
                    _ => return Err(self.invalid(&at, text!("refusal-paste-page-record-kind"))),
                }
            };
            let version = v.get("$v").and_then(Value::as_u64).unwrap_or(1);
            if version != u64::from(kind.schema_version()) {
                return Err(self.invalid(
                    &at,
                    text!(
                        "refusal-paste-schema-version",
                        version.to_string(),
                        kind.schema_version().to_string()
                    ),
                ));
            }
            let id = record.id().expect("an implemented kind has an ID");
            if !seen.insert(id) {
                return Err(self.invalid(&at, text!("refusal-params-record-twice")));
            }
            // A page item left out, with the page it stands on (the copy's page names it, `run`).
            if let Record::PageItem(item) = &record {
                let left_out = match item.kind {
                    PageItemKind::Unknown(_) => Some(LeftOut::Unknown),
                    PageItemKind::Image(_) => Some(LeftOut::Image),
                    PageItemKind::SurfaceView(_) => Some(LeftOut::SurfaceView),
                    PageItemKind::Underlay(_) => Some(LeftOut::Underlay),
                    _ => None,
                };
                if let Some(left_out) = left_out {
                    notices.push((left_out, item.page.as_uuid()));
                    continue;
                }
            }
            out.push((i, kind, id));
        }
        Ok((out, notices))
    }

    /// Checks the library copies (effect 1): the held set and the documents to embed.
    fn copies(&self, tx: &TxBuilder<'_>) -> Result<(CopySet, Vec<LibDocument>), CmdError> {
        let project = tx.project().id.as_uuid();
        let mut usable = BTreeSet::new();
        let mut embed = Vec::new();
        let mut adapted: BTreeSet<Uuid> = BTreeSet::new();
        for (i, a) in self.adapt.iter().enumerate() {
            if !adapted.insert(a.as_uuid()) {
                return Err(self.invalid(format!("/adapt/{i}"), text!("refusal-params-copy-twice")));
            }
        }
        let mut used: BTreeSet<Uuid> = BTreeSet::new();
        for (i, value) in self.fragment.copies.iter().enumerate() {
            let at = format!("{}/copies/{i}", self.prefix);
            let doc = LibDocument::from_value(value.clone()).map_err(|e| {
                self.invalid(
                    &at,
                    text!("refusal-params-detail", crate::error::schema_error_text(&e)),
                )
            })?;
            // a fragment carries the closure of its records (doc 07 §3.5), which names no macro and no address
            // profile (a part's closure holds its manufacturer)
            let (kind, meta) = match (doc.kind(), doc.copy_meta()) {
                (Some(kind), Some(meta)) if !matches!(kind, Kind::Macro | Kind::PlcProfile) => (kind, meta),
                _ => return Err(self.invalid(&at, text!("refusal-paste-library-kind"))),
            };
            let (id, claimed): (Id<()>, ew_schema::Sha256) = (Id::from_uuid(meta.id), meta.sha256);
            if !usable.insert((kind, id.as_uuid())) {
                return Err(self.invalid(&at, text!("refusal-params-copy-twice")));
            }
            match tx.row(&(kind, id)) {
                // A held copy of the same version is reused as it is (also a project-local item of this project).
                Some(row) => {
                    let Some(held) = row.to_document() else {
                        unreachable!("the key is of a library kind")
                    };
                    let held_sha = held.copy_meta().map(|m| m.sha256);
                    if held_sha != Some(claimed) && adapted.contains(&id.as_uuid()) {
                        // The held version serves the pasted records unless a CP of theirs disappears.
                        let diff = classify_update(&doc, &held);
                        let index = self.adapt.iter().position(|a| *a == id).expect("listed in adapt");
                        if diff.class == ChangeClass::Major {
                            return Err(self.invalid(
                                format!("/adapt/{index}"),
                                text!(
                                    "refusal-paste-adapt-major",
                                    crate::words::document_item(tx, &doc),
                                    crate::words::comma_list(
                                        diff.major_reasons.into_iter().map(Into::into).collect()
                                    )
                                ),
                            ));
                        }
                        used.insert(id.as_uuid());
                    } else if held_sha != Some(claimed) {
                        return Err(self.invalid(
                            &at,
                            text!(
                                "refusal-paste-held-other-version",
                                crate::words::document_item(tx, &doc)
                            ),
                        ));
                    }
                }
                // Any other is embedded exactly as `library.embed` would embed it.
                None => embed.push(check_copy(self.name, &at, value, project)?.0),
            }
        }
        if let Some(i) = self.adapt.iter().position(|a| !used.contains(&a.as_uuid())) {
            return Err(self.invalid(format!("/adapt/{i}"), text!("refusal-paste-adapt-no-copy")));
        }
        Ok((usable, embed))
    }

    /// Rebinds the structure nodes (effect 2).
    fn nodes(&self, tx: &TxBuilder<'_>) -> Result<BTreeMap<Uuid, (Option<Uuid>, String)>, CmdError> {
        let all = tx.iter::<StructureNode>();
        let by_id: BTreeMap<Id<StructureNode>, &StructureNode> = all.iter().map(|n| (n.id, &**n)).collect();
        let aspect_of = |n: &StructureNode| {
            serde_json::to_value(&n.aspect)
                .ok()
                .and_then(|v| v.as_str().map(str::to_owned))
                .unwrap_or_default()
        };
        let path_of = |n: &StructureNode| {
            let mut codes = vec![n.code.as_str().to_owned()];
            let mut cur = n.parent;
            while let Some(p) = cur.and_then(|p| by_id.get(&p)) {
                if codes.len() > by_id.len() {
                    break;
                }
                codes.push(p.code.as_str().to_owned());
                cur = p.parent;
            }
            codes.reverse();
            codes
        };
        let mut out = BTreeMap::new();
        for (i, n) in self.fragment.nodes.iter().enumerate() {
            let at = format!("{}/nodes/{i}", self.prefix);
            if n.path.is_empty() {
                return Err(self.invalid(at, text!("refusal-paste-node-no-path")));
            }
            let leaf = n.path.last().map(String::as_str).unwrap_or_default();
            let same: Vec<&StructureNode> = by_id
                .values()
                .copied()
                .filter(|t| aspect_of(t) == n.aspect)
                .collect();
            let target = same
                .iter()
                .find(|t| path_of(t) == n.path)
                .or_else(|| {
                    let mut by_alias = same
                        .iter()
                        .filter(|t| t.aliases.iter().any(|a| a.as_str() == leaf));
                    match (by_alias.next(), by_alias.next()) {
                        (Some(one), None) => Some(one),
                        _ => None,
                    }
                })
                .map(|t| t.id.as_uuid());
            // The node's designation with its aspect's sign (`+X`), as every list prints it.
            let printed = ew_derive::NodePath {
                aspect: n.aspect.parse().ok(),
                nodes: Vec::new(),
                codes: n.path.clone(),
            }
            .designation();
            if out.insert(n.id.as_uuid(), (target, printed)).is_some() {
                return Err(self.invalid(at, text!("refusal-params-node-twice")));
            }
        }
        Ok(out)
    }

    /// The devices of the fragment that a cut left unplaced, with their functions, by (kind, source ID) (doc 06 §3.6):
    /// a device the project holds with every function the fragment gives it, some of them drawn by the fragment's
    /// symbols and none of those drawn by a symbol of the project now. The strip of such a terminal comes along with
    /// its functions, so that a terminal comes back to its own strip, and so do the channels of such a module, the
    /// device links between such devices and the potential and medium definitions at such a device that the project
    /// holds.
    fn unplaced_devices(&self, tx: &TxBuilder<'_>, keys: &[RecordAt]) -> BTreeSet<(Kind, Uuid)> {
        let typed = |kind: Kind| {
            keys.iter()
                .filter(move |k| k.1 == kind)
                .filter_map(|k| Record::from_value(self.record_value(k.0).clone()).ok())
        };
        // The fragment's functions by their device, and the functions its symbols draw.
        let mut functions: BTreeMap<Uuid, Vec<Uuid>> = BTreeMap::new();
        for r in typed(Kind::Function) {
            if let Record::Function(f) = r
                && let Some(d) = f.device
            {
                functions.entry(d.as_uuid()).or_default().push(f.id.as_uuid());
            }
        }
        let mut drawn: BTreeSet<Uuid> = BTreeSet::new();
        for r in typed(Kind::Representation) {
            if let Record::Representation(rep) = r {
                drawn.extend(rep.functions.iter().map(|f| f.as_uuid()));
                drawn.extend(rep.pin_map.as_slice().iter().map(|p| p.function.as_uuid()));
            }
        }
        let held = |d: Uuid| tx.get::<Device>(Id::from_uuid(d)).is_some();
        let mut kept = BTreeSet::new();
        for (d, fs) in &functions {
            let own = fs.iter().all(|f| {
                tx.get::<ew_schema::Function>(Id::from_uuid(*f))
                    .is_some_and(|x| x.device.map(|x| x.as_uuid()) == Some(*d))
            });
            let shown: Vec<Uuid> = fs.iter().copied().filter(|f| drawn.contains(f)).collect();
            if held(*d)
                && own
                && !shown.is_empty()
                && shown
                    .iter()
                    .all(|f| tx.reps_of_function(Id::from_uuid(*f)).is_empty())
            {
                kept.insert((Kind::Device, *d));
                kept.extend(fs.iter().map(|f| (Kind::Function, *f)));
            }
        }
        let strips: Vec<Uuid> = kept
            .iter()
            .filter(|k| k.0 == Kind::Device)
            .filter_map(|k| {
                let d = tx.get::<Device>(Id::from_uuid(k.1))?;
                d.aspects.terminal.as_ref().map(|t| t.strip.as_uuid())
            })
            .collect();
        for s in strips {
            if held(s) && keys.iter().any(|k| k.1 == Kind::Device && k.2 == s) {
                kept.insert((Kind::Device, s));
                kept.extend(
                    functions
                        .get(&s)
                        .into_iter()
                        .flatten()
                        .map(|f| (Kind::Function, *f)),
                );
            }
        }
        // A kept module's channels, a link between kept devices and a definition at a kept device are the project's
        // records still.
        let device_kept = |d: ew_ids::Id<Device>| kept.contains(&(Kind::Device, d.as_uuid()));
        let stays =
            |at: &Endpoint| matches!(at, Endpoint::Cp(f, _) if kept.contains(&(Kind::Function, f.as_uuid())));
        let mut records = BTreeSet::new();
        let attached = [
            Kind::Channel,
            Kind::DeviceLink,
            Kind::PotentialDef,
            Kind::MediumDef,
        ];
        for r in attached.into_iter().flat_map(&typed) {
            let (key, with) = match &r {
                Record::Channel(c) => ((Kind::Channel, c.id.as_uuid()), device_kept(c.module)),
                Record::DeviceLink(l) => (
                    (Kind::DeviceLink, l.id.as_uuid()),
                    device_kept(l.from) && device_kept(l.to),
                ),
                Record::PotentialDef(p) => ((Kind::PotentialDef, p.id.as_uuid()), stays(&p.at)),
                Record::MediumDef(m) => ((Kind::MediumDef, m.id.as_uuid()), stays(&m.at)),
                _ => continue,
            };
            if with && tx.row(&(key.0, Id::from_uuid(key.1))).is_some() {
                records.insert(key);
            }
        }
        kept.extend(records);
        kept
    }

    /// The media of the fragment that the project has, each by the project's own: the same record in its own project, else
    /// one of the same name ([`one_name`]), kind and pressure. The others are inserted.
    fn held_media(
        &self,
        tx: &TxBuilder<'_>,
        keys: &[RecordAt],
        same_project: bool,
    ) -> BTreeMap<(Kind, Uuid), Uuid> {
        let mut out = BTreeMap::new();
        for &(index, _, old) in keys.iter().filter(|k| k.1 == Kind::Medium) {
            let Ok(Record::Medium(m)) = Record::from_value(self.record_value(index).clone()) else {
                continue;
            };
            let held = if same_project && tx.get::<Medium>(m.id).is_some() {
                Some(m.id)
            } else {
                let says = |m: &Medium| (m.discipline.clone(), m.p_nom);
                let project = tx.project();
                let source = project.languages.as_ref().map(|l| &l.source);
                let media = tx.iter::<Medium>().into_iter();
                media
                    .filter(|h| says(h) == says(&m) && one_name(&h.name, &m.name, source))
                    .map(|h| h.id)
                    .min()
            };
            out.extend(held.map(|h| ((Kind::Medium, old), h.as_uuid())));
        }
        out
    }

    /// The module and the number of the channel record at `index`; `None` where either is missing.
    fn channel_at(&self, index: usize) -> Option<(Uuid, u16)> {
        let v = self.record_value(index);
        let module = v
            .get("module")
            .and_then(Value::as_str)
            .and_then(|s| s.parse::<Uuid>().ok())?;
        let number = v
            .get("number")
            .and_then(Value::as_u64)
            .and_then(|n| u16::try_from(n).ok())?;
        Some((module, number))
    }

    /// The new IDs (effect 3): every record but a PLC channel takes one of the set [`NewIds`] makes, handed out in the
    /// order of the records' own IDs (`ew_ids::v5::in_order`); a PLC channel takes `plc_channel_id(new module, number)`
    /// once its module's ID is known. Of two channels of one module with one number (data that bypassed that rule),
    /// the one the rule names keeps it (`ew_ids::v5::derived_keepers`) and the other takes one of the set as any other
    /// record does, so that the copy never makes two records of one ID; EW-CORE-008 names it in the copy.
    fn mint_ids(
        &self,
        tx: &mut TxBuilder<'_>,
        keys: &[RecordAt],
        order: &[usize],
    ) -> Result<BTreeMap<(Kind, Uuid), Uuid>, CmdError> {
        let mut ids = BTreeMap::new();
        let keepers = ew_ids::v5::derived_keepers(
            keys.iter()
                .filter(|(_, kind, _)| *kind == Kind::Channel)
                .filter_map(|(index, _, old)| {
                    let (module, number) = self.channel_at(*index)?;
                    let rule: Id<()> = ew_ids::v5::plc_channel_id(Id::<()>::from_uuid(module), number);
                    Some((*old, (module, number), rule.as_uuid()))
                }),
        );
        // A channel takes its derived ID unless another channel of its module and number keeps it.
        let derived = |(index, kind, old): &RecordAt| {
            *kind == Kind::Channel && (keepers.contains(old) || self.channel_at(*index).is_none())
        };
        let others: Vec<(Uuid, Kind)> = order
            .iter()
            .map(|&i| keys[i])
            .filter(|at| !derived(at))
            .map(|(_, kind, old)| (old, kind))
            .collect();
        let made: Vec<Uuid> = others.iter().map(|(old, _)| self.ids.of(tx, *old)).collect();
        for ((old, kind), new) in ew_ids::v5::in_order(others, made) {
            ids.insert((kind, old), new);
        }
        for &i in order {
            let (index, kind, old) = keys[i];
            if !derived(&keys[i]) {
                continue;
            }
            // A PLC channel's ID is its new module's and number's in either way (a paste carries none; `page.copy`
            // mints the others).
            let channel = self.channel_at(index);
            let new = match channel.and_then(|(m, n)| Some((ids.get(&(Kind::Device, m))?, n))) {
                Some((m, n)) => {
                    let id: Id<()> = ew_ids::v5::plc_channel_id(Id::<()>::from_uuid(*m), n);
                    id.as_uuid()
                }
                None => {
                    return Err(self.invalid(
                        self.pointer(index),
                        text!("refusal-paste-channel-module", named(tx, kind, old)),
                    ));
                }
            };
            ids.insert((kind, old), new);
        }
        Ok(ids)
    }

    /// Runs the insertion (effects 1 to 7 of [`PasteFragment`]).
    #[allow(clippy::too_many_lines)]
    pub(crate) fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Inserted, CmdError> {
        if self.fragment.format != ew_schema::FORMAT {
            return Err(self.invalid(
                format!("{}/format", self.prefix),
                text!(
                    "refusal-paste-format",
                    self.fragment.format.to_string(),
                    ew_schema::FORMAT.to_string()
                ),
            ));
        }
        let (keys, skipped_items) = self.records()?;
        let (page, grid, steps, fit) = self.place(tx)?;
        let (copies, embed) = self.copies(tx)?;
        let nodes = self.nodes(tx)?;
        // What the insertion says, worded once the transaction is done: its records named as its pages show them, by
        // the tags numbering gives them (doc 06 §3.6). What it left unbound is said first, the rest in this order.
        let mut notices: Vec<Said> = Vec::new();
        let same_project = self.fragment.project.as_uuid() == tx.project().id.as_uuid();
        // Effect 8: a device a cut left unplaced comes back itself, keeping its ID, its functions and its tag; it is
        // not inserted again.
        let kept = if self.keep_unplaced && same_project {
            self.unplaced_devices(tx, &keys)
        } else {
            BTreeSet::new()
        };
        // A cut and its paste are a move (doc 06 §3.6): either some cut devices stayed unplaced (`kept`), or Cut's
        // delete removed every cut device and representation of the fragment from the project.
        let mut frag_conns: BTreeMap<Uuid, Connection> = BTreeMap::new();
        let mut rep_ids: Vec<Id<Representation>> = Vec::new();
        let mut dev_ids: Vec<Id<Device>> = Vec::new();
        for &(record_index, kind, id) in &keys {
            match kind {
                Kind::Representation => rep_ids.push(Id::from_uuid(id)),
                Kind::Device => dev_ids.push(Id::from_uuid(id)),
                Kind::Connection => {
                    if let Ok(Record::Connection(c)) =
                        Record::from_value(self.record_value(record_index).clone())
                    {
                        frag_conns.insert(id, c);
                    }
                }
                _ => {}
            }
        }
        let is_cut_move = self.keep_unplaced
            && same_project
            && !self.has_pages()
            && (!kept.is_empty()
                || (!rep_ids.is_empty()
                    && rep_ids.iter().all(|r| tx.get::<Representation>(*r).is_none())
                    && dev_ids.iter().all(|d| tx.get::<Device>(*d).is_none())));
        let mut used_cores: BTreeSet<Id<ew_schema::Conductor>> = BTreeSet::new();
        let mut used_bus_cables: BTreeSet<Id<Device>> = BTreeSet::new();
        if is_cut_move {
            for c in tx.iter::<Connection>() {
                if frag_conns.contains_key(&c.id.as_uuid()) {
                    continue;
                }
                match &c.kind {
                    ew_schema::ConnectionKind::Core(k) => {
                        used_cores.insert(*k);
                    }
                    ew_schema::ConnectionKind::Bus(b) => {
                        used_bus_cables.extend(b.cable);
                    }
                    _ => {}
                }
            }
        }
        let media = self.held_media(tx, &keys, same_project);
        // Effect 3: the new IDs, in the order of the records' own IDs.
        let mut order: Vec<usize> = (0..keys.len()).collect();
        order.sort_by_key(|&i| (keys[i].1.rank(), keys[i].0));
        let minted: Vec<usize> = order
            .iter()
            .copied()
            .filter(|&i| {
                let key = (keys[i].1, keys[i].2);
                !kept.contains(&key) && !media.contains_key(&key)
            })
            .collect();
        let mut ids = self.mint_ids(tx, &keys, &minted)?;
        ids.extend(kept.iter().map(|k| (*k, k.1)));
        ids.extend(media);
        let plan = Plan {
            ids,
            copies,
            nodes,
            same_project,
        };
        // A page item left out, named by the page of the copy it would stand on: a copied page's copy, else the target.
        for (left_out, source) in skipped_items {
            let on: Id<Page> = Id::from_uuid(
                plan.ids
                    .get(&(Kind::Page, source))
                    .copied()
                    .unwrap_or(page.id.as_uuid()),
            );
            notices.push(Box::new(move |tx| {
                let page = crate::words::page(tx, on);
                Some(match left_out {
                    LeftOut::Unknown => text!("notice-paste-unknown-item", page),
                    LeftOut::Image => text!("notice-paste-image", page),
                    LeftOut::SurfaceView => text!("notice-paste-surface-view", page),
                    LeftOut::Underlay => text!("notice-paste-underlay", page),
                })
            }));
        }
        // The new IDs of the pasted devices (effect 6).
        let pasted_devices: BTreeSet<Uuid> = plan
            .ids
            .iter()
            .filter(|((k, _), _)| *k == Kind::Device)
            .map(|(_, new)| *new)
            .collect();
        // The page kinds of the new pages, for their representations.
        let mut new_pages: BTreeMap<Uuid, PageType> = BTreeMap::new();
        // Effects 3 and 4 on each record's JSON, then the typed record.
        let mut typed: Vec<(usize, Uuid, Record)> = Vec::with_capacity(keys.len());
        // What a cleared reference left unbound: the copy's record (its kind and new ID) and the end it named, in
        // record order; said first, in one notice.
        let mut unbound: Vec<(Kind, Uuid, End)> = Vec::new();
        for &i in &minted {
            let (record_index, kind, old) = keys[i];
            let at = self.pointer(record_index);
            let mut v = self.record_value(record_index).clone();
            // A cable's mark is placed by the move's function (`cable_mark::follow_moves` -> `mark_cores`) when cut
            // cores or bus lines come back, and is never pasted as a plain marker on a copy's plain wires (`page.copy`
            // carries its own cables and keeps its marks as copied).
            if !self.has_pages()
                && kind == Kind::PageItem
                && let Ok(Record::PageItem(item)) = Record::from_value(v.clone())
                && let PageItemKind::WireMarker(m) = &item.kind
                && !m.connections.is_empty()
            {
                let all_cabled = m.connections.iter().all(|c| {
                    frag_conns.get(&c.as_uuid()).is_some_and(|c| match &c.kind {
                        ew_schema::ConnectionKind::Core(_) => true,
                        ew_schema::ConnectionKind::Bus(b) => b.cable.is_some(),
                        _ => false,
                    })
                });
                let cable_mark = if all_cabled && same_project {
                    let mut cable = None;
                    let mut mismatch = false;
                    for c in &m.connections {
                        let Some(of) = frag_conns
                            .get(&c.as_uuid())
                            .and_then(|c| crate::commands::cable_mark::cable_of(tx, &c.kind))
                        else {
                            continue;
                        };
                        if *cable.get_or_insert(of) != of {
                            mismatch = true;
                            break;
                        }
                    }
                    !mismatch
                } else {
                    all_cabled
                };
                if cable_mark {
                    continue;
                }
            }
            drop_lineage(&mut v);
            if kind == Kind::Page {
                // the new page's section and folio are the target's (below), never the source's
                if let Some(folio) = v.get_mut("folio").and_then(Value::as_object_mut) {
                    folio.remove("section");
                }
            }
            if let Some(id) = v.get_mut("id") {
                *id = Value::from(plan.ids[&(kind, old)].hyphenated().to_string());
            }
            let mut unresolved: Vec<(Vec<Step>, &LinkDecl, Uuid, Option<String>)> = Vec::new();
            for decl in LINKS.iter().filter(|d| d.from == kind) {
                for (path, target) in occurrences(&v, decl.field) {
                    let keep_cable_ref = is_cut_move
                        && decl.from == Kind::Connection
                        && ((decl.field == "kind.core"
                            && tx.get::<ew_schema::Conductor>(Id::from_uuid(target)).is_some()
                            && !used_cores.contains(&Id::from_uuid(target)))
                            || (decl.field == "kind.bus.cable"
                                && tx.get::<Device>(Id::from_uuid(target)).is_some()
                                && (!kept.is_empty() || !used_bus_cables.contains(&Id::from_uuid(target)))));
                    let resolved = if keep_cable_ref {
                        Resolved::Keep
                    } else {
                        self.resolve(tx, &plan, decl, target)
                    };
                    match resolved {
                        Resolved::To(new) => {
                            if let Some(slot) = at_path(&mut v, &path) {
                                *slot = Value::from(new.hyphenated().to_string());
                            }
                        }
                        Resolved::Keep => {}
                        Resolved::Nothing(why) => unresolved.push((path, decl, target, why)),
                    }
                }
            }
            // Later list elements first, so the earlier paths stay valid.
            unresolved.sort_by(|a, b| b.0.cmp(&a.0));
            let new = plan.ids[&(kind, old)];
            // This record's unbound references, kept where the record is inserted.
            let mut lost: Vec<(Kind, Uuid, End)> = Vec::new();
            let mut parent_cleared = false;
            for (path, decl, target, why) in unresolved {
                let cleared = (decl.policy != Policy::Cascade)
                    .then(|| cleared(&v, &path, decl.policy))
                    .flatten();
                let Some(next) = cleared else {
                    // What the copy cannot carry, named as the project names it where it holds it.
                    return Err(self.invalid(
                        &at,
                        text!(
                            "refusal-paste-reference-missing",
                            named(tx, kind, old),
                            end_words(tx, &self.end(tx, decl.to, target))
                                .unwrap_or_else(|| text!("notice-paste-end-unnamed").into())
                        ),
                    ));
                };
                v = next;
                // The copy named as its page shows it; the end as it lives (`end_words`).
                if let Some(path) = why {
                    notices.push(Box::new(move |tx| {
                        let copy = crate::words::record(tx, (kind, Id::from_uuid(new)));
                        Some(if kind == Kind::Page {
                            text!("notice-paste-structure-gone-page", copy, path.clone())
                        } else {
                            text!("notice-paste-structure-gone", copy, path.clone())
                        })
                    }));
                } else {
                    parent_cleared |= decl.from == Kind::Device && decl.field == "parent";
                    lost.push((kind, new, self.end(tx, decl.to, target)));
                }
            }
            let mut record = Record::from_value(v).map_err(|e| {
                self.invalid(
                    &at,
                    text!("refusal-params-detail", crate::error::schema_error_text(&e)),
                )
            })?;
            // Effect 7: a marker whose connections were all cleared is not inserted.
            if let Record::PageItem(item) = &record
                && item.kind.wire_marker().is_some_and(|m| m.connections.is_empty())
            {
                let on = item.page;
                notices.push(Box::new(move |tx| {
                    Some(text!("notice-paste-marker", crate::words::page(tx, on)))
                }));
                continue;
            }
            unbound.extend(lost);
            match &mut record {
                Record::Page(p) => {
                    new_pages.insert(p.id.as_uuid(), p.kind.clone());
                }
                Record::Device(d) => {
                    // A child whose parent was not copied (said among what the copy left unbound).
                    if parent_cleared {
                        d.position = None;
                        if d.tag.scheme == TagScheme::Child {
                            d.tag.scheme = TagScheme::Default;
                        }
                    }
                    // Effect 6: the copies are numbered by the target's normalisers. A child tag counts under its
                    // parent, which online numbering does not number: a child whose parent comes along keeps its
                    // counter under the new parent, as `macro.insert` keeps it.
                    let parent_pasted = d.tag.scheme == TagScheme::Child
                        && d.parent.is_some_and(|p| pasted_devices.contains(&p.as_uuid()));
                    if !self.keep_counter.contains(&old) && !parent_pasted {
                        d.tag.counter = None;
                    }
                    if !self.keep_frozen {
                        d.tag.frozen = None;
                    }
                    // Its part uses told apart as a project saved before is read (doc 12 §2.3): an older clipboard or
                    // macro may list a copy twice without a number, or one number twice.
                    if let Some(parts) = crate::normalise::part_numbers::numbered_uses(d, true) {
                        d.parts = parts;
                    }
                }
                // A channel's own PLC symbol and address name one place of the PLC, as a frozen tag names one device:
                // where frozen tags are cleared, the copy takes the derived ones (EW-PLC-001 and EW-PLC-007 would refuse
                // the same again in the configuration project); its other settings stay.
                Record::Channel(c) if !self.keep_frozen => {
                    c.symbol = None;
                    if matches!(c.address, ew_schema::AddrSpec::Manual(_)) {
                        c.address = ew_schema::AddrSpec::Auto;
                    }
                }
                // A copy is a new wire with the next free number of its page (doc 08 §5.3), unless it keeps its counter.
                Record::Connection(c)
                    if !(self.keep_counter.contains(&old)
                        && matches!(c.kind, ew_schema::ConnectionKind::Wire)
                        && matches!(c.number, NumberSpec::Assigned(_))) =>
                {
                    c.number = NumberSpec::Unassigned;
                }
                // A representation on a page record of the fragment stands on a page of its source's kind, as the
                // source holds it; one pasted onto the target page must suit that page.
                Record::Representation(r) if !new_pages.contains_key(&r.page.as_uuid()) => {
                    if let Some(allowed) = allowed_rep_types(&page.kind)
                        && !matches!(r.rep_type, ew_schema::RepType::Unknown(_))
                        && !allowed.contains(&r.rep_type)
                    {
                        return Err(self.invalid(
                            &at,
                            text!("refusal-paste-rep-type", crate::words::rep_type(&r.rep_type)),
                        ));
                    }
                }
                _ => {}
            }
            typed.push((record_index, old, record));
        }
        // What the copy left unbound, first: each thing as the copy's page shows it and what it was bound to as it lives
        // (`ew_api::lost_work`: the window says it first, in the warning tone).
        if !unbound.is_empty() {
            tx.notice_named(move |tx| Some(unbound_notice(tx, &unbound)));
        }
        // Effect 1: the copies the project does not hold, in this transaction.
        for doc in embed {
            match doc {
                LibDocument::Part(c) => {
                    tx.insert(c)?;
                }
                LibDocument::Symbol(c) => {
                    tx.insert(c)?;
                }
                LibDocument::Fndef(c) => {
                    tx.insert(c)?;
                }
                LibDocument::Form(c) => {
                    tx.insert(c)?;
                }
                LibDocument::Manufacturer(c) => {
                    tx.insert(c)?;
                }
                LibDocument::Macro(_) | LibDocument::PlcProfile(_) | LibDocument::Unknown(_) => {
                    unreachable!("refused by `copies`")
                }
            }
        }
        let too_far = |i: usize| self.invalid(self.pointer(i), text!("refusal-paste-out-of-range"));
        // Effect 5 fitted: moved by `at − anchor`, then onto the page's grid together (`geometry::fit`); the
        // connections routed anew.
        if fit.is_some() {
            let d = sub(self.at, self.fragment.anchor)
                .map_err(|_| self.invalid("/at", text!("refusal-paste-far-from-anchor")))?;
            let mut items = Vec::new();
            for (i, _, record) in &mut typed {
                let i = *i;
                match record {
                    Record::Representation(r) => {
                        r.pos = crate::geometry::add(r.pos, d).map_err(|_| too_far(i))?;
                        items.push((i, crate::geometry::FitItem::rep(tx, r).map_err(|_| too_far(i))?));
                    }
                    Record::Junction(j) => {
                        j.at = crate::geometry::add(j.at, d).map_err(|_| too_far(i))?;
                        items.push((i, crate::geometry::FitItem::point(j.at)));
                    }
                    Record::PageItem(item) => {
                        *item = crate::commands::items::translate_item(item, d).ok_or_else(|| too_far(i))?;
                    }
                    Record::StructureBox(b) => {
                        for p in &mut b.outline {
                            let at = crate::geometry::add(*p, d).map_err(|_| too_far(i))?;
                            *p = crate::geometry::nearest_grid_point(grid, at).map_err(|_| too_far(i))?;
                        }
                    }
                    Record::Connection(c) => c.route.clear(),
                    _ => {}
                }
            }
            let fitted: Vec<crate::geometry::FitItem> = items.iter().map(|(_, item)| *item).collect();
            let moves: BTreeMap<usize, Pt2> = crate::geometry::fit(grid, &fitted, &Default::default())
                .map_err(|_| {
                    self.invalid(
                        format!("{}/records", self.prefix),
                        text!("refusal-paste-out-of-range"),
                    )
                })?
                .into_iter()
                .zip(&items)
                .map(|(m, (i, _))| (*i, m))
                .collect();
            for (i, _, record) in &mut typed {
                let (i, m) = (*i, moves.get(i).copied().unwrap_or(Pt2::ORIGIN));
                match record {
                    Record::Representation(r) => {
                        r.pos = crate::geometry::placed(grid, r.pos, m).map_err(|_| too_far(i))?;
                        if rep_cps_checked(tx, r).is_err() {
                            return Err(too_far(i));
                        }
                    }
                    Record::Junction(j) => j.at = crate::geometry::add(j.at, m).map_err(|_| too_far(i))?,
                    _ => {}
                }
            }
        } else if !self.has_pages() {
            self.move_by_steps(tx, &mut typed, grid, steps)?;
        }
        // A fragment with its pages keeps every position as its source holds it (a symbol off the grid too).
        // Effect 8: what the cut left of the devices that come back goes, so nothing is left behind: the wires of the
        // fragment and its junctions where the project still holds them (they are pasted anew), and a wire drawn on
        // another page that ends at such a device (left open there by the cut).
        if !kept.is_empty() {
            let mut gone: BTreeSet<ew_model::AnyKey> = BTreeSet::new();
            for &(_, kind, id) in &keys {
                if matches!(kind, Kind::Connection | Kind::Junction)
                    && tx.row(&(kind, Id::from_uuid(id))).is_some()
                {
                    gone.insert((kind, Id::from_uuid(id)));
                }
            }
            // The wires left open on another page, by page; the notice counts them.
            let mut open: BTreeMap<Id<Page>, BTreeSet<Id<Connection>>> = BTreeMap::new();
            for &(kind, f) in &kept {
                if kind != Kind::Function {
                    continue;
                }
                for c in tx.connections_of_function(Id::from_uuid(f)) {
                    if gone.contains(&(Kind::Connection, c.cast())) {
                        continue;
                    }
                    if let Some(p) = tx
                        .get::<Connection>(c)
                        .and_then(|c| c.page)
                        .filter(|p| *p != page.id)
                    {
                        open.entry(p).or_default().insert(c);
                    }
                }
            }
            for (p, wires) in &open {
                gone.extend(wires.iter().map(|c| (Kind::Connection, c.cast())));
                let on = crate::words::page(tx, *p);
                let named: Vec<ew_l10n::TextArg> =
                    wires.iter().map(|c| crate::words::wire(tx, *c).into()).collect();
                // Wires of the project that this transaction removes: named now, as they were.
                let text = if wires.len() == 1 {
                    text!("notice-paste-moved-wire-removed", few(named), on)
                } else {
                    text!("notice-paste-moved-wires-removed", few(named), on)
                };
                notices.push(Box::new(move |_| Some(text.clone())));
            }
            let gone: Vec<ew_model::AnyKey> = gone.into_iter().collect();
            tx.delete_many(&gone)?;
        }
        // The records, in (kind rank, fragment order).
        // Effect 6 is completed by online numbering (normaliser #4), which numbers the new devices in the order
        // of their anchor cells (FR-NUM-028), whatever IDs this transaction mints.
        let mut out = Inserted::default();
        let mut moved_conns: Vec<Id<Connection>> = Vec::new();
        let mut moved_annotations: Vec<Id<ew_schema::PageItem>> = Vec::new();
        let target = page.id;
        let mut after = page;
        for (_, old, record) in typed {
            let key = match record {
                Record::Page(mut p) => {
                    if let Some(folio) = self.folios.and_then(|f| f.get(&old)) {
                        p.folio.clone_from(folio);
                    } else {
                        // FR-MAC-002: the folio proposed after the target page, then after each new page in turn.
                        let (number, label) = crate::commands::page::propose_folio(tx, &after)?;
                        p.folio.section = after.folio.section;
                        p.folio.number = number;
                        p.folio.label = label;
                    }
                    let id = tx.insert(p)?;
                    out.pages.push(id.cast());
                    after = tx.require::<Page>(id.cast())?;
                    (Kind::Page, id.cast())
                }
                Record::Device(r) => (Kind::Device, tx.insert(r)?.cast()),
                Record::Function(r) => (Kind::Function, tx.insert(r)?.cast()),
                Record::Representation(r) => (Kind::Representation, tx.insert(r)?.cast()),
                Record::Connection(r) => {
                    let id = tx.insert::<Connection>(r)?;
                    moved_conns.push(id);
                    (Kind::Connection, id.cast())
                }
                Record::Junction(r) => (Kind::Junction, tx.insert(r)?.cast()),
                Record::Channel(r) => (Kind::Channel, tx.insert(r)?.cast()),
                Record::PotentialDef(r) => (Kind::PotentialDef, tx.insert(r)?.cast()),
                Record::MediumDef(r) => (Kind::MediumDef, tx.insert(r)?.cast()),
                // A medium is the project's from now on, not a part of what is pasted: a macro's instance does not list
                // it, so the instance's removal leaves it.
                Record::Medium(r) => {
                    tx.insert(r)?;
                    continue;
                }
                Record::DeviceLink(r) => (Kind::DeviceLink, tx.insert(r)?.cast()),
                Record::PageItem(r) => {
                    let is_annotation = matches!(r.kind, PageItemKind::WireMarker(_));
                    let id = tx.insert(r)?;
                    if is_annotation {
                        moved_annotations.push(id);
                    }
                    (Kind::PageItem, id.cast())
                }
                Record::StructureBox(r) => (Kind::StructureBox, tx.insert(r)?.cast()),
                // `page.copy`'s cables, bonds and embedded report blocks.
                Record::Conductor(r) => (Kind::Conductor, tx.insert(r)?.cast()),
                Record::Bond(r) => (Kind::Bond, tx.insert(r)?.cast()),
                Record::ReportBlock(r) => (Kind::ReportBlock, tx.insert(r)?.cast()),
                _ => unreachable!("refused by the kind check"),
            };
            out.members.push((old, key.1.as_uuid()));
            match key.0 {
                Kind::Representation => {
                    out.first_rep.get_or_insert(key);
                }
                Kind::Device => {
                    out.first_device.get_or_insert(key);
                }
                _ => {}
            }
        }
        // Effect 8 on the target page: a wire there that ends at a device that came back (to a device the cut did not
        // take) follows its new place as a drag's wires do (`rep.move`, `geometry::follow_end`): its end moves from
        // where the route ended, the point the cut symbol drew, to the pin the pasted symbol draws.
        if !kept.is_empty() {
            self.follow_kept_ends(tx, &kept, target, grid)?;
        }
        // A cut and its paste follow the move's own mark, annotation and page-judgement rules (`cable_mark::follow_moves`,
        // `move_keep::settle`, `DrawnPages::worse`).
        if is_cut_move {
            for cid in moved_conns {
                tx.wire_moved(cid);
            }
            for mid in moved_annotations {
                tx.annotation_moved(mid);
            }
            tx.moved_between(target, target);
        }
        for said in notices {
            tx.notice_named(said);
        }
        Ok(out)
    }

    /// The wires on `page` that end at a function of `kept` (the devices a paste brought back), each end moved by
    /// [`crate::geometry::follow_end`] from its route's end point to the point the function's new symbol on `page`
    /// draws that pin at. A wire with no route, or whose end has no symbol on the page, keeps its route.
    fn follow_kept_ends(
        &self,
        tx: &mut TxBuilder<'_>,
        kept: &BTreeSet<(Kind, Uuid)>,
        page: Id<Page>,
        grid: Grid,
    ) -> Result<(), CmdError> {
        let pin_at = |tx: &TxBuilder<'_>, e: &Endpoint| -> Option<Pt2> {
            let Endpoint::Cp(f, idx) = e else { return None };
            if !kept.contains(&(Kind::Function, f.as_uuid())) {
                return None;
            }
            tx.reps_of_function(*f).into_iter().find_map(|r| {
                let rep = tx.get::<Representation>(r).filter(|rep| rep.page == page)?;
                crate::geometry::rep_cps(tx, &rep)
                    .into_iter()
                    .find(|c| c.function == *f && c.idx == *idx)
                    .map(|c| c.pos)
            })
        };
        let mut wires: BTreeSet<Id<Connection>> = BTreeSet::new();
        for &(kind, f) in kept {
            if kind == Kind::Function {
                wires.extend(tx.connections_of_function(Id::from_uuid(f)));
            }
        }
        for cid in wires {
            let Some(c) = tx.get::<Connection>(cid).filter(|c| c.page == Some(page)) else {
                continue;
            };
            let (Some(first), Some(last)) = (c.route.first().copied(), c.route.last().copied()) else {
                continue;
            };
            let delta = |to: Option<Pt2>, from: Pt2| {
                to.and_then(|to| sub(to, from).ok()).filter(|d| *d != Pt2::ORIGIN)
            };
            let (da, db) = (delta(pin_at(tx, &c.a), first), delta(pin_at(tx, &c.b), last));
            if da.is_none() && db.is_none() {
                continue;
            }
            let mut next = (*c).clone();
            if crate::geometry::follow_ends(&mut next.route, grid, da, db).is_err() {
                return tx.reject(text!(
                    "refusal-rep-move-route-out-of-range",
                    crate::words::wire(tx, cid)
                ));
            }
            tx.put(next);
        }
        Ok(())
    }
}

impl Insertion<'_> {
    /// The end `target` of kind `kind` a cleared reference named, with the words the fragment carries for it.
    fn end(&self, tx: &TxBuilder<'_>, kind: Kind, target: Uuid) -> End {
        let carried = (tx.row(&(kind, Id::from_uuid(target))).is_none())
            .then(|| self.fragment.names.iter().find(|n| n.id.as_uuid() == target))
            .flatten()
            .map(|n| n.name.clone());
        End {
            kind,
            id: target,
            carried,
        }
    }
}

/// The end of a cleared reference in words: as the project names it where it holds it (a paste or a copy in its own
/// project: `-201K1-Q2`, `logical bus network PROFIBUS DP`), else by the words the fragment carries, as its source
/// project named it (a paste into another project), else by what it is in the window's words (`an external
/// reference`); a device or a function without words (a clipboard of an earlier build, which carries none) is `None`,
/// never `a function`.
fn end_words(tx: &TxBuilder<'_>, end: &End) -> Option<ew_l10n::TextArg> {
    let key = (end.kind, Id::from_uuid(end.id));
    if tx.row(&key).is_some() {
        return Some(crate::words::record(tx, key));
    }
    Some(match (&end.carried, end.kind) {
        (Some(name), Kind::PhysicalNet) => text!("refusal-words-physical-net-named", name.as_str()).into(),
        (Some(name), Kind::LogicalNet) => text!("refusal-words-logical-net-named", name.as_str()).into(),
        (Some(name), _) => ew_l10n::TextArg::Plain(name.clone()),
        (None, Kind::Device | Kind::Function) => return None,
        (None, kind) => crate::words::kind_words(kind),
    })
}

/// The notice of what a copy left unbound (`unbound`: the copy's record by kind and new ID, and the end it was bound to):
/// one thing as a sentence of its own (`channel 2 of -106A1 is unbound: -201K1-Q2 was not copied`), several as one list
/// the log shows whole and a toast cuts to its first few (`ew_l10n::Text::with_lists_cut`). An end without words
/// ([`end_words`]) is not spoken of: `channel 2 of -201K2 is not bound`, an item of the list by the copy alone.
fn unbound_notice(tx: &TxBuilder<'_>, unbound: &[(Kind, Uuid, End)]) -> Text {
    let copy = |kind: Kind, id: Uuid| crate::words::record(tx, (kind, Id::from_uuid(id)));
    if let [(kind, id, end)] = unbound {
        return match end_words(tx, end) {
            Some(end) => text!("notice-paste-unbound", copy(*kind, *id), end),
            None => text!("notice-paste-unbound-unnamed", copy(*kind, *id)),
        };
    }
    let items = unbound
        .iter()
        .map(|(kind, id, end)| match end_words(tx, end) {
            Some(end) => text!("notice-paste-unbound-item", copy(*kind, *id), end).into(),
            None => copy(*kind, *id),
        })
        .collect();
    let list = ew_l10n::List::new(
        items,
        ew_derive::text!("part-fields-between"),
        ew_derive::text!("part-fields-and"),
    );
    text!("notice-paste-unbound-many", list)
}

/// Whether `notice` says that work a person did is lost, which the window says first, in the warning tone, and never
/// cuts away, whatever the command (doc 16 §4): what a paste, a macro or a copy of pages left unbound, and a typed
/// length, a tube, a line kind or a number of one's own that a tube could not keep (doc 11 §2.4 rule 9).
pub fn lost_work(notice: &Text) -> bool {
    matches!(
        notice.key(),
        "notice-paste-unbound"
            | "notice-paste-unbound-unnamed"
            | "notice-paste-unbound-many"
            | "notice-tube-length-off"
            | "notice-tube-size-off"
            | "notice-tube-kind-off"
            | "notice-tube-number-off"
    )
}

/// A record of the fragment by the words the project names it with where it holds it (a copy of its own pages or
/// selection: `channel 3 of -104A2`, `-201Y1`), else by its kind (`a function`): the record a refused paste could not
/// carry.
fn named(tx: &TxBuilder<'_>, kind: Kind, id: Uuid) -> ew_l10n::TextArg {
    let key = (kind, Id::from_uuid(id));
    if tx.row(&key).is_some() {
        crate::words::record(tx, key)
    } else {
        crate::words::kind_words(kind)
    }
}

/// Whether the names `a` and `b` of two media are one: they share a language, and read alike in every language both
/// have. A name renamed in one language keeps its old word in the others, so one that reads alike is no proof. A name
/// without languages (typed, as the older projects hold it) is read against the other's in the project's language
/// `source`.
fn one_name(a: &ew_mltext::MlText, b: &ew_mltext::MlText, source: Option<&ew_mltext::LangTag>) -> bool {
    if a.is_neutral() || b.is_neutral() {
        return a.text_in(source) == b.text_in(source);
    }
    let mut shared = (a.languages())
        .filter_map(|l| {
            let of_b = b.printed_tag(Some(l))?;
            (of_b.language().eq_ignore_ascii_case(l.language())).then(|| a.get(l) == b.get(of_b))
        })
        .peekable();
    shared.peek().is_some() && shared.all(|alike| alike)
}

/// The most things a notice names before it counts the rest.
const NAMED_FEW: usize = 3;

/// Things a notice names: all of them in a sentence (`a, b and c`), or the first [`NAMED_FEW`] and how many more where
/// that is more than one.
fn few(mut items: Vec<ew_l10n::TextArg>) -> ew_l10n::TextArg {
    if items.len() <= NAMED_FEW + 1 {
        return crate::words::and_list(items);
    }
    let more = items.len() - NAMED_FEW;
    items.truncate(NAMED_FEW);
    text!(
        "notice-words-and-more",
        crate::words::comma_list(items),
        more.to_string()
    )
    .into()
}

/// Drops a record's import lineage (`source_ref`): a pasted record is new, not imported, so its lineage is not a
/// reference to resolve (the copy drops it too; a fragment from elsewhere may carry one).
pub(super) fn drop_lineage(v: &mut Value) {
    if let Some(o) = v.as_object_mut() {
        o.remove("source_ref");
    }
}
