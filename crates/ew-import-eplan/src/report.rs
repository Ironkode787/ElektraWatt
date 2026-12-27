// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! EPLAN report spreadsheets, as a table and a column map, into a project without drawings (doc 14 §5.4, FR-IMP-029).
//!
//! The host reads the XLSX or CSV (`ew-import-catalog`'s readers) and hands the importer the header row and the data
//! rows with their lines; the importer keeps to the contract: bytes in a table, a [`ReportMap`] of the user's own
//! columns, records out.
//!
//! - **devices** (`designation`, `part`, `description`): one device each, unplaced, a black-box function, the tag the
//!   designation (a frozen tag, its structure prefix kept in `extra`);
//! - **terminals** (`strip`, `designation`, `level`): the strips and their terminals in file order; consecutive rows of
//!   one designation with rising levels are one multi-level terminal (EW-IMP-207);
//! - **connections** (`from`, `to`, `from_level`, `to_level`): `<strip designation>:<terminal designation>` on both
//!   ends; a connection joins the two terminals' connection points (the first side of the first, the second side of
//!   the other), of the level each end's level column names (1 without one): a terminal named at more levels is one
//!   multi-level terminal (EW-IMP-207). A connection with an end that no terminal of the file answers is dropped
//!   (EW-IMP-003): a device's connection points need its part, which a report does not give.
//!
//! The identity of every record is `v5(lineage namespace, "eplan:<table>:<row key>")` in the lineage `eplan` anchored on
//! the map's key, so a newer export of the same list is the same records (a re-import updates in place).

use std::collections::{BTreeMap, BTreeSet};

use ew_interop_api::ew_ids::{Id, Uuid, v5};
use ew_interop_api::ew_schema::{
    Connection, ConnectionKind, Device, DeviceAspects, DeviceKind, Endpoint, Extra, FnRole, Function,
    FunctionKind, ImportLineage, LevelSpec, LibDocument, LineageAnchor, MasterData, NumberSpec, Project,
    Record, Side, Strip, TagSign, TagSpec, Terminal, WireOverrides, split_designation, starter, tag_letters,
};
use ew_interop_api::{
    Code, EplanSay, ImportBatch, ImportError, ImportReport, ReportEntry, Say, Severity, SourceInfo,
    SourceLocation, SourceRef,
};
use ew_mltext::{Ident, MlText};
use serde::{Deserialize, Serialize};

/// The importer's lineage name.
pub const REPORT_IMPORTER_ID: &str = "eplan";

/// The importer's version, recorded in the report. From 2 on, a finding's line is the file's own; an import made by 1
/// shows no row.
pub const REPORT_IMPORTER_VERSION: &str = "2";

/// The key of the project record a report import creates.
const PROJECT_KEY: &str = "eplan:project";

/// What a report spreadsheet lists.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReportTarget {
    /// A device list.
    Devices,
    /// A terminal diagram.
    Terminals,
    /// A wire or connection list.
    Connections,
}

impl ReportTarget {
    /// The members a map of this target names, the required ones first.
    pub fn members(self) -> &'static [(&'static str, bool)] {
        match self {
            ReportTarget::Devices => &[("designation", true), ("part", false), ("description", false)],
            ReportTarget::Terminals => &[
                ("strip", true),
                ("designation", true),
                ("level", false),
                ("part", false),
            ],
            ReportTarget::Connections => &[
                ("from", true),
                ("to", true),
                ("from_level", false),
                ("to_level", false),
            ],
        }
    }
}

/// The saved mapping of one kind of report (doc 14 §5.4): the target, the sheet where the file has one, and the column
/// of each member by its header text.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReportMap {
    /// What the report lists.
    pub target: ReportTarget,
    /// The XLSX sheet (the first when absent).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sheet: Option<String>,
    /// The `header_row` of a mapping an earlier version saved: read and not used, for the names find the header row.
    #[serde(default, rename = "header_row", skip_serializing)]
    pub earlier_header_row: Option<u32>,
    /// Member → header text.
    pub columns: BTreeMap<String, String>,
}

impl ReportMap {
    /// Reads a map from TOML.
    ///
    /// # Errors
    ///
    /// The text of the problem: not TOML of this shape, an unknown member, or a required member without a column.
    pub fn from_toml(text: &str) -> Result<ReportMap, String> {
        let map: ReportMap = toml::from_str(text).map_err(|e| e.to_string())?;
        for key in map.columns.keys() {
            if !map.target.members().iter().any(|(m, _)| m == key) {
                return Err(format!("`{key}` is not a column of a {:?} report", map.target));
            }
        }
        for (m, required) in map.target.members() {
            if *required && map.columns.get(*m).is_none_or(|h| h.trim().is_empty()) {
                return Err(format!("the column of `{m}` is missing"));
            }
        }
        Ok(map)
    }

    /// The map as TOML.
    pub fn to_toml(&self) -> String {
        toml::to_string(self).unwrap_or_default()
    }
}

/// The presets that ship, by name (`devices-de`, `terminals-en`, ...): the headers of EPLAN's report exports in
/// German and English (`data/report-presets.toml`).
pub fn report_presets() -> BTreeMap<String, ReportMap> {
    #[derive(Deserialize)]
    struct File {
        preset: BTreeMap<String, ReportMap>,
    }
    toml::from_str::<File>(include_str!("../data/report-presets.toml"))
        .map(|f| f.preset)
        .unwrap_or_else(|e| unreachable!("the shipped report presets read: {e}"))
}

/// A report spreadsheet read as a table: the header row and the data rows, one cell per header.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ReportTable {
    /// The header row's line in the file.
    pub header_line: u32,
    /// The headers.
    pub headers: Vec<String>,
    /// The data rows, each with its line in the file.
    pub rows: Vec<(u32, Vec<String>)>,
    /// That rows above the header were not read, as the table's reader says it: a warning of the whole file.
    pub above: Option<Say>,
    /// The cells that hold a spreadsheet's error, as the table's reader says them: warnings, told after what the rows
    /// say, so that a column full of them leaves a dropped row among the findings listed.
    pub errors: Vec<Say>,
}

/// The findings of one import, capped.
struct Notes {
    file: String,
    entries: Vec<ReportEntry>,
    suppressed: BTreeMap<Code, u32>,
}

impl Notes {
    /// Adds a finding of the row on `line`; 0 is a finding of the whole file, which names no line.
    fn push(&mut self, code: Code, severity: Severity, line: u32, say: impl Into<Say>) {
        if self.entries.len() >= crate::MAX_ENTRIES {
            *self.suppressed.entry(code).or_default() += 1;
            return;
        }
        self.entries
            .push(ReportEntry::new(code, severity, say).at(SourceLocation {
                file: self.file.clone(),
                line: (line > 0).then_some(line),
                ..SourceLocation::default()
            }));
    }
}

/// Record IDs of the import.
#[derive(Clone, Copy)]
struct Ids {
    namespace: Uuid,
    lineage: Id<ImportLineage>,
}

impl Ids {
    fn id<T>(&self, key: &str) -> Id<T> {
        v5::imported_id(self.namespace, key)
    }
    fn source_ref(&self, key: &str) -> SourceRef {
        SourceRef {
            lineage: self.lineage,
            key: key.to_owned(),
            extra: BTreeMap::new(),
        }
    }
}

/// The member `member` of a map as the target's own table names it (a map holds only members of the table, so the
/// name of the table's entry is the member's; a name it does not hold, which a map read from a file refuses before this
/// is asked, is told apart by being empty).
fn report_member(target: &ReportTarget, member: &str) -> ew_interop_api::ReportMember {
    let name = target
        .members()
        .iter()
        .find(|(m, _)| *m == member)
        .map_or("", |(m, _)| *m);
    ew_interop_api::ReportMember::of(name)
}

fn ident(text: &str) -> Option<Ident> {
    Ident::from_input(text.trim()).ok()
}

/// The place a designation of a report begins with, and the tag of the rest ([`split_designation`],
/// [`TagSpec::written`]): the letter X where the text has none, and the sign shown, which a list often leaves out.
fn named(designation: &str) -> (&str, Option<TagSpec>) {
    let (place, product) = split_designation(designation);
    let mut tag = TagSpec::written(product, ew_mltext::ident!("X")).ok();
    if let Some(own) = tag.as_mut().and_then(|t| t.frozen.as_mut()) {
        own.sign = TagSign::Shown;
    }
    (place, tag)
}

/// Whether the terminal designation `text` is `name`, alone or with a number on either side (`PE`, `PE1`, `PE.2`, `PE-3`,
/// `PE 4`, `PE/5`, `1PE`).
fn is_numbered(text: &str, name: &str) -> bool {
    text.trim_matches(|c: char| c.is_ascii_digit() || "-. /".contains(c))
        .eq_ignore_ascii_case(name)
}

/// The terminal level in the cell `text` of the terminal `end` (`-X1:2`): 1 for an empty cell, and for a cell that is
/// no number, which is said.
fn level_of(text: &str, end: &str, line: u32, notes: &mut Notes) -> u8 {
    text.parse::<u8>().unwrap_or_else(|_| {
        if !text.is_empty() {
            notes.push(
                Code::MALFORMED_ITEM,
                Severity::Warning,
                line,
                EplanSay::LevelNotNumber {
                    level: ew_interop_api::Datum::from_file(text),
                    end: ew_interop_api::Datum::from_file(end),
                },
            );
        }
        1
    })
}

fn find<'t>(row: &'t [String], headers: &[String], map: &ReportMap, member: &str) -> &'t str {
    map.columns
        .get(member)
        .and_then(|h| headers.iter().position(|x| x == h.trim()))
        .and_then(|i| row.get(i))
        .map_or("", |c| c.trim())
}

/// Reads `table` through `map` into the records of a project without drawings: `source` names the file (never a path),
/// `key` the lineage (the map's key: the same report of another date is the same lineage), `sha256` the file's hash,
/// `fndefs` the starter function definitions the records name (`ew.fn.terminal`, `ew.fn.terminal-pe`, `ew.fn.blackbox`).
///
/// # Errors
///
/// [`ImportError::Malformed`] when a required column of the map is not in the table's headers, a column of the map
/// stands there twice or a function definition is missing; an optional column the table lacks and item-level problems
/// are report entries.
pub fn read_report(
    table: &ReportTable,
    map: &ReportMap,
    source: (&str, [u8; 32], u64),
    key: &str,
    fndefs: &[LibDocument],
) -> Result<ImportBatch, ImportError> {
    let (file, sha256, size) = source;
    let mut missing = Vec::new();
    for (member, header) in &map.columns {
        let columns = table.headers.iter().filter(|h| *h == header.trim()).count();
        if columns > 1 {
            return Err(ImportError::malformed(
                ew_interop_api::RefuseSay::ColumnTwice {
                    header: ew_interop_api::Datum::from_file(header.as_str()),
                },
                None,
            ));
        }
        if columns == 0 {
            let required = map.target.members().iter().any(|(m, r)| m == member && *r);
            if required {
                return Err(ImportError::malformed(
                    ew_interop_api::RefuseSay::ReportColumnMissing {
                        header: ew_interop_api::Datum::from_file(header.as_str()),
                        report_member: report_member(&map.target, member),
                    },
                    None,
                ));
            }
            missing.push((member, header));
        }
    }
    let def = |k: &str| -> Result<(Id<ew_interop_api::ew_schema::FnDef>, LibDocument), ImportError> {
        fndefs
            .iter()
            .find_map(|d| match d {
                LibDocument::Fndef(c) if c.item.meta.key.as_ref().is_some_and(|m| m.as_str() == k) => {
                    Some((c.id, d.clone()))
                }
                _ => None,
            })
            .ok_or_else(|| {
                ImportError::malformed(
                    ew_interop_api::RefuseSay::EplanFnDefMissing {
                        key: ew_interop_api::Datum::from_file(k),
                    },
                    None,
                )
            })
    };
    let (terminal, terminal_doc) = def(starter::FN_TERMINAL)?;
    let (terminal_pe, pe_doc) = def(starter::FN_TERMINAL_PE)?;
    let (blackbox, box_doc) = def(starter::FN_BLACKBOX)?;
    let namespace = v5::lineage_namespace(REPORT_IMPORTER_ID, &v5::LineageAnchor::Fixed(key))
        .map_err(|_| ImportError::malformed(ew_interop_api::RefuseSay::MapKeyNotName, None))?;
    let lineage_id: Id<ImportLineage> = v5::imported_id(namespace, "eplan:lineage");
    let ids = Ids {
        namespace,
        lineage: lineage_id,
    };
    let mut notes = Notes {
        file: file.to_owned(),
        entries: Vec::new(),
        suppressed: BTreeMap::new(),
    };
    if let Some(say) = &table.above {
        notes.push(Code::DROPPED_BY_DESIGN, Severity::Warning, 0, say.clone());
    }
    for (member, header) in missing {
        notes.push(
            Code::imp(206),
            Severity::Warning,
            table.header_line,
            EplanSay::ReportColumnMissing {
                header: ew_interop_api::Datum::from_file(header),
                report_member: report_member(&map.target, member),
            },
        );
    }
    for h in &table.headers {
        if !h.is_empty() && !map.columns.values().any(|m| m.trim() == h) {
            notes.push(
                Code::imp(206),
                Severity::Warning,
                table.header_line,
                EplanSay::ReportColumnUnmapped {
                    header: ew_interop_api::Datum::from_file(h),
                },
            );
        }
    }
    let mut records: Vec<Record> = Vec::new();
    let mut used: Vec<LibDocument> = Vec::new();
    // Terminals by (strip designation, terminal designation) → the function and the sides' CP.
    let mut answers: BTreeMap<(String, String), Id<Function>> = BTreeMap::new();
    let (mut dropped, mut folded) = (0u32, 0u32);
    match map.target {
        ReportTarget::Devices => {
            used.push(box_doc);
            // The part and the description of each designation as it is first listed.
            let mut listed: BTreeMap<&str, [&str; 2]> = BTreeMap::new();
            for (line, row) in &table.rows {
                let line = *line;
                let designation = find(row, &table.headers, map, "designation");
                if designation.is_empty() {
                    continue;
                }
                let (structure, tag) = named(designation);
                let Some(tag) = tag else {
                    notes.push(
                        Code::MALFORMED_ITEM,
                        Severity::Error,
                        line,
                        EplanSay::NotDesignation {
                            value: ew_interop_api::Datum::from_file(designation),
                        },
                    );
                    dropped += 1;
                    continue;
                };
                let dkey = format!("eplan:device:{designation}");
                let part = find(row, &table.headers, map, "part");
                let description = find(row, &table.headers, map, "description");
                if let Some(first) = listed.get(designation) {
                    notes.push(
                        Code::DROPPED_BY_DESIGN,
                        twice_severity(*first == [part, description]),
                        line,
                        EplanSay::ListedTwice {
                            value: ew_interop_api::Datum::from_file(designation),
                        },
                    );
                    continue;
                }
                listed.insert(designation, [part, description]);
                let mut extra = Extra::new();
                if !structure.is_empty() {
                    extra.insert("eplan.structure".into(), serde_json::json!(structure));
                }
                if !part.is_empty() {
                    extra.insert("eplan.part".into(), serde_json::json!(part));
                }
                let device: Id<Device> = ids.id(&dkey);
                records.push(Record::Device(Device {
                    id: device,
                    v: 1,
                    tag,
                    kind: None,
                    parent: None,
                    position: None,
                    structure: Default::default(),
                    parts: Vec::new(),
                    accessory_choices: Vec::new(),
                    function_text: MlText::neutral(description),
                    process_tag: None,
                    tech_data: Default::default(),
                    state: Default::default(),
                    source_ref: Some(ids.source_ref(&dkey)),
                    aspects: DeviceAspects::default(),
                    extra,
                    gland: None,
                    duty: None,
                }));
                records.push(Record::Function(function(&ids, &dkey, device, blackbox)));
            }
        }
        ReportTarget::Terminals | ReportTarget::Connections => {
            // The terminals of the file: from a terminal diagram, or for a connection list the terminals its ends name.
            used.push(terminal_doc);
            used.push(pe_doc);
            let mut seq: BTreeMap<String, u32> = BTreeMap::new();
            let mut strips: BTreeMap<String, Id<Device>> = BTreeMap::new();
            let mut last: Option<(String, String, u8)> = None;
            // Every row of a terminal diagram as it was read, to tell a terminal listed twice with other cells.
            let mut listed: BTreeSet<(String, String, u8, String)> = BTreeSet::new();
            let mut rows: Vec<(u32, String, String, u8, String)> = Vec::new();
            match map.target {
                ReportTarget::Terminals => {
                    for (line, row) in &table.rows {
                        let (strip, designation) = (
                            find(row, &table.headers, map, "strip"),
                            find(row, &table.headers, map, "designation"),
                        );
                        if strip.is_empty() && designation.is_empty() {
                            continue;
                        }
                        let text = find(row, &table.headers, map, "level");
                        let level = level_of(text, &format!("{strip}:{designation}"), *line, &mut notes);
                        let part = find(row, &table.headers, map, "part").to_owned();
                        rows.push((*line, strip.to_owned(), designation.to_owned(), level, part));
                    }
                }
                _ => {
                    for (line, row) in &table.rows {
                        for member in ["from", "to"] {
                            // Only a terminal strip ("X…") names terminals; a device pin is no terminal.
                            if let Some((s, d)) = find(row, &table.headers, map, member).split_once(':')
                                && tag_letters(split_designation(s).1)
                                    .is_some_and(|l| l.starts_with(['X', 'x']))
                            {
                                rows.push((
                                    *line,
                                    s.trim().to_owned(),
                                    d.trim().to_owned(),
                                    1,
                                    String::new(),
                                ));
                            }
                        }
                    }
                }
            }
            for (line, strip, designation, level, part) in rows {
                let again = !listed.insert((strip.clone(), designation.clone(), level, part.clone()));
                let (structure, tag) = named(&strip);
                let (Some(tag), Some(desig)) = (tag, ident(&designation)) else {
                    notes.push(
                        Code::MALFORMED_ITEM,
                        Severity::Error,
                        line,
                        EplanSay::NotStripAndTerminal {
                            value: ew_interop_api::Datum::from_file(format!("{strip}:{designation}")),
                        },
                    );
                    dropped += 1;
                    continue;
                };
                let skey = format!("eplan:strip:{strip}");
                let strip_id = *strips.entry(strip.clone()).or_insert_with(|| {
                    let id: Id<Device> = ids.id(&skey);
                    let mut extra = Extra::new();
                    if !structure.is_empty() {
                        extra.insert("eplan.structure".into(), serde_json::json!(structure));
                    }
                    records.push(Record::Device(Device {
                        id,
                        v: 1,
                        tag,
                        kind: None,
                        parent: None,
                        position: None,
                        structure: Default::default(),
                        parts: Vec::new(),
                        accessory_choices: Vec::new(),
                        function_text: MlText::default(),
                        process_tag: None,
                        tech_data: Default::default(),
                        state: Default::default(),
                        source_ref: Some(ids.source_ref(&skey)),
                        aspects: DeviceAspects {
                            strip: Some(Strip {
                                label_mode: Default::default(),
                                designation_scheme: None,
                                accessories: Vec::new(),
                                tag_print: Default::default(),
                                groups: Vec::new(),
                                field_side: Side::Side2,
                                extra: BTreeMap::new(),
                            }),
                            ..DeviceAspects::default()
                        },
                        extra,
                        gland: None,
                        duty: None,
                    }));
                    id
                });
                // Rising levels of one designation fold into the terminal they continue (EW-IMP-207).
                let previous = last.clone();
                if let Some((s, d, l)) = previous
                    && s == strip
                    && d == designation
                    && level > l
                {
                    let tkey = format!("eplan:terminal:{strip}:{designation}");
                    for r in &mut records {
                        if let Record::Device(dev) = r
                            && dev.source_ref.as_ref().is_some_and(|x| x.key == tkey)
                            && let Some(t) = dev.aspects.terminal.as_mut()
                        {
                            if t.levels.is_empty() {
                                t.levels.push(LevelSpec {
                                    level: l,
                                    role: Default::default(),
                                    designation: None,
                                    extra: BTreeMap::new(),
                                });
                            }
                            t.levels.push(LevelSpec {
                                level,
                                role: Default::default(),
                                designation: None,
                                extra: BTreeMap::new(),
                            });
                        }
                    }
                    folded += 1;
                    notes.push(
                        Code::imp(207),
                        Severity::Info,
                        line,
                        EplanSay::LevelFolded {
                            terminal: ew_interop_api::Datum::from_file(format!("{strip}:{designation}")),
                            level: u64::from(level).into(),
                        },
                    );
                    last = Some((strip, designation, level));
                    continue;
                }
                last = Some((strip.clone(), designation.clone(), level));
                let tkey = format!("eplan:terminal:{strip}:{designation}");
                if answers.contains_key(&(strip.clone(), designation.clone())) {
                    // A connection list names a terminal once per connection; a terminal diagram lists it once.
                    if map.target == ReportTarget::Terminals {
                        notes.push(
                            Code::DROPPED_BY_DESIGN,
                            twice_severity(again),
                            line,
                            EplanSay::ListedTwice {
                                value: ew_interop_api::Datum::from_file(format!("{strip}:{designation}")),
                            },
                        );
                    }
                    continue;
                }
                let n = seq.entry(strip.clone()).or_insert(0);
                *n += 1;
                let device: Id<Device> = ids.id(&tkey);
                let pe = is_numbered(&designation, "PE");
                if is_numbered(&designation, "PEN") {
                    notes.push(
                        Code::FOREIGN_VALUE,
                        Severity::Warning,
                        line,
                        EplanSay::PenTerminal {
                            terminal: ew_interop_api::Datum::from_file(format!("{strip}:{designation}")),
                        },
                    );
                }
                records.push(Record::Device(Device {
                    id: device,
                    v: 1,
                    tag: TagSpec::new(ident("X").unwrap_or(desig.clone()), None),
                    kind: Some(DeviceKind::Terminal),
                    parent: None,
                    position: None,
                    structure: Default::default(),
                    parts: Vec::new(),
                    accessory_choices: Vec::new(),
                    function_text: MlText::default(),
                    process_tag: None,
                    tech_data: Default::default(),
                    state: Default::default(),
                    source_ref: Some(ids.source_ref(&tkey)),
                    aspects: DeviceAspects {
                        terminal: Some(Terminal {
                            strip: strip_id,
                            seq: *n,
                            designation: desig,
                            levels: Vec::new(),
                            // A report says what a terminal is for, not how it is mounted: a person ticks the bond.
                            rail_bonded: false,
                            extra: BTreeMap::new(),
                        }),
                        ..DeviceAspects::default()
                    },
                    gland: None,
                    duty: None,
                    extra: if part.is_empty() {
                        Extra::new()
                    } else {
                        Extra::from([("eplan.part".to_owned(), serde_json::json!(part))])
                    },
                }));
                let f = function(&ids, &tkey, device, if pe { terminal_pe } else { terminal });
                answers.insert((strip, designation), f.id);
                records.push(Record::Function(f));
            }
            if map.target == ReportTarget::Connections {
                // The level of each end, where the map names a column for it (1 where it names none or the cell is
                // empty): a terminal an end names at another level lists its levels, the first included, and the end
                // joins that level's connection points (doc 08 §6.3, EW-IMP-207).
                let key_of = |text: &str| {
                    text.split_once(':')
                        .map(|(s, d)| (s.trim().to_owned(), d.trim().to_owned()))
                };
                let mut levels: Vec<[u8; 2]> = Vec::with_capacity(table.rows.len());
                let mut named: BTreeMap<(String, String), (u32, Vec<u8>)> = BTreeMap::new();
                for (line, row) in &table.rows {
                    let pair = [("from", "from_level"), ("to", "to_level")].map(|(member, level)| {
                        let text = find(row, &table.headers, map, member);
                        let level = level_of(find(row, &table.headers, map, level), text, *line, &mut notes);
                        if level != 1
                            && let Some(key) = key_of(text).filter(|k| answers.contains_key(k))
                        {
                            let (_, list) = named.entry(key).or_insert((*line, vec![1]));
                            if !list.contains(&level) {
                                list.push(level);
                            }
                        }
                        level
                    });
                    levels.push(pair);
                }
                for ((strip, designation), (line, list)) in &mut named {
                    list.sort_unstable();
                    let tkey = format!("eplan:terminal:{strip}:{designation}");
                    for r in &mut records {
                        if let Record::Device(dev) = r
                            && dev.source_ref.as_ref().is_some_and(|x| x.key == tkey)
                            && let Some(t) = dev.aspects.terminal.as_mut()
                        {
                            t.levels = list
                                .iter()
                                .map(|&level| LevelSpec {
                                    level,
                                    role: Default::default(),
                                    designation: None,
                                    extra: BTreeMap::new(),
                                })
                                .collect();
                        }
                    }
                    folded += 1;
                    let list: Vec<String> = list.iter().map(u8::to_string).collect();
                    notes.push(
                        Code::imp(207),
                        Severity::Info,
                        *line,
                        EplanSay::MultiLevelTerminal {
                            terminal: ew_interop_api::Datum::from_file(format!("{strip}:{designation}")),
                            levels: ew_interop_api::Datum::from_file(list.join(", ")),
                        },
                    );
                }
                // The connection point of side `side` (0 the first, 1 the second) of `level` of the terminal `text`
                // names: its own at level 1, else the copy its levels add (`Terminal::level_copies`).
                let own: BTreeMap<_, Vec<(u16, Option<u8>)>> = used
                    .iter()
                    .filter_map(|d| match d {
                        LibDocument::Fndef(c) => Some((
                            c.id,
                            c.item.cps.as_slice().iter().map(|p| (p.idx, p.level)).collect(),
                        )),
                        _ => None,
                    })
                    .collect();
                let end =
                    |records: &[Record], text: &str, level: u8, side: u16| -> Option<(Id<Function>, u16)> {
                        let key = key_of(text)?;
                        let f = answers.get(&key).copied()?;
                        if level == 1 {
                            return Some((f, side));
                        }
                        let tkey = format!("eplan:terminal:{}:{}", key.0, key.1);
                        let terminal = records.iter().find_map(|r| match r {
                            Record::Device(d) if d.source_ref.as_ref().is_some_and(|x| x.key == tkey) => {
                                d.aspects.terminal.as_ref()
                            }
                            _ => None,
                        })?;
                        let def = records.iter().find_map(|r| match r {
                            Record::Function(x) if x.id == f => Some(x.def),
                            _ => None,
                        })?;
                        terminal
                            .level_copies(own.get(&def)?)
                            .into_iter()
                            .find(|(_, of, l)| *of == side && *l == level)
                            .map(|(idx, _, _)| (f, idx))
                    };
                let mut pairs = 0u32;
                for ((line, row), [from_level, to_level]) in table.rows.iter().zip(levels) {
                    let line = *line;
                    let (from, to) = (
                        find(row, &table.headers, map, "from"),
                        find(row, &table.headers, map, "to"),
                    );
                    if from.is_empty() && to.is_empty() {
                        continue;
                    }
                    let (Some((a, a_idx)), Some((b, b_idx))) =
                        (end(&records, from, from_level, 0), end(&records, to, to_level, 1))
                    else {
                        notes.push(
                            Code::UNRESOLVED_REFERENCE,
                            Severity::Warning,
                            line,
                            EplanSay::ConnectionEndNotTerminal {
                                from: ew_interop_api::Datum::from_file(from),
                                to: ew_interop_api::Datum::from_file(to),
                            },
                        );
                        dropped += 1;
                        continue;
                    };
                    if a == b && from_level == to_level {
                        notes.push(
                            Code::MALFORMED_ITEM,
                            Severity::Warning,
                            line,
                            EplanSay::ConnectionToItself {
                                value: ew_interop_api::Datum::from_file(from),
                            },
                        );
                        dropped += 1;
                        continue;
                    }
                    // The key names a level other than 1, so a connection of level 1 keeps the key it had.
                    let at = |text: &str, level: u8| {
                        if level == 1 {
                            text.to_owned()
                        } else {
                            format!("{text}/{level}")
                        }
                    };
                    let ckey = format!("eplan:connection:{}>{}", at(from, from_level), at(to, to_level));
                    if records.iter().any(|r| matches!(r, Record::Connection(c) if c.source_ref.as_ref().is_some_and(|s| s.key == ckey))) {
                        continue;
                    }
                    pairs += 1;
                    records.push(Record::Connection(Connection {
                        id: ids.id(&ckey),
                        v: 1,
                        a: Endpoint::Cp(a, a_idx),
                        b: Endpoint::Cp(b, b_idx),
                        page: None,
                        route: Vec::new(),
                        kind: ConnectionKind::default(),
                        overrides: WireOverrides::default(),
                        number: NumberSpec::default(),
                        source_ref: Some(ids.source_ref(&ckey)),
                        computed: false,
                        extra: Extra::new(),
                    }));
                }
                if pairs > 0 {
                    notes.push(
                        Code::DROPPED_BY_DESIGN,
                        Severity::Info,
                        0,
                        EplanSay::ConnectionSidesAssumed,
                    );
                }
            }
        }
    }
    let placed = records
        .iter()
        .filter(|r| matches!(r, Record::Device(d) if d.extra.contains_key("eplan.structure")))
        .count();
    if placed > 0 {
        notes.push(
            Code::FOREIGN_VALUE,
            Severity::Info,
            0,
            EplanSay::PlacesInProperties { count: placed.into() },
        );
    }
    for say in &table.errors {
        notes.push(Code::DROPPED_BY_DESIGN, Severity::Warning, 0, say.clone());
    }
    let lineage = ImportLineage {
        id: lineage_id,
        v: 1,
        importer: ident(REPORT_IMPORTER_ID).unwrap_or_else(|| unreachable!("a valid importer name")),
        source_name: file.to_owned(),
        anchor: LineageAnchor::Fixed(
            ident(key)
                .ok_or_else(|| ImportError::malformed(ew_interop_api::RefuseSay::MapKeyNotName, None))?,
        ),
        namespace: Id::from_uuid(namespace),
        last_source_sha256: Some(ew_interop_api::ew_schema::Sha256(sha256)),
        last_run: None,
        extra: BTreeMap::new(),
    };
    records.push(Record::ImportLineage(lineage));
    records.push(Record::Project(Project {
        id: ids.id(PROJECT_KEY),
        v: 1,
        master: MasterData::default(),
        parties: Vec::new(),
        supply: None,
        control_voltage: None,
        rated_consumption: None,
        settings: Default::default(),
        languages: None,
        derivation_profile: ident("2027.1").unwrap_or_else(|| unreachable!("a valid profile key")),
        kind: Default::default(),
        source_ref: Some(ids.source_ref(PROJECT_KEY)),
        user_prop_defs: Vec::new(),
        user_props: Vec::new(),
        basic_project: None,
        extra: Extra::new(),
    }));
    records.sort_by_key(|r| (r.kind().and_then(|k| k.rank()), r.id()));
    used.sort_by_key(|d| match d {
        LibDocument::Fndef(c) => c.id.as_uuid(),
        _ => Uuid::nil(),
    });
    used.dedup_by_key(|d| match d {
        LibDocument::Fndef(c) => c.id.as_uuid(),
        _ => Uuid::nil(),
    });
    let mut report = ImportReport::new(
        REPORT_IMPORTER_ID,
        REPORT_IMPORTER_VERSION,
        SourceInfo {
            name: file.to_owned(),
            sha256,
            size,
            format: ew_interop_api::REPORT_FORMAT.to_owned(),
            format_version: None,
            detail: Some(format!("{:?}", map.target)),
        },
    );
    for r in &records {
        *report
            .stats
            .per_kind
            .entry(r.kind_name().unwrap_or("?").to_owned())
            .or_default() += 1;
    }
    report.stats.dropped = dropped;
    report.stats.inferred = folded;
    report.entries = crate::with_not_listed(notes.entries, &notes.suppressed, file);
    report.stats.suppressed = notes.suppressed;
    Ok(ImportBatch {
        records,
        lib: used,
        assets: Vec::new(),
        report,
    })
}

/// The severity of a row listed twice: a warning where the second says something else, which is not imported.
fn twice_severity(same: bool) -> Severity {
    if same { Severity::Info } else { Severity::Warning }
}

/// A main function of `device` of the function definition `def`.
fn function(ids: &Ids, key: &str, device: Id<Device>, def: Id<ew_interop_api::ew_schema::FnDef>) -> Function {
    Function {
        id: ids.id(&format!("{key}#function")),
        v: 1,
        device: Some(device),
        def,
        role: FnRole::Main,
        kind: FunctionKind::default(),
        cp_overrides: Default::default(),
        source_ref: Some(ids.source_ref(&format!("{key}#function"))),
        template_entry: None,
        bus_port: None,
        added: None,
        extra: Extra::new(),
    }
}
