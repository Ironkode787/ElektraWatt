// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Page order with sections, dividers and generated pages (doc 09 §3.1, FR-PAG-005, FR-PAG-006,
//! FR-PAG-008, FR-PAG-009, FR-PAG-012, FR-PAG-013, ARCH §6.4 `page_order()`).
//!
//! # Generated pages: the provider hook
//!
//! Report pagination lives in `ew-reports`, which sits above this crate (ARCH §3), so `page_order` reaches it
//! through the [`ReportPagesProvider`] trait object a [`Q`] carries ([`Q::with_report_pages`]). The session
//! facade installs the report engine; a `Q` without a provider has no generated pages. A provider must not
//! read [`PageOrder`] (it runs inside it): row sources that need page positions read [`DrawnPageOrder`],
//! whose relative order of drawn pages and dividers is the same.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::ops::Range;
use std::sync::Arc;

use ew_ids::Id;
use ew_mltext::{LangTag, MlText, NaturalKey, natural_key};
use ew_schema::{FormDef, Page, PageType, ReportBlock, ReportKind, ReportSource, Section};

use crate::Q;
use crate::query::{Policy, Query};
use crate::structure::{PAGE_ASPECTS, PageStructure, ResolvedStructure, SlotSource, resolved_slot};
use crate::toc::TocRow;

/// The printed folio label of a drawn page: its label, else its number (`101`, `101.1`, `101a`).
pub fn folio_label(page: &Page) -> String {
    match &page.folio.label {
        Some(l) => l.as_str().to_owned(),
        None => page.folio.number.to_string(),
    }
}

/// The folio a page takes in a section after the number `after` (doc 06 "A page moved into a section"): the first
/// number that is both after `after` and inside `range` and that `free` accepts; `None` where the range holds none.
/// `after` is the section's last page for a page that comes in (`page.reorder`, New page on a section), the page it is
/// made from for one made after another (`page.create`'s proposal, New page on a page); `None` starts at the range's
/// first folio. A page below the range (a project saved before the ranges were held) is passed over, so the number
/// is never one of another section's. The one rule of a page's new number in a section: the commands, the checks and
/// the window's proposals call it.
pub fn folio_in_section(range: (u32, u32), after: Option<u32>, free: impl Fn(u32) -> bool) -> Option<u32> {
    let start = match after {
        Some(n) => n.checked_add(1)?.max(range.0),
        None => range.0,
    };
    (start..=range.1).find(|n| free(*n))
}

/// The folio numbers of up to `count` new pages made one after another after the number `after` inside the folio range
/// `range`, as a card's further pages are numbered (doc 10 §3.6): each the first number after the one before
/// ([`folio_in_section`]) that no page the window shows prints ([`PageOrderV::shown_by_folio`]: a drawn page, a
/// divider, a generated page, the place of a report block without rows), so that a sub-page 202.1 leaves 202 free, as
/// `page.create` takes it; fewer where the range runs out. The one rule of a new page's number after another: a card's
/// further pages, a valve terminal's parts and EW-FL-021's fix.
pub fn free_folios(q: &Q, range: (u32, u32), after: u32, count: usize) -> Vec<u32> {
    let order = q.get::<PageOrder>(());
    let mut out: Vec<u32> = Vec::new();
    let mut before = after;
    while out.len() < count {
        let Some(n) = folio_in_section(range, Some(before), |n| {
            order.shown_by_folio(&n.to_string()).is_none()
        }) else {
            break;
        };
        out.push(n);
        before = n;
    }
    out
}

/// [`free_folios`] straight after page `after`, in its section's range: `None` where the range has not `count` left,
/// or the page is gone.
pub fn free_folios_after(q: &Q, after: Id<Page>, count: usize) -> Option<Vec<u32>> {
    let page = q.table::<Page>().get(after)?;
    let range = page
        .folio
        .section
        .and_then(|s| q.table::<Section>().get(s).map(|s| s.folio_range))
        .unwrap_or((0, u32::MAX));
    let out = free_folios(q, range, page.folio.number, count);
    (out.len() == count).then_some(out)
}

/// Applies `f` to every language string of `src` (or to its neutral text).
pub fn map_ml(src: &MlText, f: impl Fn(&str) -> String) -> MlText {
    if let Some(n) = src.as_neutral() {
        return MlText::neutral(&f(n));
    }
    MlText::from_langs(
        src.languages()
            .map(|l| (l.clone(), f(src.get(l).unwrap_or_default()))),
    )
}

/// The text of `src` printed in `lang` (doc 09 §4.7): the neutral text; else the string of exactly `lang`; else of
/// its language (`nl-NL` for `nl`, `nl` for `nl-NL`); else English's, by the same rule; else the first language in
/// tag order; else empty. A text in many languages (a QElectroTech element's name: `ar`, `cs`, `de`, `en` …) thus
/// prints in English, not in the first of them, where `lang` is absent or not among its languages.
pub fn text_in<'a>(src: &'a MlText, lang: Option<&LangTag>) -> &'a str {
    if let Some(n) = src.as_neutral() {
        return n;
    }
    printed_tag(src, lang)
        .and_then(|t| src.get(t))
        .unwrap_or_default()
}

/// The language of `src` that [`text_in`] prints in `lang`, and so the one a field of one language shows it in and a
/// text typed there writes; `None` for a neutral text or one without a language.
pub fn printed_tag<'a>(src: &'a MlText, lang: Option<&LangTag>) -> Option<&'a LangTag> {
    let in_language = |l: &LangTag| {
        src.languages().find(|t| *t == l).or_else(|| {
            src.languages()
                .find(|t| t.language().eq_ignore_ascii_case(l.language()))
        })
    };
    let english = "en".parse::<LangTag>().ok();
    lang.and_then(in_language)
        .or_else(|| english.as_ref().and_then(in_language))
        .or_else(|| src.languages().next())
}

/// `src` as the project's pages print it ([`text_in`] in [`print_language`]): the one way the window reads a text a
/// person wrote in several languages, so that a pane shows it as the page and its lists print it.
pub fn printed_text<'a>(q: &Q, src: &'a MlText) -> &'a str {
    text_in(src, print_language(q).as_ref())
}

/// The language a project's pages print in (doc 09 §4.7): its source language; `None` for a project that names none
/// (the neutral text and the first language print, as before).
pub fn print_language(q: &Q) -> Option<LangTag> {
    q.project().languages.as_ref().map(|l| l.source.clone())
}

/// `page_title(page)`: the page description printed in the title block's large cell and the TOC
/// (FR-PAG-010).
///
/// - A drawn page: `Page.title`.
/// - A section divider (FR-PAG-009): `"<structure> - Section <n> - Page <first> - <last> - <title>"` in every
///   language the program has words for ("Sectie … Pagina …" in Dutch), the section's title in each as it has it,
///   where `<structure>` is the section's structure (`=P01+J-E-2416`, [`SectionStructure`]: per aspect the node the
///   section gives, else the one every drawn page of it stands in); without any, the prefix and its separator are
///   left out.
/// - A generated page: the title its block's pagination supplies ("Partlist 2", FR-PAG-011), as the page
///   order holds it.
#[derive(Debug)]
pub struct PageTitle;

impl Query for PageTitle {
    type Key = PageRef;
    type Value = MlText;
    const FAMILY: &'static str = "page_title";
    const POLICY: Policy = Policy::Cold;

    fn run(q: &Q, key: &PageRef) -> Arc<MlText> {
        match *key {
            PageRef::Drawn(p) => Arc::new(q.pages().get(p).map(|p| p.title.clone()).unwrap_or_default()),
            PageRef::Divider(s) => {
                let Some(section) = q.sections().get(s) else {
                    return Arc::new(MlText::new());
                };
                let title = crate::text::divider_title(section.number, section.folio_range, &section.title);
                Arc::new(match section_structure(q, s) {
                    Some(p) => map_ml(&title, |t| format!("{p} - {t}")),
                    None => title,
                })
            }
            PageRef::Generated { .. } => Arc::new(
                q.get::<PageOrder>(())
                    .generated(*key)
                    .map(|g| g.title.clone())
                    .unwrap_or_default(),
            ),
        }
    }
}

/// The rendered structure every drawn page of a section shares, if they all share one.
fn section_structure(q: &Q, section: Id<Section>) -> Option<String> {
    let s = q.get::<SectionStructure>(section);
    let text = s.render(&ew_rds::RdsSyntax::default());
    (!text.is_empty()).then_some(text)
}

/// `section_structure(section)`: per aspect, the node the section gives, else the node every drawn page of the section
/// stands in ([`shared_structure`]). Dividers and generated pages of the section print it (FR-PAG-009).
#[derive(Debug)]
pub struct SectionStructure;

impl Query for SectionStructure {
    type Key = Id<Section>;
    type Value = ResolvedStructure;
    const FAMILY: &'static str = "section_structure";
    const POLICY: Policy = Policy::Cold;

    fn run(q: &Q, key: &Id<Section>) -> Arc<ResolvedStructure> {
        let mut out = shared_structure(q, q.idx().pages_of_section(*key));
        let section = q.sections().get(*key);
        for aspect in PAGE_ASPECTS {
            if let Some(ew_schema::Slot::Node(n)) = section.and_then(|s| s.structure.slot(aspect))
                && let Some(rs) = resolved_slot(q, *n, SlotSource::Explicit)
            {
                out.slots.insert(aspect, rs);
            }
        }
        Arc::new(out)
    }
}

/// Per aspect, the node every page of `pages` stands in ([`PageStructure`]); an aspect where two pages differ, or one
/// stands in no node, is left out, and so is every aspect of no pages. What a generated page prints at section and at
/// project level.
fn shared_structure(q: &Q, pages: impl IntoIterator<Item = Id<Page>>) -> ResolvedStructure {
    let mut pages = pages.into_iter().map(|p| q.get::<PageStructure>(p));
    let Some(first) = pages.next() else {
        return ResolvedStructure::default();
    };
    let mut out = first.as_ref().clone();
    for page in pages {
        out.slots
            .retain(|aspect, slot| page.node(*aspect) == Some(slot.node));
        if out.slots.is_empty() {
            break;
        }
    }
    for slot in out.slots.values_mut() {
        slot.source = SlotSource::Explicit;
    }
    out
}

/// `page_ref_structure(page)`: the structure of any page of the page order: a drawn page's own, the
/// section's structure ([`SectionStructure`]) for a divider and for a generated page of a block in a section, and for a
/// generated page of a block outside every section (the table of contents) per aspect the node every drawn page of the
/// project stands in ([`shared_structure`]). A legend list's page takes the structure the layout page
/// it follows shows (`legend_layout_page`) (`page_display_structure`: the cabinet of its view where it names no location of its own, doc 09 §2.2), so
/// its rows print their tags as the layout's labels do.
#[derive(Debug)]
pub struct PageRefStructure;

impl Query for PageRefStructure {
    type Key = PageRef;
    type Value = ResolvedStructure;
    const FAMILY: &'static str = "page_ref_structure";
    const POLICY: Policy = Policy::Cold;

    fn run(q: &Q, key: &PageRef) -> Arc<ResolvedStructure> {
        match *key {
            PageRef::Drawn(p) => q.get::<PageStructure>(p),
            PageRef::Divider(s) => q.get::<SectionStructure>(s),
            PageRef::Generated { block, .. } => {
                let b = q.report_blocks().get(block).cloned();
                match b.as_ref().and_then(|b| crate::layout::legend_layout_page(q, b)) {
                    Some(layout) => q.get::<crate::structure::PageDisplayStructure>(layout),
                    None => match b.and_then(|b| b.section) {
                        Some(s) => q.get::<SectionStructure>(s),
                        None => Arc::new(shared_structure(q, q.pages().ids())),
                    },
                }
            }
        }
    }
}

/// One page of the page order.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum PageRef {
    /// An authored page.
    Drawn(Id<Page>),
    /// The divider page of a section (FR-PAG-009).
    Divider(Id<Section>),
    /// Page `index` (0 = the block's first page) of a report block.
    Generated {
        /// The report block.
        block: Id<ReportBlock>,
        /// The page within the block.
        index: u32,
    },
}

/// Where a page comes from; the tie-breaker of equal folios (doc 09 §3.1: drawn < divider < generated).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Origin {
    /// An authored page.
    Drawn,
    /// A section divider.
    Divider,
    /// A generated report page.
    Generated,
}

/// One generated report page, as the report engine's pagination supplies it (doc 09 §3.2:
/// `GeneratedPage { id: v5(block, index), block, folio, title, rows, group, form }`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GeneratedPage {
    /// `v5(block, index)` (ADR-0004, [`ew_ids::v5::report_page_id`]): stable across regenerations, so PDF
    /// named destinations survive.
    pub id: Id<GeneratedPage>,
    /// The block.
    pub block: Id<ReportBlock>,
    /// The page within the block (0 = the block's first page).
    pub index: u32,
    /// The section of the block.
    pub section: Option<Id<Section>>,
    /// The folio number: the block's first folio, or a later one after a `NewFolio` group break or under
    /// the `NextFolio` continuation policy.
    pub number: u32,
    /// The folio label: `"901"` for the first page, `"901.1"` for its first continuation (FR-PAG-030).
    pub label: String,
    /// The page title ("Partlist 1", FR-PAG-011): the block's title format with `{n}`, `{count}` and
    /// `{group}` filled.
    pub title: MlText,
    /// The rows of the block's row set this page shows (indices into its final, arranged row list). For a
    /// table of contents, [`PageOrder`] fits the ranges to the TOC's row count (one row per page): clamped,
    /// and the block's last page extended to the end.
    pub rows: Range<u32>,
    /// The group key text of the page's first group, if the block groups (`{group}`, `{group.key}`).
    pub group: Option<String>,
    /// The form of this page: the block's form for the first page, then its `continuation` chain.
    pub form: Id<FormDef>,
    /// The number of pages of the block (`{block.page_count}`), filled after pagination.
    pub page_count: u32,
    /// A text the page shows instead of rows: the block's `OnePage` text when it has no rows, the sentence of
    /// what gives the list its rows on a block's place, or the placeholder of a row source that is not derived
    /// yet. `None` on ordinary pages.
    pub note: Option<MlText>,
    /// Whether the page prints. False only on the place of a block without rows whose `empty` omits its pages:
    /// the window shows the page, the page order leaves it out ([`PageOrderV::places`]).
    pub printed: bool,
}

/// The report engine as `page_order` sees it: the generated pages of one block, and how a table of contents pages the
/// rows it lists.
///
/// Implemented by `ew-reports` and installed on a [`Q`] with [`Q::with_report_pages`] (the session does
/// this); `ew-derive` never depends on `ew-reports` (ARCH §3).
///
/// # Contract
///
/// - **Pure:** a function of the tracked reads made through `q` and of its arguments; it reads nothing
///   else (ADR-0002 decision 1).
/// - **No page order:** it runs inside [`PageOrder`], so neither it nor any query it calls may read
///   [`PageOrder`] (that would be a [`Cycle`](crate::Cycle)); page positions come from
///   [`DrawnPageOrder`]. A cycle met anyway is answered with a placeholder page, never a panic.
/// - **Only TOC blocks depend on `toc_pages`:** the pages of every other block are the same for every
///   `toc_pages` (`page_order` asks for them once, with 0).
/// - **TOC blocks:** a block of kind `toc` gets exactly `toc_pages` pages; their row ranges are
///   [`toc_pages`](ReportPagesProvider::toc_pages)' slices of the rows they list, which `page_order` sets once the
///   count has settled.
/// - **Embedded blocks** (`embedded` set) have no pages; they do not join the page order (doc 09 §3.4).
/// - The pages come in block order (`index` 0, 1, …) with folio numbers and labels filled.
pub trait ReportPagesProvider: Send + Sync {
    /// The generated pages of `block` when the table of contents has `toc_pages` pages.
    fn pages(&self, q: &Q, block: Id<ReportBlock>, toc_pages: u32) -> Vec<GeneratedPage>;

    /// The row ranges of the pages of the TOC block `block` when it lists `rows` (one per page of the order, in
    /// order), one range per page: the rows paged as every list is, by the lines they take when drawn (doc 09 §3.2).
    /// The default, for a provider that measures nothing, puts the profile's `toc.rows_per_page` rows on a page.
    fn toc_pages(&self, q: &Q, block: Id<ReportBlock>, rows: &[TocRow]) -> Vec<Range<u32>> {
        let _ = block;
        let per = q.profile().toc.rows_per_page.max(1);
        let n = len_u32(rows.len());
        (0..n.div_ceil(per).max(1))
            .map(|k| (k * per).min(n)..((k + 1) * per).min(n))
            .collect()
    }
}

/// The provider a [`Q`] carries, if any.
#[derive(Clone, Default)]
pub(crate) struct ProviderSlot(pub(crate) Option<Arc<dyn ReportPagesProvider>>);

impl fmt::Debug for ProviderSlot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(if self.0.is_some() {
            "ProviderSlot(Some)"
        } else {
            "ProviderSlot(None)"
        })
    }
}

/// The hook through which report pagination feeds generated pages into the page order: the
/// pages of one block when the table of contents has `toc_pages` pages, from the [`ReportPagesProvider`]
/// the `Q` carries; none without one.
pub fn report_pages(q: &Q, block: Id<ReportBlock>, toc_pages: u32) -> Vec<GeneratedPage> {
    match &q.report_pages.0 {
        Some(p) => p.pages(q, block, toc_pages),
        None => Vec::new(),
    }
}

/// One entry of the page order.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PageEntry {
    /// The page.
    pub page: PageRef,
    /// Its origin.
    pub origin: Origin,
    /// The section; `None` for front matter.
    pub section: Option<Id<Section>>,
    /// The folio number.
    pub number: u32,
    /// The printed folio label.
    pub folio: String,
    /// The page type (dividers are `SectionDivider`, generated pages `Report`).
    pub kind: PageType,
}

/// The derived page order: the single source of Prev/Next, the TOC, the PDF outline and `/PageLabels`.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct PageOrderV {
    /// The pages in order: exactly what prints.
    pub entries: Vec<PageEntry>,
    /// The places of report blocks without rows whose pages are omitted (doc 09 §3.1, "A block's place") and of the
    /// dividers of sections that hold no page that prints ("A divider's place"): one page each, sorted by the same key as
    /// `entries`, shown in the window ([`PageOrderV::shown`]) and never printed.
    pub places: Vec<PageEntry>,
    /// The number of table-of-contents pages the fixpoint settled on.
    pub toc_pages: u32,
    /// Whether the TOC page count settled (else EW-CORE-025; see [`PageOrder`]).
    pub fixpoint_reached: bool,
    index: BTreeMap<PageRef, usize>,
    generated: BTreeMap<PageRef, GeneratedPage>,
    /// For each place, the position in `entries` it stands before by its key.
    place_at: Vec<usize>,
}

impl PageOrderV {
    /// The order of sorted `(key, entry)` pairs, beside the sorted places.
    fn new(
        sorted: Vec<(PageKey, PageEntry)>,
        places: Vec<(PageKey, PageEntry)>,
        toc_pages: u32,
        fixpoint_reached: bool,
        generated: BTreeMap<PageRef, GeneratedPage>,
    ) -> PageOrderV {
        let place_at = places
            .iter()
            .map(|(key, _)| sorted.partition_point(|(k, _)| k < key))
            .collect();
        let entries: Vec<PageEntry> = sorted.into_iter().map(|(_, e)| e).collect();
        let index = entries.iter().enumerate().map(|(i, e)| (e.page, i)).collect();
        PageOrderV {
            entries,
            places: places.into_iter().map(|(_, e)| e).collect(),
            toc_pages,
            fixpoint_reached,
            index,
            generated,
            place_at,
        }
    }

    /// The page the window shows for `page`: its entry in the order, else its place. Only the window's lookups read
    /// it (and [`PageOrderV::shown_by_folio`], [`PageOrderV::shown_entries`]); everything that prints or counts reads
    /// `entries`.
    pub fn shown(&self, page: PageRef) -> Option<&PageEntry> {
        self.entry(page)
            .or_else(|| self.places.iter().find(|e| e.page == page))
    }

    /// The page the window shows at the printed folio label `folio`: the entry, else the place.
    pub fn shown_by_folio(&self, folio: &str) -> Option<&PageEntry> {
        self.by_folio(folio)
            .or_else(|| self.places.iter().find(|e| e.folio == folio))
    }

    /// Every page the window shows, in key order: the entries with the places among them, each with whether it
    /// prints.
    pub fn shown_entries(&self) -> Vec<(&PageEntry, bool)> {
        let mut out = Vec::with_capacity(self.entries.len() + self.places.len());
        let mut places = self.places.iter().zip(&self.place_at).peekable();
        for (i, e) in self.entries.iter().enumerate() {
            while let Some((place, _)) = places.next_if(|(_, at)| **at <= i) {
                out.push((place, false));
            }
            out.push((e, true));
        }
        out.extend(places.map(|(place, _)| (place, false)));
        out
    }

    /// The position of a page (0-based).
    pub fn position(&self, page: PageRef) -> Option<usize> {
        self.index.get(&page).copied()
    }

    /// The entry of a page.
    pub fn entry(&self, page: PageRef) -> Option<&PageEntry> {
        self.position(page).map(|i| &self.entries[i])
    }

    /// The entry whose printed folio label is `folio`; the first in page order.
    pub fn by_folio(&self, folio: &str) -> Option<&PageEntry> {
        self.entries.iter().find(|e| e.folio == folio)
    }

    /// The previous page; `None` on the first page (FR-PAG-013).
    pub fn prev(&self, page: PageRef) -> Option<&PageEntry> {
        let i = self.position(page)?;
        i.checked_sub(1).map(|j| &self.entries[j])
    }

    /// The next page; `None` on the last page (FR-PAG-013).
    pub fn next(&self, page: PageRef) -> Option<&PageEntry> {
        let i = self.position(page)?;
        self.entries.get(i + 1)
    }

    /// The number of pages.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether there are no pages.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The folio labels in order.
    pub fn labels(&self) -> Vec<&str> {
        self.entries.iter().map(|e| e.folio.as_str()).collect()
    }

    /// The generated page behind a [`PageRef::Generated`] entry or place: title, rows, group, form.
    pub fn generated(&self, page: PageRef) -> Option<&GeneratedPage> {
        self.generated.get(&page)
    }
}

/// The sort key of doc 09 §3.1: (section rank, folio number, label in natural order, origin, page ref).
/// Front matter (no section) ranks before every section; sections rank by number, then ID.
pub type PageKey = (u32, u32, NaturalKey, Origin, PageRef);

/// `page_order()` (doc 09 §3.1).
///
/// Merges the drawn pages, the dividers of sections with `divider` set (at the first folio of the
/// section's range) and the generated pages of the report blocks, and sorts them numerically, never
/// textually. A generated page that does not print (a block's place) goes into [`PageOrderV::places`] instead, and so
/// does the divider of a section that holds no other page that prints (a drawn page, a list page that prints, a table
/// of contents): it prints once the section does.
///
/// # The TOC page count
///
/// The table of contents lists every page of the order, its own pages included, so its page count feeds back into
/// the order. Only TOC pages depend on it (provider contract), so the other pages are counted once. A round builds
/// each TOC block's pages with its count (1 at first), lists every page of the order as the contents print it
/// ([`TocRow`]), and asks the provider how the block pages those rows ([`ReportPagesProvider::toc_pages`]: as every
/// list is paged, by the lines its rows take when drawn); a block that needs another count gets it in the next round.
/// More pages list more rows, so the counts only grow, and they settle when every block needs the count it has and gave
/// as many pages (at most [`TOC_ROUNDS`] rounds). The settled round's slices are the pages' row ranges. A count that
/// does not settle is the finding EW-CORE-025: the order is built with the largest counts seen, and the last page of
/// each TOC block takes every row after its slices, so no page is ever missing from the TOC (doc 09 §7 pitfall 1: a
/// blank row is preferable to a missing one).
#[derive(Debug)]
pub struct PageOrder;

/// The most rounds of the TOC page count (see [`PageOrder`]): each round can add a page to a block, so ten thousand
/// pages on contents of 23 rows settle in five.
pub const TOC_ROUNDS: usize = 12;

impl Query for PageOrder {
    type Key = ();
    type Value = PageOrderV;
    const FAMILY: &'static str = "page_order";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, _key: &()) -> Arc<PageOrderV> {
        let base = Base::new(q);

        let mut toc_blocks: Vec<Id<ReportBlock>> = Vec::new();
        let mut other_blocks: Vec<Id<ReportBlock>> = Vec::new();
        for (id, b) in q.report_blocks().iter() {
            if matches!(b.source, ReportSource::Kind(ReportKind::Toc)) {
                toc_blocks.push(id);
            } else {
                other_blocks.push(id);
            }
        }

        // The pages that do not depend on the TOC page count, counted once.
        // A page that does not print is a block's place, beside the order.
        let mut fixed = base.fixed.clone();
        let mut places = Vec::new();
        let mut generated = BTreeMap::new();
        for block in &other_blocks {
            for g in report_pages(q, *block, 0) {
                if g.printed {
                    fixed.push(base.generated_entry(&g));
                } else {
                    places.push(base.generated_entry(&g));
                }
                generated.insert(generated_ref(&g), g);
            }
        }
        // A divider introduces what its section holds: while no other page of the section prints (a drawn page, a list
        // page that prints, a table of contents), it is a place (doc 09 §3.1, "A divider's place").
        let holding: BTreeSet<Id<Section>> = fixed
            .iter()
            .filter(|(_, e)| e.origin != Origin::Divider)
            .filter_map(|(_, e)| e.section)
            .chain(toc_blocks.iter().filter_map(|b| {
                q.report_blocks()
                    .get(*b)
                    .filter(|b| b.embedded.is_none())
                    .and_then(|b| b.section)
            }))
            .collect();
        let (mut fixed, empty): (Vec<_>, Vec<_>) = fixed.into_iter().partition(|(_, e)| {
            e.origin != Origin::Divider || e.section.is_some_and(|s| holding.contains(&s))
        });
        places.extend(empty);
        places.sort_by(|a, b| a.0.cmp(&b.0));

        if toc_blocks.is_empty() {
            fixed.sort_by(|a, b| a.0.cmp(&b.0));
            return Arc::new(PageOrderV::new(fixed, places, 1, true, generated));
        }

        let mut counts = vec![1u32; toc_blocks.len()];
        let mut largest = counts.clone();
        let mut round = TocRound::build(q, &base, &toc_blocks, &counts, &fixed, &generated);
        let mut reached = false;
        for rounds in 1.. {
            let needed = round.needed();
            if needed == counts && round.consistent(&counts) {
                reached = true;
                break;
            }
            if rounds == TOC_ROUNDS {
                break;
            }
            counts = needed;
            for (l, c) in largest.iter_mut().zip(&counts) {
                *l = (*l).max(*c);
            }
            round = TocRound::build(q, &base, &toc_blocks, &counts, &fixed, &generated);
        }
        if !reached && counts != largest {
            counts = largest;
            round = TocRound::build(q, &base, &toc_blocks, &counts, &fixed, &generated);
        }

        round.fit_rows(&toc_blocks);
        let toc_pages = counts.iter().copied().max().unwrap_or(1);
        generated.extend(round.generated);
        Arc::new(PageOrderV::new(round.all, places, toc_pages, reached, generated))
    }
}

/// The page reference of a generated page.
fn generated_ref(g: &GeneratedPage) -> PageRef {
    PageRef::Generated {
        block: g.block,
        index: g.index,
    }
}

fn len_u32(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// One round of the TOC page count: the order with each TOC block's pages at its count, and how each block pages the
/// rows the contents list then.
struct TocRound {
    /// Every page of the order, sorted.
    all: Vec<(PageKey, PageEntry)>,
    /// The TOC blocks' pages.
    generated: BTreeMap<PageRef, GeneratedPage>,
    /// The page count each TOC block gave (0 for an embedded TOC block, which has none).
    counts: Vec<u32>,
    /// Each TOC block's slices of the rows the contents list ([`ReportPagesProvider::toc_pages`]).
    slices: Vec<Vec<Range<u32>>>,
}

impl TocRound {
    /// The round with TOC block `k` at `counts[k]` pages, beside the `fixed` pages (`generated`: theirs).
    fn build(
        q: &Q,
        base: &Base,
        toc_blocks: &[Id<ReportBlock>],
        counts: &[u32],
        fixed: &[(PageKey, PageEntry)],
        generated: &BTreeMap<PageRef, GeneratedPage>,
    ) -> TocRound {
        let mut all = fixed.to_vec();
        let mut own = BTreeMap::new();
        let mut given = Vec::with_capacity(toc_blocks.len());
        for (block, n) in toc_blocks.iter().zip(counts) {
            let pages = report_pages(q, *block, *n);
            given.push(len_u32(pages.len()));
            for g in pages {
                all.push(base.generated_entry(&g));
                own.insert(generated_ref(&g), g);
            }
        }
        all.sort_by(|a, b| a.0.cmp(&b.0));
        let rows: Vec<TocRow> = all
            .iter()
            .map(|(_, e)| {
                let title = match e.page {
                    PageRef::Generated { .. } => own
                        .get(&e.page)
                        .or_else(|| generated.get(&e.page))
                        .map(|g| g.title.clone())
                        .unwrap_or_default(),
                    _ => (*q.get::<PageTitle>(e.page)).clone(),
                };
                crate::toc::toc_row(q, e, title)
            })
            .collect();
        let slices = toc_blocks
            .iter()
            .zip(&given)
            .map(|(block, n)| {
                if *n == 0 {
                    return Vec::new();
                }
                match &q.report_pages.0 {
                    Some(p) => p.toc_pages(q, *block, &rows),
                    None => std::iter::once(0..len_u32(rows.len())).collect(),
                }
            })
            .collect();
        TocRound {
            all,
            generated: own,
            counts: given,
            slices,
        }
    }

    /// The page count each TOC block needs for the rows of this round (a block without pages keeps 1).
    fn needed(&self) -> Vec<u32> {
        self.slices.iter().map(|s| len_u32(s.len()).max(1)).collect()
    }

    /// Whether every TOC block with pages gave the count it was asked for (the provider kept the contract).
    fn consistent(&self, counts: &[u32]) -> bool {
        self.counts
            .iter()
            .zip(counts)
            .all(|(given, asked)| *given == 0 || given == asked)
    }

    /// Sets each TOC block's row ranges from its slices: page `k` its `k`-th slice, a page past them none, and the
    /// block's last page every row to the end of the order, so no page is missing even when the count did not settle
    /// (its last page may then overflow; EW-CORE-025 reports it).
    fn fit_rows(&mut self, toc_blocks: &[Id<ReportBlock>]) {
        let rows = len_u32(self.all.len());
        for (block, slices) in toc_blocks.iter().zip(&self.slices) {
            let last = self
                .generated
                .values()
                .filter(|g| g.block == *block)
                .map(|g| g.index)
                .max();
            for g in self.generated.values_mut().filter(|g| g.block == *block) {
                let at = usize::try_from(g.index).unwrap_or(usize::MAX);
                let mut range = slices.get(at).cloned().unwrap_or(rows..rows);
                if Some(g.index) == last {
                    range.end = rows;
                }
                g.rows = range.start.min(range.end)..range.end;
            }
        }
    }
}

/// The rank of each of the project's sections `(number, ID)` in the page order: 1 + its place in (number, ID) order;
/// 0 is front matter.
pub fn section_ranks(sections: impl IntoIterator<Item = (u16, Id<Section>)>) -> BTreeMap<Id<Section>, u32> {
    let mut sections: Vec<(u16, Id<Section>)> = sections.into_iter().collect();
    sections.sort();
    sections.iter().zip(1u32..).map(|((_, id), r)| (*id, r)).collect()
}

/// The sort key of drawn page `id` in the page order, by the [`section_ranks`] of the project: two drawn pages stand
/// in [`PageOrder`] and [`DrawnPageOrder`] in the order of their keys. A section ID that resolves to no section counts
/// as front matter (REFS_RESOLVE rules it out).
pub fn drawn_page_key(ranks: &BTreeMap<Id<Section>, u32>, id: Id<Page>, page: &Page) -> PageKey {
    let rank = page
        .folio
        .section
        .and_then(|s| ranks.get(&s).copied())
        .unwrap_or(0);
    (
        rank,
        page.folio.number,
        natural_key(&folio_label(page)),
        Origin::Drawn,
        PageRef::Drawn(id),
    )
}

/// The drawn pages and dividers with their sort keys, and the section ranks: the part of the page order
/// that does not depend on report pagination.
struct Base {
    rank: BTreeMap<Id<Section>, u32>,
    fixed: Vec<(PageKey, PageEntry)>,
}

impl Base {
    fn new(q: &Q) -> Base {
        let mut base = Base {
            rank: section_ranks(q.sections().iter().map(|(id, s)| (s.number, id))),
            fixed: Vec::new(),
        };

        for (id, page) in q.pages().iter() {
            let key = drawn_page_key(&base.rank, id, page);
            let entry = PageEntry {
                page: PageRef::Drawn(id),
                origin: Origin::Drawn,
                section: page.folio.section.filter(|s| base.rank.contains_key(s)),
                number: page.folio.number,
                folio: folio_label(page),
                kind: page.kind.clone(),
            };
            base.fixed.push((key, entry));
        }
        for (id, s) in q.sections().iter() {
            if !s.divider {
                continue;
            }
            let number = s.folio_range.0;
            let folio = number.to_string();
            let entry = PageEntry {
                page: PageRef::Divider(id),
                origin: Origin::Divider,
                section: Some(id),
                number,
                folio: folio.clone(),
                kind: PageType::SectionDivider,
            };
            let key = (
                base.rank_of(Some(id)),
                number,
                natural_key(&folio),
                Origin::Divider,
                entry.page,
            );
            base.fixed.push((key, entry));
        }
        base
    }

    fn rank_of(&self, s: Option<Id<Section>>) -> u32 {
        s.and_then(|s| self.rank.get(&s).copied()).unwrap_or(0)
    }

    /// The entry and sort key of a generated page.
    fn generated_entry(&self, g: &GeneratedPage) -> (PageKey, PageEntry) {
        let section = g.section.filter(|s| self.rank.contains_key(s));
        let entry = PageEntry {
            page: generated_ref(g),
            origin: Origin::Generated,
            section,
            number: g.number,
            folio: g.label.clone(),
            kind: PageType::Report,
        };
        let key = (
            self.rank_of(section),
            g.number,
            natural_key(&g.label),
            Origin::Generated,
            entry.page,
        );
        (key, entry)
    }
}

/// `drawn_page_order()`: the page order of the drawn pages and dividers alone, without generated pages.
///
/// The relative order of any two of its pages is the same as in [`PageOrder`], since generated pages only
/// interleave; positions differ. Queries that order rows by page position and feed report pagination
/// (`bom_rows`, and the connectivity row sources) read this one, because [`PageOrder`] runs the pagination
/// and reading it from there would be a cycle. `toc_pages` is 0 and the fixpoint is trivially reached.
#[derive(Debug)]
pub struct DrawnPageOrder;

impl Query for DrawnPageOrder {
    type Key = ();
    type Value = PageOrderV;
    const FAMILY: &'static str = "drawn_page_order";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, _key: &()) -> Arc<PageOrderV> {
        let mut fixed = Base::new(q).fixed;
        fixed.sort_by(|a, b| a.0.cmp(&b.0));
        Arc::new(PageOrderV::new(fixed, Vec::new(), 0, true, BTreeMap::new()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tag(s: &str) -> LangTag {
        s.parse().expect("a language tag")
    }

    /// A text in many languages prints in the asked one (or its language), else in English, else in the first.
    #[test]
    fn a_text_prints_in_its_language_else_in_english_else_in_the_first() {
        let name = MlText::from_langs([(tag("ar"), "رمز"), (tag("en"), "Coil"), (tag("nl"), "Spoel")]);
        assert_eq!(text_in(&name, Some(&tag("en"))), "Coil");
        assert_eq!(text_in(&name, Some(&tag("nl"))), "Spoel");
        assert_eq!(text_in(&name, Some(&tag("nl-BE"))), "Spoel");
        assert_eq!(text_in(&name, Some(&tag("de"))), "Coil");
        assert_eq!(text_in(&name, None), "Coil");
        let no_english = MlText::from_langs([(tag("cs"), "Cívka"), (tag("de"), "Spule")]);
        assert_eq!(text_in(&no_english, None), "Cívka");
        assert_eq!(text_in(&MlText::neutral("K"), Some(&tag("nl"))), "K");
    }
}
