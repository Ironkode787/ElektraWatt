// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Value rendering rules (doc 09 §3.6): the display formatting of typed cells, applied late
//! (FR-I18N-009), so the same [`Cell`] prints "0.75 mm²" in an English PDF and "0,75 mm²" in an nl-NL one
//! while XLSX keeps the number.
//!
//! # Not modelled yet
//!
//! - The project date format (FR-PRJ-023): dates print as `DD-MM-YYYY`; the ISO 8601 option arrives with the
//!   project setting.
//! - Number formats beyond the decimal separator: the ICU format of the output language also owns
//!   grouping; thousands separators are not printed.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::sync::Arc;

use ew_derive::text::writes_comma;
use ew_derive::{
    DeviceTag, DisplayedTag, DrawnPageOrder, PageDisplayStructure, PageOrder, PageRef, Policy, Q, Query,
    ResolvedStructure, folio_label,
};
use ew_ids::Id;
use ew_mltext::{LangTag, MlText, NaturalKey, natural_key};
use ew_schema::{Device, OrderUnit, Unit};
use ew_units::Dec3;

use crate::rowset::{Cell, MissingReason, QtyUnit};

/// Which form a [`Cell::Tag`] prints in.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum TagForm {
    /// The full designation (`=P01+J-E-2416-102G1`).
    Full,
    /// The displayed form (FR-NUM-002): the structure of the page omitted.
    #[default]
    Displayed,
}

/// The context of one rendering.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RenderOptions {
    /// The output language; `None` prints neutral text and the decimal separator of the project's formatting
    /// settings (the point when it sets none).
    pub lang: Option<LangTag>,
    /// The form of tags.
    pub tag_form: TagForm,
    /// The text of [`Cell::Tbd`]; `None`: the program's ("TBD", in Dutch "n.t.b.").
    pub tbd: Option<String>,
    /// The page being drawn, for the displayed form of tags (the structure of that page is omitted).
    pub page: Option<PageRef>,
    /// Whether a table of the window is filled, which has no page: a [`Cell::Named`] then leaves out what a list of the
    /// whole project prints in its heading ([`ew_derive::list_display_structure`]). A CSV, which prints it, sets neither.
    pub window: bool,
}

impl Default for RenderOptions {
    fn default() -> RenderOptions {
        RenderOptions {
            lang: None,
            tag_form: TagForm::Displayed,
            tbd: None,
            page: None,
            window: false,
        }
    }
}

/// Prints one cell (doc 09 §3.6).
///
/// Reads `PageOrder` for a generated page's folio, so it must be called at draw or export time and **never from inside
/// pagination** (`page_order` runs the pagination: a read from there is a query cycle).
pub fn render(q: &Q, cell: &Cell, opts: &RenderOptions) -> String {
    render_with(q, cell, opts, false)
}

/// Prints one cell as the pagination measures it (`BlockPages`, inside `page_order`): as [`render`] prints it, except
/// that the folio of a generated page, which the page order has not numbered yet, prints empty. No list's cell names a
/// generated page but the contents' (whose rows the page order measures with their labels) and the revision overview's
/// Pages (which the pagination measures empty, `crate::lines::late_column`).
pub(crate) fn render_for_pagination(q: &Q, cell: &Cell, opts: &RenderOptions) -> String {
    render_with(q, cell, opts, true)
}

fn render_with(q: &Q, cell: &Cell, opts: &RenderOptions, paginate: bool) -> String {
    match cell {
        Cell::Text(ml) => text(ml, opts.lang.as_ref()),
        Cell::Ident(s) | Cell::Address(s) => s.clone(),
        Cell::Named(n) => n.print(q, opts.lang.as_ref(), heading(q, opts).as_ref()),
        Cell::Number(n) => n.to_string(),
        Cell::Bool(b) => words(&if *b { text!("cell-yes") } else { text!("cell-no") }, opts),
        Cell::Tag(id) => tag(q, *id, opts),
        Cell::Folio(p) => folio_with(q, *p, paginate),
        Cell::Folios(ps) => folios_with(q, ps, paginate),
        Cell::CellRef(p, c) => format!("{}-{c}", folio_with(q, *p, paginate)),
        Cell::Qty(v, unit) => {
            let comma = writes_comma(q, opts.lang.as_ref());
            if let QtyUnit::Gauge(gauge) = unit {
                return ew_derive::text::gauge_text(gauge, *v, &|d| decimal(d, comma));
            }
            let n = match unit {
                QtyUnit::Places(places) => fixed(*v, *places, comma),
                _ => decimal(*v, comma),
            };
            if is_piece(unit) {
                return format!("{n} {}", words(&text!("cell-piece"), opts));
            }
            match unit_symbol(unit) {
                "" => n,
                s => format!("{n} {s}"),
            }
        }
        Cell::Colour(c) => ew_derive::colour_text(c),
        Cell::Date(d) => q.project().settings.formatting.date_format().format(*d),
        Cell::Range(ds) => compress_range(q, ds, &|d| tag(q, d, opts)),
        Cell::Tbd => match &opts.tbd {
            Some(own) => own.clone(),
            None => words(&text!("cell-tbd"), opts),
        },
        Cell::Missing(reason) => words(
            &match reason {
                MissingReason::Length => text!("cell-length-missing"),
                MissingReason::Part => text!("cell-part-missing"),
                MissingReason::CrossSection => text!("cell-cross-section-missing"),
                MissingReason::Colour => text!("cell-colour-missing"),
                MissingReason::Manufacturer => text!("cell-manufacturer-missing"),
            },
            opts,
        ),
        Cell::Stale(v, _) => format!("≈ {}", render_with(q, v, opts, paginate)),
        Cell::Empty => String::new(),
    }
}

/// The program's own word of a cell in the output language (English without one).
fn words(t: &ew_l10n::Text, opts: &RenderOptions) -> String {
    crate::words::text(t, opts.lang.as_ref())
}

/// The text in `lang` (`ew_derive::text_in`: the neutral text, else that language, else its language, else the first
/// language's text, else "").
fn text(ml: &MlText, lang: Option<&LangTag>) -> String {
    ew_derive::text_in(ml, lang).to_owned()
}

/// The structure that a text's reader has before him where it names a device ([`ew_derive::list_tag`]): none in full, the
/// page's, the project's in a table of the window; `None` in a CSV.
fn heading(q: &Q, opts: &RenderOptions) -> Option<ResolvedStructure> {
    match (opts.tag_form, opts.page) {
        (TagForm::Full, _) => Some(ResolvedStructure::default()),
        (TagForm::Displayed, Some(PageRef::Drawn(p))) => {
            Some(q.get::<PageDisplayStructure>(p).as_ref().clone())
        }
        (TagForm::Displayed, Some(page)) => Some(ew_derive::list_display_structure(q, page)),
        (TagForm::Displayed, None) => opts.window.then(|| project_structure(q)),
    }
}

/// What a list of the whole project `q` prints in its heading: the page of a block that stands in no section, as
/// `project_rows` makes the rows of a table.
pub(crate) fn project_structure(q: &Q) -> ResolvedStructure {
    let block = Id::from_uuid(ew_ids::Uuid::nil());
    ew_derive::list_display_structure(q, PageRef::Generated { block, index: 0 })
}

fn tag(q: &Q, id: Id<Device>, opts: &RenderOptions) -> String {
    let t = q.get::<DeviceTag>(id);
    let Some(t) = t.as_ref() else {
        return String::new();
    };
    match (opts.tag_form, opts.page) {
        (TagForm::Full, _) => t.full.clone(),
        (TagForm::Displayed, Some(PageRef::Drawn(p))) => (*q.get::<DisplayedTag>((id, p))).clone(),
        // A list's page omits the structure it prints its tags against (`list_display_structure`), so that a device of
        // another location carries its location (`+FLD-102H1` on a list of +CAB) and reads where it sorts.
        (TagForm::Displayed, Some(page @ PageRef::Generated { .. })) => {
            t.displayed(&ew_derive::list_display_structure(q, page))
        }
        (TagForm::Displayed, _) => t.short(),
    }
}

/// The folio label as the page order prints it; a drawn page's and a divider's read without it, so that the pagination
/// prints them too (`paginate`: a generated page's then prints empty).
fn folio_with(q: &Q, p: PageRef, paginate: bool) -> String {
    let order = if paginate || !matches!(p, PageRef::Generated { .. }) {
        q.get::<DrawnPageOrder>(())
    } else {
        q.get::<PageOrder>(())
    };
    if let Some(e) = order.entry(p) {
        return e.folio.clone();
    }
    match p {
        PageRef::Drawn(id) => q.pages().get(id).map(|pg| folio_label(pg)).unwrap_or_default(),
        _ => String::new(),
    }
}

/// The Folios column of the BOM: runs of at least three drawn pages that are consecutive among the drawn pages and
/// dividers ([`DrawnPageOrder`]) print "first–last" with an en dash and no spaces, shorter runs as a ", " list; a
/// generated page is in no run. The pagination measures the cell as the page prints it: both count by one order.
///
/// The doc's rows: "-201U1, -202U1" on "201, 202" (two pages: a list) and "-201U3-Q1 … -202U2-Q4" on
/// "203–206" (four consecutive pages: a range).
fn folios_with(q: &Q, ps: &[PageRef], paginate: bool) -> String {
    folios_spans(&folio_positions(q, ps, paginate)).0
}

/// Each of `ps` with its folio label ([`folio_with`]) and its position among the drawn pages and dividers.
fn folio_positions(q: &Q, ps: &[PageRef], paginate: bool) -> Vec<(String, Option<usize>)> {
    let order = q.get::<DrawnPageOrder>(());
    ps.iter()
        .map(|p| (folio_with(q, *p, paginate), order.position(*p)))
        .collect()
}

/// The printed text of a `Folios` cell of `ps` and the byte span of each page in it ([`folios_spans`]): the
/// printer and the link boxes of the cell's pages read this one function.
///
/// Reads `PageOrder` for a generated page's label: draw or export time only, like [`render`].
pub fn folios_printed(q: &Q, ps: &[PageRef]) -> (String, Vec<Option<Range<usize>>>) {
    folios_spans(&folio_positions(q, ps, false))
}

/// The printed Folios text of `pages`, each its folio label and its position in the page order (`None` when it
/// has none), with the byte span of every page in that text, in the order of `pages`.
///
/// A run of at least three pages consecutive in the page order prints "first–last" (the en dash is 3 bytes): its two
/// ends each get their own span, and a page inside the run has none (`None`: it is not printed). Every other page
/// prints its label in a ", " list and spans it. Pure: the same input always gives the same text and spans.
pub fn folios_spans(pages: &[(String, Option<usize>)]) -> (String, Vec<Option<Range<usize>>>) {
    let mut text = String::new();
    let mut spans: Vec<Option<Range<usize>>> = vec![None; pages.len()];
    let mut push = |text: &mut String, k: usize| {
        let start = text.len();
        text.push_str(&pages[k].0);
        spans[k] = Some(start..text.len());
    };
    let mut i = 0;
    while i < pages.len() {
        let mut j = i;
        while j + 1 < pages.len() {
            match (pages[j].1, pages[j + 1].1) {
                (Some(a), Some(b)) if b == a + 1 => j += 1,
                _ => break,
            }
        }
        if i > 0 {
            text.push_str(", ");
        }
        if j - i + 1 >= 3 {
            push(&mut text, i);
            text.push('–');
            push(&mut text, j);
        } else {
            for k in i..=j {
                if k > i {
                    text.push_str(", ");
                }
                push(&mut text, k);
            }
        }
        i = j + 1;
    }
    (text, spans)
}

/// Whether the unit is the piece: the one unit whose symbol is a word (`pc`, in Dutch `st.`; `cell-piece`).
fn is_piece(u: &QtyUnit) -> bool {
    matches!(u, QtyUnit::Order(OrderUnit::Piece) | QtyUnit::Unit(Unit::Piece))
}

/// The typographic symbol of a unit other than the piece ([`is_piece`]); empty for a pure number.
fn unit_symbol(u: &QtyUnit) -> &'static str {
    match u {
        QtyUnit::None | QtyUnit::Gauge(_) | QtyUnit::Places(_) => "",
        QtyUnit::Unit(u) => u.symbol(),
        QtyUnit::Order(o) => match o {
            OrderUnit::Piece => "",
            OrderUnit::Metre => "m",
            OrderUnit::Set => "set",
            OrderUnit::Unknown(_) => "",
        },
    }
}

/// A decimal without trailing fractional zeros or a trailing separator and without grouping:
/// 750 → "0.75", 1500 → "1.5", 2000 → "2", -5 → "-0.005".
pub fn decimal(v: Dec3, comma: bool) -> String {
    let s = v.to_string();
    if comma { s.replace('.', ",") } else { s }
}

/// A decimal with at least `places` fractional digits, zeros added where [`decimal`] drops them: 747 to one place →
/// "747.0", 0.45 to three → "0.450". A value rounded finer than `places` keeps its digits.
pub fn fixed(v: Dec3, places: u8, comma: bool) -> String {
    let mut s = v.to_string();
    let have = s.split_once('.').map_or(0, |(_, f)| f.len());
    if have == 0 && places > 0 {
        s.push('.');
    }
    for _ in have..usize::from(places) {
        s.push('0');
    }
    if comma { s.replace('.', ",") } else { s }
}

/// The tag class of a device: its letter code and its assembly root (the top of the `parent` chain), or
/// its strip for a terminal.
pub type Class = (String, Id<Device>);

/// One tagged device of a class: the natural key of its short tag, the device and the short tag.
pub type ClassMember = (NaturalKey, Id<Device>, String);

fn class_of(q: &Q, id: Id<Device>) -> Option<Class> {
    let devices = q.devices();
    let dev = devices.get(id)?;
    let letter = dev.tag.letter.as_str().to_owned();
    if let Some(t) = &dev.aspects.terminal {
        return Some((letter, t.strip));
    }
    let mut seen = BTreeSet::new();
    let mut cur = id;
    seen.insert(cur);
    while let Some(p) = devices.get(cur).and_then(|d| d.parent) {
        if !seen.insert(p) || devices.get(p).is_none() {
            break;
        }
        cur = p;
    }
    Some((letter, cur))
}

fn short_tag(q: &Q, id: Id<Device>) -> Option<String> {
    q.get::<DeviceTag>(id).as_ref().as_ref().map(|t| t.short())
}

/// `tag_class_members()`: every tagged device of the project grouped by its tag [`Class`], each class
/// ordered by the natural order of the short tag (ties by device ID).
///
/// [`compress_range`] reads it, so a report that prints many [`Cell::Range`] cells walks the devices once
/// per [`Q`] instead of once per cell.
#[derive(Debug)]
pub struct TagClassMembers;

impl Query for TagClassMembers {
    type Key = ();
    type Value = BTreeMap<Class, Vec<ClassMember>>;
    const FAMILY: &'static str = "tag_class_members";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, _key: &()) -> Arc<Self::Value> {
        let mut members: BTreeMap<Class, Vec<ClassMember>> = BTreeMap::new();
        let all: Vec<Id<Device>> = q.devices().iter().map(|(id, _)| id).collect();
        for id in all {
            let Some(c) = class_of(q, id) else { continue };
            if let Some(s) = short_tag(q, id) {
                members.entry(c).or_default().push((natural_key(&s), id, s));
            }
        }
        for list in members.values_mut() {
            list.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
        }
        Arc::new(members)
    }
}

/// The compressed tag list of a [`Cell::Range`] (FR-REP-046, doc 09 §3.6).
///
/// Each tag prints as `name` says, as the page prints a [`Cell::Tag`]. The class of a tag is its device's letter code plus
/// its assembly root (a terminal: its strip). Within a class the devices are ordered by the natural order
/// of the short tag (ties by device ID); a maximal run of the given devices that is consecutive in that
/// order, with no other device of the class between and none printed with another structure, prints "first … last" from three devices on
/// ("…" is U+2026 with spaces) and as a ", " list below that. A terminal run drops the strip prefix of its
/// last element ("-X1031:1 … 20"). Runs of several classes are ordered by the natural order of their first
/// tag.
pub fn compress_range(q: &Q, devices: &[Id<Device>], name: &dyn Fn(Id<Device>) -> String) -> String {
    let given: BTreeSet<Id<Device>> = devices.iter().copied().collect();
    let mut classes: BTreeSet<Class> = BTreeSet::new();
    for d in &given {
        if short_tag(q, *d).is_some() {
            if let Some(c) = class_of(q, *d) {
                classes.insert(c);
            }
        }
    }
    if classes.is_empty() {
        return String::new();
    }
    // Every tagged device of those classes, ordered per class (memoised for the whole project).
    let all = q.get::<TagClassMembers>(());
    // What the page prints before the short tag: the devices of one run stand in one location.
    let place = |e: &ClassMember| name(e.1).strip_suffix(e.2.as_str()).map(str::to_owned);
    let mut runs: Vec<(NaturalKey, Id<Device>, String)> = Vec::new();
    for class in &classes {
        let Some(list) = all.get(class) else { continue };
        let mut i = 0;
        while i < list.len() {
            if !given.contains(&list[i].1) {
                i += 1;
                continue;
            }
            let mut j = i;
            let first = place(&list[i]);
            while j + 1 < list.len() && given.contains(&list[j + 1].1) && place(&list[j + 1]) == first {
                j += 1;
            }
            let text = if j - i + 1 >= 3 {
                let (first, last) = (&name(list[i].1), &name(list[j].1));
                let tail = match (first.split_once(':'), last.split_once(':')) {
                    (Some((a, _)), Some((b, t))) if a == b => t,
                    _ => last.as_str(),
                };
                format!("{first} … {tail}")
            } else {
                list[i..=j]
                    .iter()
                    .map(|e| name(e.1))
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            runs.push((list[i].0.clone(), list[i].1, text));
            i = j + 1;
        }
    }
    runs.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    runs.into_iter().map(|r| r.2).collect::<Vec<_>>().join(", ")
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use ew_derive::RecordingTracker;
    use ew_ids::Uuid;
    use ew_schema::{Project, Record};
    use serde_json::json;

    use super::*;

    fn uid(n: u128) -> String {
        Uuid::from_u128(n).hyphenated().to_string()
    }

    fn dev(n: u128) -> Id<Device> {
        Id::from_uuid(Uuid::from_u128(n))
    }

    /// Strip `-X1` with terminals 1 to 6 (devices 0x11 to 0x16) and a second strip `-X2` with one terminal
    /// (0x21).
    fn model() -> ew_model::Model {
        let project: Project =
            serde_json::from_value(json!({"id": uid(1), "derivation_profile": "2027.1"})).unwrap();
        let mut records = Vec::new();
        for (strip, text) in [(0x10u128, "X1"), (0x20, "X2")] {
            records.push(json!({
                "$k": "device", "id": uid(strip),
                "tag": {"letter": "X", "frozen": {"text": text}},
                "strip": {},
            }));
        }
        let terminals = [
            (0x11u128, 0x10u128, 1u32),
            (0x12, 0x10, 2),
            (0x13, 0x10, 3),
            (0x14, 0x10, 4),
            (0x15, 0x10, 5),
            (0x16, 0x10, 6),
            (0x21, 0x20, 1),
        ];
        for (n, strip, seq) in terminals {
            records.push(json!({
                "$k": "device", "id": uid(n), "tag": {"letter": "X"},
                "terminal": {"strip": uid(strip), "seq": seq, "designation": seq.to_string()},
            }));
        }
        let records: Vec<Record> = records
            .into_iter()
            .map(|r| serde_json::from_value(r).unwrap())
            .collect();
        ew_model::Model::from_records(project, records, []).unwrap()
    }

    #[test]
    fn a_run_of_three_terminals_compresses_and_a_gap_breaks_it() {
        let m = model();
        let q = Q::new(&m);
        let t = |ns: &[u128]| {
            let devices = ns.iter().map(|n| dev(*n)).collect::<Vec<_>>();
            compress_range(&q, &devices, &|d| short_tag(&q, d).unwrap_or_default())
        };
        assert_eq!(t(&[0x11, 0x12, 0x13]), "-X1:1 … 3");
        assert_eq!(t(&[0x13, 0x11, 0x12, 0x14]), "-X1:1 … 4");
        assert_eq!(t(&[0x11, 0x12]), "-X1:1, -X1:2");
        // 0x14 is missing: the run is cut, and the single device after the gap stands alone.
        assert_eq!(t(&[0x11, 0x12, 0x13, 0x15, 0x16]), "-X1:1 … 3, -X1:5, -X1:6");
        // Another strip is another class.
        assert_eq!(t(&[0x11, 0x21]), "-X1:1, -X2:1");
        assert_eq!(t(&[]), "");
        assert_eq!(t(&[0x999]), "");
    }

    #[test]
    fn tag_class_members_is_evaluated_once_for_many_ranges() {
        let m = model();
        let rec = Rc::new(RecordingTracker::new());
        let mut q = Q::with_recorder(&m, Rc::clone(&rec));
        for _ in 0..5 {
            assert_eq!(
                compress_range(&q, &[dev(0x11), dev(0x12), dev(0x13)], &|d| short_tag(&q, d)
                    .unwrap_or_default()),
                "-X1:1 … 3"
            );
            assert_eq!(
                compress_range(&q, &[dev(0x21)], &|d| short_tag(&q, d).unwrap_or_default()),
                "-X2:1"
            );
        }
        assert_eq!(q.diagnostics().cached("tag_class_members"), 1);
        let evaluated = rec.evaluated();
        let runs = evaluated
            .iter()
            .filter(|(f, _)| *f == "tag_class_members")
            .count();
        assert_eq!(runs, 1, "{evaluated:?}");
    }
}
