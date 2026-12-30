// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The EPLAN importer: reads EPLAN's files into plain import data under the importer contract of `ew-interop-api`,
//! within fixed bounds. It holds the symbol import (EDZ archives, PXF macro drawings, the SLK companion tables), the
//! part import (`read_parts`: EDZ part packages and parts XML, doc 14 §5.2, §5.3) and the report spreadsheets
//! (`read_report`, §5.4).
//!
//! Not here: what the program does with the result (the import dialog and its commands are in `ew-api` and
//! `ew-viewmodel`); the archive and 7z bounds are in `archive.rs` and `seven.rs`.

#![forbid(unsafe_code)]

mod archive;
mod documents;
mod macro_fns;
mod parts;
mod pxf;
mod report;
mod seven;
pub mod slk;

pub use parts::{
    FluidFn, FndefMap, FndefMapError, FndefMapWhy, IMPORTER_ID, IMPORTER_VERSION, PartsRead, PointOf, is_edz,
    read_parts,
};
pub use report::{
    REPORT_IMPORTER_ID, REPORT_IMPORTER_VERSION, ReportMap, ReportTable, ReportTarget, read_report,
    report_presets,
};
use std::collections::BTreeMap;

use ew_interop_api::{Code, EplanSay, ReportEntry, Severity, SourceLocation};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Maximum compressed archive input.
pub const MAX_INPUT: u64 = 32 * 1024 * 1024;
/// Maximum individual archive entry or standalone XML.
pub const MAX_FILE: u64 = 4 * 1024 * 1024;
/// Maximum total unpacked archive bytes.
pub const MAX_TOTAL: u64 = 64 * 1024 * 1024;
/// Maximum EDZ of a parts import, which brings the part's documents (doc 14 §11).
pub const MAX_EDZ: u64 = 128 * 1024 * 1024;
/// Maximum total unpacked bytes of an EDZ of a parts import: of a ZIP what it reads, of a 7-Zip all it holds.
pub const MAX_EDZ_UNPACKED: u64 = 256 * 1024 * 1024;

/// The most findings one read lists (doc 14 §11 "Report volume").
pub(crate) const MAX_ENTRIES: usize = 1_000;

/// The findings `entries` of `file`, ended by one EW-IMP-001 entry that counts those left out beyond [`MAX_ENTRIES`].
pub(crate) fn with_not_listed(
    mut entries: Vec<ReportEntry>,
    suppressed: &BTreeMap<Code, u32>,
    file: &str,
) -> Vec<ReportEntry> {
    let count: u32 = suppressed.values().sum();
    if count > 0 {
        let say = EplanSay::FindingsCapped {
            count: count.into(),
            limit: MAX_ENTRIES.into(),
        };
        entries.push(
            ReportEntry::new(Code::LIMIT, Severity::Error, say).at(SourceLocation {
                file: file.to_owned(),
                ..SourceLocation::default()
            }),
        );
    }
    entries
}

/// The refusal keys of the reader's bounds, one per limit; [`limit_of`] names each with its value.
pub(crate) const OVER_INPUT: &str = "eplan-limit-input";
pub(crate) const OVER_MEMBER: &str = "eplan-limit-member";
pub(crate) const OVER_TOTAL: &str = "eplan-limit-total";
pub(crate) const OVER_EDZ: &str = "eplan-limit-edz";
pub(crate) const OVER_EDZ_UNPACKED: &str = "eplan-limit-edz-total";
pub(crate) const OVER_FILES: &str = "eplan-limit-files";
pub(crate) const OVER_RATIO: &str = "eplan-limit-ratio";
pub(crate) const OVER_ENTRIES: &str = "eplan-limit-entries";
pub(crate) const OVER_DESCRIPTOR: &str = "eplan-limit-descriptor";
pub(crate) const OVER_XML_NODES: &str = "eplan-limit-xml-nodes";
pub(crate) const OVER_XML_ATTRIBUTES: &str = "eplan-limit-xml-attributes";
pub(crate) const OVER_XML_DEPTH: &str = "eplan-limit-xml-depth";
pub(crate) const OVER_XML_PER_ELEMENT: &str = "eplan-limit-xml-per-element";
pub(crate) const OVER_XML_VALUE: &str = "eplan-limit-xml-value";
pub(crate) const OVER_SYMBOL_ITEMS: &str = "eplan-limit-symbol-items";
pub(crate) const OVER_READ_ITEMS: &str = "eplan-limit-read-items";
pub(crate) const OVER_SYMBOLS: &str = "eplan-limit-symbols";

/// Why the reader refuses its input: by a key of its own (`eplan-…`, a bound's [`limit_of`]), or in the contract's
/// words where it names more than a key can: an archive's entry by its name, why the name is refused or that the
/// archive holds it twice.
#[derive(Debug)]
pub enum ReadError {
    /// A key of the reader.
    Key(String),
    /// A refusal in the contract's words.
    Refused(ew_interop_api::ImportError),
}

impl From<String> for ReadError {
    fn from(key: String) -> ReadError {
        ReadError::Key(key)
    }
}

impl From<&str> for ReadError {
    fn from(key: &str) -> ReadError {
        ReadError::Key(key.to_owned())
    }
}

/// A refusal by a key is that key.
impl PartialEq<&str> for ReadError {
    fn eq(&self, key: &&str) -> bool {
        matches!(self, ReadError::Key(k) if k == key)
    }
}

/// The limit a refusal key of this reader names, with its value; `None` for a key of another refusal. The window
/// words it as the importers' limits are worded ("input exceeds the … limit of …").
pub fn limit_of(key: &str) -> Option<(ew_interop_api::LimitWhat, u64)> {
    use ew_interop_api::LimitWhat as W;
    Some(match key {
        OVER_INPUT => (W::FileSize, MAX_INPUT),
        OVER_MEMBER => (W::ArchiveEntrySize, MAX_FILE),
        OVER_TOTAL => (W::ExpandedArchiveSize, MAX_TOTAL),
        OVER_EDZ => (W::FileSize, MAX_EDZ),
        OVER_EDZ_UNPACKED => (W::ExpandedArchiveSize, MAX_EDZ_UNPACKED),
        OVER_FILES => (W::CollectionSize, MAX_TOTAL),
        OVER_RATIO => (W::ArchiveEntryExpansionRatio, seven::RATIO),
        OVER_ENTRIES => (W::ArchiveEntryCount, seven::MAX_COUNT),
        OVER_DESCRIPTOR => (W::FileSize, slk::MAX_DESCRIPTOR as u64),
        OVER_XML_NODES => (W::XmlNodeCount, pxf::MAX_TAGS as u64),
        OVER_XML_ATTRIBUTES => (W::XmlAttributeCount, pxf::MAX_EQUALS as u64),
        OVER_XML_DEPTH => (W::XmlDepth, pxf::MAX_DEPTH as u64),
        OVER_XML_PER_ELEMENT => (W::XmlAttributesPerElement, pxf::MAX_ATTRIBUTES as u64),
        OVER_XML_VALUE => (W::XmlAttributeSize, pxf::MAX_VALUE as u64),
        OVER_SYMBOL_ITEMS => (W::SymbolGraphics, SYMBOL_ITEMS as u64),
        OVER_READ_ITEMS => (W::ReadGraphics, READ_ITEMS as u64),
        OVER_SYMBOLS => (W::Symbols, SYMBOLS as u64),
        _ => return None,
    })
}

/// One editable drawing recovered from a source file. Geometry is in EW nanometres, y down.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ImportedSymbol {
    /// Source member name, never a filesystem path.
    pub source: String,
    /// Human name of the symbol, part or macro variant.
    pub name: String,
    /// Native SymbolDef primitive JSON.
    pub graphics: Vec<Value>,
    /// Symbol CP geometry and FnDef designation pairs.
    pub pins: Vec<Pin>,
    /// Stable diagnostic keys. An incomplete import requires explicit review in the editor.
    pub notes: Vec<String>,
}

/// A connection recovered from XML. Native-library references may need manual verification.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Pin {
    /// Printed designation.
    pub designation: String,
    /// Position in nanometres relative to insertion origin.
    pub position: [i64; 2],
    /// Outward direction when known; `None` requires author input.
    pub direction: Option<String>,
}

/// Import EDZ (7z/ZIP), PXF XML macros (.ema/.ems/.esl), or parts XML.
/// Native SLK databases use [`slk::directory`] and [`slk::read`] with bounded companion tables.
/// This byte-only entry point refuses binary input and unknown PXF revisions.
/// No filesystem extraction, linked-file loading or code execution occurs.
///
/// # Errors
/// Stable diagnostic key for unsupported, unsafe, malformed or oversized input; an archive's entry by its name.
pub fn read(bytes: &[u8], name: &str) -> Result<Vec<ImportedSymbol>, ReadError> {
    if bytes.len() as u64 > MAX_INPUT {
        return Err(OVER_INPUT.into());
    }
    let is_archive = bytes.starts_with(b"7z\xbc\xaf\x27\x1c") || bytes.starts_with(b"PK");
    let files = if is_archive {
        archive::read(bytes)?
    } else {
        vec![(archive::safe_name(name)?, bytes.to_vec())]
    };
    let mut result = Vec::new();
    let mut budget = Budget::default();
    // An archive member that is not read, or an XML of another kind, is reported on every symbol.
    let mut skipped = false;
    for (name, data) in files {
        let lower = name.to_ascii_lowercase();
        if ![".xml", ".pxf", ".ema", ".ems", ".esl", ".slk"]
            .iter()
            .any(|e| lower.ends_with(e))
        {
            skipped = true;
            continue;
        }
        if lower.ends_with("manifest.xml") || lower.ends_with("manufacturer.xml") {
            continue;
        }
        if data.len() as u64 > MAX_FILE {
            return Err(OVER_MEMBER.into());
        }
        let text = text(&data)?;
        if !text.trim_start_matches('\u{feff}').trim_start().starts_with('<') {
            return Err("eplan-binary-unsupported".into());
        }
        let doc = pxf::xml(&text)?;
        match doc.root_element().tag_name().name() {
            "EplanPxfRoot" => result.extend(pxf::read(&doc, &name, &mut budget)?),
            "partsmanagement" => result.extend(parts(&doc, &name, &mut budget)?),
            _ if !is_archive => return Err("eplan-format-unsupported".into()),
            _ => skipped = true,
        }
    }
    if result.is_empty() {
        return Err("eplan-no-symbols".into());
    }
    if skipped {
        for symbol in &mut result {
            symbol.notes.push("eplan-archive-skipped".into());
        }
    }
    Ok(result)
}

/// The text of an XML member: UTF-8, or UTF-16 after its byte-order mark.
fn text(data: &[u8]) -> Result<std::borrow::Cow<'_, str>, String> {
    let utf16 = |rest: &[u8], unit: fn([u8; 2]) -> u16| {
        if !rest.len().is_multiple_of(2) {
            return Err("eplan-binary-unsupported".to_owned());
        }
        let units: Vec<u16> = rest.as_chunks::<2>().0.iter().map(|c| unit(*c)).collect();
        String::from_utf16(&units)
            .map(std::borrow::Cow::Owned)
            .map_err(|_| "eplan-binary-unsupported".to_owned())
    };
    match data {
        [0xff, 0xfe, rest @ ..] => utf16(rest, u16::from_le_bytes),
        [0xfe, 0xff, rest @ ..] => utf16(rest, u16::from_be_bytes),
        _ => std::str::from_utf8(data)
            .map(std::borrow::Cow::Borrowed)
            .map_err(|_| "eplan-binary-unsupported".to_owned()),
    }
}

/// The distance between connection points the file gives no place of their own, in nm.
pub(crate) const PIN_STEP: i64 = 4_000_000;
/// The most graphics, and the most connection points, of one imported symbol.
const SYMBOL_ITEMS: usize = 4096;
/// The most graphics and connection points of one read, all its symbols together (M25-p2#2), as many as the SLK
/// reader's graphics.
const READ_ITEMS: usize = 65_536;
/// The most symbols of one read.
const SYMBOLS: usize = 512;

/// One budget across a read and every document in it: each symbol, graphic and connection point is counted
/// before it is added, so a read never holds more than the limits above.
#[derive(Default)]
pub(crate) struct Budget {
    items: usize,
    symbols: usize,
}

impl Budget {
    /// One more graphic or connection point, for a symbol that holds `held` of its kind already.
    pub(crate) fn item(&mut self, held: usize) -> Result<(), String> {
        if held >= SYMBOL_ITEMS {
            return Err(OVER_SYMBOL_ITEMS.into());
        }
        if self.items >= READ_ITEMS {
            return Err(OVER_READ_ITEMS.into());
        }
        self.items += 1;
        Ok(())
    }

    /// One more symbol.
    pub(crate) fn symbol(&mut self) -> Result<(), String> {
        if self.symbols >= SYMBOLS {
            return Err(OVER_SYMBOLS.into());
        }
        self.symbols += 1;
        Ok(())
    }
}

fn parts(
    doc: &roxmltree::Document<'_>,
    source: &str,
    budget: &mut Budget,
) -> Result<Vec<ImportedSymbol>, String> {
    let mut out = Vec::new();
    for part in doc.descendants().filter(|n| n.has_tag_name("part")) {
        let name = part
            .attribute("P_ARTICLE_PARTNR")
            .unwrap_or("Imported part")
            .to_owned();
        let mut pins = Vec::new();
        // The first variant gives the pins, as the parts import has it.
        let variant = part.descendants().find(|n| n.has_tag_name("variant"));
        for template in (variant.unwrap_or(part).descendants()).filter(|n| n.has_tag_name("functiontemplate"))
        {
            for designation in template
                .attribute("connectionDesignation")
                .unwrap_or("")
                .split(['\n', '\r', '¶'])
            {
                let designation = designation.trim();
                if designation.is_empty() {
                    continue;
                }
                budget.item(pins.len())?;
                pins.push(Pin {
                    designation: designation.into(),
                    position: [0, (pins.len() as i64 + 1) * PIN_STEP],
                    direction: Some("left".into()),
                });
            }
        }
        if pins.is_empty() {
            continue;
        }
        budget.symbol()?;
        budget.item(0)?;
        let height = (pins.len() as i64 + 1) * PIN_STEP;
        let mut graphics =
            vec![json!({"rect":{"rect":[[4_000_000,0],[24_000_000,height]],"stroke":{"pen":"p026"}}})];
        for pin in &pins {
            budget.item(graphics.len())?;
            graphics.push(json!({"line":{"from":pin.position,"to":[4_000_000,pin.position[1]],"stroke":{"pen":"p026"}}}));
        }
        out.push(ImportedSymbol {
            source: source.into(),
            name,
            graphics,
            pins,
            notes: vec!["eplan-generated-body".into(), "eplan-function-review".into()],
        });
    }
    Ok(out)
}
