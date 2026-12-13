// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The import driver: inputs → tables → emitters → sorted batch.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::Arc;

use ew_interop_api::{
    Code, ImportBatch, ImportContext, ImportError, ImportInput, ImportReport, Severity, SourceInfo, TablesSay,
};
use ew_schema::{ImportLineage, LibDocument, LineageAnchor, Record, Sha256};
use sha2::Digest;

use crate::csv::{self, CsvError, TableLimits};
use crate::emit::{self, Cx};
use crate::ids;
use crate::library::BuiltinLibrary;
use crate::schema;
use crate::table::{Findings, Table};
use crate::{IMPORTER_ID, IMPORTER_VERSION, LINEAGE_LABEL};

/// The CSV bootstrap (`ew import csv`, FR-IMP-022).
///
/// It reads the set of table files of one `tables/` directory, given as [`ImportInput`]s (file names only, never
/// paths; the host reads the files).
#[derive(Clone, Debug)]
pub struct TablesImporter {
    library: BuiltinLibrary,
    limits: TableLimits,
}

impl TablesImporter {
    /// An importer resolving symbol, FnDef and form keys in `library`, under the default [`TableLimits`].
    pub fn new(library: BuiltinLibrary) -> TablesImporter {
        TablesImporter {
            library,
            limits: TableLimits::default(),
        }
    }

    /// The same importer under `limits` (per table file; `ImportContext::limits.max_input_bytes` bounds every
    /// file and their sum as well).
    pub fn with_limits(self, limits: TableLimits) -> TablesImporter {
        TablesImporter { limits, ..self }
    }

    /// The importer ID, also `ImportLineage.importer`.
    pub fn id(&self) -> &'static str {
        IMPORTER_ID
    }

    /// The importer version.
    pub fn version(&self) -> &'static str {
        IMPORTER_VERSION
    }

    /// Imports the tables `inputs` into a new project.
    ///
    /// The bootstrap creates the project, whose ID is `v5(ns, "project|<key>")` ([`ids::project_id`]):
    /// `ctx.project` must be nil or the derived ID. `ctx.lineage` must be absent or the golden lineage.
    ///
    /// # Errors
    ///
    /// [`ImportError::LimitExceeded`] for more than `ctx.limits.max_input_files` files, a file or a total above the
    /// limits, a table above the row, column or cell limits; [`ImportError::Malformed`] for a repeated file
    /// name, a missing or unusable `project.csv`, or a `ctx.project` that is neither nil nor the derived project ID;
    /// [`ImportError::Unsupported`] for another lineage.
    /// Everything else is a report entry.
    pub fn import(&self, inputs: &[ImportInput], ctx: &ImportContext) -> Result<ImportBatch, ImportError> {
        let ns = ids::golden_namespace();
        if let Some(l) = ctx.lineage
            && l.namespace != ns
        {
            return Err(ImportError::unsupported(
                ew_interop_api::RefuseSay::TablesLineageOnly,
            ));
        }
        if inputs.len() as u64 > u64::from(ctx.limits.max_input_files) {
            return Err(ImportError::limit(
                ew_interop_api::LimitWhat::TableFiles,
                u64::from(ctx.limits.max_input_files),
            ));
        }
        let max_total = ctx.limits.max_input_bytes;
        let mut total: u64 = 0;
        let mut by_name: BTreeMap<&str, &ImportInput> = BTreeMap::new();
        for input in inputs {
            total = total.saturating_add(input.bytes().len() as u64);
            if by_name.insert(input.name(), input).is_some() {
                return Err(ImportError::malformed(
                    ew_interop_api::RefuseSay::TablesFileTwice {
                        file: ew_interop_api::Datum::from_file(input.name()),
                    },
                    None,
                ));
            }
        }
        if total > max_total {
            return Err(ImportError::limit(
                ew_interop_api::LimitWhat::InputSize,
                max_total,
            ));
        }
        let limits = TableLimits {
            max_file_bytes: self.limits.max_file_bytes.min(max_total),
            max_rows: self.limits.max_rows.min(ctx.limits.max_table_rows as usize),
            max_columns: self.limits.max_columns.min(ctx.limits.max_table_columns as usize),
            ..self.limits
        };

        let mut findings = Findings::default();
        let mut tables: BTreeMap<&'static str, Table> = BTreeMap::new();
        for (name, input) in &by_name {
            let Some(stem) = name.strip_suffix(".csv") else {
                findings.at(
                    Code::DROPPED_BY_DESIGN,
                    Severity::Info,
                    name,
                    None,
                    None,
                    TablesSay::FileNotCsv,
                );
                continue;
            };
            let Some(spec) = schema::ALL.iter().find(|s| s.name == stem) else {
                findings.at(
                    Code::DROPPED_BY_DESIGN,
                    Severity::Warning,
                    name,
                    None,
                    None,
                    TablesSay::TableUnknown,
                );
                continue;
            };
            match csv::parse(input.bytes(), &limits) {
                Ok(t) => {
                    if let Some(t) =
                        Table::new(*spec, name, Arc::clone(input.bytes()), t, ctx.mode, &mut findings)
                    {
                        tables.insert(spec.name, t);
                    }
                }
                Err(e) => match table_refusal(&e) {
                    Err((what, limit)) => {
                        return Err(ImportError::LimitExceeded {
                            say: ew_interop_api::RefuseSay::LimitOf {
                                limit_what: what,
                                file: ew_interop_api::Datum::from_file(*name),
                                limit: limit.into(),
                            }
                            .into(),
                        });
                    }
                    Ok((say, line)) => {
                        findings.at(Code::MALFORMED_ITEM, Severity::Error, name, None, line, say)
                    }
                },
            }
        }

        // The project row decides the project ID, which the project-local parts need.
        let project_key = tables
            .get("project")
            .and_then(|t| t.rows().next())
            .map(|r| r.key().to_owned())
            .filter(|k| !k.is_empty())
            .ok_or_else(|| ImportError::malformed(ew_interop_api::RefuseSay::TablesNoProject, None))?;
        let project_id = ids::project_id(&project_key);
        let nil = ew_ids::Id::from_uuid(ew_ids::Uuid::nil());
        if ctx.project != nil && ctx.project != project_id {
            return Err(ImportError::malformed(
                ew_interop_api::RefuseSay::TablesProjectMismatch {
                    context: ew_interop_api::Datum::from_file(ctx.project.to_string()),
                    key: ew_interop_api::Datum::from_file(project_key.as_str()),
                    project: ew_interop_api::Datum::from_file(project_id.to_string()),
                },
                Some(2),
            ));
        }
        let mut cx = Cx::new(&self.library, project_id);
        cx.findings = findings;

        let t = |name: &str| tables.get(name);
        emit::parts::emit(
            &mut cx,
            t("parts"),
            t("part_cps"),
            t("part_templates"),
            t("cable_cores"),
            t("part_plc"),
        );
        emit::project::emit_structure(&mut cx, t("structure"));
        emit::project::emit_external_refs(&mut cx, t("external_refs"));
        emit::project::emit_sections(&mut cx, t("sections"));
        emit::project::emit_pages(&mut cx, t("pages"));
        let projects = emit::plc::read_config_projects(&mut cx, t("plc_config_projects"));
        emit::devices::emit_devices(&mut cx, t("devices"));
        emit::devices::emit_terminals(&mut cx, t("terminals"));
        emit::plc::emit_config_projects(&mut cx, projects);
        emit::devices::emit_functions(&mut cx, t("functions"));
        emit::devices::emit_representations(&mut cx, t("representations"));
        emit::connect::register_junctions(&mut cx, t("junctions"));
        emit::connect::emit_conductors(&mut cx, t("conductors"));
        emit::connect::emit_connections(&mut cx, t("connections"));
        emit::connect::emit_junctions(&mut cx, t("junctions"));
        emit::connect::emit_potentials(&mut cx, t("potentials"));
        emit::connect::emit_bonds(&mut cx, t("bonds"));
        emit::plc::emit_channels(&mut cx, t("channels"));
        emit::plc::emit_device_links(&mut cx, t("device_links"));
        // The bus nets after the functions their masters and member orders name, then the ports.
        let lnets = emit::bus::emit_logical_nets(&mut cx, t("logical_nets"));
        let pnets = emit::bus::emit_physical_nets(&mut cx, t("physical_nets"));
        emit::bus::emit_bus_ports(&mut cx, t("bus_ports"), &lnets, &pnets);
        emit::assembly::emit_assembly_configs(&mut cx, t("assembly_configs"));
        emit::layout::emit(
            &mut cx,
            t("layout_spaces"),
            t("enclosures"),
            t("carriers"),
            t("placements"),
        );
        // The surface views of the panel-layout pages, after the surfaces they show.
        emit::project::emit_surface_views(&mut cx, t("pages"));
        emit::project::emit_report_blocks(&mut cx, t("report_blocks"));
        emit::project::emit_revisions(&mut cx, t("revisions"), t("parties"));
        let profiles = emit::profiles::emit(&mut cx, t("profiles"), t("colour_profile"), t("size_profile"));
        let project = emit::project::emit_project(&mut cx, t("project"), t("parties"), profiles);
        if project.is_none() {
            return Err(ImportError::malformed(
                ew_interop_api::RefuseSay::TablesProjectUnusable,
                None,
            ));
        }
        // The manifest digest: file names and SHA-256 of every input, in name order.
        let mut manifest = String::new();
        for (name, input) in &by_name {
            let _ = write!(manifest, "{name}\0");
            for b in input.sha256() {
                let _ = write!(manifest, "{b:02x}");
            }
            manifest.push('\n');
        }
        let digest: [u8; 32] = sha2::Sha256::digest(manifest.as_bytes()).into();

        cx.records.push(Record::ImportLineage(ImportLineage {
            id: ids::lineage_id(),
            v: 1,
            importer: IMPORTER_ID.parse().expect("a valid identifier"),
            source_name: "tables".into(),
            anchor: LineageAnchor::Fixed(LINEAGE_LABEL.parse().expect("a valid identifier")),
            namespace: ew_ids::Id::from_uuid(ns),
            last_source_sha256: Some(Sha256(digest)),
            last_run: None,
            extra: Default::default(),
        }));

        let mut records = std::mem::take(&mut cx.records);
        records.sort_by_key(|r| (r.kind().and_then(|k| k.rank()), r.id()));
        let mut lib = self.library.closure(&cx.used_lib);
        lib.append(&mut cx.local_lib);
        lib.sort_by_key(|d: &LibDocument| (d.kind().map(|k| k.name()), crate::library::doc_id(d)));

        let mut report = ImportReport::new(
            IMPORTER_ID,
            IMPORTER_VERSION,
            SourceInfo {
                name: "tables".into(),
                sha256: digest,
                size: total,
                format: "golden-csv".into(),
                format_version: Some("1".into()),
                detail: None,
            },
        );
        for r in &records {
            if let Some(k) = r.kind_name() {
                *report.stats.per_kind.entry(k.to_owned()).or_default() += 1;
            }
        }
        for d in &lib {
            if let Some(k) = d.kind() {
                *report.stats.per_kind.entry(k.name().to_owned()).or_default() += 1;
            }
        }
        let entries = std::mem::take(&mut cx.findings).finish();
        // A row dropped is an error that names the row's key; the findings about a whole table name none.
        report.stats.dropped = entries
            .iter()
            .filter(|e| {
                e.severity == Severity::Error && e.location.as_ref().is_some_and(|l| l.item.is_some())
            })
            .count() as u32;
        report.entries = entries;
        Ok(ImportBatch {
            records,
            lib,
            assets: Vec::new(),
            report,
        })
    }
}

/// The refusal of the table `file` that is not one of the dialect ([`table_refusal`]): the limit it exceeds, else the
/// finding at its line, worded by the program's import texts.
pub fn csv_refusal(file: &str, e: &CsvError) -> ew_interop_api::ImportError {
    match table_refusal(e) {
        Err((what, limit)) => ew_interop_api::ImportError::LimitExceeded {
            say: ew_interop_api::RefuseSay::LimitOf {
                limit_what: what,
                file: ew_interop_api::Datum::from_file(file),
                limit: limit.into(),
            }
            .into(),
        },
        Ok((say, line)) => ew_interop_api::ImportError::Said {
            file: file.to_owned(),
            row: None,
            line,
            say: say.into(),
        },
    }
}

/// What a table that is not one of the dialect says: the finding and its line, or, for a limit the table exceeds, the
/// limit's name and value (the whole import is refused).
pub(crate) fn table_refusal(
    e: &CsvError,
) -> Result<(TablesSay, Option<u32>), (ew_interop_api::LimitWhat, u64)> {
    let said = |say: TablesSay, line: u32| Ok((say, Some(line)));
    match *e {
        CsvError::TooLarge { limit } => Err((ew_interop_api::LimitWhat::FileSize, limit)),
        CsvError::TooManyRows { limit } => Err((ew_interop_api::LimitWhat::RowCount, limit as u64)),
        CsvError::TooManyCells { limit } => Err((ew_interop_api::LimitWhat::CellCount, limit as u64)),
        CsvError::TooManyColumns { limit, .. } => Err((ew_interop_api::LimitWhat::ColumnCount, limit as u64)),
        CsvError::CellTooLong { limit, .. } => Err((ew_interop_api::LimitWhat::CellSize, limit as u64)),
        CsvError::Bom => Ok((TablesSay::CsvBom, None)),
        CsvError::Empty => Ok((TablesSay::CsvEmpty, None)),
        CsvError::EmptyColumnName { column } => Ok((
            TablesSay::CsvEmptyColumnName {
                column: column.into(),
            },
            None,
        )),
        CsvError::DuplicateColumn { ref name } => Ok((
            TablesSay::CsvDuplicateColumn {
                name: ew_interop_api::Datum::from_file(name),
            },
            None,
        )),
        CsvError::NotUtf8 { line } => said(TablesSay::CsvNotUtf8 { line: line.into() }, line),
        CsvError::EmptyLine { line } => said(TablesSay::CsvEmptyLine { line: line.into() }, line),
        CsvError::StrayQuote { line, column } => said(
            TablesSay::CsvStrayQuote {
                line: line.into(),
                column: column.into(),
            },
            line,
        ),
        CsvError::StrayCr { line, column } => said(
            TablesSay::CsvStrayCr {
                line: line.into(),
                column: column.into(),
            },
            line,
        ),
        CsvError::UnterminatedQuote { line, column } => said(
            TablesSay::CsvUnterminatedQuote {
                line: line.into(),
                column: column.into(),
            },
            line,
        ),
        CsvError::RaggedRow {
            line,
            expected,
            found,
        } => said(
            TablesSay::CsvRaggedRow {
                line: line.into(),
                expected: expected.into(),
                found: found.into(),
            },
            line,
        ),
    }
}
