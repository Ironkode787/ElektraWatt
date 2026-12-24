// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Page commands (doc 06 §3.1): `page.create`, `page.delete`, `page.renumber`, `page.reorder`; and
//! `page.surface_view.set`, the view of a panel-layout page.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ew_ids::Id;
use ew_mltext::{Ident, MlText};
use ew_model::ModelError;
use ew_schema::{
    Connection, ContinuationPolicy, Device, Endpoint, Extra, Folio, FormDef, Function, Junction, Kind,
    LayoutLabels, MountingSurface, Page, PageItem, PageItemKind, PageType, ReportBlock, Representation,
    Scale, Section, StructureAssignment, SurfaceLabelMode, SurfaceView, page_grid,
};
use ew_units::{Grid, Pt2};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::command::{Command, Outcome};
use crate::error::CmdError;
use crate::meta::CommandMeta;
use crate::proxy::{GridS, IdentS, MlTextS, Pt2S, UuidS};
use crate::tx::TxBuilder;
use ew_l10n::Text;

/// `page.create`: a new drawn page (FR-PAG-005, doc 06 §5.6).
///
/// The folio is `{section, number, label}` when `number` is given. Otherwise `after` names the page to
/// insert after and the folio is proposed (doc 06 §5.6): `after.number + 1` if it lies in the section's
/// range (any number when the page has no section) and no page, divider or report block of that section
/// uses it; else the sub-page `{after.number, label}` with the printed label `<after's folio>.k` (`101.1`
/// after `101`, `101.1.1` after `101.1`) for the smallest `k ≥ 1` no page of the section prints. The
/// section is `after`'s; a different explicit `section` is rejected. `new_section` makes the explicit folio's section
/// first, in the same step, as `section.create` makes it (refused as it refuses), and the outcome's notice says so.
///
/// Rejected: neither `number` nor `after`; a printed folio (the label, else the number) another page of the
/// section already prints; kind `report` (report pages are generated, EW-INV-012). An explicit `number` is also
/// rejected (FR-PAG-012, FR-REP-041) outside the section's folio range, at the folio of the section's divider
/// page (the range's first folio) and at a folio a page-oriented report block of the same section generates (its
/// first folio; with sub-page continuation also `<first>.<k>`). The section and form must exist; `new_section`
/// needs an explicit `number` and no `section`.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct CreatePage {
    /// The section of an explicit folio.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<UuidS>")]
    pub section: Option<Id<Section>>,
    /// An explicit folio number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<u32>,
    /// The label of an explicit folio (sub-pages).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<IdentS>")]
    pub label: Option<Ident>,
    /// The page to insert after, when the folio is proposed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<UuidS>")]
    pub after: Option<Id<Page>>,
    /// The page type; default multi-line.
    pub kind: PageType,
    /// The page title.
    #[serde(default, skip_serializing_if = "MlText::is_empty")]
    #[schemars(with = "MlTextS")]
    pub title: MlText,
    /// The page's structure assignment.
    #[serde(default, skip_serializing_if = "StructureAssignment::is_empty")]
    pub structure: StructureAssignment,
    /// The frame form copy.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<UuidS>")]
    pub form: Option<Id<FormDef>>,
    /// The wiring grid; default the QET 10 px grid.
    #[schemars(with = "GridS")]
    pub grid: Grid,
    /// A section made for the page in the same step, as `section.create` makes it, which holds the explicit folio;
    /// not with `section`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_section: Option<super::CreateSection>,
}

/// What a submission with no parameters reads as, and the value of every member it leaves out (`serde(default)` on
/// the struct): a multi-line page on the QET 10 px grid, nothing else.
impl Default for CreatePage {
    fn default() -> CreatePage {
        CreatePage {
            section: None,
            number: None,
            label: None,
            after: None,
            kind: PageType::MultiLine,
            title: MlText::default(),
            structure: StructureAssignment::default(),
            form: None,
            grid: Grid::QET_10PX,
            new_section: None,
        }
    }
}

impl CreatePage {
    /// A page with an explicit folio and defaults elsewhere.
    pub fn at(section: Option<Id<Section>>, number: u32) -> CreatePage {
        CreatePage {
            section,
            number: Some(number),
            ..CreatePage::default()
        }
    }
}

/// The pages of a section (or of no section), with their folios.
pub(super) fn section_pages(tx: &TxBuilder<'_>, section: Option<Id<Section>>) -> Vec<(Id<Page>, Folio)> {
    match section {
        Some(s) => tx
            .pages_in_section(s)
            .into_iter()
            .filter_map(|p| tx.get::<Page>(p).map(|page| (p, page.folio.clone())))
            .collect(),
        None => tx
            .iter::<Page>()
            .into_iter()
            .filter(|p| p.folio.section.is_none())
            .map(|p| (p.id, p.folio.clone()))
            .collect(),
    }
}

use ew_derive::folio_in_section;

/// The folio proposal of doc 06 §5.6 after `after`: the next number, or one in the section's range where `after` lies
/// below it ([`folio_in_section`]); else a sub-page of `after`.
pub(super) fn propose_folio(tx: &TxBuilder<'_>, after: &Page) -> Result<(u32, Option<Ident>), CmdError> {
    let section = after.folio.section;
    let pages = section_pages(tx, section);
    let sec = match section {
        Some(s) => Some(tx.require::<Section>(s)?),
        None => None,
    };
    let range = sec.as_ref().map_or((0, u32::MAX), |s| s.folio_range);
    let free = |n: u32| {
        !pages.iter().any(|(_, f)| f.number == n)
            && held_folio_problem(tx, sec.as_deref(), section, &n.to_string()).is_none()
    };
    if let Some(n) = folio_in_section(range, Some(after.folio.number), free)
        && (Some(n) == after.folio.number.checked_add(1) || after.folio.number < range.0)
    {
        return Ok((n, None));
    }
    // The label is the printed folio (doc 06 §5.6, FR-PAG-006): `101.1` after `101`, `101.1.1` after `101.1`.
    let base = match &after.folio.label {
        Some(l) => l.as_str().to_owned(),
        None => after.folio.number.to_string(),
    };
    for k in 1u32.. {
        let text = format!("{base}.{k}");
        let label: Ident = text
            .parse()
            .map_err(|_| CmdError::internal(format!("sub-page label `{text}` is not an identifier")))?;
        let taken = pages.iter().any(|(_, f)| f.label.as_ref() == Some(&label));
        if !taken {
            return Ok((after.folio.number, Some(label)));
        }
    }
    Err(CmdError::internal("no free sub-page label"))
}

/// What is wrong with a page scale a command writes, in words: a 1:0. `page.surface_view.set` gives this text at
/// `/scale`, and `fields.set` on a page's scale at `/value`. The reader still takes a 1:0 from a
/// file, which is drawn 1:1.
pub(crate) fn scale_problem(scale: &Scale) -> Option<Text> {
    matches!(scale, Scale::OneTo(0)).then(|| text!("refusal-page-scale"))
}

/// The printed folio of a drawn page: its label, else its number (`ew_derive::folio_label`).
pub(super) fn printed_folio(number: u32, label: Option<&Ident>) -> String {
    label.map_or_else(|| number.to_string(), |l| l.as_str().to_owned())
}

/// Why an explicit folio may not be created (FR-PAG-012, FR-REP-041, FR-CHK-038), in this order: a number
/// outside the section's folio range; the printed folio of the section's divider page (its range's first folio,
/// FR-PAG-009); the printed folio of a generated page of a page-oriented report block of the same section (its first
/// folio, and with sub-page continuation any `<first>.<k>`; with next-folio continuation only the first folio is
/// known without derivation, the rest stays with the check). `None` when the folio is free of them.
fn explicit_folio_problem(
    tx: &TxBuilder<'_>,
    sec: Option<&Section>,
    section: Option<Id<Section>>,
    number: u32,
    printed: &str,
) -> Option<Text> {
    if let Some(s) = sec {
        let (first, last) = s.folio_range;
        if number < first || number > last {
            return Some(text!(
                "refusal-page-create-outside-range",
                printed,
                s.number.to_string(),
                first.to_string(),
                last.to_string()
            ));
        }
    }
    held_folio_problem(tx, sec, section, printed)
}

/// Why a page of `section` may not print `printed` (FR-PAG-009, FR-REP-041; `page.renumber`), in
/// this order: the printed folio of the section's divider page (its range's first folio); the printed folio of a
/// generated page of a page-oriented report block of the same section (its first folio, and with sub-page continuation
/// any `<first>.<k>`). `None` when the folio is free of them.
pub(super) fn held_folio_problem(
    tx: &TxBuilder<'_>,
    sec: Option<&Section>,
    section: Option<Id<Section>>,
    printed: &str,
) -> Option<Text> {
    if let Some(s) = sec {
        if s.divider && printed == s.folio_range.0.to_string() {
            return Some(text!(
                "refusal-page-create-divider",
                printed,
                s.number.to_string()
            ));
        }
    }
    for b in tx.iter::<ReportBlock>() {
        // A legend list's pages follow its layout page to a free folio (doc 09 §3.2): they hold none.
        if b.section != section || b.embedded.is_some() || b.layout_page.is_some() {
            continue;
        }
        let Some(first) = b.first_folio else { continue };
        let head = first.to_string();
        let generated = printed == head
            || (b.continuation == ContinuationPolicy::SubPage
                && printed
                    .strip_prefix(&head)
                    .is_some_and(|rest| rest.starts_with('.')));
        if generated {
            return Some(text!("refusal-page-create-generated", printed, first.to_string()));
        }
    }
    None
}

impl Command for CreatePage {
    const NAME: &'static str = "page.create";

    fn meta() -> CommandMeta {
        CommandMeta::edit(Self::NAME)
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        if self.kind == PageType::Report {
            return tx.reject(text!("refusal-page-create-report"));
        }
        crate::commands::structure_box::check_structure_assignment(
            tx,
            Self::NAME,
            "/structure",
            &self.structure,
        )?;
        if let Some(form) = self.form {
            tx.require::<ew_schema::LibCopy<FormDef>>(form)?;
        }
        // The section made for the page first, in the same step (doc 06 §2.3, "Where a made page goes").
        let made = match (&self.new_section, self.number) {
            (None, _) => None,
            (Some(_), None) => return tx.reject(text!("refusal-page-create-no-folio")),
            (Some(_), Some(_)) if self.section.is_some() => {
                return tx.reject(text!("refusal-page-create-new-section"));
            }
            (Some(s), Some(_)) => Some(s.make(tx)?),
        };
        let (section, number, label) = match (self.number, self.after) {
            (Some(n), _) => (
                made.as_ref().map(|(id, _)| *id).or(self.section),
                n,
                self.label.clone(),
            ),
            (None, Some(after)) => {
                let after = tx.require::<Page>(after)?;
                if self.section.is_some() && self.section != after.folio.section {
                    return tx.reject(text!("refusal-page-create-section"));
                }
                let (n, label) = propose_folio(tx, &after)?;
                (after.folio.section, n, label)
            }
            (None, None) => {
                return tx.reject(text!("refusal-page-create-no-folio"));
            }
        };
        let sec = match section {
            Some(s) => Some(tx.require::<Section>(s)?),
            None => None,
        };
        let printed = printed_folio(number, label.as_ref());
        if self.number.is_some() {
            if let Some(reason) = explicit_folio_problem(tx, sec.as_deref(), section, number, &printed) {
                return tx.reject(reason);
            }
        }
        // A folio in use is refused naming the page that has it, by its folio and title.
        if let Some((held, _)) = section_pages(tx, section)
            .into_iter()
            .find(|(_, f)| printed_folio(f.number, f.label.as_ref()) == printed)
        {
            let title = tx
                .get::<Page>(held)
                .and_then(|p| p.title.neutral_or_first().map(str::to_owned));
            let page = match title.filter(|t| !t.trim().is_empty()) {
                Some(t) => format!("{printed} {t}"),
                None => printed.clone(),
            };
            return tx.reject(text!("refusal-page-create-held", printed, page));
        }
        let id: Id<Page> = tx.mint();
        tx.insert(Page {
            id,
            v: 1,
            folio: Folio {
                section,
                number,
                label,
                extra: Extra::new(),
            },
            kind: self.kind.clone(),
            structure: self.structure.clone(),
            form: self.form,
            title: self.title.clone(),
            description_override: None,
            scale: Scale::default(),
            grid: page_grid(self.grid),
            user_props: Vec::new(),
            source_ref: None,
            extra: Extra::new(),
        })?;
        let mut out = Outcome::primary((ew_schema::Kind::Page, id.cast()));
        out.notices.extend(made.map(|(_, notice)| notice));
        Ok(out)
    }
}

/// `page.delete`: removes pages with everything they own (FR-PAG-025, doc 06 §3.4).
///
/// Each page is removed through the delete policies: its representations, connections and junctions
/// cascade, and an interruption-point function goes with its representation. Devices stay, unplaced,
/// unless `delete_devices` is set: then every device that had a representation of one of its functions on
/// a deleted page and has none left anywhere is removed too (with its functions and their remaining
/// connections), and so is a strip whose last terminal goes so and that is drawn nowhere. The open revision's notes on the deleted pages go in the same transaction;
/// the notes of released and withdrawn revisions stay. Bulk: it always previews (doc 06 §3.1).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeletePages {
    /// The pages, at least one.
    #[schemars(with = "Vec<UuidS>")]
    pub pages: Vec<Id<Page>>,
    /// Also delete devices left without any representation.
    #[serde(default)]
    pub delete_devices: bool,
}

impl Command for DeletePages {
    const NAME: &'static str = "page.delete";

    fn meta() -> CommandMeta {
        CommandMeta::edit(Self::NAME).bulk()
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        if self.pages.is_empty() {
            return tx.reject(text!("refusal-page-delete-none"));
        }
        for page in &self.pages {
            tx.require::<Page>(*page)?;
        }
        // Devices with a representation on a deleted page, before the cascade removes the evidence.
        let mut candidates: BTreeSet<Id<Device>> = BTreeSet::new();
        if self.delete_devices {
            for page in &self.pages {
                for rep in tx.reps_on_page(*page) {
                    let Some(rep) = tx.get::<Representation>(rep) else {
                        continue;
                    };
                    for f in &rep.functions {
                        if let Some(device) = tx.get::<Function>(*f).and_then(|f| f.device) {
                            candidates.insert(device);
                        }
                    }
                }
            }
        }
        for page in &self.pages {
            tx.delete_if_exists((Kind::Page, page.cast()))?;
        }
        // The strips of the terminals among them: a strip this delete empties goes with its last terminal.
        let strips: BTreeSet<Id<Device>> = candidates
            .iter()
            .filter_map(|d| tx.get::<Device>(*d)?.aspects.terminal.as_ref().map(|t| t.strip))
            .collect();
        for device in candidates {
            let placed = tx
                .functions_of_device(device)
                .into_iter()
                .any(|f| !tx.reps_of_function(f).is_empty());
            if placed {
                continue;
            }
            match tx.delete_if_exists((Kind::Device, device.cast())) {
                // A forbid link (a strip with terminals): the device stays, unplaced, unless the delete empties it.
                Ok(()) | Err(CmdError::Model(ModelError::Referenced { .. }, _)) => {}
                Err(e) => return Err(e),
            }
        }
        for strip in strips {
            let emptied = tx.terminals_of_strip(strip).is_empty()
                && tx
                    .functions_of_device(strip)
                    .into_iter()
                    .all(|f| tx.reps_of_function(f).is_empty());
            if !emptied {
                continue;
            }
            match tx.delete_if_exists((Kind::Device, strip.cast())) {
                Ok(()) | Err(CmdError::Model(ModelError::Referenced { .. }, _)) => {}
                Err(e) => return Err(e),
            }
        }
        crate::commands::assembly::seat_after_lost_parts(tx)?;
        crate::commands::revision::drop_notes_on_removed_pages(tx)?;
        Ok(Outcome::default())
    }
}

/// Which pages `page.renumber` renumbers.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum PageScope {
    /// The listed pages.
    Pages(#[schemars(with = "Vec<UuidS>")] Vec<Id<Page>>),
    /// Every page of a section.
    Section(#[schemars(with = "UuidS")] Id<Section>),
    /// Every page of the project.
    Project,
}

/// `page.renumber`: renumbers folio numbers (FR-PAG-007). References are by ID, so every xref, tag and
/// TOC row follows without further ops.
///
/// A page in scope takes its sub-pages along, listed or not (105 to 106 makes 105.1 the page 106.1). The pages in scope
/// are ordered by (section number, folio number, label in natural order, ID); pages
/// sharing a folio number (sub-pages) keep their labels and move together. With `keep_gaps`, a page gets
/// `start + (old − first_old) × step`; without, the i-th distinct old number (from 0) becomes
/// `start + i × step`. `step` is at least 1. A new folio that equals the folio of a page outside the scope
/// in the same section is rejected. A page of the same section whose label's leading number segment (up to the first
/// `.`, or the whole label) is the printed old number takes the printed new number instead (`101.1` becomes `20.1`
/// when 101 becomes 20; `101a` and `1011.1` keep their label); a rewritten label that equals another page's
/// printed folio is rejected. A page whose printed folio changes is rejected, in `page.create`'s words, on the folio
/// of its section's divider page or on a folio a page-oriented report block of its section generates. Bulk.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RenumberPages {
    /// The pages to renumber.
    pub scope: PageScope,
    /// The first new number.
    pub start: u32,
    /// The increment; default 1.
    #[serde(default = "crate::commands::common::one")]
    pub step: u32,
    /// Keep the gaps between the old numbers.
    #[serde(default)]
    pub keep_gaps: bool,
}

impl Command for RenumberPages {
    const NAME: &'static str = "page.renumber";

    fn meta() -> CommandMeta {
        CommandMeta::edit(Self::NAME).bulk()
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        if self.step == 0 {
            return tx.reject(text!("refusal-page-renumber-step"));
        }
        let mut scope: Vec<Arc<Page>> = match &self.scope {
            PageScope::Pages(ids) => {
                let mut ids = ids.clone();
                ids.sort();
                ids.dedup();
                ids.into_iter()
                    .map(|id| tx.require::<Page>(id))
                    .collect::<Result<_, _>>()?
            }
            PageScope::Section(s) => {
                tx.require::<Section>(*s)?;
                tx.pages_in_section(*s)
                    .into_iter()
                    .filter_map(|id| tx.get::<Page>(id))
                    .collect()
            }
            PageScope::Project => tx.iter::<Page>(),
        };
        if scope.is_empty() {
            return tx.reject(text!("refusal-page-renumber-no-pages"));
        }
        // A page takes its sub-pages along (`105.1` of 105), named or not: number and label move together.
        let parents: BTreeSet<(Option<Id<Section>>, String)> = scope
            .iter()
            .filter(|p| p.folio.label.as_ref().is_none_or(|l| !l.as_str().contains('.')))
            .map(|p| (p.folio.section, p.folio.number.to_string()))
            .collect();
        let of_parent = |p: &Page| {
            (p.folio.label.as_ref())
                .and_then(|l| l.as_str().split_once('.'))
                .is_some_and(|(head, _)| parents.contains(&(p.folio.section, head.to_owned())))
        };
        let named: BTreeSet<Id<Page>> = scope.iter().map(|p| p.id).collect();
        scope.extend(tx.iter::<Page>().into_iter().filter(|p| {
            !named.contains(&p.id)
                && of_parent(p)
                && parents.contains(&(p.folio.section, p.folio.number.to_string()))
        }));
        let section_number = |p: &Page| {
            p.folio
                .section
                .and_then(|s| tx.get::<Section>(s))
                .map(|s| s.number)
        };
        scope.sort_by(|a, b| {
            section_number(a)
                .cmp(&section_number(b))
                .then_with(|| folio_order(&a.folio, &b.folio))
                .then(a.id.cmp(&b.id))
        });
        // The distinct old folio numbers (per section), in order; each gets one new number.
        let first_old = i64::from(scope[0].folio.number);
        let mut new_numbers: Vec<(Id<Page>, u32)> = Vec::with_capacity(scope.len());
        let mut index: i64 = -1;
        let mut last: Option<(Option<Id<Section>>, u32)> = None;
        for p in &scope {
            let key = (p.folio.section, p.folio.number);
            if last != Some(key) {
                index += 1;
                last = Some(key);
            }
            let new = if self.keep_gaps {
                i64::from(self.start) + (i64::from(p.folio.number) - first_old) * i64::from(self.step)
            } else {
                i64::from(self.start) + index * i64::from(self.step)
            };
            let Ok(new) = u32::try_from(new) else {
                return tx.reject(text!("refusal-page-renumber-out-of-range", new.to_string()));
            };
            new_numbers.push((p.id, new));
        }
        // A new folio stays inside its section's folio range, as `page.create` keeps it.
        for (p, &(_, new)) in scope.iter().zip(&new_numbers) {
            if let Some(s) = p.folio.section.and_then(|s| tx.get::<Section>(s)) {
                let (first, last) = s.folio_range;
                if new < first || new > last {
                    return tx.reject(text!(
                        "refusal-page-renumber-outside-section",
                        new.to_string(),
                        s.number.to_string(),
                        first.to_string(),
                        last.to_string()
                    ));
                }
            }
        }
        // The folios of the pages outside the renumbered ones, indexed once: a new number clashes when a
        // page outside the scope holds the same (section, number, label).
        let in_scope: BTreeSet<Id<Page>> = scope.iter().map(|p| p.id).collect();
        let taken: BTreeSet<(Option<Id<Section>>, u32, Option<Ident>)> = tx
            .iter::<Page>()
            .iter()
            .filter(|p| !in_scope.contains(&p.id))
            .map(|p| (p.folio.section, p.folio.number, p.folio.label.clone()))
            .collect();
        for (p, &(_, new)) in scope.iter().zip(&new_numbers) {
            if taken.contains(&(p.folio.section, new, p.folio.label.clone())) {
                return tx.reject(text!("refusal-page-renumber-used", new.to_string()));
            }
        }
        // A label that carries the printed folio of its parent (`101.1`, an imported `101.1.1`, or
        // the page's own label `101`) follows the number: in the same section, a label whose leading segment (up to
        // the first `.` or the end) is the printed old number gets the printed new number in its place. `101a` and
        // `1011.1` keep their label. Computed on the old state, so chained renumbers (101 to 102, 102 to 103) cannot
        // see each other's result.
        let moves: BTreeMap<(Option<Id<Section>>, String), u32> = scope
            .iter()
            .zip(&new_numbers)
            .filter(|(p, (_, new))| p.folio.number != *new)
            .map(|(p, &(_, new))| ((p.folio.section, p.folio.number.to_string()), new))
            .collect();
        let mut relabel = labels_following(tx, &moves)?;
        // A sub-page renumbered without its page leaves the other sub-pages as they are.
        relabel.retain(|(id, _)| in_scope.contains(id) || tx.get::<Page>(*id).is_some_and(|p| of_parent(&p)));
        // A page whose printed folio changes may not take the section's divider folio or
        // a folio a page-oriented report block of the section generates, as `page.create` refuses it.
        let new_number: BTreeMap<Id<Page>, u32> = new_numbers.iter().copied().collect();
        for p in tx.iter::<Page>() {
            let number = new_number.get(&p.id).copied().unwrap_or(p.folio.number);
            let label = relabel
                .iter()
                .find(|(id, _)| *id == p.id)
                .map(|(_, l)| l)
                .or(p.folio.label.as_ref());
            let printed = printed_folio(number, label);
            if printed == printed_folio(p.folio.number, p.folio.label.as_ref()) {
                continue;
            }
            let sec = p.folio.section.and_then(|s| tx.get::<Section>(s));
            if let Some(reason) = held_folio_problem(tx, sec.as_deref(), p.folio.section, &printed) {
                return tx.reject(reason);
            }
        }
        if !relabel.is_empty() {
            // The printed folios after the renumbering must stay distinct within a section.
            let new_label: BTreeMap<Id<Page>, &Ident> = relabel.iter().map(|(id, l)| (*id, l)).collect();
            let mut printed: BTreeMap<(Option<Id<Section>>, String), u32> = BTreeMap::new();
            let mut texts: Vec<(Option<Id<Section>>, String, bool)> = Vec::new();
            for p in tx.iter::<Page>() {
                let number = new_number.get(&p.id).copied().unwrap_or(p.folio.number);
                let label = new_label.get(&p.id).copied().or(p.folio.label.as_ref());
                let text = printed_folio(number, label);
                *printed.entry((p.folio.section, text.clone())).or_default() += 1;
                texts.push((p.folio.section, text, new_label.contains_key(&p.id)));
            }
            for (section, text, relabelled) in texts {
                if relabelled && printed[&(section, text.clone())] > 1 {
                    return tx.reject(text!("refusal-page-renumber-label-used", text.to_string()));
                }
            }
        }
        for (id, new) in new_numbers {
            tx.update::<Page>(id, |p| p.folio.number = new)?;
        }
        for (id, label) in relabel {
            tx.update::<Page>(id, |p| p.folio.label = Some(label))?;
        }
        Ok(Outcome::default())
    }
}

/// The new labels of the pages whose label carries a moved printed folio (`page.renumber`, `section.reorder`): in the
/// same section, a label whose leading segment (up to the first `.` or the end) is a printed old number of `moves`
/// (keyed by section and that number's text) gets the new number in its place, the rest kept (`101.1` → `301.1`).
/// `101a` and `1011.1` keep their label. Read on the old state, so chained moves cannot see each other's result.
pub(super) fn labels_following(
    tx: &TxBuilder<'_>,
    moves: &BTreeMap<(Option<Id<Section>>, String), u32>,
) -> Result<Vec<(Id<Page>, Ident)>, CmdError> {
    let mut relabel = Vec::new();
    for p in tx.iter::<Page>() {
        let Some(label) = &p.folio.label else { continue };
        let (head, rest) = label
            .as_str()
            .split_once('.')
            .map_or((label.as_str(), ""), |(h, _)| (h, &label.as_str()[h.len()..]));
        let Some(&new) = moves.get(&(p.folio.section, head.to_owned())) else {
            continue;
        };
        let text = format!("{new}{rest}");
        let new_label: Ident = text
            .parse()
            .map_err(|_| CmdError::internal(format!("sub-page label `{text}` is not an identifier")))?;
        relabel.push((p.id, new_label));
    }
    Ok(relabel)
}

/// The folio order of two folios of one section: by number, then the unlabelled first, then the labels in natural
/// order (`page.renumber`'s and `page.reorder`'s order).
fn folio_order(a: &Folio, b: &Folio) -> std::cmp::Ordering {
    a.number.cmp(&b.number).then_with(|| match (&a.label, &b.label) {
        (Some(x), Some(y)) => x.natural_cmp(y),
        (x, y) => x.is_some().cmp(&y.is_some()),
    })
}

/// The most pages `page.reorder` moves at once.
const REORDER_MAX: usize = 1000;

/// `page.reorder`: moves page records before another page, or to the end of a section or of the front matter
/// (FR-PAG-024, doc 03 §6).
///
/// The target is the section of `before`, else `section` (absent or null: front matter); the moved pages may come from
/// any section. The target's pages are ordered by (folio number, label in natural order, ID); the moved pages, taken in
/// page order, are put as one block directly before `before`, or after the target's last page. The folio keys (number
/// and label) stay where they are in the order: the page that comes to a position takes the whole key of the page that
/// held it, so the pages a moved page passes shift by one. A page that comes in from elsewhere adds one key after the
/// target's last: its last page's number + 1, + 2 and so on, past the divider's folio and the folios a page-oriented
/// report block of the target generates (an empty section starts at its range's first free folio, empty front matter
/// at 1). The section a page leaves keeps the numbers of the pages that stay, a gap where it went. Pages whose key does
/// not change get no change; a transaction notice names each page that moved (`<old> → <new>`, or that it moves to
/// another section as its new folio). One undo step. Rejected: no page or more than 1,000 pages named, a page named
/// twice or unknown, an unknown `before` or `section`, both `before` and `section`, a `before` that is one of the moved
/// pages, a new folio past the end of the target's range, and an order that does not change. Bulk.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReorderPages {
    /// The page records to move, 1 to 1,000, in any order (they are taken in page order).
    #[schemars(with = "Vec<UuidS>")]
    pub pages: Vec<Id<Page>>,
    /// The page they are put before; absent or null: after the last page of the section.
    #[serde(default)]
    #[schemars(with = "Option<UuidS>")]
    pub before: Option<Id<Page>>,
    /// Without `before`: the section at whose end the pages go; absent or null: front matter. Not allowed with `before`.
    #[serde(default)]
    #[schemars(with = "Option<UuidS>")]
    pub section: Option<Id<Section>>,
}

impl ReorderPages {
    /// A rejection of the parameters at the JSON Pointer `path`.
    fn bad<T>(path: impl Into<String>, message: Text) -> Result<T, CmdError> {
        Err(CmdError::invalid_params(Self::NAME, path, message))
    }
}

impl Command for ReorderPages {
    const NAME: &'static str = "page.reorder";

    fn meta() -> CommandMeta {
        CommandMeta::edit(Self::NAME).bulk()
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        if self.pages.is_empty() {
            return Self::bad("/pages", text!("refusal-params-no-page"));
        }
        if self.pages.len() > REORDER_MAX {
            return Self::bad("/pages", text!("refusal-page-reorder-too-many"));
        }
        let mut seen = BTreeSet::new();
        for (i, id) in self.pages.iter().enumerate() {
            if !seen.insert(*id) {
                return Self::bad(
                    format!("/pages/{i}"),
                    text!("refusal-page-reorder-twice", crate::words::page(tx, *id)),
                );
            }
        }
        for (i, id) in self.pages.iter().enumerate() {
            if tx.get::<Page>(*id).is_none() {
                return Self::bad(format!("/pages/{i}"), text!("refusal-params-page-gone"));
            }
        }
        let target = match self.before {
            Some(b) => match tx.get::<Page>(b) {
                Some(page) => Some(page),
                None => return Self::bad("/before", text!("refusal-params-page-gone")),
            },
            None => None,
        };
        if target.is_some() && self.section.is_some() {
            return Self::bad("/section", text!("refusal-page-reorder-before-and-section"));
        }
        if let Some(s) = self.section {
            if tx.get::<Section>(s).is_none() {
                return Self::bad(
                    "/section",
                    text!("refusal-page-reorder-no-section", s.to_string()),
                );
            }
        }
        if let Some(b) = self.before {
            if seen.contains(&b) {
                return Self::bad("/before", text!("refusal-page-reorder-before-moved"));
            }
        }
        let sec = match &target {
            Some(page) => page.folio.section,
            None => self.section,
        };
        let target_section = match sec {
            Some(s) => Some(tx.require::<Section>(s)?),
            None => None,
        };
        // S: the target's pages in folio order, as `page.renumber` orders them.
        let mut current = section_pages(tx, sec);
        current.sort_by(|(ia, a), (ib, b)| folio_order(a, b).then(ia.cmp(ib)));
        // The moved pages in page order: front matter first, then the sections by number, each in folio order.
        let section_number = |f: &Folio| {
            f.section
                .and_then(|s| tx.get::<Section>(s))
                .map(|s| (s.number, s.id))
        };
        let mut moved: Vec<(Id<Page>, Folio)> = self
            .pages
            .iter()
            .map(|id| tx.require::<Page>(*id).map(|p| (p.id, p.folio.clone())))
            .collect::<Result<_, _>>()?;
        moved.sort_by(|(ia, a), (ib, b)| {
            section_number(a)
                .cmp(&section_number(b))
                .then_with(|| folio_order(a, b))
                .then(ia.cmp(ib))
        });
        // O: S without the moved pages, which go in as one block before `before`, or at the end.
        let mut order: Vec<Id<Page>> = current
            .iter()
            .map(|(id, _)| *id)
            .filter(|id| !seen.contains(id))
            .collect();
        let at = match self.before {
            Some(b) => order.iter().position(|id| *id == b).ok_or_else(|| {
                CmdError::internal("the page to put the pages before is not in its section")
            })?,
            None => order.len(),
        };
        order.splice(at..at, moved.iter().map(|(id, _)| *id));
        // The keys in order: the target's own, then one new key per page that comes in, after its last.
        let mut keys: Vec<(u32, Option<Ident>)> =
            current.iter().map(|(_, f)| (f.number, f.label.clone())).collect();
        let incoming = moved.iter().filter(|(_, f)| f.section != sec).count();
        let last_number = current.iter().map(|(_, f)| f.number).max();
        // Front matter: from folio 1, unbounded.
        let range = target_section.as_ref().map_or((1, u32::MAX), |s| s.folio_range);
        let free = |n: u32| {
            !current
                .iter()
                .any(|(_, f)| printed_folio(f.number, f.label.as_ref()) == n.to_string())
                && held_folio_problem(tx, target_section.as_deref(), sec, &n.to_string()).is_none()
        };
        let mut after = last_number;
        for _ in 0..incoming {
            let Some(next) = folio_in_section(range, after, free) else {
                let Some(s) = &target_section else {
                    return Err(CmdError::internal("the front matter has no free folio"));
                };
                let last = last_number.unwrap_or(s.folio_range.1);
                return tx.reject(text!(
                    "refusal-page-reorder-range-full",
                    s.number.to_string(),
                    s.folio_range.1.to_string(),
                    last.to_string()
                ));
            };
            keys.push((next, None));
            after = Some(next);
        }
        // A page of the target whose key moves never takes a number outside the target's range: a section that holds
        // a page outside it (a project saved before the ranges were held) is renumbered first (doc 03 §6, rule 4).
        if let Some(s) = &target_section {
            let (first, end) = s.folio_range;
            if let Some((_, (number, label))) = order.iter().zip(&keys).find(|(id, (number, _))| {
                !(first..=end).contains(number)
                    && current.iter().all(|(c, f)| c != *id || f.number != *number)
            }) {
                return tx.reject(text!(
                    "refusal-page-reorder-outside-range",
                    s.number.to_string(),
                    printed_folio(*number, label.as_ref()),
                    first.to_string(),
                    end.to_string()
                ));
            }
        }
        let old: BTreeMap<Id<Page>, &Folio> = current.iter().chain(&moved).map(|(id, f)| (*id, f)).collect();
        let mut changed = false;
        // The page that comes to position k takes the whole key of position k (no sub-page relabelling).
        for (id, (number, label)) in order.iter().zip(keys) {
            let was = old[id];
            if was.section == sec && was.number == number && was.label == label {
                continue;
            }
            let (from, to) = (
                printed_folio(was.number, was.label.as_ref()),
                printed_folio(number, label.as_ref()),
            );
            let text = match (&target_section, was.section == sec) {
                (_, true) => text!("notice-page-moved", text!("notice-change", from, to)),
                (Some(s), false) => text!("notice-page-to-section", from, s.number.to_string(), to),
                (None, false) => text!("notice-page-to-front", from, to),
            };
            tx.update::<Page>(*id, |p| {
                p.folio.section = sec;
                p.folio.number = number;
                p.folio.label = label;
            })?;
            tx.notice(text);
            changed = true;
        }
        if !changed {
            return Self::bad("/pages", text!("refusal-page-reorder-unchanged"));
        }
        Ok(Outcome::default())
    }
}

// -------------------------------------------------------------------------------------------------------------
// page.surface_view.set

/// How a surface view labels its placements (`label_mode` of `page.surface_view.set`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LabelModeParam {
    /// The displayed tag on the page ("-X1031"); the default.
    #[default]
    Abbreviated,
    /// The full designation ("=P01+J-E-2416-X1031").
    Full,
}

/// What a surface view labels each placement with (`labels` of `page.surface_view.set`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LabelsParam {
    /// The tag.
    Tags,
    /// The item number (the legend's position) in a balloon.
    ItemNumbers,
    /// The balloon and the tag.
    Both,
    /// The tag where it fits inside the footprint, else the balloon (doc 12 §5.3).
    TagsOrNumbers,
}

/// `page.surface_view.set` (`SetSurfaceView`, FR-LAY-010): sets the view of one mounting surface on a
/// panel-layout page: the surface, where its origin lands on the page (`datum_at`, page nm), the label mode
/// (default abbreviated) and what each placement is labelled with (`labels`: absent keeps the view's, tags for a new
/// view). A page holds at most one view: a page that has one keeps it, with its ID, and takes the new
/// values (members this build keeps verbatim stay); a page without one gets a new page item. What the view draws is
/// derived from the layout records at the page's scale, never stored. With `scale` the page takes that scale in the
/// same undo step (the window sends the fitting scale to a page still drawn not to scale); without
/// it the page keeps its scale.
///
/// Rejected: a missing page (not found); a page that is not a panel-layout page; a surface that is not in the project
/// (`/surface`); a scale of 1:0 (`/scale`).
/// Interactive. Outcome: the surface view's page item.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetSurfaceView {
    /// The panel-layout page.
    #[schemars(with = "UuidS")]
    pub page: Id<Page>,
    /// The mounting surface shown.
    #[schemars(with = "UuidS")]
    pub surface: Id<MountingSurface>,
    /// Where the surface's origin lands on the page.
    #[schemars(with = "Pt2S")]
    pub datum_at: Pt2,
    /// How placements are labelled; default abbreviated.
    #[serde(default)]
    pub label_mode: LabelModeParam,
    /// What each placement is labelled with: `tags`, `item_numbers` or `both`; absent keeps the view's (tags for a
    /// new view).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub labels: Option<LabelsParam>,
    /// The scale the page takes in the same step (`"not_to_scale"` or `{"one_to": n}`, n at least 1); absent keeps
    /// the page's scale.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale: Option<Scale>,
}

impl Command for SetSurfaceView {
    const NAME: &'static str = "page.surface_view.set";

    fn meta() -> CommandMeta {
        CommandMeta::edit(Self::NAME)
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        let page = tx.require::<Page>(self.page)?;
        if page.kind != PageType::PanelLayout {
            return tx.reject(text!(
                "refusal-page-surface-view-not-layout",
                printed_folio(page.folio.number, page.folio.label.as_ref())
            ));
        }
        if !tx.exists::<MountingSurface>(self.surface) {
            return Err(CmdError::invalid_params(
                Self::NAME,
                "/surface",
                text!("refusal-params-mounting-surface-gone"),
            ));
        }
        if let Some(problem) = self.scale.as_ref().and_then(scale_problem) {
            return Err(CmdError::invalid_params(Self::NAME, "/scale", problem));
        }
        if let Some(scale) = self.scale.as_ref().filter(|s| **s != page.scale) {
            tx.update::<Page>(self.page, |p| p.scale = scale.clone())?;
        }
        let label_mode = match self.label_mode {
            LabelModeParam::Abbreviated => SurfaceLabelMode::Abbreviated,
            LabelModeParam::Full => SurfaceLabelMode::Full,
        };
        let labels = self.labels.map(|l| match l {
            LabelsParam::Tags => LayoutLabels::Tags,
            LabelsParam::ItemNumbers => LayoutLabels::ItemNumbers,
            LabelsParam::Both => LayoutLabels::Both,
            LabelsParam::TagsOrNumbers => LayoutLabels::TagsOrNumbers,
        });
        // The page's view: the first by ID (a file may hold more; the page draws the first).
        let existing = tx
            .page_items_on_page(self.page)
            .into_iter()
            .filter(|id| {
                tx.get::<PageItem>(*id)
                    .is_some_and(|i| matches!(i.kind, PageItemKind::SurfaceView(_)))
            })
            .min();
        let id = match existing {
            Some(id) => {
                tx.update::<PageItem>(id, |item| {
                    if let PageItemKind::SurfaceView(v) = &mut item.kind {
                        v.surface = self.surface;
                        v.datum_at = self.datum_at;
                        v.label_mode = label_mode;
                        if let Some(l) = labels {
                            v.labels = l;
                        }
                    }
                })?;
                id
            }
            None => {
                let id: Id<PageItem> = tx.mint();
                tx.insert(PageItem {
                    id,
                    v: 1,
                    page: self.page,
                    layer: None,
                    kind: PageItemKind::SurfaceView(SurfaceView {
                        surface: self.surface,
                        datum_at: self.datum_at,
                        label_mode,
                        labels: labels.unwrap_or_default(),
                        extra: Extra::new(),
                    }),
                    extra: Extra::new(),
                })?;
                id
            }
        };
        Ok(Outcome::primary((Kind::PageItem, id.cast())))
    }
}

/// `page.set_grid` (`SetPageGrid`): changes a page's connection grid and fits what stands on it to the new
/// grid, in one undo step: the representations (each by its first connection point; a symbol whose own pin spacing does
/// not fit the grid has its first pin on it) and the junctions move onto the grid together, each to its nearest grid
/// point or on by whole steps where that would bring it nearer what it faces than it stood (`geometry::fit`, doc 06 §8
/// item 3), each structure box's outline vertex to its nearest grid point; page items keep their places, and every
/// connection on the page loses its route, to be routed anew between the same ends (the window routes them in the same
/// undo step). Two pins wired straight that stood in line stay as near in line as the grid allows, and where the pin of
/// only one of them lands on the grid what stands beside that pin's line keeps a step from it. The page's own grid
/// again changes nothing. Rejected: a page that does not exist; a point that would leave the drawable range.
/// Interactive. Outcome: the page.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetPageGrid {
    /// The page.
    #[schemars(with = "UuidS")]
    pub page: Id<Page>,
    /// The new connection grid.
    #[schemars(with = "GridS")]
    pub grid: Grid,
    /// The page's drawing area as the router reads it, two opposite corners in page nm (the window gives the frame's):
    /// a symbol with pins on a side that faces an edge of it, whose wires turn along that edge, which stood a step of
    /// the new grid or more from it, keeps a grid line for each pin between, a step from the edge, from each other and
    /// from itself, the way out for the pins' wires. Without it the fit keeps no room at the edges.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<[Pt2S; 2]>")]
    pub area: Option<(Pt2, Pt2)>,
}

impl Command for SetPageGrid {
    const NAME: &'static str = "page.set_grid";

    fn meta() -> CommandMeta {
        CommandMeta::edit(Self::NAME)
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        let page = tx.require::<Page>(self.page)?;
        let outcome = Outcome::primary((Kind::Page, self.page.cast()));
        let grid = page_grid(self.grid);
        if page.grid == grid {
            return Ok(outcome);
        }
        let folio = printed_folio(page.folio.number, page.folio.label.as_ref());
        let out_of_range =
            |tx: &TxBuilder<'_>| tx.reject::<()>(text!("refusal-page-grid-out-of-range", folio.clone()));
        tx.update::<Page>(self.page, |p| p.grid = grid)?;
        // The symbols and the junctions fitted together (`geometry::fit`), so that none ends on another.
        let reps: Vec<Arc<Representation>> = tx
            .reps_on_page(self.page)
            .into_iter()
            .map(|id| tx.require::<Representation>(id))
            .collect::<Result<_, _>>()?;
        let junctions: Vec<Arc<Junction>> = tx
            .junctions_on_page(self.page)
            .into_iter()
            .map(|id| tx.require::<Junction>(id))
            .collect::<Result<_, _>>()?;
        // The straight wires between pins of two symbols, which the fit keeps in line or gives room.
        let mut pins = BTreeMap::new();
        for (n, r) in reps.iter().enumerate() {
            for c in crate::geometry::rep_cps(tx, r) {
                pins.insert((c.function, c.idx), (n, c.pos));
            }
        }
        let wires = tx
            .connections_on_page(self.page)
            .into_iter()
            .filter_map(|id| {
                let c = tx.get::<Connection>(id)?;
                let pin = |e: &Endpoint| match e {
                    Endpoint::Cp(f, idx) => pins.get(&(*f, *idx)).copied(),
                    _ => None,
                };
                let (a, b) = (pin(&c.a)?, pin(&c.b)?);
                let on_line = |p: &Pt2| (a.1.x == b.1.x && p.x == a.1.x) || (a.1.y == b.1.y && p.y == a.1.y);
                (on_line(&a.1) && c.route.iter().all(on_line)).then_some([a, b])
            })
            .collect();
        let room = crate::geometry::FitRoom {
            area: self.area.map(|(a, b)| {
                [
                    Pt2::new(a.x.min(b.x), a.y.min(b.y)),
                    Pt2::new(a.x.max(b.x), a.y.max(b.y)),
                ]
            }),
            wires,
        };
        let fitted = reps
            .iter()
            .map(|r| crate::geometry::FitItem::rep(tx, r))
            .chain(
                junctions
                    .iter()
                    .map(|j| Ok(crate::geometry::FitItem::point(j.at))),
            )
            .collect::<Result<Vec<_>, _>>()
            .and_then(|items| crate::geometry::fit(grid, &items, &room));
        let Ok(moves) = fitted else {
            out_of_range(tx)?;
            return Ok(outcome);
        };
        let (rep_moves, junction_moves) = moves.split_at(reps.len());
        for (r, d) in reps.iter().zip(rep_moves) {
            if *d == Pt2::ORIGIN {
                continue;
            }
            let Ok(pos) = crate::geometry::placed(grid, r.pos, *d) else {
                out_of_range(tx)?;
                continue;
            };
            tx.update::<Representation>(r.id, |r| r.pos = pos)?;
        }
        for (j, d) in junctions.iter().zip(junction_moves) {
            if *d == Pt2::ORIGIN {
                continue;
            }
            let Ok(at) = crate::geometry::add(j.at, *d) else {
                out_of_range(tx)?;
                continue;
            };
            tx.update::<Junction>(j.id, |j| j.at = at)?;
        }
        for id in tx.structure_boxes_on_page(self.page) {
            let b = tx.require::<ew_schema::StructureBox>(id)?;
            let Ok(outline) = b
                .outline
                .iter()
                .map(|p| crate::geometry::nearest_grid_point(grid, *p))
                .collect::<Result<Vec<Pt2>, _>>()
            else {
                out_of_range(tx)?;
                continue;
            };
            if outline != b.outline {
                tx.update::<ew_schema::StructureBox>(id, |b| b.outline = outline)?;
            }
        }
        for id in tx.connections_on_page(self.page) {
            if tx.get::<Connection>(id).is_some_and(|c| !c.route.is_empty()) {
                tx.update::<Connection>(id, |c| c.route.clear())?;
            }
        }
        Ok(outcome)
    }
}
