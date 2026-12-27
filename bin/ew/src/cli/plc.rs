// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The PLC exchange (doc 10 §7): `ew export plc-aml`, `plc-xlsx` and `plcopen`, `ew import plc-aml`, `plc-xlsx` and
//! `instrument-list`, and `ew plc status`.

use clap::Args;
use clap::builder::{PossibleValue, TypedValueParser};

use super::*;
use ew_api::import::Said;

use ew_api::plc_exchange::{
    ExchangeDirection, ExchangeFormat, PlcExchangeError, PlcFormat, PlcImport, PlcOptions, field_text,
    object_text,
};

/// The line of a refused exchange.
fn refusal(e: &PlcExchangeError) -> String {
    error_line(e.said_by_default())
}

fn origin(subcommand: &str) -> ew_api::Origin {
    ew_api::Origin::Cli {
        subcommand: subcommand.to_owned(),
        confirmed: false,
    }
}

/// Saves after an exchange command; `false`, with the error printed, when the save fails.
fn save(session: &mut ew_api::Session, io: &mut Io<'_>) -> bool {
    match session.save() {
        Ok(r) => {
            warn_unreleased(r.unstable, &mut *io.err);
            true
        }
        Err(e) => {
            io.error(save_failed(&e));
            false
        }
    }
}

/// The document date of an exchange: `SOURCE_DATE_EPOCH`, else the model's (`None`).
fn document_date(env: &Env) -> Result<Option<ew_api::plc_exchange::Date>, String> {
    Ok(source_date(env)?.and_then(|d| ew_api::plc_exchange::Date::new(d.year, d.month, d.day).ok()))
}

impl Leaf for PlcAmlCli {
    const EXITS: &'static [Exit] = &[OK, USAGE_ETC];

    fn check(&self) -> Result<(), clap::Error> {
        self.plc.format_and_out("plc-aml").map(drop)
    }
}

impl Leaf for PlcXlsxCli {
    const EXITS: &'static [Exit] = &[OK, USAGE_ETC];

    fn check(&self) -> Result<(), clap::Error> {
        self.plc.format_and_out("plc-xlsx").map(drop)
    }
}

impl Leaf for PlcopenCli {
    const EXITS: &'static [Exit] = &[OK, USAGE_ETC];

    fn check(&self) -> Result<(), clap::Error> {
        self.plc.format_and_out("plcopen").map(drop)
    }
}

/// `ew export plc-aml | plc-xlsx | plcopen`: the configuration project as an exchange file in `--out`, written whole
/// or not at all; an AML file or a tag table is recorded in the project as the base of the next import's merge
/// (`plc.record_exchange`), which is saved.
pub(super) fn run_plc_export(word: &str, a: &PlcExportCli, io: &mut Io<'_>) -> i32 {
    let (format, out) = match a.format_and_out(word) {
        Ok(line) => line,
        Err(e) => return usage(&e, io),
    };
    let Some(dir) = project_dir(a.project.as_ref(), io) else {
        return 2;
    };
    let date = match document_date(io.env) {
        Ok(d) => d,
        Err(e) => {
            io.error(e);
            return 2;
        }
    };
    let mut session = match open_for_writing(&dir, origin("export plc"), io) {
        Ok(s) => s,
        Err(code) => return code,
    };
    let options = PlcOptions {
        config: a.config.clone(),
        stations: a.station.clone(),
        date,
        lang: a.lang.clone(),
        ..PlcOptions::default()
    };
    let export = match session.plc_export(format, &options) {
        Ok(e) => e,
        Err(e) => {
            errln!(io, "{}", refusal(&e));
            session.close();
            return 2;
        }
    };
    if let Err(e) = write_atomically(out, &export.bytes) {
        io.error(format_args!("{}: {e}", out.display()));
        session.close();
        return 2;
    }
    if let Some(record) = &export.record {
        if let Err(e) = session.execute(record) {
            io.error(format_args!(
                "the file is written, but the exchange is not recorded: {e}"
            ));
            session.close();
            return 2;
        }
        if !save(&mut session, io) {
            session.close();
            return 2;
        }
    }
    session.close();
    for w in &export.warnings {
        io.warning(w.english());
    }
    let [stations, modules, channels, tags] = export.counts;
    let plural = |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
    let mut tags_held = plural(tags, "tag", "tags");
    if export.by_address > 0 {
        tags_held.push_str(&format!(
            " ({} named by its address, its channel having no symbol name)",
            export.by_address
        ));
    }
    let held = if matches!(format, PlcFormat::TiaXlsx | PlcFormat::Plcopen) {
        tags_held
    } else {
        format!(
            "{}, {}, {} and {}",
            plural(stations, "station", "stations"),
            plural(modules, "module", "modules"),
            plural(channels, "channel", "channels"),
            tags_held
        )
    };
    outln!(
        io,
        "wrote {held}{}",
        if export.record.is_some() {
            "; the exchange is recorded in the project"
        } else {
            ""
        }
    );
    0
}

/// The text preview of an import: one line per change with its key, the parked objects and the removed ones, then
/// the counts.
fn import_text(
    import: &PlcImport,
    applied: bool,
    refusal: Option<&(ew_api::CmdError, Vec<String>)>,
) -> String {
    use std::fmt::Write as _;
    let side = |v: &Option<String>| v.clone().unwrap_or_else(|| "nothing".to_owned());
    // The changes Apply's refusal concerns: their rows say so.
    let named: &[String] = refusal.map_or(&[], |(_, changes)| changes.as_slice());
    let mut out = String::new();
    for say in &import.said {
        let _ = writeln!(out, "{}", ew_api::import::said_by_default(say));
    }
    for c in &import.plan.changes {
        // A conflict takes the project's value or the file's; `{}` takes the default.
        let default = match (c.state.word(), &c.default) {
            ("conflict", ew_api::plc_exchange::Choice::Ours) => "; by default the project's value stays",
            ("conflict", ew_api::plc_exchange::Choice::Theirs) => "; by default the file's value is taken",
            _ => "",
        };
        let refused = if named.contains(&c.id) {
            "; Apply refuses it"
        } else {
            ""
        };
        let _ = writeln!(
            out,
            "{}: {}: {} {} → {}{default}{refused}  [{}]",
            c.state.word(),
            c.subject,
            field_text(&c.object, &c.field).english(),
            side(&c.ours),
            side(&c.theirs),
            c.id
        );
    }
    for p in &import.plan.parking {
        let _ = writeln!(
            out,
            "parked: {} {} ({}){}  [{}]",
            object_text(&p.object).english(),
            p.name,
            if p.ambiguous {
                "several objects of the project match it"
            } else {
                "nothing in the project matches it"
            },
            if p.creatable {
                "; `create` creates it unplaced"
            } else {
                ""
            },
            p.id
        );
    }
    for (object, _, name) in &import.plan.removed {
        let _ = writeln!(
            out,
            "removed: {} {name} is no longer in the file",
            object_text(object).english()
        );
    }
    let _ = writeln!(
        out,
        "{} change(s), {} parked, {} removed{}",
        import.plan.changes.len(),
        import.plan.parking.len(),
        import.plan.removed.len(),
        if applied {
            "; applied and saved"
        } else {
            "; nothing is written: apply with --accept <choices.json> (`{}` takes every default)"
        }
    );
    if let Some((e, _)) = refusal {
        let _ = writeln!(out, "Apply is refused: {e}");
    }
    out
}

impl Leaf for ImportPlcAmlCli {
    const EXITS: &'static [Exit] = &[
        exit(0, "previewed, and with `--accept` applied and saved"),
        exit(
            2,
            "usage, open, read and save errors, a file that is no AML file, a refused choice",
        ),
    ];
    const RESULT: Option<&'static str> = Some(results::ImportPlcResult::AML);
}

impl Leaf for ImportPlcXlsxCli {
    const EXITS: &'static [Exit] = &[
        exit(0, "previewed, and with `--accept` applied and saved"),
        exit(
            2,
            "usage, open, read and save errors, a workbook without a tag table, a refused choice",
        ),
    ];
    const RESULT: Option<&'static str> = Some(results::ImportPlcResult::XLSX);
}

/// `ew import plc-aml | plc-xlsx <file>`: the preview of an exchange file against the configuration project, and
/// with `--accept <choices.json>` its `plc.apply_exchange` committed and the project saved.
pub(super) fn run_plc_import(schema: &str, a: &PlcImportCli, io: &mut Io<'_>) -> i32 {
    let Some(dir) = project_dir(a.project.as_ref(), io) else {
        return 2;
    };
    let bytes = match read_bounded(&a.file, ew_api::plc_exchange::max_file_bytes()) {
        Ok(b) => b,
        Err(e) => {
            io.error(format_args!("{}: {e}", a.file.display()));
            return 2;
        }
    };
    let resolutions = match &a.accept {
        None => None,
        Some(path) => match std::fs::read_to_string(path)
            .map_err(|e| e.to_string())
            .and_then(|t| serde_json::from_str(&t).map_err(|e| e.to_string()))
        {
            Ok(r) => Some(r),
            Err(e) => {
                io.error(format_args!(
                    "{}: {e}; the choices are a JSON object from a change's key or a parked object's ID to \
                     `ours`, `theirs` or `create`",
                    path.display()
                ));
                return 2;
            }
        },
    };
    let date = match document_date(io.env) {
        Ok(d) => d,
        Err(e) => {
            io.error(e);
            return 2;
        }
    };
    let apply = resolutions.is_some();
    let mut session = if apply {
        match open_for_writing(&dir, origin("import plc"), io) {
            Ok(s) => s,
            Err(code) => return code,
        }
    } else {
        match open_reader(&dir, "import plc", io) {
            Ok((s, _)) => s,
            Err(e) => {
                io.error(format_args!("{}: {e}", dir.display()));
                return 2;
            }
        }
    };
    let options = PlcOptions {
        config: a.config.clone(),
        date,
        lang: a.lang.clone(),
        complete: a.complete,
        resolutions: resolutions.unwrap_or_default(),
        ..PlcOptions::default()
    };
    let import = match session.plc_import(&file_name(&a.file), &bytes, &options) {
        Ok(i) => i,
        Err(e) => {
            errln!(io, "{}", refusal(&e));
            session.close();
            return 2;
        }
    };
    if apply {
        let committed = session
            .preview(&import.apply)
            .and_then(|preview| session.commit(preview));
        if let Err(e) = committed {
            io.error(e);
            session.close();
            return 2;
        }
        if !save(&mut session, io) {
            session.close();
            return 2;
        }
    }
    // Apply tried on a fork (its prevent rules run), so the preview says when Apply would be refused.
    let refusal = (!apply).then(|| session.plc_import_refusal(&import)).flatten();
    session.close();
    if a.json {
        out!(io, "{}", results::to_text(&import.result(schema, apply)));
    } else {
        out!(io, "{}", import_text(&import, apply, refusal.as_ref()));
    }
    0
}

impl Leaf for InstrumentListArgs {
    const EXITS: &'static [Exit] = &[OK, USAGE_ETC];
}

/// `ew import instrument-list <file>`: the rows of an instrument list against the configuration project, and with
/// `--apply` its `plc.apply_instrument_list` committed and the project saved.
pub(super) fn run_instrument_list(a: &InstrumentListArgs, io: &mut Io<'_>) -> i32 {
    let Some(dir) = project_dir(a.project.as_ref(), io) else {
        return 2;
    };
    let bytes = match read_bounded(&a.file, ew_api::catalog::table_limits().max_input_bytes) {
        Ok(b) => b,
        Err(e) => {
            io.error(format_args!("{}: {e}", a.file.display()));
            return 2;
        }
    };
    let mut session = match open_for_writing(&dir, origin("import instrument-list"), io) {
        Ok(s) => s,
        Err(code) => return code,
    };
    let preview = session
        .instrument_list(a.config.as_deref(), &file_name(&a.file), &bytes)
        .map_err(|e| refusal(&e))
        .and_then(|list| Ok((session.preview(&list.apply).map_err(error_line)?, list.said)));
    let (preview, said) = match preview {
        Ok(p) => p,
        Err(line) => {
            errln!(io, "{line}");
            session.close();
            return 2;
        }
    };
    let notices = preview.outcome().notices.clone();
    if a.apply {
        if let Err(e) = session.commit(preview) {
            io.error(e);
            session.close();
            return 2;
        }
        if !save(&mut session, io) {
            session.close();
            return 2;
        }
    }
    session.close();
    for say in &said {
        outln!(io, "{}", ew_api::import::said_by_default(say));
    }
    for n in &notices {
        outln!(io, "{n}", n = n.english());
    }
    outln!(
        io,
        "{}",
        if a.apply {
            "applied and saved"
        } else {
            "nothing is written: apply with --apply"
        }
    );
    0
}

/// The word of a format's or a direction's value in the project file (`aml`, `export`).
fn word(value: serde_json::Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

impl Leaf for PlcStatusArgs {
    const EXITS: &'static [Exit] = &[exit(0, "the status printed"), exit(2, "usage and open errors")];
    const RESULT: Option<&'static str> = Some(results::PlcStatusResult::SCHEMA);
}

/// `ew plc status [<file>]`: the last exchange of the configuration project, what changed in the project since
/// (EW-PLC-016), and whether `<file>` is the file last exchanged. Exit 0 with the status, 2 on usage and open errors.
pub(super) fn run_plc_status(a: &PlcStatusArgs, io: &mut Io<'_>) -> i32 {
    let Some(dir) = reader_dir(a.project.as_ref(), io) else {
        return 2;
    };
    let file = match &a.file {
        None => None,
        Some(path) => match read_bounded(path, ew_api::plc_exchange::max_file_bytes()) {
            Ok(b) => Some(b),
            Err(e) => {
                io.error(format_args!("{}: {e}", path.display()));
                return 2;
            }
        },
    };
    let session = match open_reader(&dir, "plc status", io) {
        Ok((s, _)) => s,
        Err(e) => {
            io.error(format_args!("{}: {e}", dir.display()));
            return 2;
        }
    };
    let status = session.plc_status(a.config.as_deref(), file.as_deref());
    session.close();
    let status = match status {
        Ok(s) => s,
        Err(e) => {
            errln!(io, "{}", refusal(&e));
            return 2;
        }
    };
    if a.json {
        let result = results::PlcStatusResult {
            schema: results::PlcStatusResult::SCHEMA.to_owned(),
            config: status.config.clone(),
            exchange: status.stamp.as_ref().map(|s| results::PlcStatusExchange {
                format: word(serde_json::json!(s.format)),
                version: s.version.clone(),
                direction: word(serde_json::json!(s.direction)),
                date: s.date.to_string(),
                file_sha256: s.file_sha256.to_string(),
            }),
            drift: status
                .drift
                .iter()
                .map(|(object, name, fields)| results::PlcStatusDrift {
                    object: object.name().to_owned(),
                    name: name.clone(),
                    fields: fields.clone(),
                })
                .collect(),
            same_file: status.same_file,
        };
        out!(io, "{}", results::to_text(&result));
        return 0;
    }
    match &status.stamp {
        None => outln!(io, "{}: not exchanged yet", status.config),
        Some(s) => outln!(
            io,
            "{}: last exchange: {}{} {} of {}",
            status.config,
            match s.format {
                ExchangeFormat::Aml => "AML",
                ExchangeFormat::TiaXlsx => "tag table",
                ExchangeFormat::Plcopen => "PLCopen XML",
                ExchangeFormat::Unknown(_) => "a format of a newer ElektraWatt",
            },
            s.version.as_ref().map(|v| format!(" {v}")).unwrap_or_default(),
            match s.direction {
                ExchangeDirection::Import => "import",
                _ => "export",
            },
            s.date
        ),
    }
    if status.stamp.is_some() {
        if status.drift.is_empty() {
            outln!(io, "the project is as exchanged");
        }
        for (object, name, fields) in &status.drift {
            let words = object_text(object);
            if fields.is_empty() {
                outln!(
                    io,
                    "changed since: {words} {name} (added or gone)",
                    words = words.english()
                );
            } else {
                let fields: Vec<String> = fields.iter().map(|f| field_text(object, f).english()).collect();
                outln!(
                    io,
                    "changed since: {words} {name}: {}",
                    fields.join(", "),
                    words = words.english()
                );
            }
        }
    }
    match status.same_file {
        Some(true) => outln!(io, "the file is the one last exchanged"),
        Some(false) => outln!(
            io,
            "the file is not the one last exchanged: `ew import plc-aml` (or `plc-xlsx`) previews what it changes"
        ),
        None => {}
    }
    0
}

/// `ew export plc-aml`, `plc-xlsx` and `plcopen`.
#[derive(Args, Clone, PartialEq, Eq, Debug)]
pub(crate) struct PlcExportCli {
    /// The project directory: the positional one or `--project`.
    #[command(flatten)]
    pub project: ProjectArg,
    /// The configuration project by name (default: the project's only one).
    #[arg(long, value_name = "name", allow_hyphen_values = true, overrides_with = "config", value_parser = tree::word)]
    pub(super) config: Option<String>,
    /// The AR APC version of `plc-aml`: 1.4.0 (default) or 1.2.0.
    #[arg(long, value_name = "version", overrides_with = "apc", value_parser = apc_version())]
    pub(super) apc: Option<ew_api::plc_exchange::ApcVersion>,
    /// A station to export, by its tag (repeatable; default: every station of the configuration project).
    #[arg(long, value_name = "tag", allow_hyphen_values = true, value_parser = tree::word)]
    pub(super) station: Vec<String>,
    /// The language of comments (`plc-xlsx`) and of the documentation (`plcopen`), as a language tag
    /// (default: the project's language).
    #[arg(long, value_name = "tag", overrides_with = "lang", value_parser = tree::word)]
    pub(super) lang: Option<String>,
    /// Leave person fields out; a PLC exchange file holds none either way.
    #[arg(long, overrides_with = "omit_personal_data")]
    pub(super) omit_personal_data: bool,
    /// The file to write (required).
    #[arg(long, value_name = "file", allow_hyphen_values = true, overrides_with = "out")]
    pub(super) out: Option<PathBuf>,
}

/// `ew import plc-aml` and `plc-xlsx`.
#[derive(Args, Clone, PartialEq, Eq, Debug)]
pub(crate) struct PlcImportCli {
    /// The exchange file: an AML file or a tag workbook.
    #[arg(value_name = "file", value_parser = path_word)]
    pub(super) file: PathBuf,
    /// The project directory: the positional one or `--project`.
    #[command(flatten)]
    pub project: ProjectArg,
    /// The configuration project by name (default: the project's only one).
    #[arg(long, value_name = "name", allow_hyphen_values = true, overrides_with = "config", value_parser = tree::word)]
    pub(super) config: Option<String>,
    /// The language of a tag workbook's comment column, as a language tag (default: the project's language).
    #[arg(long, value_name = "tag", overrides_with = "lang", value_parser = tree::word)]
    pub(super) lang: Option<String>,
    /// The file is complete: a station it does not hold was removed in the PLC software.
    #[arg(long, overrides_with = "complete")]
    pub(super) complete: bool,
    /// Print the preview and write nothing (the default without `--accept`).
    #[arg(long, overrides_with = "preview", conflicts_with = "accept")]
    pub(super) preview: bool,
    /// Apply the import with these choices: a JSON object from a change's key or a parked object's ID to `ours`,
    /// `theirs` or `create` (`{}` takes every default).
    #[arg(
        long,
        value_name = "choices.json",
        allow_hyphen_values = true,
        overrides_with = "accept"
    )]
    pub(super) accept: Option<PathBuf>,
    /// Print the result as JSON.
    #[arg(long, overrides_with = "json")]
    pub(super) json: bool,
}

/// An `export plc-aml --apc`.
fn apc_version() -> impl TypedValueParser<Value = ew_api::plc_exchange::ApcVersion> {
    one_of(
        ew_api::plc_exchange::ApcVersion::all()
            .iter()
            .map(|(v, text)| (PossibleValue::new(*text), *v))
            .collect(),
    )
}

/// The refusal of a PLC export without `--out`.
pub(super) const PLC_NEEDS_OUT: &str = "a PLC export writes a file: give `--out <file>`";

/// `ew export plc-aml`.
#[derive(Args, Clone, PartialEq, Eq, Debug)]
pub(crate) struct PlcAmlCli {
    /// The export's arguments.
    #[command(flatten)]
    pub(super) plc: PlcExportCli,
}

/// `ew export plc-xlsx`.
#[derive(Args, Clone, PartialEq, Eq, Debug)]
pub(crate) struct PlcXlsxCli {
    /// The export's arguments.
    #[command(flatten)]
    pub(super) plc: PlcExportCli,
}

/// `ew export plcopen`.
#[derive(Args, Clone, PartialEq, Eq, Debug)]
pub(crate) struct PlcopenCli {
    /// The export's arguments.
    #[command(flatten)]
    pub(super) plc: PlcExportCli,
}

impl PlcExportCli {
    /// The file format of `export <word>` (`plc-aml`, `plc-xlsx`, `plcopen`) and the file it writes: `--apc` is an
    /// option of `plc-aml` alone, and `--out` is needed.
    pub(super) fn format_and_out(
        &self,
        word: &str,
    ) -> Result<(ew_api::plc_exchange::PlcFormat, &PathBuf), clap::Error> {
        use ew_api::plc_exchange::PlcFormat;
        let format = match word {
            "plc-aml" => PlcFormat::Aml(self.apc.unwrap_or_default()),
            _ if self.apc.is_some() => {
                return Err(usage_error(
                    &["export", word],
                    "`--apc` is an option of `export plc-aml`",
                ));
            }
            "plc-xlsx" => PlcFormat::TiaXlsx,
            _ => PlcFormat::Plcopen,
        };
        let Some(out) = &self.out else {
            return Err(usage_error(&["export", word], PLC_NEEDS_OUT));
        };
        Ok((format, out))
    }
}

/// `ew import plc-aml`.
#[derive(Args, Clone, PartialEq, Eq, Debug)]
pub(crate) struct ImportPlcAmlCli {
    /// The import's arguments.
    #[command(flatten)]
    pub(super) plc: PlcImportCli,
}

/// `ew import plc-xlsx`.
#[derive(Args, Clone, PartialEq, Eq, Debug)]
pub(crate) struct ImportPlcXlsxCli {
    /// The import's arguments.
    #[command(flatten)]
    pub(super) plc: PlcImportCli,
}

/// The name of the file at `path` as a refusal names it.
fn file_name(path: &std::path::Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}
