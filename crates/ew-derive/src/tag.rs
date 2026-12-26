// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Device tags (doc 03 §8.2–§8.5, FR-NUM-001, FR-NUM-002, FR-DEV-021, ADR-0026, D-27, D-41).
//!
//! **Agreement with the command layer.** The counter of a tag is assigned by the online-numbering
//! normaliser of `ew-commands` in the scope (page of the main representation, letter). For the
//! printed tags to be unique wherever the counters are, the command layer takes the main representation by the
//! one rule of [`main_rep_with`] over its transaction: the main function is the device's function with role
//! `Main` and the smallest ID, and the main representation is the smallest-ID representation that draws it,
//! contact images excluded (doc 03 §5.1: a contact image never counts as the main representation). The richer rule
//! of doc 03 §8.2 step 4 (lowest page order, row, column among the counted representation types) replaces it later.
//!
//! **Schemes the command layer does not number.** The command layer numbers per (page of the main
//! representation, letter) and nothing else. A scheme is therefore applied only when that makes
//! its tags unique wherever the counters are: its counter scope is `"page"` and its format and every
//! rule's format contain `{page}`, `{letter}` and `{counter}`. Any other scheme (from the project's
//! settings or named by `TagScheme::Named`) is skipped and the pinned profile's default scheme formats the tag (until every scheme is
//! numbered).

use std::collections::BTreeSet;
use std::sync::Arc;

use ew_ids::Id;
use ew_rds::{Aspect, Designation, RdsSyntax};
use ew_schema::{
    Conductor, Connection, ConnectionKind, Device, DeviceKind, FnRole, Function, Page, RepType,
    Representation, TagScheme, TagSign,
};

use crate::Q;
use crate::cell::RepAnchorCell;
use crate::note::SchemeIssue;
use crate::pages::folio_label;
use crate::profile::{self, CounterScope, NumberingScheme, NumberingSettings};
use crate::query::{Policy, Query};
use crate::structure::{PageDisplayStructure, ResolvedStructure, StructureOf};

/// `main_function(device)`: the device's function with role `Main` and the smallest ID.
#[derive(Debug)]
pub struct MainFunction;

impl Query for MainFunction {
    type Key = Id<Device>;
    type Value = Option<Id<Function>>;
    const FAMILY: &'static str = "main_function";
    const POLICY: Policy = Policy::Cold;

    fn run(q: &Q, key: &Self::Key) -> Arc<Option<Id<Function>>> {
        let functions = q.functions();
        Arc::new(
            q.idx()
                .functions_of_device(*key)
                .find(|f| functions.get(*f).is_some_and(|f| f.role == FnRole::Main)),
        )
    }
}

/// `main_rep(device)`: the smallest-ID representation that draws the main function and is not a contact
/// image (doc 03 §5.1); `None` for an unplaced device.
///
/// **A strip without a segment** (a device with a strip aspect whose main function has no such
/// representation, ▲U-43) takes the main representation of its first placed terminal: the
/// terminal whose own main representation is on the lowest page (folio number, then folio label in natural
/// order, then page ID), then with the lowest designation (natural order), then the smallest ID. So the
/// strip has a page for `{page}` and for numbering.
///
/// **A device whose main function is not drawn** (a contact placed from a part's function template before its
/// coil), and a strip without a placed terminal, take the smallest-ID representation of the device's functions that
/// is not a contact image: the device is placed through it and gets a page for `{page}` and for numbering.
/// The rule is [`main_rep_with`], which the command layer also runs over its transaction.
#[derive(Debug)]
pub struct MainRep;

impl Query for MainRep {
    type Key = Id<Device>;
    type Value = Option<Id<Representation>>;
    const FAMILY: &'static str = "main_rep";
    const POLICY: Policy = Policy::Cold;

    fn run(q: &Q, key: &Self::Key) -> Arc<Option<Id<Representation>>> {
        Arc::new(main_rep_with(q, *key))
    }
}

/// What the rule of [`MainRep`] reads ([`main_rep_with`]): [`Q`] over a snapshot, and the command layer's view of a
/// transaction with its pending writes, which places and numbers devices by the same rule.
pub trait MainRepRows {
    /// The device's main function: role `Main`, the smallest ID.
    fn main_function(&self, device: Id<Device>) -> Option<Id<Function>>;
    /// The functions of a device, in ID order.
    fn functions_of_device(&self, device: Id<Device>) -> impl Iterator<Item = Id<Function>>;
    /// The representations of a function, in ID order.
    fn reps_of_function(&self, function: Id<Function>) -> impl Iterator<Item = Id<Representation>>;
    /// The page of a representation that counts (it exists and is no contact image); `None` for any other.
    fn counted_rep_page(&self, rep: Id<Representation>) -> Option<Id<Page>>;
    /// Whether a device has a strip aspect; `None` for a device that does not exist.
    fn is_strip(&self, device: Id<Device>) -> Option<bool>;
    /// The terminals of a strip.
    fn terminals_of_strip(&self, strip: Id<Device>) -> impl Iterator<Item = Id<Device>>;
    /// A terminal's designation in natural order; `None` for a device that is no terminal.
    fn terminal_designation(&self, terminal: Id<Device>) -> Option<ew_mltext::NaturalKey>;
    /// A page's folio number and its label in natural order.
    fn folio(&self, page: Id<Page>) -> Option<(u32, Option<ew_mltext::NaturalKey>)>;
}

/// The main representation of `device` by the rule of [`MainRep`], over the records `rows` reads.
pub fn main_rep_with(rows: &impl MainRepRows, device: Id<Device>) -> Option<Id<Representation>> {
    // The own main representation: the first representation of the main function that counts.
    let own = |d: Id<Device>| {
        let f = rows.main_function(d)?;
        rows.reps_of_function(f)
            .find(|r| rows.counted_rep_page(*r).is_some())
    };
    // The auxiliary fallback: the smallest-ID representation of any function of the device that counts.
    let aux = || {
        rows.functions_of_device(device)
            .flat_map(|f| rows.reps_of_function(f))
            .filter(|r| rows.counted_rep_page(*r).is_some())
            .min()
    };
    if let Some(rep) = own(device) {
        return Some(rep);
    }
    if !rows.is_strip(device)? {
        return aux();
    }
    // A strip without a segment: the own main representation of its first placed terminal.
    rows.terminals_of_strip(device)
        .filter_map(|t| {
            let designation = rows.terminal_designation(t)?;
            let rep = own(t)?;
            let page = rows.counted_rep_page(rep)?;
            let (number, label) = rows.folio(page)?;
            Some(((number, label, page, designation, t), rep))
        })
        .min_by(|a, b| a.0.cmp(&b.0))
        .map(|(_, rep)| rep)
        .or_else(aux)
}

impl MainRepRows for Q {
    fn main_function(&self, device: Id<Device>) -> Option<Id<Function>> {
        *self.get::<MainFunction>(device)
    }

    fn functions_of_device(&self, device: Id<Device>) -> impl Iterator<Item = Id<Function>> {
        // The index view's iterator borrows the view.
        self.idx()
            .functions_of_device(device)
            .collect::<Vec<_>>()
            .into_iter()
    }

    fn reps_of_function(&self, function: Id<Function>) -> impl Iterator<Item = Id<Representation>> {
        // The index view's iterator borrows the view.
        self.idx()
            .reps_of_function(function)
            .collect::<Vec<_>>()
            .into_iter()
    }

    fn counted_rep_page(&self, rep: Id<Representation>) -> Option<Id<Page>> {
        self.reps()
            .get(rep)
            .filter(|r| r.rep_type != RepType::ContactImage)
            .map(|r| r.page)
    }

    fn is_strip(&self, device: Id<Device>) -> Option<bool> {
        self.devices().get(device).map(|d| d.aspects.strip.is_some())
    }

    fn terminals_of_strip(&self, strip: Id<Device>) -> impl Iterator<Item = Id<Device>> {
        // The index view's iterator borrows the view.
        self.idx()
            .terminals_of_strip(strip)
            .collect::<Vec<_>>()
            .into_iter()
    }

    fn terminal_designation(&self, terminal: Id<Device>) -> Option<ew_mltext::NaturalKey> {
        let t = self.devices().get(terminal)?.aspects.terminal.as_ref()?;
        Some(t.designation.natural_key())
    }

    fn folio(&self, page: Id<Page>) -> Option<(u32, Option<ew_mltext::NaturalKey>)> {
        let folio = &self.pages().get(page)?.folio;
        Some((
            folio.number,
            folio.label.as_ref().map(ew_mltext::Ident::natural_key),
        ))
    }
}

/// How the product designation of a tag was obtained.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum TagSource {
    /// A frozen tag (doc 03 §8.5); listed by the numbering report.
    Frozen,
    /// A child tag: the parent's product designation, the separator, letter and counter.
    Child,
    /// A terminal: its strip's designation and the terminal designation as connection point.
    Terminal,
    /// A numbering scheme's format.
    Scheme {
        /// The scheme key.
        key: String,
        /// The format that applied (the scheme's or a rule's).
        format: String,
    },
    /// No tag: an earth connection (`crate::layout::is_earth_connection`) stands for a connection to earth, not for
    /// an object, so it has no product designation (doc 03 §8.2).
    EarthConnection,
}

/// A derived device tag: the full designation and what is needed for the displayed one.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Tag {
    /// The device.
    pub device: Id<Device>,
    /// The device's resolved structure.
    pub structure: ResolvedStructure,
    /// The product designation without its sign: `101F1`, `201U3-Q1`, `S51`, `X1031`.
    pub product: String,
    /// The connection point after `:` (terminals: the terminal designation).
    pub cp: Option<String>,
    /// Whether pages print the product sign (`false` only for a frozen tag with a hidden sign).
    pub sign_on_pages: bool,
    /// Where the product designation came from.
    pub source: TagSource,
    /// The full designation: `=P01+J-E-2416-101F1`, `=P01+J-E-2416-X1031:1`; empty for an earth connection.
    pub full: String,
}

impl Tag {
    /// The displayed tag on a page with structure `page`: every aspect whose node equals the page's node
    /// is omitted (FR-NUM-002). A tag whose sign is hidden prints without "-" when no structure is left
    /// in front of it (`S51`); a structure prefix keeps the sign, so the text stays a designation.
    pub fn displayed(&self, page: &ResolvedStructure) -> String {
        if self.source == TagSource::EarthConnection {
            return String::new();
        }
        let mut kept = false;
        let mut d = self.structure.designation(|a| {
            let keep = page.node(a) != self.structure.node(a);
            kept |= keep;
            keep
        });
        if !kept && !self.sign_on_pages {
            return match &self.cp {
                Some(cp) => format!("{}:{cp}", self.product),
                None => self.product.clone(),
            };
        }
        push_product(&mut d, &self.product, self.cp.as_deref());
        d.format(&RdsSyntax::default())
    }

    /// The displayed tag as a report prints it when no page applies: the structure omitted entirely.
    pub fn short(&self) -> String {
        self.displayed(&self.structure)
    }
}

fn push_product(d: &mut Designation, product: &str, cp: Option<&str>) {
    if !product.is_empty() {
        let _ = d.push(Aspect::Product, product);
    }
    if cp.is_some() {
        let _ = d.set_connection_point(cp.filter(|c| !c.is_empty()));
    }
}

/// `device_tag(device)`: the derived tag (doc 03 §8.2); `None` for a missing device.
///
/// Product designation, first match wins:
/// 1. a **frozen** tag (wins over every other rule, doc 03 §8.2): its text; the sign is hidden on pages for
///    `TagSign::Hidden`;
/// 2. an **earth connection** (an earth symbol without a part, `crate::layout::is_earth_connection`): none; it
///    stands for a connection to earth, not for an object, so only a frozen tag, typed or imported, names it;
/// 3. a **terminal** (`Terminal` aspect): its strip's product designation, the terminal designation as
///    connection point (`X1031` + `:1`), the strip's structure;
/// 4. scheme **`Child`**: the parent's product designation, the scheme's `child_separator`, the letter and
///    the counter (`201U3-Q1`, FR-DEV-021); the parent's structure;
/// 5. otherwise the device's numbering scheme (the project's `settings.numbering`, else the pinned
///    profile's): the format of the first rule whose selector matches, else the scheme's format, with
///    `{letter}`, `{counter}`, `{page}` (folio label of the main representation's page as a level takes it,
///    `ew_rds::level_text`: `104.1` is `1041`), `{row}` and
///    `{column}` (its anchor cell) and `{subcounter}` (empty: no sub-counter exists yet). A value that
///    cannot be derived prints "?" (an unnumbered or unplaced device); an unknown token prints verbatim.
///
/// Letters print as stored: display never re-maps a letter through the identifier set (ADR-0026
/// decision 4); the set takes part only in conformance checks and renumbering.
#[derive(Debug)]
pub struct DeviceTag;

impl Query for DeviceTag {
    type Key = Id<Device>;
    type Value = Option<Tag>;
    const FAMILY: &'static str = "device_tag";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, key: &Self::Key) -> Arc<Option<Tag>> {
        let Some(dev) = q.devices().get(*key) else {
            return Arc::new(None);
        };
        let structure = (*q.get::<StructureOf>(*key)).clone();
        let (product, cp, sign_on_pages, source) = product_designation(q, *key, dev);
        let full = if source == TagSource::EarthConnection {
            String::new()
        } else {
            let mut d = structure.designation(|_| true);
            push_product(&mut d, &product, cp.as_deref());
            d.format(&RdsSyntax::default())
        };
        Arc::new(Some(Tag {
            device: *key,
            structure,
            product,
            cp,
            sign_on_pages,
            source,
            full,
        }))
    }
}

/// A device's displayed tag without structure (`-201U3-Q1`); empty without one.
pub fn short_tag(q: &Q, d: Id<Device>) -> String {
    q.get::<DeviceTag>(d)
        .as_ref()
        .as_ref()
        .map(|t| t.short())
        .unwrap_or_default()
}

/// The tag of `device` as a line about `context` prints it, the one rule the lists use (doc 13 §3.2): without the
/// structure the two share, so a device in `context`'s location reads `-106B1` and one in another location
/// `+FLD-106B1`; [`short_tag`] where `context` has no tag. Empty for a device without one.
pub fn tag_against(q: &Q, device: Id<Device>, context: Id<Device>) -> String {
    let tag = q.get::<DeviceTag>(device);
    let Some(tag) = tag.as_ref() else {
        return String::new();
    };
    match q.get::<DeviceTag>(context).as_ref() {
        Some(far) => tag.displayed(&far.structure),
        None => tag.short(),
    }
}

/// How a text writes the devices it names, a terminal's at a level: by their short tags ([`short_names`]), or as places
/// that a list fills where it is printed ([`list_tag`]). Empty for a device without a tag.
pub type Naming<'a> = dyn Fn(Id<Device>, Option<u8>) -> String + 'a;

/// The [`Naming`] by short tags ([`level_short_tag`]).
pub fn short_names(q: &Q) -> impl Fn(Id<Device>, Option<u8>) -> String + '_ {
    |device, level| level_short_tag(q, device, level)
}

/// The tag of `device`, a terminal's at the level `level`, where a list names it in a text: without the structure
/// `heading` its page prints ([`crate::list_display_structure`]), so a location is left out only where the heading says
/// it (doc 09 §3.6); a CSV has no heading, the empty structure. Empty for a device without a tag.
pub fn list_tag(q: &Q, device: Id<Device>, level: Option<u8>, heading: &ResolvedStructure) -> String {
    level_tag(q, device, level)
        .map(|t| t.displayed(heading))
        .unwrap_or_default()
}

/// The [`Naming`] of a list under `heading` ([`list_tag`]).
pub fn list_names<'a>(
    q: &'a Q,
    heading: &'a ResolvedStructure,
) -> impl Fn(Id<Device>, Option<u8>) -> String + 'a {
    |device, level| list_tag(q, device, level, heading)
}

/// `tag`, of one end of a wire that a marker names, without the structure it shares with the device `other` at the other end; its location only where
/// that one has a location of its own. Without a tag at the other end, without structure.
pub(crate) fn beside(q: &Q, tag: &Tag, other: Option<Id<Device>>) -> String {
    let Some(far) = other.and_then(|d| q.get::<DeviceTag>(d).as_ref().clone()) else {
        return tag.short();
    };
    let mut against = far.structure;
    if against.node(Aspect::Location).is_none()
        && let Some(own) = tag.structure.slots.get(&Aspect::Location)
    {
        against.slots.insert(Aspect::Location, own.clone());
    }
    tag.displayed(&against)
}

/// The short tag of the terminal `device` at a connection point of level `level` (doc 08 §6.3): its strip and the
/// level's designation (`-X1:11`, the second level of the block `-X1:10`); [`short_tag`] for a device that is no
/// terminal, for a level designated by its terminal's designation and for a tag without one (a frozen tag).
pub fn level_short_tag(q: &Q, device: Id<Device>, level: Option<u8>) -> String {
    level_tag(q, device, level).map(|t| t.short()).unwrap_or_default()
}

/// The tag of [`level_short_tag`] before it is printed: the device's tag, a terminal's connection point the level's
/// designation; `None` for a missing device.
pub(crate) fn level_tag(q: &Q, device: Id<Device>, level: Option<u8>) -> Option<Tag> {
    let mut t = q.get::<DeviceTag>(device).as_ref().clone()?;
    let devices = q.devices();
    let own = devices
        .get(device)
        .and_then(|d| d.aspects.terminal.as_ref())
        .map(|term| term.level_designation(level).as_str());
    if let Some(d) = own
        && t.cp.as_deref().is_some_and(|cp| cp != d)
    {
        t.cp = Some(d.to_owned());
    }
    Some(t)
}

/// The terminal level that the representation `rep` draws (doc 08 §6.3): the level of the first of its symbol's CPs, in
/// the symbol's order, whose function CP (by its pin map, else the first function's `fn_cp`) has one; `None` for a
/// representation that draws no CP with a level or whose symbol copy is missing.
pub fn rep_level(q: &Q, rep: &Representation) -> Option<u8> {
    let symbols = q.symbols();
    let symbol = symbols.get(rep.symbol)?;
    symbol.item.cps.iter().find_map(|cp| {
        let (f, i) = rep.fn_cp_of(cp)?;
        q.get::<crate::FunctionCps>(f)
            .iter()
            .find(|c| c.idx == i)
            .and_then(|c| c.level)
    })
}

/// How many levels a terminal part has: the levels its pins carry (a pin without one is on level 1), at least 1. The
/// one reading of a part's levels: a page draws a terminal once per level, Place lays a block of that many symbols, and
/// a terminal's levels follow it when its part changes.
pub fn part_levels(part: &ew_schema::Part) -> u8 {
    if part.kind != ew_schema::PartKind::Terminal {
        return 1;
    }
    let mut seen: Vec<u8> = part.cp_pattern.iter().map(|c| c.level.unwrap_or(1)).collect();
    seen.sort_unstable();
    seen.dedup();
    u8::try_from(seen.len()).unwrap_or(u8::MAX).max(1)
}

fn counter_text(counter: Option<u32>) -> String {
    counter.map_or_else(|| "?".to_owned(), |c| c.to_string())
}

/// The tag of the device another tag is built from (a terminal's strip, a child's parent), through
/// [`Q::try_get`]; `Err` on a cycle.
fn tag_of(q: &Q, device: Id<Device>) -> Result<Option<Tag>, ()> {
    q.try_get::<DeviceTag>(device)
        .map(|t| (*t).clone())
        .map_err(|_| ())
}

/// Why the command layer's counters would not make `scheme`'s tags unique, if they would not.
pub(crate) fn scheme_issue(scheme: &NumberingScheme) -> Option<SchemeIssue> {
    if scheme.counter_scope != CounterScope::Named("page".to_owned()) {
        return Some(SchemeIssue::CounterScope);
    }
    let formats =
        std::iter::once(scheme.format.as_str()).chain(scheme.rules.iter().map(|r| r.format.as_str()));
    formats.into_iter().find_map(counted_issue)
}

/// Why the command layer's counters would not make the tags of `format` unique: it lacks `{page}` (the counter counts
/// on each page) or `{letter}` or `{counter}`.
fn counted_issue(format: &str) -> Option<SchemeIssue> {
    if !format.contains("{page}") {
        return Some(SchemeIssue::FormatWithoutPage);
    }
    if !(format.contains("{letter}") && format.contains("{counter}")) {
        return Some(SchemeIssue::FormatWithoutCounter);
    }
    None
}

/// Why a numbering format typed for a project (a device's, a strip's, a cable's) would make tags it does not keep:
/// the one rule the company-standard wizard, Properties' numbering and `settings.set` ask.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum FormatIssue {
    /// A `{…}` that is no token, or a `{` without its `}`: it would print into the tags as typed.
    UnknownToken(String),
    /// No `{page}`: the counter counts on each page, so two pages would make the same tags
    /// ([`SchemeIssue::FormatWithoutPage`]).
    WithoutPage,
    /// No `{letter}` or no `{counter}` ([`SchemeIssue::FormatWithoutCounter`]).
    WithoutCounter,
    /// The tag it makes is no designation the check accepts (EW-RDS-001, `ew_rds::parse_strict`): the tag of a device
    /// lettered K, counted 1, on page 101 (column 1, row A), with its product sign.
    NotDesignation {
        /// That tag.
        sample: String,
    },
}

/// Why the numbering format `format` would make tags a project does not keep ([`FormatIssue`]); `None` when it makes
/// good ones.
pub fn format_issue(format: &str) -> Option<FormatIssue> {
    if let Some(token) = unknown_numbering_token(format) {
        return Some(FormatIssue::UnknownToken(token));
    }
    match counted_issue(format) {
        Some(SchemeIssue::FormatWithoutPage) => return Some(FormatIssue::WithoutPage),
        Some(_) => return Some(FormatIssue::WithoutCounter),
        None => {}
    }
    let sample = render_tokens(format, |token| {
        let value = match token {
            "letter" => "K",
            "counter" | "column" => "1",
            "page" => "101",
            "row" => "A",
            "subcounter" => "",
            _ => return None,
        };
        Some(value.to_owned())
    });
    let sample = format!("{}{sample}", Aspect::Product.default_sign());
    ew_rds::parse_strict(&sample, &RdsSyntax::default(), &ew_rds::KnownCodes::new())
        .is_err()
        .then_some(FormatIssue::NotDesignation { sample })
}

/// The scheme that formats a numbered tag: the requested one ([`profile::scheme_for`]: the named scheme,
/// else the project's default, else the profile's), or the pinned profile's default scheme when the command
/// layer's counters would not keep the requested one's tags unique.
fn applied_scheme<'a>(
    q: &'a Q,
    settings: Option<&'a NumberingSettings>,
    named: Option<&str>,
) -> &'a NumberingScheme {
    let profile = q.profile();
    let requested = profile::scheme_for(settings, profile, named);
    if std::ptr::eq(requested, &profile.numbering) {
        return requested;
    }
    match scheme_issue(requested) {
        None => requested,
        Some(_) => &profile.numbering,
    }
}

fn product_designation(q: &Q, id: Id<Device>, dev: &Device) -> (String, Option<String>, bool, TagSource) {
    if let Some(frozen) = dev.frozen_tag() {
        let sign = !matches!(frozen.sign, TagSign::Hidden);
        return (frozen.text.as_str().to_owned(), None, sign, TagSource::Frozen);
    }
    rule_designation(q, id, dev)
}

/// The rule-derived product designation of a device: what [`DeviceTag`] derives when the device's frozen
/// tag is left out (rules 2 to 4), with its source. The numbering report and EW-NUM-001 print it next to a
/// frozen tag ("rule-derived value", FR-REP-022, FR-CHK-025); "?" stands for a value the scheme cannot
/// derive (an unnumbered or unplaced device). `None` for a missing device.
pub fn rule_product(q: &Q, device: Id<Device>) -> Option<(String, TagSource)> {
    let dev = q.devices().get(device)?;
    let (product, _, _, source) = rule_designation(q, device, dev);
    Some((product, source))
}

/// The numbering format a new device with the aspect `aspect` (`strip`, `cable`) and the letter `letter` takes (the
/// default scheme and no kind): the applied scheme's first matching rule's format, else the scheme's.
pub fn numbering_format(q: &Q, aspect: &str, letter: &str) -> String {
    let settings = q.get::<profile::NumberingSettingsOf>(());
    let scheme = applied_scheme(q, settings.as_ref().as_ref(), None);
    scheme
        .rules
        .iter()
        .find(|r| {
            let s = &r.select;
            s.aspect.as_deref().is_none_or(|a| a == aspect)
                && s.letter.as_deref().is_none_or(|l| l == letter)
                && s.kind.is_none()
        })
        .map_or(scheme.format.as_str(), |r| r.format.as_str())
        .to_owned()
}

fn rule_designation(q: &Q, id: Id<Device>, dev: &Device) -> (String, Option<String>, bool, TagSource) {
    if crate::layout::is_earth_connection(q, dev) {
        return (String::new(), None, true, TagSource::EarthConnection);
    }
    if let Some(t) = &dev.aspects.terminal {
        // The strip edge of the inheritance graph (EW-INV-015): a cycle prints "?" instead of panicking.
        let (product, sign) = match tag_of(q, t.strip) {
            Ok(Some(s)) => (s.product, s.sign_on_pages),
            Ok(None) => (String::new(), true),
            Err(()) => ("?".to_owned(), true),
        };
        return (
            product,
            Some(t.designation.as_str().to_owned()),
            sign,
            TagSource::Terminal,
        );
    }
    let settings = q.get::<profile::NumberingSettingsOf>(());
    let letter = dev.tag.letter.as_str();
    if dev.tag.scheme == TagScheme::Child {
        let scheme = profile::scheme_for(settings.as_ref().as_ref(), q.profile(), None);
        // The parent edge of the inheritance graph (EW-INV-015): a cycle prints "?" for the parent.
        let parent = dev.parent.map(|p| match tag_of(q, p) {
            Ok(t) => t.map(|t| t.product),
            Err(()) => Some("?".to_owned()),
        });
        let own = format!("{letter}{}", counter_text(dev.tag.counter));
        let product = match parent.flatten() {
            Some(p) if !p.is_empty() => format!("{p}{}{own}", scheme.child_separator),
            _ => own,
        };
        return (product, None, true, TagSource::Child);
    }
    let named = match &dev.tag.scheme {
        TagScheme::Named(k) => Some(k.as_str()),
        _ => None,
    };
    let scheme = applied_scheme(q, settings.as_ref().as_ref(), named);
    let format = rule_format(scheme, dev);
    let product = render_format(q, id, dev, format);
    (
        product,
        None,
        true,
        TagSource::Scheme {
            key: scheme.key.clone(),
            format: format.to_owned(),
        },
    )
}

/// The format for a device: the first matching rule's, else the scheme's.
fn rule_format<'s>(scheme: &'s NumberingScheme, dev: &Device) -> &'s str {
    scheme
        .rules
        .iter()
        .find(|r| {
            let s = &r.select;
            s.aspect.as_deref().is_none_or(|a| has_aspect(dev, a))
                && s.letter.as_deref().is_none_or(|l| l == dev.tag.letter.as_str())
                && s.kind
                    .as_deref()
                    .is_none_or(|k| dev.kind.as_ref().is_some_and(|dk| kind_name(dk) == Some(k)))
        })
        .map_or(scheme.format.as_str(), |r| r.format.as_str())
}

/// Whether a device has the named aspect, one a numbering rule selects by (`strip`, `terminal`, `cable`: the names
/// `RuleSelect::aspect` allows); another name by a member the device keeps unread in `extra`.
fn has_aspect(dev: &Device, name: &str) -> bool {
    match name {
        "strip" => dev.aspects.strip.is_some(),
        "terminal" => dev.aspects.terminal.is_some(),
        "cable" => dev.aspects.cable.is_some(),
        other => dev.extra.contains_key(other),
    }
}

fn kind_name(kind: &DeviceKind) -> Option<&str> {
    match kind {
        DeviceKind::Psu => Some("psu"),
        DeviceKind::Terminal => Some("terminal"),
        DeviceKind::BlankingPlate => Some("blanking_plate"),
        DeviceKind::Unknown(v) => v.as_str(),
    }
}

/// The tokens of a numbering format ([`render_format`]).
const NUMBERING_TOKENS: [&str; 6] = ["letter", "counter", "subcounter", "page", "column", "row"];

/// The first `{…}` of a numbering format that [`render_format`] would print verbatim (an unknown token or
/// an unclosed `{`); `None` when every token is known.
pub(crate) fn unknown_numbering_token(format: &str) -> Option<String> {
    let mut rest = format;
    while let Some(open) = rest.find('{') {
        let after = &rest[open..];
        let Some(close) = after.find('}') else {
            return Some(after.to_owned());
        };
        if !NUMBERING_TOKENS.contains(&&after[1..close]) {
            return Some(after[..=close].to_owned());
        }
        rest = &after[close + 1..];
    }
    None
}

/// The connections that the cable `cable` carries, each with its page: a core of one of its conductors, or a bus line
/// that names it.
pub fn cable_connections(q: &Q, cable: Id<Device>) -> Vec<(Id<Connection>, Option<Id<Page>>)> {
    let conductors: BTreeSet<Id<Conductor>> = q.idx().conductors_of_cable(cable).collect();
    (q.connections().iter())
        .filter(|(_, c)| match &c.kind {
            ConnectionKind::Core(k) => conductors.contains(k),
            ConnectionKind::Bus(line) => line.cable == Some(cable),
            _ => false,
        })
        .map(|(id, c)| (id, c.page))
        .collect()
}

/// Whether the cable `cable` connects anything (doc 08 §7.8): one of its cores is on a wire, or it carries a bus line.
/// The lists hold a cable that connects nothing as any other; EW-CORE-047 and a delete's toast name it.
pub fn cable_connects(q: &Q, cable: Id<Device>) -> bool {
    !cable_connections(q, cable).is_empty()
}

/// The page of a cable's first connected core or bus line: of the connections it carries (as [`cable_connects`] asks)
/// that lie on a page, the one of the smallest ID; `None` for a device that is no cable or has no such connection. A
/// cable without a drawn definition line is placed through it, as `ew_commands::numbering::main_page` places it.
pub fn cable_core_page(q: &Q, device: Id<Device>) -> Option<Id<Page>> {
    q.devices().get(device)?.aspects.cable.as_ref()?;
    cable_connections(q, device)
        .into_iter()
        .filter_map(|(id, page)| page.map(|p| (id, p)))
        .min()
        .map(|(_, p)| p)
}

/// Renders a numbering format for a device. A cable without a drawn definition line takes the page of its first
/// connected core or bus line, and without one no page: `{page}` prints nothing, its counter being the project's. An
/// enclosure's device, which no page draws, prints no page either (Enclosure… numbers it so, `-UC1`).
fn render_format(q: &Q, id: Id<Device>, dev: &Device, format: &str) -> String {
    let main_rep = *q.get::<MainRep>(id);
    let rep = main_rep.and_then(|r| q.reps().get(r));
    let page_id = rep.map(|r| r.page).or_else(|| cable_core_page(q, id));
    let page = page_id.and_then(|p| q.pages().get(p));
    let pageless = rep.is_none()
        && page_id.is_none()
        && (dev.aspects.cable.is_some()
            || q.table::<ew_schema::Enclosure>()
                .iter()
                .any(|(_, e)| e.device == id));
    let cell = || main_rep.and_then(|r| (*q.get::<RepAnchorCell>(r)).clone());
    render_tokens(format, |token| {
        let value = match token {
            "letter" => dev.tag.letter.as_str().to_owned(),
            "counter" => counter_text(dev.tag.counter),
            "subcounter" => String::new(),
            // The page's folio label as a designation level takes it: `104.1` prints `1041`.
            "page" => match page {
                Some(p) => ew_rds::level_text(&folio_label(p)),
                None if pageless => String::new(),
                None => "?".to_owned(),
            },
            "column" => cell().map_or_else(|| "?".to_owned(), |c| c.column_label),
            "row" => cell().map_or_else(|| "?".to_owned(), |c| c.row_label),
            _ => return None,
        };
        Some(value)
    })
}

/// A numbering format with each `{token}` replaced by `value(token)`; a token `value` does not know (`None`) and a `{`
/// without its `}` print as written.
fn render_tokens(format: &str, mut value: impl FnMut(&str) -> Option<String>) -> String {
    let mut out = String::new();
    let mut rest = format;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open..];
        let Some(close) = after.find('}') else {
            out.push_str(after);
            rest = "";
            break;
        };
        match value(&after[1..close]) {
            Some(v) => out.push_str(&v),
            None => out.push_str(&after[..=close]),
        }
        rest = &after[close + 1..];
    }
    out.push_str(rest);
    out
}

/// `displayed_tag(device, page)`: the device's tag as printed on a page (FR-NUM-002), against the page's
/// [`PageDisplayStructure`](crate::structure::PageDisplayStructure) (its location left out where every device of the
/// page shares it); empty for a
/// missing device.
#[derive(Debug)]
pub struct DisplayedTag;

impl Query for DisplayedTag {
    type Key = (Id<Device>, Id<ew_schema::Page>);
    type Value = String;
    const FAMILY: &'static str = "displayed_tag";
    const POLICY: Policy = Policy::Cold;

    fn run(q: &Q, key: &Self::Key) -> Arc<String> {
        let tag = q.get::<DeviceTag>(key.0);
        let Some(tag) = tag.as_ref() else {
            return Arc::new(String::new());
        };
        let page = q.get::<PageDisplayStructure>(key.1);
        Arc::new(tag.displayed(&page))
    }
}
