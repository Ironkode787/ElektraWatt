// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The PLC exchange of a session (doc 10 §4, §7): the files a configuration project is exported as, the preview of
//! a file that comes back, the exchange status and the instrument list.
//!
//! Nothing here writes: an export returns the file's bytes and the `plc.record_exchange` command that records them
//! as the base of the next merge (an AML file or a tag table; PLCopen XML never comes back and is not recorded); an
//! import returns its preview (the merge of `ew-plc` on the session's snapshot)
//! and the `plc.apply_exchange` command whose own run makes the same merge, so what was previewed is what is
//! applied. The host writes the file, runs the command and saves.
//!
//! - [`Session::plc_export`]: AML AR APC 1.4.0 or 1.2.0 on CAEX 2.15, the TIA "PLC Tags" workbook, or the PLCopen XML
//!   global variable list. An AML or PLCopen export is refused while a symbol is no IEC identifier under the
//!   configuration project's strict policy (EW-PLC-005, FR-PLC-047). The dates of a file are the export's document
//!   date: the caller's, else the model's edited date, never the clock (NFR-REL-07), so the same model and options
//!   give the same bytes (FR-EXP-006). No file holds a person field, with or without the personal-data option
//!   (FR-EXP-009).
//! - [`Session::plc_import`]: an AML file (CAEX 2.15 or 3.0) or a TIA tag workbook, read under the limits of doc 14
//!   §11 and inside `catch_unwind`.
//! - [`Session::plc_status`]: what changed since the last exchange (the drift of EW-PLC-016), and whether a file is
//!   the one last exchanged.
//! - [`Session::instrument_list`]: an instrument list (CSV or XLSX) as the `plc.apply_instrument_list` command.

use std::collections::BTreeMap;
use std::fmt;

use ew_caex::{AmlOptions, ExchangeImage, read_aml, write_aml};
use ew_checks::Rule as _;
use ew_derive::Q;
use ew_ids::Id;
use ew_import_catalog::sheet::{SheetTable, read_sheet};
use ew_import_catalog::{SourceFormat, TableKind};
use ew_interop_api::{Limits, Say};
use ew_plc::{MergeOptions, Plan, Projection, Vocabulary};
use ew_schema::{Device, ExchangeStamp, PlcConfigProject, Sha256};
use serde_json::{Value, json};
use sha2::Digest as _;

use crate::commands::{ApplyExchange, ApplyInstrumentList, RecordExchange};
use crate::{AnyCommand, Session};

pub use ew_caex::ApcVersion;
pub use ew_commands::commands::{field_text, object_text};
pub use ew_plc::{Choice, FieldName, State, field_name, object_key};
pub use ew_schema::{Date, ExchangeDirection, ExchangeFormat, ExchangeObject};

/// The largest exchange file a host reads (doc 14 §11): the input limit of the AML reader.
pub fn max_file_bytes() -> u64 {
    Limits::default().max_input_bytes
}

/// A file format of the PLC exchange.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PlcFormat {
    /// AutomationML AR APC in the given version, on CAEX 2.15.
    Aml(ApcVersion),
    /// The TIA Portal "PLC Tags" workbook.
    TiaXlsx,
    /// PLCopen XML with the global variable list.
    Plcopen,
}

impl PlcFormat {
    fn stamp(self) -> (ExchangeFormat, Option<String>) {
        match self {
            PlcFormat::Aml(v) => (ExchangeFormat::Aml, Some(v.text().to_owned())),
            PlcFormat::TiaXlsx => (ExchangeFormat::TiaXlsx, None),
            PlcFormat::Plcopen => (ExchangeFormat::Plcopen, Some("2.01".to_owned())),
        }
    }

    /// The file extension of the format: `aml`, `xlsx` or `xml`.
    pub fn extension(self) -> &'static str {
        match self {
            PlcFormat::Aml(_) => "aml",
            PlcFormat::TiaXlsx => "xlsx",
            PlcFormat::Plcopen => "xml",
        }
    }
}

/// What an export or import is asked.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct PlcOptions {
    /// The configuration project by name; `None`: the project's only one.
    pub config: Option<String>,
    /// The stations to export, by tag; empty: every station of the configuration project.
    pub stations: Vec<String>,
    /// The document date; `None`: the model's edited date.
    pub date: Option<Date>,
    /// The language of comments in a tag table and of the documentation in PLCopen XML, which print a text as pages and
    /// lists do (`MlText::text_in`); `None`: the project's ([`ew_derive::print_language`]).
    pub lang: Option<String>,
    /// An import's file is complete: what it does not hold was removed in the PLC software.
    pub complete: bool,
    /// An import's choices: the key of a change or the ID of a parked object, with `ours`, `theirs` or `create`.
    pub resolutions: BTreeMap<String, String>,
}

/// Why an exchange was refused.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum PlcExchangeError {
    /// The project has no configuration project of that name (the name, the names it has).
    NoConfig(Option<String>, Vec<String>),
    /// No station of the configuration project has that tag.
    NoStation(String),
    /// Symbols that are no IEC identifiers block the export (EW-PLC-005): the findings.
    InvalidSymbols(Vec<ew_checks::Finding>),
    /// The reader refused the file (a limit, a file that is no table or no AML): what the program words in the reader's
    /// language ([`crate::import::Said`]).
    Refused(ew_interop_api::ImportError),
    /// The sheet is no tag table.
    TagTable(ew_plc::tia::TagTableError),
    /// The table is no instrument list.
    InstrumentList(ew_plc::instrument::InstrumentListError),
    /// The tag table cannot be written as a workbook.
    Unwritable(ew_reports::xlsx::XlsxError),
    /// Reading the file (its name) panicked; the model is as it was (NFR-REL-12).
    Panicked(String),
}

impl PlcExchangeError {
    /// The error as a text of the program's words; the findings of a blocked export in `lang`.
    ///
    /// Every variant is worded here, none by a fallback: a variant added to the error does not compile until it has its
    /// words in both languages.
    fn text(&self, lang: &str) -> crate::Text {
        use ew_plc::instrument::InstrumentListError as I;
        use ew_plc::tia::TagTableError as T;
        use ew_reports::xlsx::XlsxError as X;
        let unreadable = ew_checks::rules::imp::unreadable_with;
        match self {
            PlcExchangeError::NoConfig(None, names) if names.is_empty() => text!("plc-no-config"),
            PlcExchangeError::NoConfig(None, names) => text!("plc-config-several", names.join(", ")),
            PlcExchangeError::NoConfig(Some(name), names) if names.is_empty() => {
                text!("plc-config-named-none", name.as_str())
            }
            PlcExchangeError::NoConfig(Some(name), names) => {
                text!("plc-config-named", name.as_str(), names.join(", "))
            }
            PlcExchangeError::NoStation(tag) => text!("plc-no-station", tag.as_str()),
            PlcExchangeError::InvalidSymbols(findings) => text!(
                "plc-invalid-symbols",
                ew_l10n::listed(
                    &findings
                        .iter()
                        .map(|f| ew_checks::messages::render(f, lang))
                        .collect::<Vec<_>>()
                )
            ),
            PlcExchangeError::Refused(e) => unreadable(ew_checks::rules::imp::refusal_text(e)),
            PlcExchangeError::TagTable(T::MissingColumns { name, address }) => {
                unreadable(text!("plc-tag-table-columns", *name, *address))
            }
            PlcExchangeError::InstrumentList(I::MissingColumns) => {
                unreadable(text!("plc-instrument-columns", "tag", "signal type"))
            }
            PlcExchangeError::InstrumentList(I::BadSignal { row, tag, word }) => unreadable(text!(
                "plc-instrument-signal",
                row.to_string(),
                tag.as_str(),
                word.as_str()
            )),
            PlcExchangeError::InstrumentList(I::TagTwice { row, tag }) => {
                unreadable(text!("plc-instrument-twice", row.to_string(), tag.as_str()))
            }
            PlcExchangeError::Unwritable(X::TooManyRows(_, rows)) => text!(
                "plc-unwritable-rows",
                rows.to_string(),
                ew_reports::xlsx::MAX_SHEET_ROWS.to_string()
            ),
            PlcExchangeError::Unwritable(X::TooManyColumns(..) | X::Zip(_) | X::NoBaseDigest(_)) => {
                text!("plc-unwritable")
            }
            // The stop of an importer, in its one set of words.
            PlcExchangeError::Panicked(file) => {
                crate::import::Refusal::Panicked { file: file.clone() }.text()
            }
        }
    }
}

/// The words of the error in `lang`.
impl crate::import::Said for PlcExchangeError {
    fn said(&self, lang: &str) -> String {
        crate::import::text_in(&self.text(lang), lang)
    }
}

/// The error for a log: a refusal of the reader as its plain kind line; the rest in the command line's words.
impl fmt::Display for PlcExchangeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PlcExchangeError::Refused(e) => write!(f, "the file cannot be read: {}", e.say()),
            other => f.write_str(&crate::import::Said::said_by_default(other)),
        }
    }
}

impl std::error::Error for PlcExchangeError {}

/// An exported file with the command that records it.
#[derive(Clone, PartialEq, Debug)]
pub struct PlcExport {
    /// The file's bytes.
    pub bytes: Vec<u8>,
    /// A name for the file: the configuration project's name with the format's extension.
    pub file_name: String,
    /// `plc.record_exchange` for this file: run it once the file is written. `None` for PLCopen XML, which never
    /// comes back and so is no base of a merge.
    pub record: Option<RecordExchange>,
    /// What the reader of the file should know (addresses no import has confirmed), by key: a window says it in its
    /// language, the command line in English.
    pub warnings: Vec<crate::Text>,
    /// The stations, modules, channels and tags in the file.
    pub counts: [usize; 4],
    /// The tags among them named by their address: connected channels without a symbol.
    pub by_address: usize,
}

/// The preview of an import with the command that applies it.
#[derive(Clone, PartialEq, Debug)]
pub struct PlcImport {
    /// The merge: the changes, the parked objects and the removed ones.
    pub plan: Plan,
    /// `plc.apply_exchange` for this file with the given resolutions.
    pub apply: AnyCommand,
    /// What the table's reader says of a tag table beside its rows; empty for an AML file.
    pub said: Vec<Say>,
}

/// An instrument list read: the command that applies it and what the table's reader says of the file beside its rows.
#[derive(Debug)]
pub struct InstrumentList {
    /// `plc.apply_instrument_list` with the list's rows.
    pub apply: ApplyInstrumentList,
    /// The reader's findings.
    pub said: Vec<Say>,
}

impl PlcImport {
    /// The preview as the result of `ew import plc-aml --json` or `plc-xlsx --json` (`schema` names which): every
    /// change with its key, its sides and what the merge makes of it, the parked objects and the removed ones.
    pub fn result(&self, schema: &str, applied: bool) -> crate::cli_results::ImportPlcResult {
        use crate::cli_results::{ImportPlcChange, ImportPlcParked, ImportPlcRemoved, ImportPlcResult};
        let word = |v: Value| v.as_str().map(str::to_owned);
        ImportPlcResult {
            schema: schema.to_owned(),
            changes: self
                .plan
                .changes
                .iter()
                .map(|c| ImportPlcChange {
                    id: c.id.clone(),
                    object: c.object.name().to_owned(),
                    subject: c.subject.clone(),
                    field: c.field.clone(),
                    label: field_text(&c.object, &c.field).english(),
                    base: c.base.clone(),
                    ours: c.ours.clone(),
                    theirs: c.theirs.clone(),
                    group: c.group.as_ref().and_then(|g| word(json!(g))),
                    owner: c.owner.as_ref().and_then(|o| word(json!(o))),
                    state: c.state.word().to_owned(),
                    default: match c.default {
                        ew_plc::Choice::Ours => "ours",
                        ew_plc::Choice::Theirs => "theirs",
                    }
                    .to_owned(),
                    acceptable: c.acceptable,
                })
                .collect(),
            parking: self
                .plan
                .parking
                .iter()
                .map(|p| ImportPlcParked {
                    id: p.id.clone(),
                    object: p.object.name().to_owned(),
                    name: p.name.clone(),
                    reason: if p.ambiguous { "ambiguous" } else { "unmatched" }.to_owned(),
                    creatable: p.creatable,
                })
                .collect(),
            removed: self
                .plan
                .removed
                .iter()
                .map(|(o, _, name)| ImportPlcRemoved {
                    object: o.name().to_owned(),
                    name: name.clone(),
                })
                .collect(),
            applied,
            notices: self.said.iter().map(crate::import::said_by_default).collect(),
        }
    }
}

/// The exchange status of a configuration project (`ew plc status`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PlcStatus {
    /// The configuration project's name.
    pub config: String,
    /// The stamp of the last exchange; `None` before the first.
    pub stamp: Option<ExchangeStamp>,
    /// The objects that differ from the last exchange: the object's kind, its name and its differing fields (none
    /// for an object added or gone since).
    pub drift: Vec<(ExchangeObject, String, Vec<String>)>,
    /// Whether the given file is the one last exchanged (its SHA-256 is the stamp's); `None` without a file or a
    /// stamp.
    pub same_file: Option<bool>,
}

fn sha256(bytes: &[u8]) -> Sha256 {
    Sha256(sha2::Sha256::digest(bytes).into())
}

/// The model's date (FR-OUT-026): edited, else created, else 1980-01-01.
fn model_date(q: &Q) -> Date {
    let m = &q.project().master;
    m.edited
        .or(m.created)
        .or_else(|| Date::new(1980, 1, 1).ok())
        .expect("1980-01-01 is a date")
}

/// The configuration project named `name` (or with that ID), or the project's only one.
fn config_project(q: &Q, name: Option<&str>) -> Result<Id<PlcConfigProject>, PlcExchangeError> {
    let all: Vec<(Id<PlcConfigProject>, String)> = q
        .table::<PlcConfigProject>()
        .iter()
        .map(|(id, c)| (id, c.name.to_string()))
        .collect();
    let names = || all.iter().map(|(_, n)| n.clone()).collect();
    match name {
        Some(name) => all
            .iter()
            .find(|(id, n)| n == name || id.as_uuid().to_string() == name)
            .map(|(id, _)| *id)
            .ok_or_else(|| PlcExchangeError::NoConfig(Some(name.to_owned()), names())),
        None => match all.as_slice() {
            [(id, _)] => Ok(*id),
            _ => Err(PlcExchangeError::NoConfig(None, names())),
        },
    }
}

impl PlcOptions {
    /// The language the comments are in: the one asked for, else the one the project's pages print in.
    fn language(&self, q: &ew_derive::Q) -> Option<String> {
        (self.lang.clone()).or_else(|| ew_derive::print_language(q).map(|l| l.to_string()))
    }
}

impl Session {
    /// The configuration project `config` exported in `format` (doc 10 §4.3, §4.5, §4.6), with the command that
    /// records the export. `writer_version` is the program's version in the file's header.
    ///
    /// # Errors
    ///
    /// [`PlcExchangeError::NoConfig`], [`PlcExchangeError::NoStation`]; [`PlcExchangeError::InvalidSymbols`] for an
    /// AML or PLCopen export under the strict symbol policy; [`PlcExchangeError::Unwritable`] for a tag table larger
    /// than a sheet.
    pub fn plc_export(&self, format: PlcFormat, options: &PlcOptions) -> Result<PlcExport, PlcExchangeError> {
        let q = self.query();
        let cfg = config_project(&q, options.config.as_deref())?;
        let stations: Vec<Id<Device>> = options
            .stations
            .iter()
            .map(|tag| {
                let station: Option<Id<Device>> = self.resolve_reference(tag).ok().map(Id::from_uuid);
                station
                    .filter(|s| {
                        q.devices()
                            .get(*s)
                            .and_then(|d| d.aspects.plc_station.as_ref())
                            .is_some_and(|p| p.config_project == cfg)
                    })
                    .ok_or_else(|| PlcExchangeError::NoStation(tag.clone()))
            })
            .collect::<Result<_, _>>()?;
        if format != PlcFormat::TiaXlsx {
            let findings = ew_checks::rules::plc_wiring::InvalidSymbol.run(&q, &ew_checks::Scope::Cfg(cfg));
            if !findings.is_empty() {
                return Err(PlcExchangeError::InvalidSymbols(findings));
            }
        }
        let scope = (!stations.is_empty()).then_some(stations.as_slice());
        let projection = ew_plc::exchange_image(&q, cfg, scope)
            .ok_or_else(|| PlcExchangeError::NoConfig(options.config.clone(), Vec::new()))?;
        let lang = options.language(&q);
        let date = options.date.unwrap_or_else(|| model_date(&q));
        let name = projection.image.project.name.clone();
        let file_name = format!("{name}.{}", format.extension());
        // A file of tags (the TIA tag table, PLCopen XML) carries addresses that the PLC's own configuration decides:
        // until an import from the PLC software has set the module starts, they are this project's. An AML file carries
        // the configuration itself.
        let confirmed = q
            .table::<PlcConfigProject>()
            .get(cfg)
            .and_then(|c| c.ownership.as_ref())
            .is_some_and(|o| o.imported.is_some());
        let mut warnings = Vec::new();
        if !confirmed && !matches!(format, PlcFormat::Aml(_)) {
            warnings.push(text!("plc-export-unconfirmed"));
        }
        let bytes = match format {
            PlcFormat::Aml(apc) => write_aml(
                &projection.image,
                &AmlOptions {
                    apc,
                    file_name: file_name.clone(),
                    date: date.to_string(),
                    writer_version: env!("CARGO_PKG_VERSION").to_owned(),
                    project_title: name.clone(),
                    project_id: q.project().id.to_string(),
                },
            )
            .into_bytes(),
            PlcFormat::Plcopen => ew_plc::plcopen::write_gvl(
                &projection,
                &ew_plc::plcopen::GvlOptions {
                    date: date.to_string(),
                    writer_version: env!("CARGO_PKG_VERSION").to_owned(),
                    lang: lang.clone(),
                },
            )
            .into_bytes(),
            PlcFormat::TiaXlsx => {
                let rows = ew_plc::tia::tag_rows(&projection, lang.as_deref());
                ew_reports::xlsx::plain_xlsx(
                    ew_plc::tia::SHEET,
                    &rows,
                    ew_plc::tia::COLUMNS.len(),
                    ew_reports::xlsx::DateTime {
                        year: date.year(),
                        month: date.month(),
                        day: date.day(),
                        hour: 0,
                        minute: 0,
                        second: 0,
                    },
                )
                .map_err(PlcExchangeError::Unwritable)?
            }
        };
        let (stamp_format, version) = format.stamp();
        let record = (format != PlcFormat::Plcopen).then(|| RecordExchange {
            config_project: cfg,
            stations: stations.clone(),
            format: stamp_format,
            version,
            file_sha256: sha256(&bytes),
            date,
            comment_lang: lang.filter(|_| format == PlcFormat::TiaXlsx),
        });
        Ok(PlcExport {
            bytes,
            file_name,
            record,
            warnings,
            counts: counts(&projection),
            by_address: projection.tags.iter().filter(|t| t.by_address).count(),
        })
    }

    /// The preview of the exchange file `file`, read as `bytes` (an AML file, or a TIA tag workbook), against configuration project
    /// `config` (doc 10 §4.4, §4.5), with the command that applies it under `options.resolutions`.
    ///
    /// # Errors
    ///
    /// [`PlcExchangeError::NoConfig`]; [`PlcExchangeError::Refused`] for a file that is neither, is beyond a limit
    /// or is not well-formed, with the reader's reason; [`PlcExchangeError::Panicked`].
    pub fn plc_import(
        &self,
        file: &str,
        bytes: &[u8],
        options: &PlcOptions,
    ) -> Result<PlcImport, PlcExchangeError> {
        self.plc_import_read(options)?.run(file, bytes)
    }

    /// What [`Session::plc_import`] takes from the session (the configuration project, its image, its last exchange and
    /// its ownership), so that the file can be read and merged on another thread ([`PlcImportRead::run`]).
    ///
    /// # Errors
    ///
    /// [`PlcExchangeError::NoConfig`] when `options` names no configuration project of the project.
    pub fn plc_import_read(&self, options: &PlcOptions) -> Result<PlcImportRead, PlcExchangeError> {
        let q = self.query();
        let cfg = config_project(&q, options.config.as_deref())?;
        Ok(PlcImportRead {
            cfg,
            projection: ew_plc::exchange_image(&q, cfg, None),
            snapshot: ew_plc::snapshot(&q, cfg),
            ownership: q
                .table::<PlcConfigProject>()
                .get(cfg)
                .and_then(|c| c.ownership.clone()),
            date: options.date.unwrap_or_else(|| model_date(&q)),
            options: PlcOptions {
                lang: options.language(&q),
                ..options.clone()
            },
        })
    }
}

/// The read and merge of [`Session::plc_import`] without the session ([`Session::plc_import_read`]).
#[derive(Clone, Debug)]
pub struct PlcImportRead {
    cfg: Id<PlcConfigProject>,
    projection: Option<Projection>,
    snapshot: ew_plc::Snapshot,
    ownership: Option<ew_schema::Ownership>,
    date: Date,
    options: PlcOptions,
}

impl PlcImportRead {
    /// The preview of the exchange file `file`, read as `bytes`, as [`Session::plc_import`] makes it.
    ///
    /// # Errors
    ///
    /// As [`Session::plc_import`].
    pub fn run(&self, file: &str, bytes: &[u8]) -> Result<PlcImport, PlcExchangeError> {
        let options = &self.options;
        let (image, format, version, said) =
            guard(file, || read_exchange_file(bytes, options.lang.as_deref()))?;
        let vocabulary = match format {
            ExchangeFormat::TiaXlsx => Vocabulary::Tags {
                comment: ew_plc::tia::comment_field(options.lang.as_deref()),
            },
            _ => Vocabulary::All,
        };
        let projection = self
            .projection
            .as_ref()
            .ok_or_else(|| PlcExchangeError::NoConfig(options.config.clone(), Vec::new()))?;
        let plan = ew_plc::merge(
            projection,
            &self.snapshot,
            &image,
            &MergeOptions {
                ownership: self.ownership.as_ref(),
                complete: options.complete,
                vocabulary,
            },
        );
        // The resolutions are words a person gave (`--resolve`, the preview's choices): the engine reads and refuses them.
        let apply = AnyCommand::named::<ApplyExchange>(json!({
            "config_project": self.cfg.to_string(),
            "image": image,
            "format": format,
            "version": version,
            "file_sha256": sha256(bytes),
            "date": self.date,
            "complete": options.complete,
            "comment_lang": options.lang,
            "resolutions": options.resolutions,
        }));
        Ok(PlcImport { plan, apply, said })
    }
}

impl Session {
    /// What Apply of `import` would meet (doc 10 §4.4): its `plc.apply_exchange` tried on a fork, so its prevent rules
    /// run; `None` when it would commit, else the refusal and the keys of the changes it concerns (a change of a record
    /// the refusing rule names, or of the module of a channel it names), so that the preview says it before Apply.
    pub fn plc_import_refusal(&mut self, import: &PlcImport) -> Option<(crate::CmdError, Vec<String>)> {
        let e = self.preview(&import.apply).err()?;
        let named: std::collections::BTreeSet<ew_schema::AnyId> = match &e {
            crate::CmdError::Prevented { keys, .. } => {
                let q = self.query();
                let channels = q.table::<ew_schema::Channel>();
                keys.iter()
                    .flat_map(|(kind, id)| {
                        let module = (*kind == ew_schema::Kind::Channel)
                            .then(|| channels.get(id.cast()).map(|c| c.module.cast()))
                            .flatten();
                        [Some(*id), module].into_iter().flatten()
                    })
                    .collect()
            }
            _ => Default::default(),
        };
        let changes = (import.plan.changes.iter())
            .filter(|c| named.contains(&c.target))
            .map(|c| c.id.clone())
            .collect();
        Some((e, changes))
    }

    /// The exchange status of configuration project `config` (doc 10 §4.4, FR-PLC-035): its stamp, what differs
    /// from the last exchange, and whether `file` is the file last exchanged.
    ///
    /// # Errors
    ///
    /// [`PlcExchangeError::NoConfig`].
    pub fn plc_status(
        &self,
        config: Option<&str>,
        file: Option<&[u8]>,
    ) -> Result<PlcStatus, PlcExchangeError> {
        let q = self.query();
        let cfg = config_project(&q, config)?;
        let record = q.table::<PlcConfigProject>().get(cfg).cloned();
        let stamp = record.as_ref().and_then(|c| c.exchange.clone());
        Ok(PlcStatus {
            config: record.map(|c| c.name.to_string()).unwrap_or_default(),
            drift: ew_plc::drift(&q, cfg)
                .into_iter()
                .map(|(object, _, name, fields)| (object, name, fields))
                .collect(),
            same_file: file
                .zip(stamp.as_ref())
                .map(|(bytes, s)| sha256(bytes) == s.file_sha256),
            stamp,
        })
    }

    /// The instrument list `file`, read as `bytes` (a CSV, or the first sheet of a workbook; doc 10 §4.7, FR-PLC-050), as the
    /// `plc.apply_instrument_list` command for configuration project `config`.
    ///
    /// # Errors
    ///
    /// [`PlcExchangeError::NoConfig`]; [`PlcExchangeError::Refused`], [`PlcExchangeError::InstrumentList`] for a file that is no table or no instrument
    /// list, with the reason; [`PlcExchangeError::Panicked`].
    pub fn instrument_list(
        &self,
        config: Option<&str>,
        file: &str,
        bytes: &[u8],
    ) -> Result<InstrumentList, PlcExchangeError> {
        let q = self.query();
        let cfg = config_project(&q, config)?;
        let (rows, said) = guard(file, || {
            let limits = ew_import_catalog::table_limits();
            let format = SourceFormat::detect(bytes);
            let unreadable = |e: &ew_interop_api::ImportError| PlcExchangeError::Refused(e.clone());
            let names = ew_plc::instrument::column_names();
            let table = read_sheet(bytes, format, None, TableKind::List, &names, &limits)
                .map_err(|e| unreadable(&e))?;
            let rows = ew_plc::instrument::read_rows(&table.headers, &table.text_rows())
                .map_err(PlcExchangeError::InstrumentList)?;
            Ok((rows, sheet_said(&table)))
        })?;
        Ok(InstrumentList {
            apply: ApplyInstrumentList {
                config_project: cfg,
                rows,
            },
            said,
        })
    }
}

/// The stations, modules, channels and tags of a projection's image.
fn counts(projection: &Projection) -> [usize; 4] {
    let objects = ew_plc::objects(&projection.image);
    let of = |name: &str| objects.iter().filter(|o| o.object.name() == name).count();
    [of("station"), of("module"), of("channel"), of("tag")]
}

/// Runs a read of the foreign file `file` inside `catch_unwind` (NFR-REL-12).
fn guard<T>(file: &str, read: impl FnOnce() -> Result<T, PlcExchangeError>) -> Result<T, PlcExchangeError> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(read))
        .unwrap_or_else(|_| Err(PlcExchangeError::Panicked(file.to_owned())))
}

/// What the table's reader says of the file beside its rows.
fn sheet_said(table: &SheetTable) -> Vec<Say> {
    table
        .above_said()
        .into_iter()
        .chain(table.errors_said())
        .collect()
}

/// An exchange file as its image, with the format and version it is and what a table's reader says of it: a workbook
/// (a ZIP) is a TIA tag table, in which the comment column is the comment in `lang`; everything else is read as AML.
fn read_exchange_file(
    bytes: &[u8],
    lang: Option<&str>,
) -> Result<(ExchangeImage, ExchangeFormat, Option<String>, Vec<Say>), PlcExchangeError> {
    let unreadable = |e: &ew_interop_api::ImportError| PlcExchangeError::Refused(e.clone());
    if SourceFormat::detect(bytes) == SourceFormat::Xlsx {
        let limits = ew_import_catalog::table_limits();
        let (sheet, names) = (Some(ew_plc::tia::SHEET), ew_plc::tia::column_names());
        let table = read_sheet(bytes, SourceFormat::Xlsx, sheet, TableKind::List, &names, &limits)
            .map_err(|e| unreadable(&e))?;
        let image = ew_plc::tia::read_tags(&table.headers, &table.text_rows(), lang)
            .map_err(PlcExchangeError::TagTable)?;
        return Ok((composed(image), ExchangeFormat::TiaXlsx, None, sheet_said(&table)));
    }
    let image = read_aml(bytes, &Limits::default()).map_err(|e| unreadable(&e))?;
    Ok((composed(image), ExchangeFormat::Aml, None, Vec::new()))
}

/// `image` with every text in the composed form (NFC, FT-2543): a foreign file's texts are a person's input, so a symbol
/// or a comment whose accent the file writes as a character of its own is compared with the project's, and applied, as
/// the same text. The image is plain data, so its JSON form is normalised as the loader normalises a file's line.
fn composed(image: ExchangeImage) -> ExchangeImage {
    let Ok(mut value) = serde_json::to_value(&image) else {
        return image;
    };
    if !ew_schema::normalize_nfc(&mut value) {
        return image;
    }
    serde_json::from_value(value).unwrap_or(image)
}
