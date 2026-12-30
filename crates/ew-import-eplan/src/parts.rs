// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! EDZ part packages, EPLAN parts XML and a bare `part.xml` into [`PartDraft`]s (doc 14 §5.2, §5.3, FR-IMP-025 to
//! FR-IMP-028), under the importer contract of `ew-interop-api`.
//!
//! The reader is pure: it reads the bytes it is handed and nothing else. An EDZ (7-Zip or ZIP, told apart by its
//! content) is read under the archive limits of [`crate::archive`]; its `*.part.xml` members are opened, its
//! `*.manufacturer.xml` ones for the makers' names and its documents by their content ([`crate::documents`]), the
//! others (3D models) are counted and reported. The XML is streamed with `quick-xml` part by part, under
//! the XML limits of [`Limits`]; a DOCTYPE is refused. Every part becomes one [`PartDraft`] whose body is the
//! `lib/` JSON of a `Part`; `ew-import-catalog`'s `Placer` places it into a library.

use std::collections::BTreeMap;

use ew_interop_api::ew_ids::v5;
use ew_interop_api::ew_schema::{PotentialType, starter};
use ew_interop_api::{
    Code, EplanSay, ImportError, ImportInput, Limits, PartDraft, RefuseSay, ReportEntry, Severity,
    SourceFile, SourceLocation, pn_search,
};
use ew_mltext::{Ident, LangTag};
use quick_xml::events::{BytesStart, Event};
use quick_xml::{Reader, XmlVersion};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::{archive, documents};

/// The importer's ID in the report and in a part's provenance.
pub const IMPORTER_ID: &str = "eplan";

/// The importer's version, recorded in the report; bumped on every mapping change.
pub const IMPORTER_VERSION: &str = "7";

/// The most pins of one part, and of one file (a part's pins are JSON for the library: a hostile list of millions would
/// not fit the 256 MB of doc 14 §11).
const MAX_PINS: usize = 4_096;
const MAX_PINS_TOTAL: usize = 262_144;

// -------------------------------------------------------------------------------------------------------------------
// The function-definition table

/// Why the user's rows of the function-definition table are refused: what is wrong ([`FndefMapWhy`]) at its 1-based
/// line and column (a character count), which the program words in the reader's language. It has no `Display`: no
/// English of the TOML reader reaches a person.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FndefMapError {
    /// The line.
    pub line: u32,
    /// The column.
    pub column: u32,
    /// What is wrong.
    pub why: FndefMapWhy,
}

/// What is wrong with the user's rows of the function-definition table.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum FndefMapWhy {
    /// The text is not TOML.
    NotToml,
    /// The TOML is not the table's: a member other than `map`, a row member other than `category`, `group`, `id`,
    /// `fndef`, `kind` and `of`, or a value that is no text.
    NotRows,
    /// A row lacks a category, a group or a fndef, gives an empty id, or an `of` that is no `"c.g.i"`.
    RowIncomplete,
    /// A row names a function definition `key` the program does not have.
    UnknownFndef(String),
}

/// The 1-based line and column (in characters) of the byte `at` of `text`.
fn place(text: &str, at: usize) -> (u32, u32) {
    let before = text.get(..at).unwrap_or(text);
    let line = before.matches('\n').count() + 1;
    let column = before.rsplit('\n').next().map_or(0, |l| l.chars().count()) + 1;
    (
        u32::try_from(line).unwrap_or(u32::MAX),
        u32::try_from(column).unwrap_or(u32::MAX),
    )
}

/// One row of `fndef-map.toml`. A row without `id` maps every id of its category and group that no row with an id maps
/// (doc 14 §5.2).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Row {
    category: String,
    group: String,
    #[serde(default)]
    id: Option<String>,
    fndef: String,
    #[serde(default)]
    kind: Option<String>,
    /// The definitions a maker draws this row's piece from, side by side, as `"c.g.i"` (doc 14 §5.2.1 rule 6).
    #[serde(default)]
    of: Vec<String>,
}

/// The file `fndef-map.toml`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MapFile {
    #[serde(default)]
    map: Vec<toml::Spanned<Row>>,
}

/// What an EW function definition is to the fluid rules of the import (doc 14 §5.2.1): a directional valve's, whose
/// part takes its coils and its pilots, a cylinder's, whose part's type gives its sizes, a mark's, which takes no pin,
/// or another fluid piece's.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum FluidFn {
    /// A directional valve.
    Valve {
        /// The solenoids its function names, in their order ("14", "12").
        solenoids: Vec<String>,
        /// How many pilot ports its function names.
        pilots: usize,
        /// The other functions of its way and positions by their key, each with the solenoids and the count of pilot
        /// ports it names: a monostable valve's bistable and piloted variants and the other way round.
        variants: Vec<(String, Vec<String>, usize)>,
    },
    /// A cylinder.
    Cylinder,
    /// A mark, which takes no pin (a cylinder sensor's).
    Mark,
    /// Another fluid piece (a flow control, a filter).
    Other,
}

/// What a row of the function-definition table maps to: the EW function definition, the part kind, and the
/// definitions (category, group, id) the row's piece is composed of (rule 6).
type RowTo = (String, Option<String>, Vec<(String, String, String)>);

/// A point of an EW function definition: its designation and the potential it carries.
pub type PointOf = (String, Option<PotentialType>);

/// Where a row of the function-definition table stands: EPLAN's category, group and id, `None` for a row without id.
type RowAt = (String, String, Option<String>);

/// EPLAN's function definitions (category, group, id) and the EW function definition each stands for (doc 14 §5.2):
/// the table that ships ([`FndefMap::shipped`]) and, over it, the user's own rows ([`FndefMap::with_user`]); with what
/// each EW function definition is to the fluid rules ([`FndefMap::fluid_by`]) and its points by name
/// ([`FndefMap::points_by`]).
#[derive(Clone, Debug)]
pub struct FndefMap {
    /// By category, group and id; a row without id under `None`.
    rows: BTreeMap<RowAt, RowTo>,
    /// What an EW function definition is to the fluid rules, by its key.
    fluid: fn(&str) -> Option<FluidFn>,
    /// An EW function definition's points, in its order, by its key.
    points: fn(&str) -> Vec<PointOf>,
}

/// A definition written `"c.g.i"`, each part trimmed and none empty.
fn definition_text(text: &str) -> Option<(String, String, String)> {
    let mut parts = text.split('.').map(str::trim);
    let key = (parts.next()?, parts.next()?, parts.next()?);
    (parts.next().is_none() && !key.0.is_empty() && !key.1.is_empty() && !key.2.is_empty())
        .then(|| (key.0.to_owned(), key.1.to_owned(), key.2.to_owned()))
}

impl FndefMap {
    /// The table that ships (`data/fndef-map.toml`), knowing no function definition's fluid part:
    /// `ew_api::eplan::fndef_map` adds it from the starter library.
    pub fn shipped() -> FndefMap {
        FndefMap::default()
            .with_user(include_str!("../data/fndef-map.toml"), |_| true)
            .unwrap_or_else(|e| unreachable!("the shipped fndef-map.toml reads: {e:?}"))
    }

    /// This table with the rows of `toml` over it: a row for a definition that is mapped already replaces it. `known`
    /// says whether the program has the function definition a row names.
    ///
    /// # Errors
    ///
    /// [`FndefMapError`], at its place: the text is not TOML or not the table's, a row lacks a member, or names a
    /// function definition `known` does not know.
    pub fn with_user(mut self, toml: &str, known: impl Fn(&str) -> bool) -> Result<FndefMap, FndefMapError> {
        let at = |at: usize, why: FndefMapWhy| {
            let (line, column) = place(toml, at);
            FndefMapError { line, column, why }
        };
        // TOML first, then the table's shape: two refusals a person mends differently.
        let refused = |e: toml::de::Error, why: FndefMapWhy| at(e.span().map_or(0, |s| s.start), why);
        toml::from_str::<toml::Table>(toml).map_err(|e| refused(e, FndefMapWhy::NotToml))?;
        let file: MapFile = toml::from_str(toml).map_err(|e| refused(e, FndefMapWhy::NotRows))?;
        for row in file.map {
            let start = row.span().start;
            let r = row.into_inner();
            let (c, g, i) = (r.category.trim(), r.group.trim(), r.id.as_deref().map(str::trim));
            if c.is_empty() || g.is_empty() || i == Some("") || r.fndef.trim().is_empty() {
                return Err(at(start, FndefMapWhy::RowIncomplete));
            }
            if !known(r.fndef.trim()) {
                return Err(at(start, FndefMapWhy::UnknownFndef(r.fndef.trim().to_owned())));
            }
            let of = (r.of.iter().map(|d| definition_text(d)))
                .collect::<Option<Vec<_>>>()
                .ok_or_else(|| at(start, FndefMapWhy::RowIncomplete))?;
            self.rows.insert(
                (c.to_owned(), g.to_owned(), i.map(str::to_owned)),
                (r.fndef.trim().to_owned(), r.kind.map(|k| k.trim().to_owned()), of),
            );
        }
        Ok(self)
    }

    /// This table, with `points` giving an EW function definition's points in its order (doc 14 §5.2.1 rule 9): the
    /// caller that knows the function definitions gives it.
    #[must_use]
    pub fn points_by(mut self, points: fn(&str) -> Vec<PointOf>) -> FndefMap {
        self.points = points;
        self
    }

    /// This table, with `fluid` saying what an EW function definition is to the fluid rules (doc 14 §5.2): the caller
    /// that knows the function definitions' categories gives it.
    #[must_use]
    pub fn fluid_by(mut self, fluid: fn(&str) -> Option<FluidFn>) -> FndefMap {
        self.fluid = fluid;
        self
    }

    /// The EW function definition keys the table names, each once, in key order.
    pub fn fndef_keys(&self) -> Vec<&str> {
        let mut keys: Vec<&str> = self.rows.values().map(|(k, _, _)| k.as_str()).collect();
        keys.sort_unstable();
        keys.dedup();
        keys
    }

    /// The row of definition `key`: its own, else its category and group's row without id.
    fn get(&self, key: &(String, String, String)) -> Option<&RowTo> {
        let (c, g, i) = key;
        (self.rows.get(&(c.clone(), g.clone(), Some(i.clone()))))
            .or_else(|| self.rows.get(&(c.clone(), g.clone(), None)))
    }
}

impl Default for FndefMap {
    /// An empty table: every template becomes a generic pin.
    fn default() -> FndefMap {
        FndefMap {
            rows: BTreeMap::new(),
            fluid: |_| None,
            points: |_| Vec::new(),
        }
    }
}

// -------------------------------------------------------------------------------------------------------------------
// The XML, streamed

/// One `functiontemplate`, or one function of a schematic macro (doc 14 §5.2.1 rule 2).
#[derive(Default, Clone)]
pub(crate) struct Template {
    pub(crate) designations: Vec<String>,
    pub(crate) descriptions: Vec<String>,
    pub(crate) terminal_nrs: Vec<String>,
    pub(crate) key: Option<(String, String, String)>,
}

/// One `variant` (a part without one has a single, unnamed variant).
#[derive(Default)]
struct Variant {
    name: String,
    templates: Vec<Template>,
    /// Its `P_ARTICLE_CONNECTIONDESIGNATION`, one line per connection (rule 10).
    connections: Vec<String>,
}

/// One `part` as the XML says it.
#[derive(Default)]
struct Article {
    /// The part's line in its file.
    line: u32,
    /// Its `P_ARTICLE_*` attributes.
    attrs: BTreeMap<String, String>,
    variants: Vec<Variant>,
    free: Vec<(String, String)>,
    accessories: Vec<(String, String, String)>,
    drilling: u32,
}

impl Article {
    fn attr(&self, name: &str) -> &str {
        self.attrs.get(name).map_or("", |v| v.trim())
    }
}

/// A reader's own text as a refusal.
fn unreadable(why: impl std::fmt::Display) -> ImportError {
    ImportError::malformed(
        RefuseSay::XmlReader {
            reason: ew_interop_api::ReaderSaid::of(why.to_string()),
        },
        None,
    )
}

fn limit(what: ew_interop_api::LimitWhat, limit: u64) -> ImportError {
    ImportError::limit(what, limit)
}

/// The attributes of `e` by name, bounded by the per-element and per-document limits.
fn attributes(
    e: &BytesStart<'_>,
    limits: &Limits,
    total: &mut u64,
) -> Result<BTreeMap<String, String>, ImportError> {
    let mut out = BTreeMap::new();
    for (n, a) in e.attributes().enumerate() {
        if n as u64 >= u64::from(limits.max_xml_attributes_per_element) {
            return Err(limit(
                ew_interop_api::LimitWhat::XmlAttributesPerElement,
                u64::from(limits.max_xml_attributes_per_element),
            ));
        }
        *total += 1;
        if *total > u64::from(limits.max_xml_attributes) {
            return Err(limit(
                ew_interop_api::LimitWhat::XmlAttributeCount,
                u64::from(limits.max_xml_attributes),
            ));
        }
        let a = a.map_err(unreadable)?;
        let value = a.normalized_value(XmlVersion::Implicit1_0).map_err(unreadable)?;
        if value.len() > limits.max_attribute_bytes {
            return Err(limit(
                ew_interop_api::LimitWhat::XmlAttributeSize,
                limits.max_attribute_bytes as u64,
            ));
        }
        let name = String::from_utf8_lossy(a.key.local_name().as_ref()).into_owned();
        out.insert(name, value.into_owned());
    }
    Ok(out)
}

/// The values of a template attribute that lists one value per pin: split at line breaks (`\r\n` one break) and the
/// pilcrow.
fn list(value: Option<&String>) -> Vec<String> {
    value
        .map(|v| {
            v.replace("\r\n", "\n")
                .split(['\n', '\r', '¶'])
                .take(MAX_PINS + 1)
                .map(|s| s.trim().to_owned())
                .collect()
        })
        .unwrap_or_default()
}

/// The function definition a template names: its three attributes, else `functiondefinition="c.g.i"`.
fn definition(attrs: &BTreeMap<String, String>) -> Option<(String, String, String)> {
    let get = |k: &str| {
        attrs
            .get(k)
            .map(|v| v.trim().to_owned())
            .filter(|v| !v.is_empty())
    };
    if let (Some(c), Some(g), Some(i)) = (
        get("functiondefcategory"),
        get("functiondefgroup"),
        get("functiondefid"),
    ) {
        return Some((c, g, i));
    }
    let text = get("functiondefinition")?;
    let mut parts = text.split(['.', '/', ',', ';']).map(str::trim);
    let key = (parts.next()?, parts.next()?, parts.next()?);
    (parts.next().is_none() && !key.0.is_empty() && !key.1.is_empty() && !key.2.is_empty())
        .then(|| (key.0.to_owned(), key.1.to_owned(), key.2.to_owned()))
}

/// The `length-unit` of the file as nanometres per unit.
fn unit_nm(unit: &str) -> Option<i64> {
    Some(match unit.trim().to_lowercase().as_str() {
        "" | "mm" => 1_000_000,
        "um" | "µm" => 1_000,
        "cm" => 10_000_000,
        "dm" => 100_000_000,
        "m" => 1_000_000_000,
        "in" | "inch" => 25_400_000,
        "ft" => 304_800_000,
        _ => return None,
    })
}

/// What [`stream`] finds.
enum Item {
    /// The root `partsmanagement` with its `length-unit` (empty when it has none).
    Management(String),
    /// A maker's record: its short code, which the parts name, and its name.
    Maker(String, String),
    /// A part, as it ends.
    Part(Article),
}

/// The maker's name of an `address` record: its long name, else the first line of its address; `None` without either
/// or without a short code.
fn maker(a: &BTreeMap<String, String>) -> Option<Item> {
    let get = |k: &str| a.get(k).map(|v| v.trim()).filter(|v| !v.is_empty());
    let name = get("P_PART_ADDRESS_LONGNAME").or_else(|| get("P_PART_ADDRESS_NAME1"))?;
    Some(Item::Maker(
        get("P_PART_ADDRESS_SHORTNAME")?.to_owned(),
        name.to_owned(),
    ))
}

/// The part number `pn` without the maker's short code EPLAN writes before it (`ABC.1234`): what follows the first
/// `.`, where that is the order number or what stands before it is the maker's `code`. A number that is the order
/// number whole keeps its first part.
fn bare_number<'a>(pn: &'a str, order: &str, code: &str) -> &'a str {
    let same = |a: &str, b: &str| !b.trim().is_empty() && pn_search(a) == pn_search(b);
    match pn.split_once('.') {
        Some((before, rest))
            if !rest.trim().is_empty()
                && !same(pn, order)
                && (same(rest, order) || before.trim().eq_ignore_ascii_case(code.trim())) =>
        {
            rest.trim()
        }
        _ => pn,
    }
}

/// Streams the parts of `xml` (a `partsmanagement` or a bare `part`) to `on`, in file order.
fn stream(
    xml: &str,
    limits: &Limits,
    mut on: impl FnMut(Item) -> Result<(), ImportError>,
) -> Result<(), ImportError> {
    let mut reader = Reader::from_str(xml);
    let (mut depth, mut nodes, mut attrs_total) = (0u32, 0u64, 0u64);
    let (mut line, mut at) = (1u32, 0usize);
    let mut open: Option<Article> = None;
    let mut variant: Option<Variant> = None;
    let mut parts = 0u32;
    loop {
        let event = reader.read_event().map_err(unreadable)?;
        nodes += 1;
        if nodes > u64::from(limits.max_xml_nodes) {
            return Err(limit(
                ew_interop_api::LimitWhat::XmlNodeCount,
                u64::from(limits.max_xml_nodes),
            ));
        }
        let pos = usize::try_from(reader.buffer_position())
            .unwrap_or(xml.len())
            .min(xml.len());
        let begin = xml.as_bytes()[at..pos].iter().filter(|&&b| b == b'\n').count();
        let here = line;
        line = line.saturating_add(u32::try_from(begin).unwrap_or(u32::MAX));
        at = pos;
        let (e, empty) = match event {
            Event::Start(e) => {
                depth += 1;
                if depth > limits.max_xml_depth {
                    return Err(limit(
                        ew_interop_api::LimitWhat::XmlDepth,
                        u64::from(limits.max_xml_depth),
                    ));
                }
                (e, false)
            }
            Event::Empty(e) => (e, true),
            Event::End(e) => {
                depth = depth.saturating_sub(1);
                match e.local_name().as_ref() {
                    b"variant" => {
                        if let (Some(v), Some(p)) = (variant.take(), open.as_mut()) {
                            p.variants.push(v);
                        }
                    }
                    b"part" => {
                        if let Some(mut p) = open.take() {
                            if let Some(v) = variant.take() {
                                p.variants.push(v);
                            }
                            on(Item::Part(p))?;
                        }
                    }
                    _ => {}
                }
                continue;
            }
            Event::Text(t) => {
                if t.len() as u64 > u64::from(limits.max_text_bytes) {
                    return Err(limit(
                        ew_interop_api::LimitWhat::XmlTextNode,
                        u64::from(limits.max_text_bytes),
                    ));
                }
                continue;
            }
            Event::CData(t) => {
                if t.len() as u64 > u64::from(limits.max_text_bytes) {
                    return Err(limit(
                        ew_interop_api::LimitWhat::XmlTextNode,
                        u64::from(limits.max_text_bytes),
                    ));
                }
                continue;
            }
            Event::DocType(_) => return Err(ImportError::malformed(RefuseSay::Doctype, None)),
            Event::Eof => return Ok(()),
            _ => continue,
        };
        let name = e.local_name();
        match name.as_ref() {
            b"partsmanagement" => {
                let a = attributes(&e, limits, &mut attrs_total)?;
                on(Item::Management(
                    a.get("length-unit").cloned().unwrap_or_default(),
                ))?;
            }
            b"address" => {
                if let Some(item) = maker(&attributes(&e, limits, &mut attrs_total)?) {
                    on(item)?;
                }
            }
            b"part" => {
                if open.is_some() {
                    return Err(ImportError::malformed(
                        RefuseSay::EplanNestedPart {
                            line: here.max(1).into(),
                        },
                        None,
                    ));
                }
                parts += 1;
                if parts > limits.max_table_rows {
                    return Err(limit(
                        ew_interop_api::LimitWhat::Parts,
                        u64::from(limits.max_table_rows),
                    ));
                }
                let article = Article {
                    line: here.max(1),
                    attrs: attributes(&e, limits, &mut attrs_total)?,
                    ..Article::default()
                };
                if empty {
                    on(Item::Part(article))?;
                } else {
                    open = Some(article);
                }
            }
            b"variant" if open.is_some() => {
                let a = attributes(&e, limits, &mut attrs_total)?;
                let v = Variant {
                    name: a.get("P_ARTICLE_VARIANT").cloned().unwrap_or_default(),
                    templates: Vec::new(),
                    connections: list(a.get("P_ARTICLE_CONNECTIONDESIGNATION")),
                };
                if let Some(held) = variant.replace(v)
                    && let Some(p) = open.as_mut()
                {
                    p.variants.push(held);
                }
                if empty && let (Some(v), Some(p)) = (variant.take(), open.as_mut()) {
                    p.variants.push(v);
                }
            }
            b"functiontemplate" if open.is_some() => {
                let a = attributes(&e, limits, &mut attrs_total)?;
                let t = Template {
                    designations: list(a.get("connectionDesignation")),
                    descriptions: list(a.get("connectiondescription")),
                    terminal_nrs: list(a.get("terminalNr")),
                    key: definition(&a),
                };
                variant.get_or_insert_with(Variant::default).templates.push(t);
            }
            b"freeproperty" if open.is_some() => {
                let a = attributes(&e, limits, &mut attrs_total)?;
                if let (Some(p), Some(n)) = (open.as_mut(), a.get("name")) {
                    p.free
                        .push((n.clone(), a.get("value").cloned().unwrap_or_default()));
                }
            }
            b"accessory" if open.is_some() => {
                let a = attributes(&e, limits, &mut attrs_total)?;
                if let Some(p) = open.as_mut() {
                    let get = |k: &str| a.get(k).cloned().unwrap_or_default();
                    p.accessories.push((
                        get("P_ARTICLE_MANUFACTURER"),
                        get("P_ARTICLE_PARTNR"),
                        get("quantity"),
                    ));
                }
            }
            b"drillingPosition" if open.is_some() => {
                if let Some(p) = open.as_mut() {
                    p.drilling = p.drilling.saturating_add(1);
                }
            }
            _ => {}
        }
    }
}

// -------------------------------------------------------------------------------------------------------------------
// The mapping

/// A decimal text as nanometres with `per_unit` nanometres to the unit: `,` or `.` as the separator, no sign, rounded
/// to the nanometre (the first 18 decimals decide it). `None` for anything else, or a value of 2^62 or more.
fn to_nm(text: &str, per_unit: i64) -> Option<i64> {
    let t = text.trim().replace(',', ".");
    let (int, frac) = t.split_once('.').unwrap_or((&t, ""));
    let digits = |p: &str| p.bytes().all(|b| b.is_ascii_digit());
    if (int.is_empty() && frac.is_empty()) || !digits(int) || !digits(frac) {
        return None;
    }
    // Digits far below a nanometre of any unit, so that their power of ten stays in range.
    let frac = &frac[..frac.len().min(18)];
    let whole: i128 = if int.is_empty() { 0 } else { int.parse().ok()? };
    let fraction: i128 = if frac.is_empty() { 0 } else { frac.parse().ok()? };
    let scale = 10i128.pow(frac.len() as u32);
    let nm = whole
        .checked_mul(i128::from(per_unit))?
        .checked_add((fraction * i128::from(per_unit) * 2 + scale) / (2 * scale))?;
    i64::try_from(nm).ok().filter(|v| *v < 1 << 62)
}

/// The languages and texts of a multilingual field, `de_DE@text;en_US@text;` (`;;` inside a text is a literal `;`): a
/// map of language tag to text, the text in no language (`??_??@text;`, or the field itself when it does not begin
/// with a language mark, `xx_XX@` of two letters each: a plain text may hold an `@`), and the parts that name no
/// language.
pub(crate) fn ml_text(field: &str) -> (BTreeMap<String, String>, Option<String>, Vec<String>) {
    let field = field.trim();
    let mut langs = BTreeMap::new();
    let mut neutral = None;
    let mut bad = Vec::new();
    let names_language = field.split_once('@').is_some_and(|(lang, _)| {
        let mark = lang.trim();
        mark == NO_LANGUAGE || matches!(mark.as_bytes(), [a, b, b'_', c, d] if [a, b, c, d].iter().all(|x| x.is_ascii_alphabetic()))
    });
    if !names_language {
        return (langs, (!field.is_empty()).then(|| field.to_owned()), bad);
    }
    let mut segments: Vec<String> = vec![String::new()];
    let mut chars = field.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            ';' if chars.peek() == Some(&';') => {
                chars.next();
                segments.last_mut().unwrap_or_else(|| unreachable!()).push(';');
            }
            ';' => segments.push(String::new()),
            c => segments.last_mut().unwrap_or_else(|| unreachable!()).push(c),
        }
    }
    for s in segments {
        let s = s.trim();
        if s.is_empty() {
            continue;
        }
        match s.split_once('@') {
            Some((lang, text)) if lang.trim() == NO_LANGUAGE => {
                neutral = (!text.trim().is_empty()).then(|| text.trim().to_owned());
            }
            Some((lang, text)) => match LangTag::parse_lenient(&lang.trim().replace('_', "-")) {
                Ok(tag) if !text.trim().is_empty() => {
                    langs.insert(tag.as_str().to_owned(), text.trim().to_owned());
                }
                Ok(_) => {}
                Err(_) => bad.push(lang.trim().to_owned()),
            },
            None => bad.push(s.to_owned()),
        }
    }
    (langs, neutral, bad)
}

/// The tag EPLAN writes for a text in no language.
const NO_LANGUAGE: &str = "??_??";

/// The report of one read, with the cap of [`crate::MAX_ENTRIES`].
pub(crate) struct Notes {
    file: String,
    /// The pins kept so far, all parts together.
    pins: usize,
    entries: Vec<ReportEntry>,
    suppressed: BTreeMap<Code, u32>,
}

impl Notes {
    pub(crate) fn push(
        &mut self,
        code: Code,
        severity: Severity,
        say: EplanSay,
        member: Option<&str>,
        line: Option<u32>,
    ) {
        if self.entries.len() >= crate::MAX_ENTRIES {
            *self.suppressed.entry(code).or_default() += 1;
            return;
        }
        self.entries
            .push(ReportEntry::new(code, severity, say).at(SourceLocation {
                file: self.file.clone(),
                member: member.map(str::to_owned),
                line,
                ..SourceLocation::default()
            }));
    }
}

/// The reference to the starter function definition `key`: `v5(starter::LIBRARY, key)`.
fn builtin(key: &str) -> Value {
    json!({
        "library": starter::LIBRARY.hyphenated().to_string(),
        "item": v5::library_item_id(starter::LIBRARY, key).hyphenated().to_string(),
        "version_req": starter::VERSION_REQ,
        "key": key,
    })
}

/// What the file's `length-unit` is worth: nanometres to the unit.
struct Unit {
    per_unit: i64,
}

/// The categories of EPLAN's coil definitions (200) and of its electrical valve definitions (1100, a solenoid's
/// electrical side as a maker's macro holds it), which in a valve's part are its coils (doc 14 §5.2.1 rule 5.4).
const COIL_CATEGORIES: [&str; 2] = ["200", "1100"];

/// The categories of EPLAN's device connections, of fluid power (6002) and of electrical engineering (1302), whose
/// named points are the main piece's pins (rule 5.2).
const DEVICE_CONNECTIONS: [&str; 2] = ["6002", "1302"];

/// The category of EPLAN's operating elements, a valve's pilot where one names a point (rule 5.3).
const PILOT_CATEGORY: &str = "5103";

/// The category of EPLAN's PLC functions (channels, supplies, bus ports), which no row of the shipped table maps.
const PLC_CATEGORY: &str = "300";

/// One pin: its designation and its extras.
type PinOf = (String, Map<String, Value>);

/// `templates` with the piece a row composes of several definitions (`of`) in the place of the first of them, once,
/// where the part has a function of each (rule 6): its pins the named points of those functions, each name once, in
/// their order.
fn composed(templates: &[Template], fndefs: &FndefMap) -> Vec<Template> {
    let mut out = templates.to_vec();
    for ((c, g, i), (_, _, of)) in &fndefs.rows {
        let is_of = |t: &Template| t.key.as_ref().is_some_and(|k| of.contains(k));
        if of.is_empty() || !of.iter().all(|d| out.iter().any(|t| t.key.as_ref() == Some(d))) {
            continue;
        }
        let mut piece = Template {
            key: Some((c.clone(), g.clone(), i.clone().unwrap_or_default())),
            ..Template::default()
        };
        for t in out.iter().filter(|t| is_of(t)) {
            for (n, d) in t.designations.iter().enumerate() {
                if !d.is_empty() && !piece.designations.contains(d) {
                    piece.designations.push(d.clone());
                    piece
                        .descriptions
                        .push(t.descriptions.get(n).cloned().unwrap_or_default());
                    piece
                        .terminal_nrs
                        .push(t.terminal_nrs.get(n).cloned().unwrap_or_default());
                }
            }
        }
        let mut placed = false;
        let mut rebuilt = Vec::with_capacity(out.len());
        for t in out {
            if !is_of(&t) {
                rebuilt.push(t);
            } else if !placed {
                placed = true;
                rebuilt.push(piece.clone());
            }
        }
        out = rebuilt;
    }
    out
}

/// The named points of `t` as pins, each with its terminal number and description, within the pins one part
/// (`held` so far) and one file may have; the others are counted into `skipped`.
fn named_pins(t: &Template, held: &mut usize, notes: &mut Notes, skipped: &mut usize) -> Vec<PinOf> {
    let mut out = Vec::new();
    for (i, d) in t.designations.iter().enumerate() {
        if d.is_empty() {
            continue;
        }
        if notes.pins >= MAX_PINS_TOTAL || *held >= MAX_PINS {
            *skipped += 1;
            continue;
        }
        notes.pins += 1;
        *held += 1;
        let mut extra = Map::new();
        if let Some(n) = t.terminal_nrs.get(i).filter(|n| !n.is_empty()) {
            extra.insert("eplan.terminal_nr".into(), json!(n));
        }
        if let Some(n) = t.descriptions.get(i).filter(|n| !n.is_empty()) {
            extra.insert("eplan.description".into(), json!(n));
        }
        out.push((d.clone(), extra));
    }
    out
}

/// The terminal block a pin's `terminalNr` names, without a leading minus (doc 14 §5.2.1 rule 9): none where the file
/// gives none, only digits (a terminal's number, not a block) or the pin's own name.
fn block(pin: &PinOf) -> Option<&str> {
    let text = pin.1.get("eplan.terminal_nr")?.as_str()?;
    let text = text.strip_prefix('-').unwrap_or(text);
    (!text.bytes().all(|b| b.is_ascii_digit()) && text != pin.0).then_some(text)
}

/// `pin` named by its terminal block, a colon and its number (`X10:1`); as it is without a block.
fn with_block(mut pin: PinOf) -> PinOf {
    if let Some(block) = block(&pin) {
        pin.0 = format!("{block}:{}", pin.0);
    }
    pin
}

/// Whether a file's pin `pin` has the name of `point`, a minus written as a hyphen or as a minus sign.
fn named_as(pin: &PinOf, point: &PointOf) -> bool {
    pin.0.replace('\u{2212}', "-") == point.0
}

/// `pins` in the order of the points of their names, where every pin's name is a point of `points` (each point taken
/// once); else `None` (rule 9).
fn by_name(pins: &[PinOf], points: &[PointOf]) -> Option<Vec<usize>> {
    let mut used = vec![false; points.len()];
    let mut at = Vec::with_capacity(pins.len());
    for p in pins {
        let i = (0..points.len()).find(|&i| !used[i] && named_as(p, &points[i]))?;
        used[i] = true;
        at.push(i);
    }
    (!pins.is_empty()).then_some(at)
}

/// Whether binding `pins` to `points` would guess what a pin carries (rule 9): the points carry different potentials,
/// and the pins are not those points by name (of two alike, a supply's `+` and `+`, the file has one) and are fewer, or
/// one has the name of a point it does not stand on.
fn guessed(pins: &[PinOf], points: &[PointOf]) -> bool {
    if pins.is_empty() || points.iter().all(|p| p.1 == points[0].1) {
        return false;
    }
    match by_name(pins, points) {
        Some(at) => (0..at.iter().copied().max().unwrap_or(0))
            .any(|k| !at.contains(&k) && pins.iter().any(|p| named_as(p, &points[k]))),
        None => {
            pins.len() < points.len()
                || (pins.iter().zip(points))
                    .any(|(p, at)| !named_as(p, at) && points.iter().any(|q| named_as(p, q)))
        }
    }
}

/// The pins of the main variant's functions (its templates, or its schematic macro's functions; doc 14 §5.2.1 rules 4
/// to 10): one piece per function a row maps (§5.2.3 rule 2), the device connections and the pilot on the main piece. A
/// valve part's main piece is its valve, whose solenoids its coils reach (doc 07 §5.14 rule 4, as Parts draws them); a
/// cylinder part's type gives its sizes; the first variant's connection designations give the main piece's threads.
fn pins(
    article: &Article,
    templates: &[Template],
    fndefs: &FndefMap,
    notes: &mut Notes,
    member: &str,
    body: &mut Map<String, Value>,
) {
    let part = || ew_interop_api::Datum::from_file(article.attr("P_ARTICLE_PARTNR"));
    let templates = composed(templates, fndefs);
    let fluid_of = |t: &Template| {
        let (fndef, _, _) = fndefs.get(t.key.as_ref()?)?;
        (fndefs.fluid)(fndef)
    };
    let valve_part = (templates.iter()).any(|t| matches!(fluid_of(t), Some(FluidFn::Valve { .. })));
    // The pieces in order of first use, each with its pins; the device connections' and the pilots' pins apart.
    /// The pins of one piece: the definition, the part kind it makes, the pins with their extras.
    type Group = (String, Option<String>, Vec<PinOf>);
    let mut groups: Vec<Group> = Vec::new();
    let (mut device, mut device_defs, mut pilots) = (Vec::new(), Vec::new(), Vec::new());
    let mut said: Vec<String> = Vec::new();
    let mut not_mapped = |named: String, notes: &mut Notes| {
        // Said once per definition of a part.
        if !said.contains(&named) {
            notes.push(
                Code::imp(202),
                Severity::Warning,
                EplanSay::FnDefNotMapped {
                    definition: ew_interop_api::Datum::from_file(named.clone()),
                    part: part(),
                },
                Some(member),
                Some(article.line),
            );
            said.push(named);
        }
    };
    let (mut held, mut skipped) = (0usize, 0usize);
    let mut plc = false;
    for t in &templates {
        let category = t.key.as_ref().map(|k| k.0.as_str());
        let named = t
            .key
            .as_ref()
            .map_or_else(|| "none".to_owned(), |k| format!("{}.{}.{}", k.0, k.1, k.2));
        let found = named_pins(t, &mut held, notes, &mut skipped);
        if category.is_some_and(|c| DEVICE_CONNECTIONS.contains(&c)) {
            if !found.is_empty() {
                device_defs.push(named);
            }
            device.extend(found);
            continue;
        }
        if valve_part && category == Some(PILOT_CATEGORY) {
            pilots.extend(found);
            continue;
        }
        let coil = valve_part && category.is_some_and(|c| COIL_CATEGORIES.contains(&c));
        let (fndef, kind) = match t.key.as_ref().and_then(|k| fndefs.get(k)) {
            _ if coil => (starter::FN_VALVE_COIL.to_owned(), None),
            Some((f, k, _)) => (f.clone(), k.clone()),
            // A frame, a graphic part, a junction: nothing, and nothing said (rule 5.1).
            None if found.is_empty() => continue,
            None => {
                // A PLC part's channels are not read: one line says so for the part, not one for each definition.
                if category == Some(PLC_CATEGORY) {
                    plc = true;
                } else {
                    not_mapped(named, notes);
                }
                // A function whose EPLAN definition is not mapped: EW's generic black box.
                (starter::FN_BLACKBOX.to_owned(), None)
            }
        };
        // Each coil is a piece of its own. A function joins the piece of its definition while that has a point free for
        // each of its pins (doc 14 §5.2.3 rule 2: a file that names one point per function); a definition without points
        // (a box) has room for all.
        let room = |g: &Group| {
            let points = (fndefs.points)(&g.0).len();
            points == 0 || g.2.len() + found.len() <= points
        };
        let last = groups.iter().rposition(|g| g.0 == fndef);
        let slot = match last.filter(|&i| !coil && room(&groups[i])) {
            Some(i) => i,
            None => {
                groups.push((fndef, kind, Vec::new()));
                groups.len() - 1
            }
        };
        groups[slot].2.extend(found);
    }
    if plc {
        notes.push(
            Code::imp(202),
            Severity::Warning,
            EplanSay::PlcPartBox { part: part() },
            Some(member),
            Some(article.line),
        );
    }
    if skipped > 0 {
        notes.push(
            Code::LIMIT,
            Severity::Warning,
            EplanSay::PartPinsLimit {
                part: part(),
                skipped: skipped.into(),
            },
            Some(member),
            Some(article.line),
        );
    }
    // The main piece: a valve part's valve, as a valve made in Parts has it, else the first with pins, else the first
    // a row maps (one whose pins are its device connections).
    let mut main_at = (groups.iter())
        .position(|g| valve_part && matches!((fndefs.fluid)(&g.0), Some(FluidFn::Valve { .. })))
        .or_else(|| groups.iter().position(|g| !g.2.is_empty()))
        .or_else(|| {
            (groups.iter()).position(|g| g.0 != starter::FN_BLACKBOX && g.0 != starter::FN_VALVE_COIL)
        });
    // Whether the part's pins stand on two or more terminal blocks: a box then tells its pins apart by them.
    let several = {
        let mut blocks = (groups.iter().flat_map(|g| &g.2))
            .chain(&device)
            .chain(&pilots)
            .filter_map(block);
        blocks.next().is_some_and(|first| blocks.any(|b| b != first))
    };
    // The device connections and the pilot are the main piece's pins, each name once; a mark takes none: they are pins
    // of the part that no piece takes (rule 5.2). Without a main piece they are a black box's. A box of a part of
    // several blocks takes each name once a block: the pins of another block go last, so that every pin before them
    // keeps its index.
    let pilot_count = pilots.len();
    let mut loose: Vec<PinOf> = Vec::new();
    let mut other_blocks: Vec<PinOf> = Vec::new();
    match main_at {
        Some(n) if (fndefs.fluid)(&groups[n].0) == Some(FluidFn::Mark) => loose = device,
        Some(n) => {
            let apart = several && groups[n].0 == starter::FN_BLACKBOX;
            for p in device.into_iter().chain(pilots) {
                if !groups[n].2.iter().any(|q| q.0 == p.0) {
                    groups[n].2.push(p);
                } else if apart {
                    let mut taken = groups[n].2.iter().chain(&other_blocks);
                    if !taken.any(|q| q.0 == p.0 && block(q) == block(&p)) {
                        other_blocks.push(p);
                    }
                }
            }
        }
        None if !device.is_empty() => {
            for named in device_defs {
                not_mapped(named, notes);
            }
            groups.push((starter::FN_BLACKBOX.to_owned(), None, device));
            main_at = Some(groups.len() - 1);
        }
        None => {}
    }
    // A valve's solenoids are those of its function its coils reach, as Parts draws them (doc 07 §5.14 rule 4): a
    // function that names another count of solenoids or pilots gives way to the one variant that names as many
    // (monostable, bistable, piloted); without one the function stays and the notes say so (rule 7).
    let mut solenoids = Vec::new();
    if let Some(n) = main_at
        && let Some(FluidFn::Valve {
            solenoids: mut named,
            pilots: own_pilots,
            variants,
        }) = (fndefs.fluid)(&groups[n].0)
    {
        let coils = (groups.iter())
            .filter(|g| g.0 == starter::FN_VALVE_COIL && !g.2.is_empty())
            .count();
        if named.len() != coils || own_pilots != pilot_count {
            let mut fits = (variants.into_iter()).filter(|(_, s, p)| s.len() == coils && *p == pilot_count);
            match (fits.next(), fits.next()) {
                (Some((key, s, _)), None) => {
                    groups[n].0 = key;
                    named = s;
                }
                _ => notes.push(
                    Code::imp(202),
                    Severity::Warning,
                    EplanSay::ValveCoilsKept {
                        part: part(),
                        coils: coils.into(),
                        pilots: pilot_count.into(),
                    },
                    Some(member),
                    Some(article.line),
                ),
            }
        }
        solenoids = named.into_iter().take(coils).collect();
    }
    // A cylinder's sizes from its type, else (no type) its part number, as Parts reads them (doc 07 §5.14.3).
    let mut fluid = Map::new();
    let ty = Some(article.attr("P_ARTICLE_TYPENR"))
        .filter(|t| !t.trim().is_empty())
        .unwrap_or_else(|| article.attr("P_ARTICLE_PARTNR"));
    if let Some(g) = main_at.map(|n| &groups[n])
        && (fndefs.fluid)(&g.0) == Some(FluidFn::Cylinder)
        && let Some((piston, stroke)) = ew_interop_api::ew_schema::CylinderData::sizes_of_type(ty)
    {
        let nm = |mm: u32| i64::from(mm) * 1_000_000;
        fluid.insert(
            "cylinder".into(),
            json!({"piston": nm(piston), "stroke": nm(stroke)}),
        );
    }
    // Pins go to the points of their name, else natural order within a piece when its designations are numbered
    // ("1", "2", "10"); lettered pins (L, N, PE, +, −) keep the file's order (rule 9). An entry binds its pins to the
    // points by position: a point the file leaves unnamed before a named one becomes a pin named as the function
    // definition names it (after the threads, which go to the ports the file names), so each pin stands on its point.
    // Where that would guess what a pin carries, the piece is a black box of its pins.
    let mut gaps: Vec<Vec<(usize, String)>> = vec![Vec::new(); groups.len()];
    for ((fndef, _, group), gap) in groups.iter_mut().zip(&mut gaps) {
        let mut points = (fndefs.points)(fndef);
        if guessed(group, &points) {
            let pins: Vec<&str> = group.iter().map(|(d, _)| d.as_str()).collect();
            notes.push(
                Code::imp(202),
                Severity::Warning,
                EplanSay::PinsNotKnown {
                    part: part(),
                    pins: ew_interop_api::Datum::from_file(pins.join(", ")),
                },
                Some(member),
                Some(article.line),
            );
            starter::FN_BLACKBOX.clone_into(fndef);
            points.clear();
        }
        match by_name(group, &points) {
            Some(at) => {
                let mut order: Vec<(usize, PinOf)> = at.into_iter().zip(std::mem::take(group)).collect();
                order.sort_by_key(|(i, _)| *i);
                let last = order.last().map_or(0, |(i, _)| *i);
                *gap = (0..last)
                    .filter(|k| !order.iter().any(|(i, _)| i == k))
                    .map(|k| (k, points[k].0.clone()))
                    .collect();
                *group = order.into_iter().map(|(_, p)| p).collect();
            }
            None if group.iter().all(|(d, _)| d.chars().any(|c| c.is_ascii_digit())) => {
                group.sort_by(|a, b| ew_mltext::natural_cmp(&a.0, &b.0));
            }
            None => {}
        }
    }
    // The threads of a drawn fluid piece's ports, one line per port of the main piece in that order, where the lines
    // are exactly as many (rule 10).
    let mut lines = article
        .variants
        .first()
        .map(|v| v.connections.clone())
        .unwrap_or_default();
    while lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    if let Some(g) = main_at.map(|n| &groups[n])
        && !matches!((fndefs.fluid)(&g.0), None | Some(FluidFn::Mark))
        && !lines.is_empty()
        && lines.len() == g.2.len()
    {
        let ports: Vec<Value> = (g.2.iter().zip(&lines))
            .filter(|(_, l)| !l.is_empty())
            .map(|((d, _), l)| json!({"designation": d, "thread": l}))
            .collect();
        if !ports.is_empty() {
            fluid.insert("ports".into(), Value::Array(ports));
        }
    }
    for ((_, _, group), gap) in groups.iter_mut().zip(gaps) {
        for (k, name) in gap {
            group.insert(k, (name, Map::new()));
        }
    }
    let mut cps = Vec::new();
    let mut template = Vec::new();
    let mut kind = None;
    let mut main_entry = None;
    for (n, (fndef, k, group)) in groups.into_iter().enumerate() {
        // A piece without pins is none, unless it is the main piece that takes none (a mark).
        if group.is_empty() && !(Some(n) == main_at && (fndefs.fluid)(&fndef) == Some(FluidFn::Mark)) {
            continue;
        }
        if kind.is_none() {
            kind = k;
        }
        // A box of a part of several terminal blocks names each pin by its block, put in front after the sort above,
        // which is by the number alone: each pin keeps its index, so that an update leaves every wire on its terminal.
        let boxed = several && fndef == starter::FN_BLACKBOX;
        let mut indices = Vec::new();
        for pin in group {
            let (designation, extra) = if boxed { with_block(pin) } else { pin };
            indices.push(cps.len());
            cps.push(cp(cps.len(), designation, extra));
        }
        let mut f = Map::new();
        f.insert("fndef".into(), builtin(&fndef));
        if Some(n) == main_at {
            f.insert("main".into(), json!(true));
            main_entry = Some(template.len());
        }
        f.insert("cps".into(), json!(indices));
        template.push(Value::Object(f));
    }
    // The pins no piece takes (a sensor's wires, rule 8), after the pieces', and what to do with them (EW-IMP-210).
    if !loose.is_empty() {
        let pins: Vec<&str> = loose.iter().map(|(d, _)| d.as_str()).collect();
        notes.push(
            Code::imp(210),
            Severity::Info,
            EplanSay::SensorMarkOnly {
                part: part(),
                pins: ew_interop_api::Datum::from_file(pins.join(", ")),
            },
            Some(member),
            Some(article.line),
        );
    }
    for (designation, extra) in loose {
        cps.push(cp(cps.len(), designation, extra));
    }
    for pin in other_blocks {
        let (designation, extra) = with_block(pin);
        if let Some(of_main) = main_entry.and_then(|e| template[e]["cps"].as_array_mut()) {
            of_main.push(json!(cps.len()));
        }
        cps.push(cp(cps.len(), designation, extra));
    }
    if template.is_empty() {
        return;
    }
    if !solenoids.is_empty() {
        fluid.insert("solenoids".into(), json!(solenoids));
    }
    if !fluid.is_empty() {
        body.insert("sections".into(), json!({"fluid": fluid}));
    }
    body.insert("cp_pattern".into(), Value::Array(cps));
    body.insert("function_template".into(), Value::Array(template));
    if let Some(k) = kind.filter(|k| k != "device") {
        body.insert("kind".into(), json!(k));
    }
}

/// One pin of the CP pattern at `idx`.
fn cp(idx: usize, designation: String, extra: Map<String, Value>) -> Value {
    let mut cp = Map::new();
    cp.insert("idx".into(), json!(idx));
    cp.insert("designation".into(), json!(designation));
    cp.extend(extra);
    Value::Object(cp)
}

/// A tube's colour from a connection's designation, where it is a colour code of EW (BU, GNYE), in any letter case.
fn colour(text: &str) -> Option<Value> {
    use ew_interop_api::ew_schema::IecColour;
    let text = &text.to_ascii_uppercase();
    let iec = |s: &str| s.parse::<IecColour>().is_ok().then(|| s.to_owned());
    match text.len() {
        _ if !text.is_ascii() => None,
        2 => Some(json!([iec(text)?])),
        4 => Some(json!([iec(&text[..2])?, iec(&text[2..])?])),
        _ => None,
    }
}

/// What a part's schematic macro gave (doc 14 §5.2.1 rule 3).
enum MacroRead {
    /// Its functions, and whether they are of its fluid variant (else of its first).
    Found(Vec<Template>, bool),
    /// The archive does not hold it.
    Absent,
    /// It is above a limit, no XML, of another PXF version or without a function.
    Unreadable,
}

/// The schematic macros of an EDZ: the members kept to be read, by name, and the names of those above the member
/// limit; each macro's functions once read, and the members a part named.
#[derive(Default)]
struct Macros {
    members: Vec<(String, Vec<u8>)>,
    over: Vec<String>,
    read: BTreeMap<usize, Option<(Vec<Template>, bool)>>,
    named: Vec<String>,
}

impl Macros {
    /// Whether member `name` may be a schematic macro.
    fn is_macro(name: &str) -> bool {
        let lower = name.to_ascii_lowercase();
        lower.ends_with(".ems") || lower.ends_with(".ema")
    }

    /// The macro `path` names (after `$(MD_MACROS)\`, `\` as `/`, letter case ignored): its file name without folders,
    /// and what it gave.
    fn functions(&mut self, path: &str) -> (String, MacroRead) {
        let path = path.replace('\\', "/");
        let path = path
            .get(..13)
            .filter(|p| p.eq_ignore_ascii_case("$(MD_MACROS)/"))
            .map_or(path.as_str(), |_| &path[13..]);
        let file = path.rsplit('/').next().unwrap_or(path).to_owned();
        let wanted = format!("/{}", path.to_ascii_lowercase());
        let is = |m: &str| {
            let m = format!("/{}", m.to_ascii_lowercase());
            m.ends_with(&wanted)
        };
        let Some(at) = self.members.iter().position(|(m, _)| is(m)) else {
            let over = self.over.iter().find(|m| is(m)).cloned();
            return match over {
                Some(m) => {
                    self.named.push(m);
                    (file, MacroRead::Unreadable)
                }
                None => (file, MacroRead::Absent),
            };
        };
        self.named.push(self.members[at].0.clone());
        let data = &self.members[at].1;
        let functions = self.read.entry(at).or_insert_with(|| {
            crate::text(data)
                .ok()
                .and_then(|t| crate::macro_fns::functions(&t))
        });
        match functions {
            Some((t, fluid)) => (file, MacroRead::Found(t.clone(), *fluid)),
            None => (file, MacroRead::Unreadable),
        }
    }
}

/// One article as a draft, or `None` when it has no part number or no manufacturer (the placer rejects it).
fn draft(
    article: &Article,
    fndefs: &FndefMap,
    unit: &Unit,
    notes: &mut Notes,
    member: &str,
    sources: &[String],
    macros: &mut Macros,
) -> PartDraft {
    let mut body = Map::new();
    let at = Some(article.line);
    let pn = article.attr("P_ARTICLE_PARTNR");
    let valid = |what: ew_interop_api::PartIdent, v: &str, notes: &mut Notes| -> Option<Value> {
        if v.is_empty() {
            return None;
        }
        if Ident::from_input(v).is_err() {
            notes.push(
                Code::MALFORMED_ITEM,
                Severity::Warning,
                EplanSay::PartIdentNotValid {
                    ident: what,
                    value: ew_interop_api::Datum::from_file(v),
                    part: ew_interop_api::Datum::from_file(pn),
                },
                Some(member),
                at,
            );
            return None;
        }
        Some(json!(v))
    };
    if let Some(v) = valid(
        ew_interop_api::PartIdent::TypeNumber,
        article.attr("P_ARTICLE_TYPENR"),
        notes,
    ) {
        body.insert("type_designation".into(), v);
    }
    if let Some(v) = valid(
        ew_interop_api::PartIdent::OrderNumber,
        article.attr("P_ARTICLE_ORDERNR"),
        notes,
    ) {
        body.insert("order_number".into(), v);
    }
    // The description: the first and the second line of the article, per language.
    let (l1, n1, b1) = ml_text(article.attr("P_ARTICLE_DESCR1"));
    let (l2, n2, b2) = ml_text(article.attr("P_ARTICLE_DESCR2"));
    for lang in b1.iter().chain(&b2) {
        notes.push(
            Code::MALFORMED_ITEM,
            Severity::Warning,
            EplanSay::PartDescriptionLanguage {
                value: ew_interop_api::Datum::from_file(lang),
                part: ew_interop_api::Datum::from_file(pn),
            },
            Some(member),
            at,
        );
    }
    if !l1.is_empty() || !l2.is_empty() {
        // A line without languages goes with every language of the other.
        let mut langs = Map::new();
        for tag in l1.keys().chain(l2.keys()) {
            let joined = [l1.get(tag).or(n1.as_ref()), l2.get(tag).or(n2.as_ref())]
                .into_iter()
                .flatten()
                .cloned()
                .collect::<Vec<_>>()
                .join(", ");
            langs.insert(tag.clone(), json!(joined));
        }
        body.insert("description".into(), Value::Object(langs));
    } else if let Some(text) = [n1, n2].into_iter().flatten().reduce(|a, b| format!("{a}, {b}")) {
        body.insert("description".into(), json!(text));
    }
    // The size, in the file's unit; a size of 0 is none given (a part file writes 0 where it has none).
    let mut mech = Map::new();
    for (attr, member_name) in [
        ("P_ARTICLE_WIDTH", ew_interop_api::Dimension::Width),
        ("P_ARTICLE_HEIGHT", ew_interop_api::Dimension::Height),
        ("P_ARTICLE_DEPTH", ew_interop_api::Dimension::Depth),
    ] {
        let v = article.attr(attr);
        if v.is_empty() {
            continue;
        }
        match to_nm(v, unit.per_unit) {
            Some(0) => {}
            Some(nm) => {
                mech.insert(ew_interop_api::Word::stored(member_name).into(), json!(nm));
            }
            None => notes.push(
                Code::MALFORMED_ITEM,
                Severity::Warning,
                EplanSay::PartLengthBad {
                    dimension: member_name,
                    value: ew_interop_api::Datum::from_file(v),
                    part: ew_interop_api::Datum::from_file(pn),
                },
                Some(member),
                at,
            ),
        }
    }
    if !mech.is_empty() {
        body.insert("mech".into(), Value::Object(mech));
    }
    let own = article
        .variants
        .first()
        .map_or(&[][..], |v| v.templates.as_slice());
    match article.attr("P_ARTICLE_PRODUCTSUBGROUP") {
        // A tube and a fitting by their product subgroup: no piece, no pin (doc 14 §5.2.1 rule 1).
        "82" | "217" => {
            body.insert("kind".into(), json!("tube"));
            let named: Vec<&String> = (own.iter())
                .filter(|t| t.key.as_ref().is_some_and(|k| k.0 == "4"))
                .flat_map(|t| &t.designations)
                .collect();
            if let Some(c) = named.iter().find_map(|d| colour(d)) {
                body.insert("sections".into(), json!({"fluid": {"tube": {"colour": c}}}));
            } else if let Some(word) = named.iter().find(|d| d.contains(char::is_alphabetic)) {
                // A connection's number is no colour; a word is one that EW does not know.
                notes.push(
                    Code::MALFORMED_ITEM,
                    Severity::Warning,
                    EplanSay::TubeColour {
                        value: ew_interop_api::Datum::from_file(word.as_str()),
                        part: ew_interop_api::Datum::from_file(pn),
                    },
                    Some(member),
                    at,
                );
            }
        }
        "126" => {
            body.insert("kind".into(), json!("accessory"));
            body.insert("sections".into(), json!({"fluid": {"fitting": {}}}));
        }
        _ => {
            let named = article.attr("P_ARTICLE_GROUPSYMBOLMACRO");
            // A part with templates never reads its macro (rule 2).
            let read = (own.is_empty() && !named.is_empty()).then(|| macros.functions(named));
            if let Some((file, what)) = &read {
                let (part, macro_file) = (
                    ew_interop_api::Datum::from_file(pn),
                    ew_interop_api::Datum::from_file(file),
                );
                let (code, severity, say) = match what {
                    MacroRead::Found(_, true) => {
                        (208, Severity::Info, EplanSay::MacroRead { part, macro_file })
                    }
                    MacroRead::Found(_, false) => (
                        208,
                        Severity::Info,
                        EplanSay::MacroReadNotFluid { part, macro_file },
                    ),
                    MacroRead::Absent => (209, Severity::Warning, EplanSay::MacroAbsent { part, macro_file }),
                    MacroRead::Unreadable => (
                        209,
                        Severity::Warning,
                        EplanSay::MacroUnreadable { part, macro_file },
                    ),
                };
                notes.push(Code::imp(code), severity, say, Some(member), at);
            }
            let templates = match &read {
                Some((_, MacroRead::Found(t, _))) => t.as_slice(),
                _ => own,
            };
            pins(article, templates, fndefs, notes, member, &mut body);
        }
    }
    // Free properties, keyed by name composed (NFC), so that a name written with its accent as a character of its own
    // is the composed one's; a repeated name keeps its last value.
    let mut free: BTreeMap<String, &str> = BTreeMap::new();
    for (k, v) in &article.free {
        let k = k.trim();
        let key = Ident::from_input(k);
        if key.is_err() {
            notes.push(
                Code::MALFORMED_ITEM,
                Severity::Warning,
                EplanSay::PartFreePropertyName {
                    name: ew_interop_api::Datum::from_file(k),
                    part: ew_interop_api::Datum::from_file(pn),
                },
                Some(member),
                at,
            );
        } else if let Ok(key) = key
            && free.insert(key.as_str().to_owned(), v.trim()).is_some()
        {
            notes.push(
                Code::DROPPED_BY_DESIGN,
                Severity::Info,
                EplanSay::PartFreePropertyTwice {
                    name: ew_interop_api::Datum::from_file(k),
                    part: ew_interop_api::Datum::from_file(pn),
                },
                Some(member),
                at,
            );
        }
    }
    if !free.is_empty() {
        let mut props: Vec<(&String, &&str)> = free.iter().collect();
        props.sort_by(|a, b| Ident::from_input(a.0).ok().cmp(&Ident::from_input(b.0).ok()));
        body.insert(
            "free_props".into(),
            Value::Array(
                props
                    .into_iter()
                    .map(|(k, v)| json!({"key": k, "value": v}))
                    .collect(),
            ),
        );
    }
    // What the part model has no member for yet stays in `extra` under the importer's own names.
    if !article.accessories.is_empty() {
        body.insert(
            "eplan.accessories".into(),
            Value::Array(
                article
                    .accessories
                    .iter()
                    .map(|(m, p, q)| json!({"manufacturer": m, "part_number": p, "qty": q}))
                    .collect(),
            ),
        );
    }
    if article.variants.len() > 1 {
        body.insert(
            "eplan.variants".into(),
            Value::Array(
                article
                    .variants
                    .iter()
                    .skip(1)
                    .map(|v| {
                        let pins: Vec<&str> = v
                            .templates
                            .iter()
                            .flat_map(|t| t.designations.iter().map(String::as_str))
                            .filter(|d| !d.is_empty())
                            .collect();
                        json!({"name": v.name, "pins": pins})
                    })
                    .collect(),
            ),
        );
        notes.push(
            Code::DROPPED_BY_DESIGN,
            Severity::Info,
            EplanSay::PartVariants {
                part: ew_interop_api::Datum::from_file(pn),
                count: article.variants.len().into(),
            },
            Some(member),
            at,
        );
    }
    if article.drilling > 0 {
        notes.push(
            Code::DROPPED_BY_DESIGN,
            Severity::Info,
            EplanSay::PartDrilling {
                part: ew_interop_api::Datum::from_file(pn),
                count: article.drilling.into(),
            },
            Some(member),
            at,
        );
    }
    let mut meta = Map::new();
    meta.insert("licence".into(), json!("LicenseRef-vendor-terms"));
    meta.insert("foreign_terms".into(), json!(true));
    let code = article.attr("P_ARTICLE_MANUFACTURER");
    let number = bare_number(pn, article.attr("P_ARTICLE_ORDERNR"), code);
    PartDraft {
        line: article.line,
        part_number: number.to_owned(),
        manufacturer: code.to_owned(),
        known_as: (number != pn).then(|| (code.to_owned(), pn.to_owned())),
        body,
        meta,
        sources: sources.to_vec(),
    }
}

// -------------------------------------------------------------------------------------------------------------------
// The entry point

/// What a read of an EDZ or a parts XML gives.
#[derive(Clone, PartialEq, Debug)]
pub struct PartsRead {
    /// The detected format: `edz-7z`, `edz-zip`, `parts-xml` or `part-xml`.
    pub format: &'static str,
    /// One draft per part, in file order.
    pub drafts: Vec<PartDraft>,
    /// The document files of an EDZ the drafts name (`documents` in their bodies), each once.
    pub files: Vec<SourceFile>,
    /// What the read found (EW-IMP-202 to -205 and the parts' own notes), at most 1,000 and the line that counts the
    /// rest.
    pub entries: Vec<ReportEntry>,
    /// The findings the cap left out, per code.
    pub suppressed: BTreeMap<Code, u32>,
}

fn hex(sha: [u8; 32]) -> String {
    use std::fmt::Write as _;
    sha.iter().fold(String::with_capacity(64), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}

/// The error of an archive or a text of the old readers, as the contract's.
fn refusal(key: &str) -> ImportError {
    if let Some((what, value)) = crate::limit_of(key) {
        return limit(what, value);
    }
    match key {
        "eplan-archive-method" => ImportError::unsupported(RefuseSay::EplanArchiveMethod),
        "eplan-binary-unsupported" => ImportError::malformed(RefuseSay::EplanBinaryPart, None),
        _ => ImportError::malformed(RefuseSay::EplanArchiveDamaged, None),
    }
}

/// Whether `bytes` are an EDZ package (a 7-Zip or ZIP archive, told by the content as [`read_parts`] tells it),
/// whatever the file is called: the Data Portal terms notice (EW-IMP-201) belongs to it.
pub fn is_edz(bytes: &[u8]) -> bool {
    bytes.starts_with(b"7z\xbc\xaf\x27\x1c") || bytes.starts_with(b"PK")
}

/// Reads the parts of an EDZ (7-Zip or ZIP), an EPLAN parts XML (`partsmanagement`) or a bare part XML, into drafts
/// (doc 14 §5.2, §5.3). The format is told by the content: the 7-Zip signature, a ZIP's `PK`, else XML. An EDZ's
/// `*.part.xml` members are read, and its PDF, PNG and JPEG members, told by content, come as the parts' documents
/// ([`PartsRead::files`]); the others are counted by their endings (EW-IMP-204 for `.e3d` 3D models). A ZIP
/// container is EW-IMP-203, a length unit other than mm EW-IMP-205 (every length is converted to nm), a function
/// definition the table does not map EW-IMP-202. A draft has the maker's name where the file has the record of its
/// short code (an EDZ's `*.manufacturer.xml`, a `partsmanagement`'s `address`) and the number without that code; what
/// the file wrote is its [`PartDraft::known_as`].
///
/// # Errors
///
/// [`ImportError::LimitExceeded`] over a limit of `limits` or of the archive reader (the EDZ at most 128 MiB, a part
/// file in it at most 4 MiB, 256 MiB unpacked, of a ZIP counting only what is read; a document above the limit of its
/// format is left out, not refused; a parts XML or a part XML on its own has the input limit of `limits`);
/// [`ImportError::Malformed`] for a damaged archive, XML that does not parse, a DOCTYPE, an archive without part data or
/// a file of another kind; [`ImportError::Unsupported`] for an encrypted archive or a `length-unit` this reader does not
/// know.
pub fn read_parts(input: &ImportInput, fndefs: &FndefMap, limits: &Limits) -> Result<PartsRead, ImportError> {
    let bytes = input.bytes();
    if bytes.len() as u64 > limits.max_input_bytes {
        return Err(limit(
            ew_interop_api::LimitWhat::InputSize,
            limits.max_input_bytes,
        ));
    }
    let mut notes = Notes {
        file: input.name().to_owned(),
        entries: Vec::new(),
        suppressed: BTreeMap::new(),
        pins: 0,
    };
    let sha = hex(input.sha256());
    let zip = bytes.starts_with(b"PK");
    let part_file = |n: &str| n.to_ascii_lowercase().ends_with(".part.xml");
    let maker_file = |n: &str| n.to_ascii_lowercase().ends_with(".manufacturer.xml");
    let mut macros = Macros::default();
    // The makers' names by their short codes in small letters.
    let mut makers: BTreeMap<String, String> = BTreeMap::new();
    // The members a part may name as its schematic macro are kept as long as the member limit allows (rule 3).
    // The members not read, by name; and the document members, for the parts to take.
    let mut unread: Vec<String> = Vec::new();
    let (mut documents, mut too_large) = (Vec::new(), Vec::new());
    let (members, format): (Vec<(String, String)>, &'static str) = if is_edz(bytes) {
        let read = archive::read_matching(bytes, archive::PART_CAPS, &|n, size| {
            part_file(n) || ((Macros::is_macro(n) || maker_file(n)) && size <= crate::MAX_FILE)
        })
        .map_err(|e| match e {
            crate::ReadError::Key(k) => refusal(&k),
            crate::ReadError::Refused(e) => e,
        })?;
        (documents, too_large) = (read.documents, read.too_large);
        let (files, skipped) = (read.files, read.skipped);
        let (files, kept): (Vec<_>, Vec<_>) = files.into_iter().partition(|(n, _)| part_file(n));
        let (records, kept): (Vec<_>, Vec<_>) = kept.into_iter().partition(|(n, _)| maker_file(n));
        macros.members = kept;
        for (name, data) in &records {
            // A record that does not read costs the maker's name, never the parts.
            let read = crate::text(data).is_ok_and(|text| {
                let on = |item| {
                    if let Item::Maker(code, name) = item {
                        makers.insert(code.to_lowercase(), name);
                    }
                    Ok(())
                };
                stream(&text, limits, on).is_ok()
            });
            if !read {
                unread.push(name.clone());
            }
        }
        macros.over = (skipped.iter())
            .filter(|n| Macros::is_macro(n))
            .cloned()
            .collect();
        if zip {
            notes.push(Code::imp(203), Severity::Info, EplanSay::EdzIsZip, None, None);
        }
        let is_model = |n: &&String| n.to_ascii_lowercase().ends_with(".e3d");
        let models = skipped.iter().filter(is_model).count();
        if models > 0 {
            notes.push(
                Code::imp(204),
                Severity::Info,
                EplanSay::EdzModelsIgnored { count: models.into() },
                None,
                None,
            );
        }
        unread.extend(skipped.iter().filter(|n| !is_model(n)).cloned());
        if files.is_empty() {
            return Err(ImportError::malformed(RefuseSay::EplanNoPartData, None));
        }
        let mut members = Vec::new();
        for (name, data) in files {
            members.push((name, crate::text(&data).map_err(|k| refusal(&k))?.into_owned()));
        }
        (members, if zip { "edz-zip" } else { "edz-7z" })
    } else {
        let text = crate::text(bytes).map_err(|k| refusal(&k))?;
        let text = text.trim_start_matches('\u{feff}').to_owned();
        (vec![(String::new(), text)], "parts-xml")
    };
    let sources = vec![
        format!(
            "eplan.{}:{}",
            if format.starts_with("edz") {
                "edz"
            } else {
                "parts-xml"
            },
            input.name()
        ),
        format!("sha256:{sha}"),
    ];
    let mut drafts = Vec::new();
    // What tells whose document a member is, one for each draft.
    let mut named: Vec<documents::Named> = Vec::new();
    let mut management = false;
    for (name, text) in &members {
        let member = (!name.is_empty()).then_some(name.as_str());
        let mut unit = Unit { per_unit: 1_000_000 };
        let before = drafts.len();
        // A part is told by its line, so the lines of each member count on from those before it.
        let base = drafts.iter().map(|d: &PartDraft| d.line).max().unwrap_or(0);
        stream(text, limits, |item| {
            match item {
                Item::Management(u) => {
                    management = true;
                    unit.per_unit = unit_nm(&u).ok_or_else(|| {
                        ImportError::unsupported(RefuseSay::EplanUnknownUnit {
                            unit: ew_interop_api::Datum::from_file(u.trim()),
                        })
                    })?;
                    if unit.per_unit != 1_000_000 {
                        notes.push(
                            Code::imp(205),
                            Severity::Info,
                            EplanSay::LengthUnitConverted {
                                file_unit: ew_interop_api::Datum::from_file(u.trim()),
                            },
                            member,
                            None,
                        );
                    }
                }
                Item::Maker(code, name) => {
                    makers.insert(code.to_lowercase(), name);
                }
                Item::Part(mut a) => {
                    a.line = a.line.saturating_add(base);
                    let member = member.unwrap_or("");
                    drafts.push(draft(
                        &a,
                        fndefs,
                        &unit,
                        &mut notes,
                        member,
                        &sources,
                        &mut macros,
                    ));
                    let values = a.attrs.values().chain(a.free.iter().map(|(_, v)| v));
                    named.push(documents::Named::of(
                        (a.line, member, a.attr("P_ARTICLE_PARTNR")),
                        values.map(String::as_str),
                        a.attr("P_ARTICLE_PICTUREFILE"),
                    ));
                }
            }
            Ok(())
        })?;
        if drafts.len() == before {
            return Err(ImportError::malformed(
                match member {
                    Some(m) => RefuseSay::EplanMemberNoPart {
                        member: ew_interop_api::Datum::from_file(m),
                    },
                    None => RefuseSay::EplanFileNoPart,
                },
                None,
            ));
        }
    }
    // A parts XML may name its makers after its parts, so their names go in at the end.
    for d in &mut drafts {
        if let Some(name) = makers.get(&d.manufacturer.trim().to_lowercase())
            && *name != d.manufacturer
        {
            let code = std::mem::replace(&mut d.manufacturer, name.clone());
            d.known_as.get_or_insert_with(|| (code, d.part_number.clone()));
        }
    }
    // The members not read: those never kept and the macros kept that no part named; a macro named but above the
    // member limit is said by its part (EW-IMP-209).
    let used = |m: &String| macros.named.contains(m);
    unread.retain(|m| !used(m));
    let unused = macros.members.iter().map(|(m, _)| m).filter(|m| !used(m));
    unread.extend(unused.cloned());
    let files = documents::attach(&mut drafts, &named, documents, too_large, &mut unread, &mut notes);
    documents::not_read(&unread, &mut notes);
    let format = if format == "parts-xml" && !management {
        "part-xml"
    } else {
        format
    };
    Ok(PartsRead {
        format,
        drafts,
        files,
        entries: crate::with_not_listed(notes.entries, &notes.suppressed, input.name()),
        suppressed: notes.suppressed,
    })
}
