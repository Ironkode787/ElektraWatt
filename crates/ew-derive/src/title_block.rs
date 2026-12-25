// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Title-block values: `title_block(page)` (doc 09 §2.6–§2.7, FR-REP-033, FR-REP-036, FR-REP-037,
//! FR-REV-003, D-05, D-06, D-30).
//!
//! The query resolves exactly the paths of the pinned profile's binding set
//! ([`crate::TitleBlockBindings`]) and the fields of the project's own; a path without a value is absent from
//! [`TitleBlock::values`] and renders empty. No value ever carries placeholder text.
//!
//! # Sources
//!
//! - `project.*`: the project row (`MasterData`, `SupplySpec`).
//! - `party.<role>.*`: the first party of that role in `Project.parties` order; roles are `customer`,
//!   `end_user`, `panel_builder`, `author`, `checker` and `engineer`.
//! - `page.*` and `doc.*`: [`PageOrder`] (folio, neighbours, position), [`PageTitle`],
//!   [`PageRefStructure`] and the page row. A page that is not in the page order has none of them.
//!   `page.title` of a page drawn to scale 1:n reads `"<title> · Scale 1:n"` (FR-LAY-010); every other
//!   page prints its plain title.
//!   `page.last_changed_in` (drawn pages only) is the label of the revision that last changed the page
//!   (doc 09 §2.6, doc 15 §5.6; the no-digest branch, page digests do not exist yet): the current open
//!   revision if it names the page in its `page_notes`; else the latest released revision whose changed
//!   pages contain it (`release.changed_pages` if present, else the pages of its `page_notes`); else the
//!   first (lowest ranked) revision. `release.changed_pages` is the typed release record's member; a line
//!   whose entries are not page IDs does not load as a record.
//! - `project.prop.<key>` and `page.prop.<key>`: the fields of the project's own (doc 09 §2.10), the project's value
//!   and the drawn page's value of a field defined with that scope; they pass whatever the profile's set names.
//! - `revision.current.*`: the typed `revision` records (doc 03 §18): `label`, `date`, `state`
//!   (printed as its stored name; a state of a newer format as its text), `author` and `checker`.
//!   Withdrawal records (state `withdrawn`) are ignored, and so is the revision whose label a withdrawal
//!   record names by ID in `withdraws` (it stays `released`, EW-INV-020). The current revision is the greatest by (open
//!   before any other state, undated before dated, `date`, the label order of [`revision_label_key`], `id`): the open
//!   revision (EW-INV-016: at most one) wins over released ones, and a missing date counts as newest
//!   within its state. Author and checker are party roles; the first party with that role gives the name.
//!
//! # Supply text
//!
//! `project.supply` renders as `"<phases> x <u_nom> VAC[ + N][ + PE], <frequency> Hz"` (FR-PRJ-004, D-18):
//! `"1 x 230 VAC + N + PE, 50 Hz"`. A frequency of 0 is DC: `"VDC"` and no frequency part. Numbers print
//! without trailing zeros. The earthing system is not part of the line.
//!
//! # Not resolved yet
//!
//! `project.control_voltage` and `project.consumption` are absent: `ew-schema`'s `Quantity` has no
//! canonical text form yet (doc 09 `qty(unit, decimals)` filter, FR-PRJ-005).
//!
//! # Provisional: company data
//!
//! `project.logo` and `project.notice` (the basic project's company data, doc 07 §2.8) have no
//! record member yet. **Provisional** source until that decision is made: `Project.extra["ew.company"]`,
//! an object `{"logo": <AssetRef>, "notice": <MlText JSON>}` (`logo` also in its earlier form, read by
//! [`ew_schema::company_logo`] with the held asset's reference, [`Q::logo_asset`]). Each member is parsed on its own; a
//! missing or malformed member leaves its path absent.

use std::collections::BTreeMap;
use std::sync::Arc;

use ew_ids::Id;
use ew_mltext::{MlText, NaturalKey, natural_key};
use ew_rds::{Aspect, RdsSyntax};
use ew_schema::{
    Date, LabelFormat, Page, Party, PartyRole, Project, Revision, RevisionState, Scale, SupplySpec,
    UserPropKind, UserPropScope, UserPropValue,
};

use crate::Q;
use crate::pages::{PageOrder, PageRef, PageRefStructure, PageTitle};
use crate::query::{Policy, Query};

/// One bound value.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum TbValue {
    /// Plain text.
    Text(String),
    /// Multi-language text.
    Ml(MlText),
    /// A date, printed in the project's date format by the form layer.
    Date(Date),
    /// A tag in its two printed forms.
    Tag {
        /// The full tag.
        full: String,
        /// The displayed tag.
        displayed: String,
    },
    /// An image asset by its reference (hash, format, intrinsic size: the logo); prints no text.
    Asset(ew_schema::AssetRef),
}

/// The values of every path of the profile's title-block binding set that has a value on one page.
/// A path without a value is absent (it renders empty).
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct TitleBlock {
    /// Path (`page.title`) → value.
    pub values: BTreeMap<String, TbValue>,
}

impl TitleBlock {
    /// The value at a path.
    pub fn get(&self, path: &str) -> Option<&TbValue> {
        self.values.get(path)
    }
}

/// `title_block(page)`.
#[derive(Debug)]
pub struct TitleBlockValues;

impl Query for TitleBlockValues {
    type Key = PageRef;
    type Value = TitleBlock;
    const FAMILY: &'static str = "title_block";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, key: &PageRef) -> Arc<TitleBlock> {
        let mut out = Out::default();
        let project = q.project();
        project_scope(&mut out, q, project);
        party_scope(&mut out, project);
        page_scope(&mut out, q, project, *key);
        revision_scope(&mut out, q, project);
        // While no revision names its author, the Author cell prints the project's designer (the party of the role
        // author): a person names the designer in Project properties, and only a person at the window makes that
        // party a revision's author (without this, a person has no way to fill the cell).
        if !out.0.contains_key(AUTHOR_PATH)
            && let Some(designer) = party_of(project, &PartyRole::Author)
        {
            out.ml(AUTHOR_PATH, &designer.name);
        }

        let wanted = &q.profile().title_block.paths;
        let mut values: BTreeMap<String, TbValue> = out
            .0
            .into_iter()
            .filter(|(path, _)| wanted.iter().any(|w| w == path))
            .collect();
        // The fields of the project's own are its data, not a rule of the profile: past its filter (doc 09 §2.10).
        values.extend(user_props_scope(q, project, *key).0);
        Arc::new(TitleBlock { values })
    }
}

/// The fields of the project's own (doc 09 §2.10): `project.prop.<key>` from the project's values of a field of scope
/// project, `page.prop.<key>` from a drawn page's values of a field of scope page; a value of a key the project does
/// not define with that scope is none. A generated page has no page values.
fn user_props_scope(q: &Q, project: &Project, page: PageRef) -> Out {
    let mut out = Out::default();
    let page_values = match page {
        PageRef::Drawn(id) => q.pages().get(id).map(|p| p.user_props.clone()),
        PageRef::Divider(_) | PageRef::Generated { .. } => None,
    }
    .unwrap_or_default();
    for def in project
        .user_prop_defs
        .iter()
        .filter(|d| d.value_kind == UserPropKind::Text)
    {
        let key = def.key.as_str();
        let value =
            |values: &[UserPropValue]| values.iter().find(|v| v.key == def.key).map(|v| v.value.clone());
        if def.scope.contains(&UserPropScope::Project)
            && let Some(v) = value(&project.user_props)
        {
            out.ml(&format!("project.prop.{key}"), &v);
        }
        if def.scope.contains(&UserPropScope::Page)
            && let Some(v) = value(&page_values)
        {
            out.ml(&format!("page.prop.{key}"), &v);
        }
    }
    out
}

/// The candidate values; empty text and empty multi-language text are never stored.
#[derive(Default)]
struct Out(BTreeMap<String, TbValue>);

impl Out {
    fn text(&mut self, path: &str, text: &str) {
        if !text.is_empty() {
            self.0.insert(path.to_owned(), TbValue::Text(text.to_owned()));
        }
    }

    fn ml(&mut self, path: &str, text: &MlText) {
        if !text.is_empty() {
            self.0.insert(path.to_owned(), TbValue::Ml(text.clone()));
        }
    }

    fn date(&mut self, path: &str, date: Date) {
        self.0.insert(path.to_owned(), TbValue::Date(date));
    }
}

fn project_scope(out: &mut Out, q: &Q, project: &Project) {
    let master = &project.master;
    out.ml("project.description", &master.description);
    // The cover's Project Description: the longer text, else the one every page prints.
    out.ml("project.long_description", &master.description);
    out.ml("project.long_description", &master.long_description);
    out.ml("project.document_title", &master.document_title);
    if let Some(r) = &master.project_ref {
        out.text("project.reference", r.as_str());
    }
    if let Some(d) = &master.drawing_id {
        out.text("project.drawing_id", d.as_str());
    }
    if let Some(o) = &master.object_id {
        out.text("project.object", o.as_str());
    }
    if let Some(d) = master.created {
        out.date("project.created", d);
    }
    if let Some(d) = master.edited {
        out.date("project.edited", d);
    }
    if let Some(s) = &project.supply {
        out.text("project.supply", &supply_text(s));
    }
    // `project.control_voltage` and `project.consumption`: no canonical text form of `Quantity` yet.
    if let Some(logo) = ew_schema::company_logo(&project.extra, |sha| q.logo_asset(sha)) {
        out.0.insert("project.logo".to_owned(), TbValue::Asset(logo));
    }
    if let Some(company) = project.extra.get(ew_schema::COMPANY_MEMBER) {
        if let Some(notice) = company
            .get("notice")
            .and_then(|v| serde_json::from_value::<MlText>(v.clone()).ok())
        {
            out.ml("project.notice", &notice);
        }
    }
}

/// The title-block title of a page drawn to scale 1:n, by the texts `title-scale` (`"Scale 1:n"`, for an empty title)
/// and `title-scaled` (`"<title> · Scale 1:n"`), each in the language it prints in: a title typed as one text gets them
/// in every language of the program, so that a Dutch project prints "Schaal"; a title in several languages gets them in
/// each entry's own (the Dutch for a primary subtag `nl`, else the English).
fn scaled_title(title: &MlText, n: u32) -> MlText {
    let ratio = format!("1:{n}");
    let words = |t: &str| {
        crate::text::in_languages(&if t.is_empty() {
            text!("title-scale", ratio.clone())
        } else {
            text!("title-scaled", t.to_owned(), ratio.clone())
        })
    };
    match title.view() {
        ew_mltext::MlTextView::Neutral(t) => words(t),
        ew_mltext::MlTextView::Langs(m) => MlText::from_langs(m.iter().map(|(tag, t)| {
            let own = if tag.language().eq_ignore_ascii_case("nl") {
                "nl-NL"
            } else {
                "en-GB"
            };
            let in_all = words(t);
            let text = in_all
                .get(&own.parse().expect("a language tag"))
                .unwrap_or_default()
                .to_owned();
            (tag.clone(), text)
        })),
    }
}

/// The supply line: `"1 x 230 VAC + N + PE, 50 Hz"`; frequency 0 is DC (`"VDC"`, no frequency).
fn supply_text(s: &SupplySpec) -> String {
    let ac = s.frequency.0 != 0;
    let mut t = format!("{} x {} {}", s.phases, s.u_nom, if ac { "VAC" } else { "VDC" });
    if s.neutral {
        t.push_str(" + N");
    }
    if s.pe {
        t.push_str(" + PE");
    }
    if ac {
        t.push_str(&format!(", {} Hz", s.frequency));
    }
    t
}

/// The roles of the party scope with their path segment.
const ROLES: [(&str, PartyRole); 6] = [
    ("customer", PartyRole::Customer),
    ("end_user", PartyRole::EndUser),
    ("panel_builder", PartyRole::PanelBuilder),
    ("author", PartyRole::Author),
    ("checker", PartyRole::Checker),
    ("engineer", PartyRole::Engineer),
];

fn party_of<'a>(project: &'a Project, role: &PartyRole) -> Option<&'a Party> {
    project.parties.iter().find(|p| p.role == *role)
}

fn party_scope(out: &mut Out, project: &Project) {
    for (segment, role) in ROLES {
        let Some(party) = party_of(project, &role) else {
            continue;
        };
        out.ml(&format!("party.{segment}.name"), &party.name);
        if let Some(a) = &party.address {
            let fields = [
                ("street", &a.street),
                ("postcode", &a.postcode),
                ("city", &a.city),
                ("country", &a.country),
            ];
            for (field, value) in fields {
                if let Some(v) = value {
                    out.text(&format!("party.{segment}.address.{field}"), v);
                }
            }
        }
    }
}

fn page_scope(out: &mut Out, q: &Q, project: &Project, page: PageRef) {
    let order = q.get::<PageOrder>(());
    // The page as the window shows it, a report block's place too: it prints its folio, title and structure as its
    // first page will. Its neighbours, its position and the count are those of the printed order, which holds no place.
    let Some(entry) = order.shown(page) else {
        return;
    };
    out.text("page.folio", &entry.folio);
    if let Some(position) = order.position(page) {
        if let Some(p) = order.prev(page) {
            out.text("page.prev", &p.folio);
        }
        if let Some(n) = order.next(page) {
            out.text("page.next", &n.folio);
        }
        out.text("doc.page_index", &(position + 1).to_string());
        out.text("doc.page_count", &order.len().to_string());
    }
    let drawn: Option<&Arc<Page>> = match page {
        PageRef::Drawn(id) => q.pages().get(id),
        PageRef::Divider(_) | PageRef::Generated { .. } => None,
    };
    // FR-LAY-010: a page drawn to a scale 1:n prints "<title> · Scale 1:n" in its title block; the
    // TOC keeps the plain title (it reads `PageTitle`), and a not-to-scale page is unchanged. A stored scale of 0 draws
    // at 1:1, so it prints neither the suffix nor `page.scale`.
    let title = q.get::<PageTitle>(page);
    let scale = match drawn.map(|p| &p.scale) {
        Some(Scale::OneTo(n)) if *n > 0 => Some(*n),
        _ => None,
    };
    match scale {
        Some(n) => out.ml("page.title", &scaled_title(&title, n)),
        None => out.ml("page.title", &title),
    }

    // The description: the page's override, else the project description (doc 09 §2.7).
    match drawn.and_then(|p| p.description_override.as_ref()) {
        Some(o) if !o.is_empty() => out.ml("page.description", o),
        _ => out.ml("page.description", &project.master.description),
    }
    if let Some(n) = scale {
        out.text("page.scale", &format!("1:{n}"));
    }

    last_changed_scope(out, q, page);

    let structure = q.get::<PageRefStructure>(page);
    let syntax = RdsSyntax::default();
    out.text(
        "page.function",
        &structure.render_aspect(Aspect::Function, &syntax),
    );
    // A drawn page without a location of its own says the one its devices share once, and a list's page the project's
    // one cabinet, as their tags leave it out.
    let location = match page {
        PageRef::Drawn(p) => q
            .get::<crate::structure::PageDisplayStructure>(p)
            .render_aspect(Aspect::Location, &syntax),
        PageRef::Generated { .. } => {
            crate::list_display_structure(q, page).render_aspect(Aspect::Location, &syntax)
        }
        PageRef::Divider(_) => structure.render_aspect(Aspect::Location, &syntax),
    };
    out.text("page.location", &location);
    out.text(
        "page.document_kind",
        &structure.render_aspect(Aspect::DocumentKind, &syntax),
    );
}

/// The placeholder paths of a template, each once in the order they stand (`"Drawing: {project.drawing_id |
/// default(-)}"` names `project.drawing_id`): each `{…}` but a doubled brace and a computed cell (`{= …}`), up to its
/// first filter. The one reading of what a cell prints: Title block fields… and the refusal of a field's removal.
pub fn placeholder_paths(template: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut rest = template;
    while let Some(at) = rest.find('{') {
        let after = &rest[at + 1..];
        if let Some(skip) = after.strip_prefix('{') {
            rest = skip;
            continue;
        }
        let Some(end) = after.find('}') else {
            break;
        };
        let inner = after[..end].trim();
        let path = inner.split('|').next().unwrap_or("").trim();
        if !inner.starts_with('=') && !path.is_empty() && !out.iter().any(|p| p == path) {
            out.push(path.to_owned());
        }
        rest = &after[end + 1..];
    }
    out
}

/// Whether a cell of `form` prints a path for which `is` holds: by its value or by its text, in any of the text's
/// languages.
pub fn form_shows(form: &ew_schema::FormDef, is: &dyn Fn(&str) -> bool) -> bool {
    let names = |text: &str| placeholder_paths(text).iter().any(|p| is(p));
    form.cells.iter().any(|c| {
        c.value.as_deref().is_some_and(names)
            || c.label.as_ref().is_some_and(|l| {
                l.as_neutral().is_some_and(names) || l.languages().any(|lang| l.get(lang).is_some_and(names))
            })
    })
}

/// The order of revision labels everywhere they are ranked (the title block's current revision, `r_last`, the
/// revision overview's rows; doc 15 §5.2, FR-REV-002): a label in the project's label `format` by
/// [`LabelFormat::order_key`] (`Y < Z < AA` in the `letter` format), after every label outside the format, which
/// keep their natural order ([`natural_key`]) among themselves, as the open-revision normaliser ranks them. Two
/// labels of one position (`V1.0` twice) fall back to the natural order too; callers break the rest by ID.
pub fn revision_label_key(format: &LabelFormat, label: &str) -> (Option<(u64, u64)>, NaturalKey) {
    (format.order_key(label), natural_key(label))
}

/// What this query reads of one `revision` record.
struct RevisionView<'q> {
    rev: &'q Revision,
    /// The label's place in the project's label order ([`revision_label_key`]).
    label: (Option<(u64, u64)>, NaturalKey),
    /// The pages named in `page_notes`.
    noted_pages: Vec<Id<Page>>,
    /// `release.changed_pages`, if that member is present (the typed release record).
    changed_pages: Option<Vec<Id<Page>>>,
}

impl<'q> RevisionView<'q> {
    fn read(rev: &'q Revision, format: &LabelFormat) -> RevisionView<'q> {
        RevisionView {
            rev,
            label: revision_label_key(format, rev.label.as_str()),
            noted_pages: rev.page_notes.iter().map(|n| n.page).collect(),
            changed_pages: rev.release.as_ref().and_then(|r| r.changed_pages.clone()),
        }
    }

    fn is_open(&self) -> bool {
        self.rev.is_open()
    }

    /// Ranking: open above everything else; within a rank a missing date is newest, then the date, the label
    /// order ([`revision_label_key`]) and the id.
    #[allow(clippy::type_complexity)]
    fn order_key(
        &self,
    ) -> (
        bool,
        bool,
        Option<Date>,
        (Option<(u64, u64)>, NaturalKey),
        Id<Revision>,
    ) {
        (
            self.is_open(),
            self.rev.date.is_none(),
            self.rev.date,
            self.label.clone(),
            self.rev.id,
        )
    }
}

/// The printed form of a revision state: its stored name, or a newer format's value as text.
fn state_text(state: &RevisionState) -> Option<String> {
    match state {
        RevisionState::Open => Some("open".into()),
        RevisionState::Released => Some("released".into()),
        RevisionState::Withdrawn => Some("withdrawn".into()),
        RevisionState::Unknown(v) => v.as_str().map(str::to_owned),
    }
}

/// The revisions that are neither withdrawal records nor withdrawn by one (`withdraws` names the ID).
fn live_revisions(q: &Q) -> Vec<RevisionView<'_>> {
    let table = q.table::<Revision>();
    let format = q.project().settings.revision_label_format();
    let withdrawn: Vec<Id<Revision>> = table
        .iter()
        .filter(|(_, r)| r.state == RevisionState::Withdrawn)
        .filter_map(|(_, r)| r.withdraws)
        .collect();
    table
        .iter()
        .filter(|(_, r)| r.state != RevisionState::Withdrawn && !withdrawn.contains(&r.id))
        .map(|(_, r)| RevisionView::read(r, &format))
        .collect()
}

/// The path of the current revision's author's name, which prints the project's designer while no revision names one.
const AUTHOR_PATH: &str = "revision.current.author.name";

fn revision_scope(out: &mut Out, q: &Q, project: &Project) {
    let revisions = live_revisions(q);
    let Some(current) = revisions.iter().max_by_key(|r| r.order_key()) else {
        return;
    };
    let rev = current.rev;
    out.text("revision.current.label", rev.label.as_str());
    if let Some(s) = state_text(&rev.state) {
        out.text("revision.current.state", &s);
    }
    if let Some(d) = rev.date {
        out.date("revision.current.date", d);
    }
    for (path, role) in [
        (AUTHOR_PATH, &rev.author),
        ("revision.current.checker.name", &rev.checker),
    ] {
        if let Some(party) = role.as_ref().and_then(|r| party_of(project, r)) {
            out.ml(path, &party.name);
        }
    }
}

/// `page.last_changed_in` of a drawn page: the no-digest branch of [`last_changed_in`] (page digests are computed in
/// `ew-api`, which hands its digest-based value to the page's bindings).
fn last_changed_scope(out: &mut Out, q: &Q, page: PageRef) {
    let PageRef::Drawn(id) = page else {
        return;
    };
    if let Some(label) = last_changed_in(q, id, None) {
        out.text("page.last_changed_in", &label);
    }
}

// ---------------------------------------------------------------------------------------------------------
// The page change status of doc 15 §5.6 over the revision records. The page digests are not
// here: they are computed in `ew-api` over the page scene and handed to these functions as `changed_now`.

/// The pages a revision records as changed: `release.changed_pages` if its release record has that member, else the
/// pages its `page_notes` name, in their order (doc 15 §5.6: a release without previous digests changes the pages of
/// its notes). A page ID may name a page that no longer exists, or a generated page by its v5 ID.
pub fn recorded_changed_pages(rev: &Revision) -> Vec<Id<Page>> {
    rev.release
        .as_ref()
        .and_then(|r| r.changed_pages.clone())
        .unwrap_or_else(|| rev.page_notes.iter().map(|n| n.page).collect())
}

/// `r_last` of doc 15 §5.6: the latest released revision that no withdrawal record withdraws, in the title block's
/// rank (date, then the label order of [`revision_label_key`], then the ID).
pub fn last_released_revision(q: &Q) -> Option<Arc<Revision>> {
    live_revisions(q)
        .into_iter()
        .filter(|r| r.rev.state == RevisionState::Released)
        .max_by_key(RevisionView::order_key)
        .map(|r| Arc::new(r.rev.clone()))
}

/// The open revision `o` of doc 15 §5.6, if the current revision is open (EW-INV-016: at most one is).
pub fn open_revision(q: &Q) -> Option<Arc<Revision>> {
    live_revisions(q)
        .into_iter()
        .max_by_key(RevisionView::order_key)
        .filter(RevisionView::is_open)
        .map(|r| Arc::new(r.rev.clone()))
}

/// The current revision, open or not: the one whose `revision.current.*` a title block prints. `None` without
/// revisions.
pub fn current_revision(q: &Q) -> Option<Arc<Revision>> {
    live_revisions(q)
        .into_iter()
        .max_by_key(RevisionView::order_key)
        .map(|r| Arc::new(r.rev.clone()))
}

/// `last_changed_in(p)` of doc 15 §5.6: the open revision's label if `p` is changed now; else the latest released
/// revision whose changed pages ([`recorded_changed_pages`]) contain `p`; else the first (lowest ranked) revision.
/// `None` without revisions.
///
/// `changed_now` is the caller's page status in the digest branch (`Some`: the page's digest differs from `r_last`'s,
/// computed by `ew-api`); `None` is the no-digest branch, where `p` is changed now when the open revision's
/// `page_notes` name it. Withdrawal records, and the revisions they withdraw, take no part.
pub fn last_changed_in(q: &Q, page: Id<Page>, changed_now: Option<bool>) -> Option<String> {
    let revisions = live_revisions(q);
    let open_id = open_revision(q).map(|r| r.id);
    let open = revisions.iter().find(|r| Some(r.rev.id) == open_id);
    let changed = |r: &RevisionView<'_>| match changed_now {
        Some(now) => now,
        None => r.noted_pages.contains(&page),
    };
    let released = revisions
        .iter()
        .filter(|r| !r.is_open())
        .filter(|r| r.changed_pages.as_ref().unwrap_or(&r.noted_pages).contains(&page))
        .max_by_key(|r| r.order_key());
    let label = match open {
        Some(o) if changed(o) => Some(o),
        _ => released.or_else(|| revisions.iter().min_by_key(|r| r.order_key())),
    };
    label.map(|r| r.rev.label.as_str().to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_template_names_its_paths_once_without_filters_doubled_braces_or_computed_cells() {
        assert_eq!(
            placeholder_paths("Drawing: {project.drawing_id | default(-)} {{literal}}"),
            ["project.drawing_id"]
        );
        assert_eq!(
            placeholder_paths("{= sum(x)} {page.title}{project.drawing_id}{page.title}"),
            ["page.title", "project.drawing_id"]
        );
        assert!(placeholder_paths("{unclosed").is_empty());
    }

    use ew_mltext::LangTag;

    // The title-block value of a page drawn to scale 1:n.
    #[test]
    fn a_scaled_page_title_reads_title_dot_scale_in_every_language() {
        let en: LangTag = "en-GB".parse().expect("a tag");
        let nl: LangTag = "nl-NL".parse().expect("a tag");
        // A title typed as one text reads its scale in the language the page prints in.
        let typed = scaled_title(&MlText::neutral("Cabinet Layout"), 10);
        assert_eq!(typed.get(&en), Some("Cabinet Layout · Scale 1:10"));
        assert_eq!(typed.get(&nl), Some("Cabinet Layout · Schaal 1:10"));
        let empty = scaled_title(&MlText::neutral(""), 5);
        assert_eq!(empty.get(&en), Some("Scale 1:5"));
        assert_eq!(empty.get(&nl), Some("Schaal 1:5"));
        let title = MlText::from_langs([(en.clone(), "Cabinet Layout"), (nl.clone(), "Kastindeling")]);
        let scaled = scaled_title(&title, 10);
        assert_eq!(scaled.get(&en), Some("Cabinet Layout · Scale 1:10"));
        assert_eq!(scaled.get(&nl), Some("Kastindeling · Schaal 1:10"));
        // The word follows each entry's primary subtag ("Schaal" for `nl`, else "Scale").
        let nl: LangTag = "nl".parse().expect("a tag");
        let de: LangTag = "de-DE".parse().expect("a tag");
        let title = MlText::from_langs([(nl.clone(), "Kastindeling"), (de.clone(), "Schaltschrank")]);
        let scaled = scaled_title(&title, 10);
        assert_eq!(scaled.get(&nl), Some("Kastindeling · Schaal 1:10"));
        assert_eq!(scaled.get(&de), Some("Schaltschrank · Scale 1:10"));
    }
}
