// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The clipboard below the shell: [`Session::copy_fragment`] writes a
//! selection as a project fragment, [`parse_fragment`] reads clipboard text back into the parameters of `edit.paste`,
//! and [`Session::tag_list`] gives the "Copy tag list" text.
//!
//! **The format** (`#ew-fragment v1`, the project-fragment format of architecture §5.5). UTF-8 text, LF line ends, a
//! final LF: line 1 `#ew-fragment v1`; line 2 the header `{"$fragment": {"format", "project", "grid": [num, den],
//! "page_kind", "anchor": [x, y], "ghost": [[x0, y0, x1, y1], …], "free"?: [i, …]}}` (`free`: the indices of the ghost
//! rectangles of free texts and graphics, which may lie outside the drawing area); then one canonical record line per record, one
//! `{"$lib": <libdoc>}` line per library copy, one `{"$node": {"id", "aspect", "path", "aliases"}}` line per
//! structure node and one `{"$name": {"id", "name"}}` line per record outside the copy that a copied record names (a
//! coil a copied channel is bound to, a parent, a bus network), by the words this project names it with: a paste into
//! another project, where the ID names nothing, says by them what the copy left unbound. The record kinds a fragment carries are devices, functions, representations, connections,
//! junctions, PLC channels, potential definitions, medium definitions and the media they name, device links, page items
//! and structure boxes: a copied module's channels and the device links between copied devices come with them
//! ([`carried_with`]). Another application sees JSON Lines after one
//! comment line (FR-UI-040).
//! Within v1 the `$fragment` header is open (a member this version does not know is ignored, room for later minor
//! additions such as macros), while a `$node` line's members are closed (`id`, `aspect`, `path`,
//! `aliases`; any other is refused), and so are a `$name` line's (`id`, `name`).
//!
//! **Order** (machine text is not ordered by UUID): records by (kind rank, position,
//! ID): a representation's insertion point (x, then y), a junction's point, a function's and a device's first copied
//! representation, a connection's and a potential definition's end, a page item's anchor point (a graphic's first
//! point, a text's or marker's `at`), a structure box's first outline vertex; library copies by (kind, part number or
//! key, ID); nodes by (aspect, path, ID). `edit.paste` hands its new IDs out in the order of the records' own IDs, so
//! the copy derives what the original derives (its main representations); the online numbering numbers the copies by
//! the place of their main representations, not by ID.
//!
//! **What a copy drops**: an import lineage (`source_ref`: a pasted record is new, not imported), a
//! PLC station aspect (its configuration project is not copied; the station's own module stays with its settings, and
//! the paste is a station again by normaliser N0, which joins it to the project's configuration project), an assembly
//! cover outside the copy and a junction's sequence entries outside the copy. A paste clears the cable cores and
//! bus-line cables that stay on the fragment's connections. What a person is told of is listed in
//! [`CopiedFragment::skipped`]: a cable's symbol (`cable`), a bond and a bridge drawn on no page at copied terminals, an
//! image (`image`: its asset is not in the fragment), a page item of a kind this version does not know (`page_item`) and
//! a wire marker that keeps none of its copied connections (`wire_marker`). The fragment's records keep their source
//! IDs; it is data, not machine text, so the shell's ID alias does not apply to it.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use ew_commands::commands::{PASTE_KINDS, PASTE_MAX_RECORDS, named_copies, named_outside};
use ew_derive::{PageOrder, PageRef, Q};
use ew_format::{MIGRATIONS, Migration, Migrations, drop_part_contacts, rehash_migrated_copy};
use ew_ids::{Id, Uuid};
use ew_model::EndpointKey;
use ew_schema::{
    Connection, ConnectionKind, Device, Endpoint, Function, GraphicShape, Junction, Kind, LibDocument,
    Medium, MediumDef, Page, PageItem, PageItemKind, PotentialDef, Record, Representation, Slot,
    StructureAssignment, StructureBox, StructureNode,
};
use serde_json::{Value, json};

use crate::Session;

/// The first line of every fragment.
pub const FRAGMENT_HEADER: &str = "#ew-fragment v1";

/// The largest fragment text [`parse_fragment`] reads, in bytes.
pub const FRAGMENT_MAX_BYTES: usize = 4 << 20;

/// The longest line of a fragment, in bytes.
pub const FRAGMENT_MAX_LINE: usize = 1 << 20;

/// The deepest nesting of arrays and objects in a fragment line.
pub const FRAGMENT_MAX_DEPTH: usize = 64;

/// A selection written as a fragment.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CopiedFragment {
    /// The fragment text.
    pub text: String,
    /// How many records it holds.
    pub records: usize,
    /// What a paste of it carries, as the paste's label says it: its symbols, wires and other items
    /// ([`ParsedFragment::counts`]).
    pub counts: (usize, usize, usize),
    /// How many library copies it holds.
    pub copies: usize,
    /// How many selected connections were dropped because an end lies outside the copy.
    pub dropped_connections: usize,
    /// What was reached but not copied, by kind (`bond`, `bridge`, `cable`, `image`, `page_item`, `wire_marker`), in
    /// name order.
    pub skipped: Vec<(String, usize)>,
}

/// Why a selection is not copied.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CopyError {
    /// Nothing copyable is selected: no representation, page item or structure box.
    Empty,
    /// The selection spans several pages.
    NotOnePage,
    /// The selection is generated content (the IDs name no stored record).
    Generated,
}

impl fmt::Display for CopyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            CopyError::Empty => "nothing copyable is selected",
            CopyError::NotOnePage => "the selection spans several pages; copy from one page",
            CopyError::Generated => "generated content is not copied",
        })
    }
}

/// Clipboard text read as a fragment.
#[derive(Clone, PartialEq, Debug)]
pub struct ParsedFragment {
    /// The `fragment` member of `edit.paste`: `{"format", "project", "grid", "page_kind", "anchor", "records",
    /// "copies", "nodes"}`, records, copies and nodes as read.
    pub params: Value,
    /// How many records it holds.
    pub records: usize,
    /// The source page's connection grid `(num, den)`.
    pub grid: (i64, i64),
    /// The anchor point in the source page's nm (`(0, 0)` where the header gives none).
    pub anchor: (i64, i64),
    /// The ghost rectangles relative to the anchor, `[x0, y0, x1, y1]` in nm.
    pub ghost: Vec<[i64; 4]>,
    /// The indices of the ghost rectangles that are free texts and graphics, which may lie outside the drawing area
    /// (the header's `free`, doc 05 §12; empty for a fragment without it).
    pub free: Vec<usize>,
}

/// Which of a paste's counts a record of the kind `kind` (its word) adds to: the symbols (representations), the wires
/// (connections) or the other items (texts, graphics and boxes); `None` for the records behind them (devices,
/// functions, junctions).
fn paste_count(kind: &str) -> Option<usize> {
    match kind {
        "representation" => Some(0),
        "connection" => Some(1),
        "page_item" | "structure_box" => Some(2),
        _ => None,
    }
}

/// The counts of a paste ([`paste_count`]) over the kinds of `records`.
fn paste_counts_of<'a>(kinds: impl Iterator<Item = &'a str>) -> (usize, usize, usize) {
    let mut n = [0; 3];
    for i in kinds.filter_map(paste_count) {
        n[i] += 1;
    }
    (n[0], n[1], n[2])
}

impl ParsedFragment {
    /// What the paste carries, as its label says it before a preview: its symbols, its wires and its other items,
    /// counted from its records ([`paste_counts`] says what a preview of it puts down).
    pub fn counts(&self) -> (usize, usize, usize) {
        paste_counts_of(
            (self.params["records"].as_array().into_iter().flatten()).filter_map(|r| r["$k"].as_str()),
        )
    }
}

/// What a preview of `edit.paste` puts on the page, as the paste's label says it once previewed: the symbols, wires
/// and other items it adds. A paste may put down fewer than its fragment carries: two of its wires that meet at a
/// junction they alone are left at are one wire on the page. A wire counts where both its ends are records the paste
/// adds (a pasted function's pin, a pasted junction), as every wire of a fragment ends at its records: the connection a
/// normaliser adds where a pasted symbol splits a wire of the page (`connection_split`) ends at the page's own pin and
/// is not one the paste puts down.
pub fn paste_counts(preview: &ew_commands::Preview) -> (usize, usize, usize) {
    let added: std::collections::BTreeSet<ew_model::AnyKey> = (preview.diff().changes.iter())
        .filter(|c| c.change == ew_commands::ChangeKind::Added)
        .map(|c| c.key())
        .collect();
    let pasted = |e: &ew_schema::Endpoint| match e {
        ew_schema::Endpoint::Cp(f, _) => added.contains(&(ew_schema::Kind::Function, f.cast())),
        ew_schema::Endpoint::Junction(j) => added.contains(&(ew_schema::Kind::Junction, j.cast())),
        ew_schema::Endpoint::Unknown(_) => false,
    };
    let q = ew_derive::Q::new(preview.candidate());
    paste_counts_of(
        (added.iter())
            .filter(|(kind, id)| {
                *kind != ew_schema::Kind::Connection
                    || (q.connections().get(id.cast())).is_some_and(|c| pasted(&c.a) && pasted(&c.b))
            })
            .map(|(kind, _)| kind.name()),
    )
}

/// Why clipboard text is not pasted.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum FragmentError {
    /// The text does not start with `#ew-fragment v1`.
    NotAFragment,
    /// A newer ElektraWatt wrote it: a later fragment version, a later format or a later record version.
    Newer {
        /// The version that is newer (`v2`, a format such as `0.2`, a record's `$v`).
        version: String,
    },
    /// The text exceeds a limit, by key.
    TooLarge(crate::Text),
    /// A line is not what the format allows.
    Invalid {
        /// The 1-based line.
        line: usize,
        /// What is wrong, by key.
        message: crate::Text,
    },
}

impl FragmentError {
    /// The error by key, which the window renders in its language; its English is the error's
    /// [`Display`](fmt::Display) text.
    pub fn text(&self) -> crate::Text {
        match self {
            FragmentError::NotAFragment => text!("refusal-fragment-not"),
            FragmentError::Newer { version } => text!("refusal-fragment-newer", version),
            FragmentError::TooLarge(what) => text!("refusal-fragment-too-large", what.clone()),
            FragmentError::Invalid { line, message } => {
                text!("refusal-fragment-line", line.to_string(), message.clone())
            }
        }
    }
}

impl fmt::Display for FragmentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FragmentError::NotAFragment => {
                f.write_str("the clipboard does not contain an ElektraWatt fragment")
            }
            FragmentError::Newer { version } => write!(
                f,
                "copied from a newer version of ElektraWatt with a newer format ({version})"
            ),
            FragmentError::TooLarge(what) => write!(f, "the fragment is too large: {}", what.english()),
            FragmentError::Invalid { line, message } => {
                write!(f, "fragment line {line}: {}", message.english())
            }
        }
    }
}

impl std::error::Error for FragmentError {}

/// The greatest nesting of arrays and objects in `line` (strings skipped).
fn depth(line: &str) -> usize {
    let (mut d, mut max, mut in_str, mut escaped) = (0usize, 0usize, false, false);
    for b in line.bytes() {
        if in_str {
            match (escaped, b) {
                (true, _) => escaped = false,
                (false, b'\\') => escaped = true,
                (false, b'"') => in_str = false,
                _ => {}
            }
            continue;
        }
        match b {
            b'"' => in_str = true,
            b'[' | b'{' => {
                d += 1;
                max = max.max(d);
            }
            b']' | b'}' => d = d.saturating_sub(1),
            _ => {}
        }
    }
    max
}

/// An integer pair `[a, b]`.
fn pair(v: &Value) -> Option<(i64, i64)> {
    match v.as_array()?.as_slice() {
        [a, b] => Some((a.as_i64()?, b.as_i64()?)),
        _ => None,
    }
}

/// The refusal of a fragment of an older format, or a record of an older schema version, that the migration chain does
/// not reach.
fn older_format() -> crate::Text {
    text!("refusal-fragment-older")
}

/// Reads clipboard text as a fragment. The text is untrusted: at most 4 MiB, 10,000 record lines, 1 MiB per
/// line and a nesting of 64; every line strict JSON (repeated member names refused). Within v1 a header member this
/// version does not know is ignored; a newer `format` or a record of a newer schema version is refused
/// ([`FragmentError::Newer`]); an older `format`'s records and library copies, and a record of an older schema version,
/// migrate through the shipped chain ([`MIGRATIONS`]; a copy whose item a step changed takes its
/// migrated item's hash, as the loader does: [`rehash_migrated_copy`]), and what it does not reach is refused as
/// [`FragmentError::Invalid`]; the parameters carry this version's format. A record must be of a pasted kind and read
/// as a record; a library copy as a library document; IDs are distinct. Line ends may be CRLF (a clipboard may convert
/// them); empty lines are skipped. A leading byte-order mark is skipped. No semantic check: that is `edit.paste`'s.
pub fn parse_fragment(text: &str) -> Result<ParsedFragment, FragmentError> {
    parse_fragment_with(text, &MIGRATIONS)
}

/// [`parse_fragment`] through the migration chain `chain` (a test's).
pub fn parse_fragment_with(text: &str, chain: &Migrations) -> Result<ParsedFragment, FragmentError> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut lines = text.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l));
    let first = lines.next().unwrap_or_default();
    if first != FRAGMENT_HEADER {
        if let Some(v) = first.strip_prefix("#ew-fragment v")
            && v.parse::<u32>().is_ok_and(|n| n > 1)
        {
            return Err(FragmentError::Newer {
                version: format!("v{v}"),
            });
        }
        return Err(FragmentError::NotAFragment);
    }
    if text.len() > FRAGMENT_MAX_BYTES {
        return Err(FragmentError::TooLarge(text!(
            "refusal-fragment-bytes",
            crate::TextArg::Size(FRAGMENT_MAX_BYTES as u64)
        )));
    }
    let invalid = |line: usize, message: crate::Text| FragmentError::Invalid { line, message };
    let mut header: Option<Value> = None;
    let mut migration: Option<Migration<'_>> = None;
    let mut records: Vec<Value> = Vec::new();
    let mut copies: Vec<Value> = Vec::new();
    let mut nodes: Vec<Value> = Vec::new();
    let mut names: Vec<Value> = Vec::new();
    let mut ids: BTreeSet<Uuid> = BTreeSet::new();
    for (n, line) in lines.enumerate() {
        let line_no = n + 2;
        if line.is_empty() {
            continue;
        }
        if line.len() > FRAGMENT_MAX_LINE {
            return Err(FragmentError::TooLarge(text!(
                "refusal-fragment-line-bytes",
                line_no.to_string(),
                crate::TextArg::Size(FRAGMENT_MAX_LINE as u64)
            )));
        }
        if depth(line) > FRAGMENT_MAX_DEPTH {
            return Err(FragmentError::TooLarge(text!(
                "refusal-fragment-line-depth",
                line_no.to_string(),
                FRAGMENT_MAX_DEPTH.to_string()
            )));
        }
        let value =
            ew_schema::parse_value(line).map_err(|e| invalid(line_no, crate::schema_error_text(&e)))?;
        let Some(obj) = value.as_object() else {
            return Err(invalid(line_no, text!("refusal-fragment-object")));
        };
        if header.is_none() {
            let Some(h) = obj.get("$fragment").filter(|_| obj.len() == 1) else {
                return Err(invalid(line_no, text!("refusal-fragment-header-line")));
            };
            let (h, way) = read_header(h, line_no, chain)?;
            header = Some(h);
            migration = Some(way);
            continue;
        }
        // A record or library copy of an older format, or of an older `$v`, through the chain.
        let migrate = |value: &Value| {
            migration
                .as_ref()
                .map_or_else(|| Ok(value.clone()), |way| way.record(value.clone()))
                .map_err(|_| invalid(line_no, older_format()))
        };
        if obj.len() == 1 && obj.contains_key("$lib") {
            let mut doc = migrate(&obj["$lib"])?;
            // A step that changed the copy's item is no edit: its hash follows the item, as the loader's does.
            rehash_migrated_copy(&obj["$lib"], &mut doc);
            drop_part_contacts(&mut doc);
            LibDocument::from_value(doc.clone())
                .map_err(|e| invalid(line_no, crate::schema_error_text(&e)))?;
            copies.push(doc);
        } else if obj.len() == 1 && obj.contains_key("$node") {
            nodes.push(read_node(&obj["$node"], line_no)?);
        } else if obj.len() == 1 && obj.contains_key("$name") {
            names.push(read_name(&obj["$name"], line_no)?);
        } else if let Some(k) = obj.get("$k").and_then(Value::as_str) {
            let Some(kind) = Kind::from_name(k).filter(|k| PASTE_KINDS.contains(k)) else {
                return Err(invalid(line_no, text!("refusal-fragment-kind", k)));
            };
            let v = obj.get("$v").and_then(Value::as_u64).unwrap_or(1);
            let ours = u64::from(kind.schema_version());
            if v > ours {
                return Err(FragmentError::Newer {
                    version: format!("{k} $v {v}"),
                });
            }
            let value = migrate(&value)?;
            let record = Record::from_value(value.clone())
                .map_err(|e| invalid(line_no, crate::schema_error_text(&e)))?;
            if let Some(id) = record.id()
                && !ids.insert(id)
            {
                return Err(invalid(line_no, text!("refusal-fragment-id-twice")));
            }
            records.push(value);
            if records.len() > PASTE_MAX_RECORDS {
                return Err(FragmentError::TooLarge(text!(
                    "refusal-fragment-records",
                    PASTE_MAX_RECORDS.to_string()
                )));
            }
        } else if obj.keys().any(|k| k.starts_with('$')) {
            return Err(invalid(line_no, text!("refusal-fragment-unknown-line")));
        } else {
            return Err(invalid(line_no, text!("refusal-fragment-no-kind")));
        }
    }
    let Some(header) = header else {
        return Err(invalid(2, text!("refusal-fragment-no-header")));
    };
    let grid = pair(&header["grid"]).unwrap_or_default();
    let ghost = header["ghost"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| match r.as_array()?.as_slice() {
            [a, b, c, d] => Some([a.as_i64()?, b.as_i64()?, c.as_i64()?, d.as_i64()?]),
            _ => None,
        })
        .collect::<Vec<_>>();
    let free = header["free"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|i| usize::try_from(i.as_u64()?).ok())
        .collect();
    let count = records.len();
    let mut params = json!({
        "format": ew_schema::FORMAT,
        "project": header["project"],
        "grid": header["grid"],
        "page_kind": header["page_kind"],
        "anchor": header["anchor"],
        "records": records,
        "copies": copies,
        "nodes": nodes,
    });
    // As the typed fragment writes it: no `names` where it carries none.
    if !names.is_empty() {
        params["names"] = Value::Array(names);
    }
    let anchor = pair(&header["anchor"]).unwrap_or_default();
    Ok(ParsedFragment {
        params,
        records: count,
        grid,
        anchor,
        ghost,
        free,
    })
}

/// The `$fragment` header: its known members checked, the others ignored; with the way of its records through
/// `chain` (none for this version's format).
fn read_header<'c>(
    h: &Value,
    line: usize,
    chain: &'c Migrations,
) -> Result<(Value, Migration<'c>), FragmentError> {
    let invalid = |message: crate::Text| FragmentError::Invalid { line, message };
    let Some(obj) = h.as_object() else {
        return Err(invalid(text!("refusal-fragment-header-object")));
    };
    let member = |name: &str| {
        obj.get(name)
            .ok_or_else(|| invalid(text!("refusal-fragment-header-member", name)))
    };
    let format = member("format")?
        .as_str()
        .ok_or_else(|| invalid(text!("refusal-fragment-format-text")))?;
    let theirs = ew_schema::parse_format_lenient(format)
        .ok_or_else(|| invalid(text!("refusal-fragment-format-version", format)))?;
    let ours = ew_schema::parse_format_lenient(ew_schema::FORMAT).expect("the format version reads");
    let from = match theirs.cmp(&ours) {
        Ordering::Greater => {
            return Err(FragmentError::Newer {
                version: format.to_owned(),
            });
        }
        Ordering::Less => format,
        Ordering::Equal => ew_schema::FORMAT,
    };
    // An older format migrates through the chain; what it does not reach is refused as before.
    let migration = chain
        .towards(from, ew_schema::FORMAT)
        .map_err(|_| invalid(older_format()))?;
    if member("project")?
        .as_str()
        .and_then(|s| s.parse::<Id<()>>().ok())
        .is_none()
    {
        return Err(invalid(text!("refusal-fragment-project")));
    }
    if pair(member("grid")?).is_none_or(|(n, d)| n < 1 || d < 1) {
        return Err(invalid(text!("refusal-fragment-grid")));
    }
    if !member("page_kind")?.is_string() {
        return Err(invalid(text!("refusal-fragment-page-kind")));
    }
    if pair(member("anchor")?).is_none() {
        return Err(invalid(text!("refusal-fragment-anchor")));
    }
    let rects_ok = member("ghost")?.as_array().is_some_and(|a| {
        a.iter().all(|r| {
            r.as_array()
                .is_some_and(|r| r.len() == 4 && r.iter().all(Value::is_i64))
        })
    });
    if !rects_ok {
        return Err(invalid(text!("refusal-fragment-ghost")));
    }
    // `free` (since 0.3.5): indices into `ghost`.
    if let Some(free) = obj.get("free") {
        let n = member("ghost")?.as_array().map_or(0, Vec::len);
        let ok = free.as_array().is_some_and(|a| {
            a.iter().all(|i| {
                i.as_u64()
                    .and_then(|i| usize::try_from(i).ok())
                    .is_some_and(|i| i < n)
            })
        });
        if !ok {
            return Err(invalid(text!("refusal-fragment-free")));
        }
    }
    Ok((h.clone(), migration))
}

/// A `$node` line's value: `{"id", "aspect", "path", "aliases"}`.
fn read_node(v: &Value, line: usize) -> Result<Value, FragmentError> {
    let invalid = |message: crate::Text| FragmentError::Invalid { line, message };
    let obj = v
        .as_object()
        .ok_or_else(|| invalid(text!("refusal-fragment-node-object")))?;
    if obj
        .keys()
        .any(|k| !matches!(k.as_str(), "id" | "aspect" | "path" | "aliases"))
    {
        return Err(invalid(text!("refusal-fragment-node-members")));
    }
    let texts = |v: Option<&Value>| {
        v.and_then(Value::as_array)
            .is_some_and(|a| a.iter().all(Value::is_string))
    };
    let id_ok = obj
        .get("id")
        .and_then(Value::as_str)
        .is_some_and(|s| s.parse::<Id<()>>().is_ok());
    let path_ok = texts(obj.get("path")) && obj["path"].as_array().is_some_and(|a| !a.is_empty());
    if !id_ok || !obj.get("aspect").is_some_and(Value::is_string) || !path_ok {
        return Err(invalid(text!("refusal-fragment-node-needs")));
    }
    if obj.get("aliases").is_some_and(|a| !texts(Some(a))) {
        return Err(invalid(text!("refusal-fragment-node-aliases")));
    }
    Ok(v.clone())
}

/// A `$name` line's value: `{"id", "name"}`.
fn read_name(v: &Value, line: usize) -> Result<Value, FragmentError> {
    let obj = v.as_object().filter(|o| {
        o.len() == 2
            && o.get("id")
                .and_then(Value::as_str)
                .is_some_and(|s| s.parse::<Id<()>>().is_ok())
            && o.get("name").is_some_and(Value::is_string)
    });
    match obj {
        Some(_) => Ok(v.clone()),
        None => Err(FragmentError::Invalid {
            line,
            message: text!("refusal-fragment-name-needs"),
        }),
    }
}

/// The words a fragment carries for the record `id` of kind `kind` outside the copy ([`named_outside`]): a device's
/// printed tag, a function's device's tag (an interruption point's name), a bus network's name; `None` for a record of
/// another kind or one without words.
fn carried_name(q: &Q, kind: Kind, id: Uuid) -> Option<String> {
    let name = match kind {
        Kind::Device => ew_derive::short_tag(q, Id::from_uuid(id)),
        Kind::Function => {
            let f = q.functions().get(Id::from_uuid(id))?;
            match &f.kind {
                ew_schema::FunctionKind::Ip(ip) => ip.name.as_str().to_owned(),
                _ => ew_derive::short_tag(q, f.device?),
            }
        }
        Kind::PhysicalNet => q
            .table::<ew_schema::PhysicalNet>()
            .get(Id::from_uuid(id))?
            .name
            .as_str()
            .to_owned(),
        Kind::LogicalNet => q
            .table::<ew_schema::LogicalNet>()
            .get(Id::from_uuid(id))?
            .name
            .as_str()
            .to_owned(),
        Kind::Conductor => {
            let c = q.conductors().get(Id::from_uuid(id))?;
            let tag = ew_derive::short_tag(q, c.cable);
            if tag.is_empty() {
                c.core.as_str().to_owned()
            } else {
                ew_derive::core_name(c, &|_, _| tag.clone())
            }
        }
        _ => return None,
    };
    (!name.is_empty()).then_some(name)
}

/// What a copy carries with its devices `devices` besides their own records: the PLC channels of those that are modules
/// and the device links between two of them, without their import lineage, in ID order. Copy, a macro and a copy of
/// pages carry them alike.
pub(crate) fn carried_with(q: &Q, devices: &BTreeSet<Id<Device>>) -> Vec<Record> {
    let mut out: Vec<Record> = Vec::new();
    for (_, ch) in q.table::<ew_schema::Channel>().iter() {
        if devices.contains(&ch.module) {
            let mut ch = (**ch).clone();
            ch.source_ref = None;
            out.push(Record::Channel(ch));
        }
    }
    for (_, l) in q.table::<ew_schema::DeviceLink>().iter() {
        if devices.contains(&l.from) && devices.contains(&l.to) {
            let mut l = (**l).clone();
            l.source_ref = None;
            out.push(Record::DeviceLink(l));
        }
    }
    out
}

/// The order of a record line: (kind rank, position, ID).
type RecordKey = (u8, (bool, i64, i64), Uuid);

/// The order of a `$node` line: (aspect, path, ID).
type NodeKey = (String, Vec<String>, Uuid);

/// A position key, `None` sorting last.
type PosKey = Option<(i64, i64)>;

fn key_of(p: PosKey) -> (bool, i64, i64) {
    match p {
        Some((x, y)) => (false, x, y),
        None => (true, 0, 0),
    }
}

/// The structure nodes a structure assignment names.
pub(crate) fn named_nodes(s: &StructureAssignment) -> Vec<Id<StructureNode>> {
    [
        &s.functional_assignment,
        &s.function,
        &s.installation_site,
        &s.location,
        &s.document_kind,
        &s.user_defined,
        &s.type_,
    ]
    .into_iter()
    .filter_map(|slot| match slot {
        Some(Slot::Node(n)) => Some(*n),
        _ => None,
    })
    .collect()
}

/// The anchor point a page item orders by: a graphic's first point, a text's or marker's `at`.
fn page_item_pos(item: &PageItem) -> PosKey {
    match &item.kind {
        PageItemKind::Graphic(g) => match &g.shape {
            GraphicShape::Line(l) => Some((l.a.x.0, l.a.y.0)),
            GraphicShape::Polyline(p) | GraphicShape::Polygon(p) => p.points.first().map(|p| (p.x.0, p.y.0)),
            GraphicShape::Rect(r) => Some((r.min.x.0, r.min.y.0)),
            GraphicShape::Circle(c) => Some((c.centre.x.0, c.centre.y.0)),
            GraphicShape::Arc(a) => Some((a.centre.x.0, a.centre.y.0)),
            GraphicShape::Unknown(_) => None,
        },
        PageItemKind::FreeText(t) => Some((t.at.x.0, t.at.y.0)),
        PageItemKind::WireMarker(m) => Some((m.at.x.0, m.at.y.0)),
        PageItemKind::Image(i) => Some((i.rect.0.min().x.0, i.rect.0.min().y.0)),
        PageItemKind::SurfaceView(v) => Some((v.datum_at.x.0, v.datum_at.y.0)),
        PageItemKind::Underlay(u) => Some((u.rect.0.min().x.0, u.rect.0.min().y.0)),
        PageItemKind::Unknown(_) => None,
    }
}

/// The bounds of a structure box's outline, `[x0, y0, x1, y1]`; `None` for an empty outline.
fn outline_bounds(b: &StructureBox) -> Option<[i64; 4]> {
    b.outline.iter().fold(None, |acc, p| {
        Some(match acc {
            None => [p.x.0, p.y.0, p.x.0, p.y.0],
            Some([x0, y0, x1, y1]) => [x0.min(p.x.0), y0.min(p.y.0), x1.max(p.x.0), y1.max(p.y.0)],
        })
    })
}

/// The largest grid point not greater than `v`.
fn floor_to_grid(grid: ew_units::Grid, v: i64) -> i64 {
    let k = grid.snap(ew_units::Nm(v));
    match grid.at(k) {
        Some(p) if p.0 <= v => p.0,
        _ => grid.at(k.saturating_sub(1)).map_or(v, |p| p.0),
    }
}

/// The functions a representation draws.
fn drawn(r: &Representation) -> impl Iterator<Item = Id<Function>> + '_ {
    r.functions
        .iter()
        .copied()
        .chain(r.pin_map.as_slice().iter().map(|p| p.function))
}

/// The typed length that fluid line `line` carries in a copy of the connections `copied`, where they are a part of its
/// tube: that of the whole tube on the first of them, 0 mm on the others; `None` where the copy has the tube's every
/// line, or no length is typed for it: the line is copied as it stands.
fn carried_length(q: &Q, line: Id<Connection>, copied: &BTreeSet<Id<Connection>>) -> Option<ew_units::Nm> {
    let tube = ew_derive::tube_of(q, line)?;
    let mut with_it = tube.constituents.iter().filter(|c| copied.contains(c));
    let first = with_it.next() == Some(&line);
    if tube.constituents.iter().all(|c| copied.contains(c)) {
        return None;
    }
    let length = ew_derive::set_on_tube(q, line).length?;
    Some(if first { length } else { ew_units::Nm(0) })
}

impl Session {
    /// The selection `ids` as a fragment: the representations, connections, junctions, page items and
    /// structure boxes it names on one page, closed over what they need; [`CopyError::Empty`] without a
    /// representation, page item or structure box, [`CopyError::NotOnePage`] across pages, [`CopyError::Generated`]
    /// when no ID names a stored record of these kinds and some names none at all (generated content). Equal
    /// selections on equal snapshots give byte-equal text.
    pub fn copy_fragment(&self, ids: &[Uuid]) -> Result<CopiedFragment, CopyError> {
        let q = self.query();
        let mut reps: BTreeSet<Id<Representation>> = BTreeSet::new();
        let mut sel_conns: BTreeSet<Id<Connection>> = BTreeSet::new();
        let mut junctions: BTreeSet<Id<Junction>> = BTreeSet::new();
        let mut sel_items: BTreeSet<Id<PageItem>> = BTreeSet::new();
        let mut sel_boxes: BTreeSet<Id<StructureBox>> = BTreeSet::new();
        let mut pages: BTreeSet<Id<Page>> = BTreeSet::new();
        let mut unknown = false;
        for u in ids {
            if let Some(r) = q.reps().get(Id::from_uuid(*u)) {
                reps.insert(r.id);
                pages.insert(r.page);
            } else if let Some(c) = q.connections().get(Id::from_uuid(*u)) {
                sel_conns.insert(c.id);
                pages.extend(c.page);
            } else if let Some(j) = q.junctions().get(Id::from_uuid(*u)) {
                junctions.insert(j.id);
                pages.insert(j.page);
            } else if let Some(i) = q.page_items().get(Id::from_uuid(*u)) {
                sel_items.insert(i.id);
                pages.insert(i.page);
            } else if let Some(b) = q.structure_boxes().get(Id::from_uuid(*u)) {
                sel_boxes.insert(b.id);
                pages.insert(b.page);
            } else if !self.names_record(&q, *u) {
                unknown = true;
            }
        }
        if pages.len() > 1 {
            return Err(CopyError::NotOnePage);
        }
        let Some(&page_id) = pages.first() else {
            return Err(if unknown {
                CopyError::Generated
            } else {
                CopyError::Empty
            });
        };
        let Some(page) = q.pages().get(page_id).cloned() else {
            return Err(CopyError::Generated);
        };
        if matches!(
            page.kind,
            ew_schema::PageType::Report
                | ew_schema::PageType::TableOfContents
                | ew_schema::PageType::SectionDivider
        ) {
            return Err(CopyError::Generated);
        }
        // 1. Representations, their functions, the functions' devices and all of their functions; a terminal's strip.
        let mut skipped: BTreeMap<String, usize> = BTreeMap::new();
        let is_cable = |d: Id<Device>| q.devices().get(d).is_some_and(|d| d.aspects.cable.is_some());
        let mut cables: BTreeSet<Id<Device>> = BTreeSet::new();
        reps.retain(|r| {
            let Some(rep) = q.reps().get(*r) else { return false };
            let cable = drawn(rep).find_map(|f| {
                q.functions()
                    .get(f)
                    .and_then(|f| f.device)
                    .filter(|d| is_cable(*d))
            });
            if let Some(c) = cable {
                cables.insert(c);
            }
            cable.is_none()
        });
        if !cables.is_empty() {
            skipped.insert("cable".into(), cables.len());
        }
        if reps.is_empty() && sel_items.is_empty() && sel_boxes.is_empty() {
            return Err(CopyError::Empty);
        }
        let mut functions: BTreeSet<Id<Function>> = BTreeSet::new();
        let mut devices: BTreeSet<Id<Device>> = BTreeSet::new();
        for r in &reps {
            if let Some(rep) = q.reps().get(*r) {
                functions.extend(drawn(rep));
            }
        }
        // The functions the copied representations draw: a copied wire ends at a drawn connection point.
        let drawn_fns = functions.clone();
        for f in functions.clone() {
            if let Some(d) = q.functions().get(f).and_then(|f| f.device) {
                devices.insert(d);
            }
        }
        for d in devices.clone() {
            functions.extend(q.idx().functions_of_device(d));
            if let Some(t) = q.devices().get(d).and_then(|d| d.aspects.terminal.as_ref()) {
                devices.insert(t.strip);
            }
        }
        // 2. and 3. Connections with both ends copied; junctions where two such connections meet, to a fixed point.
        let page_conns: Vec<std::sync::Arc<Connection>> = q
            .idx()
            .connections_by_page(page_id)
            .filter_map(|c| q.connections().get(c).cloned())
            .collect();
        let page_junctions: Vec<Id<Junction>> = q.idx().junctions_by_page(page_id).collect();
        let inside = |e: &Endpoint, js: &BTreeSet<Id<Junction>>| match e {
            Endpoint::Cp(f, _) => drawn_fns.contains(f),
            Endpoint::Junction(j) => js.contains(j),
            Endpoint::Unknown(_) => false,
        };
        loop {
            let mut more = Vec::new();
            for j in &page_junctions {
                if junctions.contains(j) {
                    continue;
                }
                let here = Endpoint::Junction(*j);
                let meeting = page_conns
                    .iter()
                    .filter(|c| {
                        (c.a == here && inside(&c.b, &junctions)) || (c.b == here && inside(&c.a, &junctions))
                    })
                    .count();
                if meeting >= 2 {
                    more.push(*j);
                }
            }
            if more.is_empty() {
                break;
            }
            junctions.extend(more);
        }
        let connections: BTreeSet<Id<Connection>> = page_conns
            .iter()
            .filter(|c| inside(&c.a, &junctions) && inside(&c.b, &junctions))
            .map(|c| c.id)
            .collect();
        let dropped_connections = sel_conns.iter().filter(|c| !connections.contains(c)).count();
        // A person's wire annotation whose wires all come along goes with them, by the move's one rule.
        for id in q.idx().page_items_by_page(page_id) {
            if sel_items.contains(&id) {
                continue;
            }
            if let Some(item) = q.page_items().get(id)
                && let PageItemKind::WireMarker(m) = &item.kind
                && ew_commands::commands::annotation_follows(
                    m,
                    ew_derive::cable_mark(&q, item).is_some(),
                    |c| connections.contains(&c),
                )
            {
                sel_items.insert(id);
            }
        }
        // 4. Selected page items: graphics and free texts as they are, a wire marker only with its copied connections;
        //    an unknown variant and a marker left without a connection are counted, not copied.
        let mut items: Vec<PageItem> = Vec::new();
        let mut unknown_items = 0usize;
        let mut images = 0usize;
        let mut emptied_markers = 0usize;
        for id in &sel_items {
            let Some(item) = q.page_items().get(*id) else {
                continue;
            };
            match &item.kind {
                PageItemKind::Graphic(_) | PageItemKind::FreeText(_) => items.push((**item).clone()),
                PageItemKind::WireMarker(m) => {
                    let kept: Vec<Id<Connection>> = m
                        .connections
                        .iter()
                        .copied()
                        .filter(|c| connections.contains(c))
                        .collect();
                    if kept.is_empty() {
                        emptied_markers += 1;
                    } else {
                        let mut item = (**item).clone();
                        if let PageItemKind::WireMarker(marker) = &mut item.kind {
                            marker.connections = kept;
                        }
                        items.push(item);
                    }
                }
                // An image names an asset of this project's store, which a fragment does not carry, a surface view
                // is set on its page (`page.surface_view.set`) and an underlay is placed by an import: none is copied.
                PageItemKind::Image(_) => images += 1,
                PageItemKind::SurfaceView(_) | PageItemKind::Underlay(_) | PageItemKind::Unknown(_) => {
                    unknown_items += 1;
                }
            }
        }
        if unknown_items > 0 {
            skipped.insert("page_item".into(), unknown_items);
        }
        if images > 0 {
            skipped.insert("image".into(), images);
        }
        if emptied_markers > 0 {
            skipped.insert("wire_marker".into(), emptied_markers);
        }
        let boxes: Vec<StructureBox> = sel_boxes
            .iter()
            .filter_map(|b| q.structure_boxes().get(*b).map(|b| (**b).clone()))
            .collect();
        let copied_end = |e: &Endpoint| match e {
            Endpoint::Cp(f, _) => functions.contains(f),
            Endpoint::Junction(j) => junctions.contains(j),
            Endpoint::Unknown(_) => false,
        };
        // Potential definitions at copied endpoints; bonds there are not copied.
        let mut potentials: Vec<std::sync::Arc<PotentialDef>> = q
            .potential_defs()
            .iter()
            .filter(|(_, p)| copied_end(&p.at))
            .map(|(_, p)| p.clone())
            .collect();
        potentials.sort_by_key(|p| p.id);
        let mut bonds: BTreeSet<Id<ew_schema::Bond>> = BTreeSet::new();
        let endpoints = functions
            .iter()
            .flat_map(|f| {
                q.idx()
                    .connected_cps_of_function(*f)
                    .into_iter()
                    .map(move |(i, _)| Endpoint::Cp(*f, i))
            })
            .chain(junctions.iter().map(|j| Endpoint::Junction(*j)));
        for e in endpoints {
            if let Some(k) = EndpointKey::of(&e) {
                bonds.extend(q.idx().bonds_at(k));
            }
        }
        if !bonds.is_empty() {
            skipped.insert("bond".into(), bonds.len());
        }
        // A bridge drawn on no page between copied terminals stays behind too (a drawn one goes with the copy).
        let bridges: BTreeSet<Id<Connection>> = functions
            .iter()
            .flat_map(|f| q.idx().connected_cps_of_function(*f))
            .flat_map(|(_, c)| c)
            .filter(|c| {
                q.connections().get(*c).is_some_and(|c| {
                    c.page.is_none()
                        && matches!(c.kind, ConnectionKind::Bridge(_))
                        && copied_end(&c.a)
                        && copied_end(&c.b)
                })
            })
            .collect();
        if !bridges.is_empty() {
            skipped.insert("bridge".into(), bridges.len());
        }
        // The records, with what a copy drops.
        let pos_of_rep = |r: Id<Representation>| q.reps().get(r).map(|r| (r.pos.x.0, r.pos.y.0));
        let pos_of_function = |f: Id<Function>| -> PosKey {
            q.idx()
                .reps_of_function(f)
                .filter(|r| reps.contains(r))
                .filter_map(pos_of_rep)
                .min()
        };
        let pos_of_device = |d: Id<Device>| -> PosKey {
            q.idx()
                .functions_of_device(d)
                .filter_map(pos_of_function)
                .min()
                .or_else(|| {
                    // A strip without its own copied representation: its first copied terminal.
                    q.idx()
                        .terminals_of_strip(d)
                        .filter(|t| devices.contains(t))
                        .flat_map(|t| q.idx().functions_of_device(t).collect::<Vec<_>>())
                        .filter_map(pos_of_function)
                        .min()
                })
        };
        let pos_of_end = |e: &Endpoint| -> PosKey {
            match e {
                Endpoint::Cp(f, _) => pos_of_function(*f),
                Endpoint::Junction(j) => q.junctions().get(*j).map(|j| (j.at.x.0, j.at.y.0)),
                Endpoint::Unknown(_) => None,
            }
        };
        let mut lines: Vec<(RecordKey, Record)> = Vec::new();
        let rank = |k: Kind| k.rank().unwrap_or(u8::MAX);
        let mut stations = 0usize;
        for d in &devices {
            let Some(dev) = q.devices().get(*d) else { continue };
            let mut dev = (**dev).clone();
            dev.source_ref = None;
            // The station aspect names the configuration project, which is not copied; the station's own module
            // stays with its settings, and normaliser N0 makes the paste a station again around it (FT-2553: N0 made
            // the module anew with defaults, so the module's part use and settings were lost).
            if dev.aspects.plc_station.take().is_some() {
                stations += 1;
            }
            if let Some(a) = dev.aspects.assembly.as_mut() {
                for c in &mut a.configs {
                    c.covers = c.covers.iter().copied().filter(|x| devices.contains(x)).collect();
                }
            }
            // A sensor copied without its actuator loses its mount: it takes the place it stands in along (doc 11 §3.4
            // rule 14).
            if ew_derive::mount_of(&q, *d).is_some_and(|m| !devices.contains(&m.actuator)) {
                let stood = q.get::<ew_derive::StructureOf>(*d);
                dev.structure = ew_derive::structure_without_mount(&q, *d, &stood);
            }
            let key = (rank(Kind::Device), key_of(pos_of_device(*d)), d.as_uuid());
            lines.push((key, Record::Device(dev)));
        }
        for f in &functions {
            let Some(func) = q.functions().get(*f) else {
                continue;
            };
            let mut func = (**func).clone();
            func.source_ref = None;
            let pos = pos_of_function(*f).or_else(|| func.device.and_then(pos_of_device));
            lines.push((
                (rank(Kind::Function), key_of(pos), f.as_uuid()),
                Record::Function(func),
            ));
        }
        for r in &reps {
            let Some(rep) = q.reps().get(*r) else { continue };
            let mut rep = (**rep).clone();
            rep.source_ref = None;
            let key = (rank(Kind::Representation), key_of(pos_of_rep(*r)), r.as_uuid());
            lines.push((key, Record::Representation(rep)));
        }
        // A wire and a junction are copied as read: a point within 1 nm of a grid position on the grid's own number
        // (06a §2.1), so a paste stores the grid's numbers.
        let grid = ew_derive::page_grid(&q, page_id);
        // The PLC channels of the copied modules and the device links between copied devices, which a paste would
        // otherwise make anew with defaults or not at all.
        for r in carried_with(&q, &devices) {
            let (kind, at, id) = match &r {
                Record::Channel(c) => (Kind::Channel, c.module, c.id.as_uuid()),
                Record::DeviceLink(l) => (Kind::DeviceLink, l.from, l.id.as_uuid()),
                _ => continue,
            };
            lines.push(((rank(kind), key_of(pos_of_device(at)), id), r));
        }
        for c in &connections {
            let Some(con) = q.connections().get(*c) else {
                continue;
            };
            let mut con = (*ew_derive::read_connection(con, grid)).clone();
            con.source_ref = None;
            if let ConnectionKind::Fluid(line) = &mut con.kind
                && let Some(length) = carried_length(&q, *c, &connections)
            {
                // Of a tube through interruption points only a part may be copied: the length typed for the whole goes
                // with the first line copied, so that the part cut and pasted back brings it (doc 11 §2.4 rule 9).
                line.length = ew_schema::LengthSource::Manual(length);
            }
            let key = (rank(Kind::Connection), key_of(pos_of_end(&con.a)), c.as_uuid());
            lines.push((key, Record::Connection(con)));
        }
        for j in &junctions {
            let Some(jn) = q.junctions().get(*j) else { continue };
            let mut jn = (*ew_derive::read_junction(jn, grid)).clone();
            jn.source_ref = None;
            jn.sequence.retain(|c| connections.contains(c));
            let key = (
                rank(Kind::Junction),
                key_of(Some((jn.at.x.0, jn.at.y.0))),
                j.as_uuid(),
            );
            lines.push((key, Record::Junction(jn)));
        }
        for p in potentials {
            let mut p = (*p).clone();
            p.source_ref = None;
            let key = (
                rank(Kind::PotentialDef),
                key_of(pos_of_end(&p.at)),
                p.id.as_uuid(),
            );
            lines.push((key, Record::PotentialDef(p)));
        }
        // Medium definitions at copied ports, and the media they name.
        let mut media: BTreeSet<Id<Medium>> = BTreeSet::new();
        for (_, d) in q.table::<MediumDef>().iter().filter(|(_, d)| copied_end(&d.at)) {
            let mut d = (**d).clone();
            d.source_ref = None;
            media.insert(d.medium);
            let key = (rank(Kind::MediumDef), key_of(pos_of_end(&d.at)), d.id.as_uuid());
            lines.push((key, Record::MediumDef(d)));
        }
        for m in media.into_iter().filter_map(|m| q.table::<Medium>().get(m)) {
            let mut m = (**m).clone();
            m.source_ref = None;
            let key = (rank(Kind::Medium), key_of(None), m.id.as_uuid());
            lines.push((key, Record::Medium(m)));
        }
        for item in &items {
            let key = (
                rank(Kind::PageItem),
                key_of(page_item_pos(item)),
                item.id.as_uuid(),
            );
            lines.push((key, Record::PageItem(item.clone())));
        }
        for b in &boxes {
            let key = (
                rank(Kind::StructureBox),
                key_of(b.outline.first().map(|p| (p.x.0, p.y.0))),
                b.id.as_uuid(),
            );
            lines.push((key, Record::StructureBox(b.clone())));
        }
        if stations > 0 {
            skipped.insert("plc_station".into(), stations);
        }
        lines.sort_by_key(|l| l.0);
        // 5. Library copies and structure nodes.
        let values: Vec<Value> = lines
            .iter()
            .filter_map(|(_, r)| serde_json::to_value(r).ok())
            .collect();
        let mut named = named_copies(&values);
        let mut nodes: BTreeSet<Id<StructureNode>> = BTreeSet::new();
        for (_, r) in &lines {
            match r {
                Record::Device(d) => nodes.extend(named_nodes(&d.structure)),
                Record::StructureBox(b) => nodes.extend(named_nodes(&b.assigns)),
                _ => {}
            }
        }
        // A part's closure holds its accessories and its manufacturer: their held copies travel with the part.
        let accessories: Vec<Uuid> = named
            .iter()
            .filter(|(k, _)| *k == Kind::Part)
            .filter_map(|(_, id)| q.parts().get(Id::from_uuid(*id)).cloned())
            .flat_map(|p| {
                p.item
                    .accessories
                    .iter()
                    .map(ew_derive::accessory_copy)
                    .collect::<Vec<_>>()
            })
            .filter(|id| q.parts().get(*id).is_some())
            .map(|id| id.as_uuid())
            .collect();
        named.extend(accessories.into_iter().map(|id| (Kind::Part, id)));
        let makers: Vec<Uuid> = named
            .iter()
            .filter(|(k, _)| *k == Kind::Part)
            .filter_map(|(_, id)| q.parts().get(Id::from_uuid(*id)).cloned())
            .filter_map(|p| ew_derive::manufacturer_copy(&q, &p.item.manufacturer))
            .map(|m| m.id.as_uuid())
            .collect();
        named.extend(makers.into_iter().map(|id| (Kind::Manufacturer, id)));
        let mut libs: Vec<((Kind, String, Uuid), String)> = Vec::new();
        for (kind, id) in named {
            let doc = match kind {
                Kind::Part => q
                    .parts()
                    .get(Id::from_uuid(id))
                    .map(|c| LibDocument::Part((**c).clone())),
                Kind::Symbol => q
                    .symbols()
                    .get(Id::from_uuid(id))
                    .map(|c| LibDocument::Symbol((**c).clone())),
                Kind::Fndef => q
                    .fndefs()
                    .get(Id::from_uuid(id))
                    .map(|c| LibDocument::Fndef((**c).clone())),
                Kind::Manufacturer => q
                    .manufacturers()
                    .get(Id::from_uuid(id))
                    .map(|c| LibDocument::Manufacturer((**c).clone())),
                _ => None,
            };
            let Some(doc) = doc else { continue };
            let Ok(value) = serde_json::to_value(&doc) else {
                continue;
            };
            let title = value
                .get("part_number")
                .or_else(|| value.get("key"))
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            // The `lib/` member order of the document itself (`$k`, `id`, the copy metadata, the item's members).
            let line = format!("{{\"$lib\":{}}}", serde_json::to_string(&doc).unwrap_or_default());
            libs.push(((kind, title, id), line));
        }
        libs.sort_by(|a, b| a.0.cmp(&b.0));
        let mut node_lines: Vec<(NodeKey, String)> = Vec::new();
        for n in nodes {
            let Some(node) = q.structure_nodes().get(n) else {
                continue;
            };
            let aspect = serde_json::to_value(&node.aspect)
                .ok()
                .and_then(|v| v.as_str().map(str::to_owned))
                .unwrap_or_default();
            let path = node_path(&q, n);
            let aliases: Vec<&str> = node.aliases.iter().map(|a| a.as_str()).collect();
            let line = format!(
                "{{\"$node\":{}}}",
                ordered(&[
                    ("id", json!(n.as_uuid().hyphenated().to_string())),
                    ("aspect", json!(aspect)),
                    ("path", json!(path)),
                    ("aliases", json!(aliases)),
                ])
            );
            node_lines.push(((aspect, path, n.as_uuid()), line));
        }
        node_lines.sort_by(|a, b| a.0.cmp(&b.0));
        // The records outside the copy that it names, by their words, in the order the record lines first name them.
        let name_lines: Vec<String> = named_outside(&values)
            .into_iter()
            .filter_map(|(kind, id)| {
                let name = carried_name(&q, kind, id)?;
                Some(format!(
                    "{{\"$name\":{}}}",
                    ordered(&[("id", json!(id.hyphenated().to_string())), ("name", json!(name)),])
                ))
            })
            .collect();
        // The anchor and the ghost from the copied representations' bodies, the page items' bounds and the boxes'
        // outlines.
        let folio = q
            .get::<PageOrder>(())
            .entries
            .iter()
            .find(|e| e.page == PageRef::Drawn(page_id))
            .map(|e| e.folio.clone());
        let tables = folio.and_then(|f| self.page_tables(&f));
        // The free texts and graphics among them (`free`): they may lie outside the drawing area.
        let mut free: Vec<usize> = Vec::new();
        let mut bodies: Vec<[i64; 4]> = Vec::new();
        for (_, r) in &lines {
            let body = match r {
                Record::Representation(rep) => tables
                    .as_ref()
                    .and_then(|t| t.reps.iter().find(|t| t.id == rep.id.as_uuid()))
                    .map(|t| t.body),
                Record::PageItem(item) => tables
                    .as_ref()
                    .and_then(|t| t.items.iter().find(|t| t.id == item.id.as_uuid()))
                    .map(|t| t.bounds),
                Record::StructureBox(b) => outline_bounds(b),
                _ => None,
            };
            let Some(body) = body else { continue };
            if let Record::PageItem(item) = r
                && matches!(item.kind, PageItemKind::FreeText(_) | PageItemKind::Graphic(_))
            {
                free.push(bodies.len());
            }
            bodies.push(body);
        }
        let min_x = bodies.iter().map(|b| b[0].min(b[2])).min().unwrap_or(0);
        let min_y = bodies.iter().map(|b| b[1].min(b[3])).min().unwrap_or(0);
        let anchor = (floor_to_grid(page.grid, min_x), floor_to_grid(page.grid, min_y));
        let ghost: Vec<[i64; 4]> = bodies
            .iter()
            .map(|b| [b[0] - anchor.0, b[1] - anchor.1, b[2] - anchor.0, b[3] - anchor.1])
            .collect();
        let page_kind = serde_json::to_value(&page.kind)
            .ok()
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_default();
        let mut members = vec![
            ("format", json!(ew_schema::FORMAT)),
            (
                "project",
                json!(q.project().id.as_uuid().hyphenated().to_string()),
            ),
            ("grid", json!([page.grid.num(), page.grid.den()])),
            ("page_kind", json!(page_kind)),
            ("anchor", json!([anchor.0, anchor.1])),
            ("ghost", json!(ghost)),
        ];
        if !free.is_empty() {
            members.push(("free", json!(free)));
        }
        let header = format!("{{\"$fragment\":{}}}", ordered(&members));
        let mut text = String::new();
        text.push_str(FRAGMENT_HEADER);
        text.push('\n');
        text.push_str(&header);
        text.push('\n');
        for (_, r) in &lines {
            text.push_str(&serde_json::to_string(r).unwrap_or_default());
            text.push('\n');
        }
        for (_, l) in &libs {
            text.push_str(l);
            text.push('\n');
        }
        for (_, l) in &node_lines {
            text.push_str(l);
            text.push('\n');
        }
        for l in &name_lines {
            text.push_str(l);
            text.push('\n');
        }
        Ok(CopiedFragment {
            text,
            records: lines.len(),
            counts: paste_counts_of(lines.iter().filter_map(|(_, r)| r.kind_name())),
            copies: libs.len(),
            dropped_connections,
            skipped: skipped.into_iter().collect(),
        })
    }

    /// Where a record that `rep.move` moves stands: its page and its place there (a representation's position, a page
    /// item's anchor point, a structure box's first vertex); `None` for a record that is gone or that no move takes. A
    /// cut's paste moves what it cut while each still stands where it stood (doc 06 §3.6).
    pub fn standing(&self, id: Uuid) -> Option<(Uuid, (i64, i64))> {
        let q = self.query();
        if let Some(r) = q.reps().get(Id::from_uuid(id)) {
            return Some((r.page.as_uuid(), (r.pos.x.0, r.pos.y.0)));
        }
        if let Some(i) = q.page_items().get(Id::from_uuid(id)) {
            return Some((i.page.as_uuid(), page_item_pos(i)?));
        }
        let b = q.structure_boxes().get(Id::from_uuid(id))?;
        let first = b.outline.first()?;
        Some((b.page.as_uuid(), (first.x.0, first.y.0)))
    }

    /// Whether `u` names a stored record of any kind the copy looks at (a device, function, page, potential
    /// definition): a selection of such IDs without a representation is [`CopyError::Empty`], not generated content.
    fn names_record(&self, q: &Q, u: Uuid) -> bool {
        q.devices().contains(Id::from_uuid(u))
            || q.functions().contains(Id::from_uuid(u))
            || q.pages().contains(Id::from_uuid(u))
            || q.potential_defs().contains(Id::from_uuid(u))
            || q.structure_nodes().contains(Id::from_uuid(u))
    }

    /// The "Copy tag list" text (FR-UI-040): the devices `ids` reach (a representation its functions' devices,
    /// a function its device, a device itself), each as its tag displayed on its main page, without repeats, in
    /// natural order, one per line with a final LF; empty for none.
    pub fn tag_list(&self, ids: &[Uuid]) -> String {
        let q = self.query();
        let mut devices: BTreeSet<Id<Device>> = BTreeSet::new();
        for u in ids {
            if let Some(r) = q.reps().get(Id::from_uuid(*u)) {
                devices.extend(drawn(r).filter_map(|f| q.functions().get(f).and_then(|f| f.device)));
            } else if let Some(f) = q.functions().get(Id::from_uuid(*u)) {
                devices.extend(f.device);
            } else if q.devices().contains(Id::from_uuid(*u)) {
                devices.insert(Id::from_uuid(*u));
            }
        }
        let mut tags: Vec<String> = devices
            .into_iter()
            .map(|d| crate::output::properties::device_tag_text(&q, d))
            .filter(|t| !t.is_empty())
            .collect();
        tags.sort_by(|a, b| ew_mltext::natural_cmp(a, b).then_with(|| a.cmp(b)));
        tags.dedup();
        tags.into_iter().map(|t| t + "\n").collect()
    }
}

/// A compact JSON object with its members in the given order (the header and `$node` lines).
fn ordered(members: &[(&str, Value)]) -> String {
    let parts: Vec<String> = members
        .iter()
        .map(|(k, v)| format!("{}:{v}", Value::from(*k)))
        .collect();
    format!("{{{}}}", parts.join(","))
}

/// The codes of a node's path, root first.
pub(crate) fn node_path(q: &Q, node: Id<StructureNode>) -> Vec<String> {
    let mut codes = Vec::new();
    let mut cur = Some(node);
    while let Some(n) = cur.and_then(|n| q.structure_nodes().get(n)) {
        if codes.len() > q.structure_nodes().len() {
            break;
        }
        codes.push(n.code.as_str().to_owned());
        cur = n.parent;
    }
    codes.reverse();
    codes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn depth_skips_strings() {
        assert_eq!(depth(r#"{"a":[[1]],"b":"[[[[["}"#), 3);
        assert_eq!(depth(r#"{"a":"\"[{"}"#), 1);
    }

    #[test]
    fn floor_to_grid_is_the_largest_point_not_greater() {
        let g = ew_units::Grid::QET_10PX;
        let p = g.at(7).unwrap().0;
        assert_eq!(floor_to_grid(g, p), p);
        assert_eq!(floor_to_grid(g, p + 1), p);
        assert_eq!(floor_to_grid(g, p - 1), g.at(6).unwrap().0);
        assert_eq!(floor_to_grid(g, -1), g.at(-1).unwrap().0);
    }
}
