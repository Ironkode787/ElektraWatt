// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `ew import edz` and `ew import parts-xml` (doc 14 §5.2, §5.3, §13): the parts of an EDZ or an EPLAN parts XML into
//! a writable library, or the previewed update of a project's part copies from them.

use std::path::PathBuf;

use ew_api::eplan;
use ew_api::import::Said;

use super::io::{Io, errln, outln};
use super::tree::Leaf;
use super::{TAKE_OVER_NOTE, no_library, save_failed};
use super::{library::index_warning, library::open_libraries, open::project_dir};
use crate::catalogue::{Exit, exit};

/// The arguments of `ew import edz` and `ew import parts-xml`.
#[derive(clap::Args, Clone, PartialEq, Eq, Debug)]
pub struct ImportEplanPartsArgs {
    /// The EDZ (7-Zip or ZIP), the EPLAN parts XML or the part XML.
    #[arg(value_name = "file")]
    pub file: PathBuf,
    /// The writable library to write the parts into: its key or ID (`ew lib list`).
    #[arg(
        long,
        value_name = "library",
        allow_hyphen_values = true,
        overrides_with = "library",
        required_unless_present = "project",
        conflicts_with = "project"
    )]
    pub library: Option<String>,
    /// Update the part copies of this project from the file instead: prints what would change.
    #[arg(
        long,
        value_name = "dir",
        allow_hyphen_values = true,
        overrides_with = "project"
    )]
    pub project: Option<PathBuf>,
    /// With `--project`: commit the update as one undo step and save the project.
    #[arg(long, overrides_with = "apply", requires = "project")]
    pub apply: bool,
    /// The parts' import date, YYYY-MM-DD.
    #[arg(long, value_name = "date", allow_hyphen_values = true, overrides_with = "as_of", value_parser = super::tree::date)]
    pub as_of: Option<ew_api::catalog::Date>,
    /// With `--library`: write changed parts as the next patch version.
    #[arg(long, overrides_with = "bump", requires = "library")]
    pub bump: bool,
    /// With `--library`: take a stale library lock over.
    #[arg(long, overrides_with = "take_over", requires = "library")]
    pub take_over: bool,
    /// A company library to find the library and the manufacturers in (repeatable).
    #[arg(long, value_name = "dir", allow_hyphen_values = true)]
    pub company: Vec<PathBuf>,
    /// Your own function-definition rows (`fndef-map.toml`), over the shipped table.
    #[arg(
        long,
        value_name = "file",
        allow_hyphen_values = true,
        overrides_with = "fndef_map"
    )]
    pub fndef_map: Option<PathBuf>,
}

/// The arguments of `ew import eplan-report`.
#[derive(clap::Args, Clone, PartialEq, Eq, Debug)]
pub struct ImportEplanReportArgs {
    /// The report export: an XLSX workbook or a CSV.
    #[arg(value_name = "file")]
    pub file: PathBuf,
    /// The new project's directory: absent or empty.
    #[arg(long, value_name = "dir", allow_hyphen_values = true, overrides_with = "out")]
    pub out: PathBuf,
    /// The column mapping (a TOML file: `target`, `sheet`, `header_row`, `[columns]`).
    #[arg(
        long,
        value_name = "map.toml",
        allow_hyphen_values = true,
        overrides_with = "map",
        required_unless_present = "preset",
        conflicts_with = "preset"
    )]
    pub map: Option<PathBuf>,
    /// A shipped mapping by name: devices-de, devices-en, terminals-de, terminals-en, connections-de, connections-en.
    #[arg(
        long,
        value_name = "name",
        allow_hyphen_values = true,
        overrides_with = "preset"
    )]
    pub preset: Option<String>,
    /// The lineage key: the records of a newer export under the same key keep their IDs, in the new project it makes
    /// (default: the mapping's file name, or the preset).
    #[arg(long, value_name = "key", allow_hyphen_values = true, overrides_with = "key")]
    pub key: Option<String>,
}

impl Leaf for ImportEplanReportArgs {
    const EXITS: &'static [Exit] = &[
        exit(0, "written, with its findings"),
        exit(
            2,
            "usage, a table the mapping does not fit, an `--out` that holds something, write errors",
        ),
    ];
}

/// `ew import eplan-report`: a report export as a new project without drawings.
pub(super) fn run_import_eplan_report(a: &ImportEplanReportArgs, io: &mut Io<'_>) -> i32 {
    let (map, default_key) = match (&a.map, &a.preset) {
        (Some(path), _) => {
            let text = match std::fs::read_to_string(path) {
                Ok(t) => t,
                Err(e) => {
                    io.error(format_args!("{}: {e}", path.display()));
                    return 2;
                }
            };
            match eplan::ReportMap::from_toml(&text) {
                Ok(m) => (m, ew_api::catalog::source_key_for(&path.to_string_lossy())),
                Err(e) => {
                    io.error(format_args!("the column map: {e}"));
                    return 2;
                }
            }
        }
        (None, Some(name)) => match eplan::report_presets().remove(name) {
            Some(m) => (m, name.clone()),
            None => {
                io.error(format_args!("no preset `{name}`"));
                return 2;
            }
        },
        (None, None) => return 2,
    };
    let key = a.key.clone().unwrap_or(default_key);
    if let Err(say) = ew_api::catalog::check_source_key(&key) {
        io.error(ew_api::import::said_by_default(&say));
        return 2;
    }
    let input = match ew_api::catalog::read_input(&a.file, &ew_api::catalog::table_limits()) {
        Ok(i) => i,
        Err(e) => {
            io.error(e.said_by_default());
            return 2;
        }
    };
    let batch = match eplan::report_batch(&input, &map, &key) {
        Ok(b) => b,
        Err(e) => {
            io.error(e.said_by_default());
            return 2;
        }
    };
    for e in &batch.report.entries {
        let at = e
            .location
            .as_ref()
            .and_then(|l| l.line)
            .map_or_else(String::new, |n| format!("line {n}: "));
        outln!(
            io,
            "{} {:?}: {at}{}",
            e.code,
            e.severity,
            ew_api::import::said_by_default(&e.say)
        );
    }
    match ew_api::import::create_project(&batch, &a.out, io.env.store(env!("CARGO_PKG_VERSION"))) {
        Ok(unstable) => {
            outln!(
                io,
                "imported {} into {}: {} records, {} findings",
                input.name(),
                a.out.display(),
                batch.records.len(),
                batch.report.entries.len()
            );
            super::revision::warn_unreleased(unstable, &mut *io.err);
            0
        }
        Err(e) => {
            io.error(e);
            2
        }
    }
}

/// `import edz` and `import parts-xml` say the same.
impl Leaf for ImportEplanPartsArgs {
    const EXITS: &'static [Exit] = &[
        exit(
            0,
            "imported into the library, or the update of the part copies previewed or committed and saved",
        ),
        exit(
            2,
            "usage, a refused file, a refused library write, open and save errors",
        ),
    ];
}

/// `ew import edz` and `ew import parts-xml`: a file that is an EDZ, whatever the subcommand and the file's name,
/// shows the terms notice first (EW-IMP-201).
pub(super) fn run_import_eplan_parts(a: &ImportEplanPartsArgs, io: &mut Io<'_>) -> i32 {
    let fndefs = match a
        .fndef_map
        .as_deref()
        .map_or_else(|| eplan::fndef_map(None), eplan::fndef_map_file)
    {
        Ok(m) => m,
        Err(e) => {
            io.error(e.said_by_default());
            return 2;
        }
    };
    let input = match ew_api::catalog::read_input(&a.file, &ew_api::catalog::Limits::default()) {
        Ok(i) => i,
        Err(e) => {
            io.error(e.said_by_default());
            return 2;
        }
    };
    let edz = eplan::is_edz(input.bytes());
    if edz {
        errln!(io, "{}", eplan::TERMS_NOTICE);
    }
    match &a.library {
        Some(library) => into_library(a, library, &input, &fndefs, edz, io),
        None => update_project(a, &input, &fndefs, io),
    }
}

/// The parts into the library `library`.
fn into_library(
    a: &ImportEplanPartsArgs,
    library: &str,
    input: &ew_api::catalog::ImportInput,
    fndefs: &eplan::FndefMap,
    edz: bool,
    io: &mut Io<'_>,
) -> i32 {
    let mut reg = match open_libraries(&a.company, io) {
        Ok(r) => r,
        Err(code) => return code,
    };
    let Some((id, key)) = reg
        .libraries()
        .into_iter()
        .find(|l| l.key == library || l.id.to_string() == library)
        .map(|l| (l.id, l.key))
    else {
        io.error(no_library(library));
        return 2;
    };
    match eplan::import_into_library(&mut reg, id, input, fndefs, (a.as_of, a.bump, a.take_over), edz) {
        Ok(done) => {
            super::print_catalog_rows(&done.import.report, io);
            for (number, change) in &done.redrawn {
                outln!(io, "{number}: {}", change.english());
            }
            super::print_laid(&done.import, io);
            let written = super::written_line(done.write.as_ref());
            outln!(
                io,
                "imported {} into {key}: {}; {written}",
                input.name(),
                super::counts_text(&done.import, false)
            );
            if let Some(w) = done.write.as_ref().and_then(index_warning) {
                errln!(io, "{w}");
            }
            0
        }
        Err(e) => {
            io.error(e.said_by_default());
            if matches!(
                e,
                ew_api::catalog::CatalogError::Library(ew_api::library::LibraryError::Stale { .. })
            ) {
                errln!(io, "{TAKE_OVER_NOTE}");
            }
            2
        }
    }
}

/// The part copies of the project, updated from the file: previewed, and with `--apply` committed and saved.
fn update_project(
    a: &ImportEplanPartsArgs,
    input: &ew_api::catalog::ImportInput,
    fndefs: &eplan::FndefMap,
    io: &mut Io<'_>,
) -> i32 {
    let Some(dir) = project_dir(a.project.as_ref(), io) else {
        return 2;
    };
    let origin = ew_api::Origin::Cli {
        subcommand: "import edz".into(),
        confirmed: false,
    };
    let opened = if a.apply {
        super::open_for_writing(&dir, origin.clone(), io)
    } else {
        ew_api::Session::open_read_only(&dir, env!("CARGO_PKG_VERSION"))
            .map(|(s, _)| s)
            .map_err(|e| {
                io.error(format_args!("{}: {e}", dir.display()));
                2
            })
    };
    let Ok(mut session) = opened else {
        return 2;
    };
    let code = update_session(a, &mut session, input, fndefs, origin, io);
    session.close();
    code
}

fn update_session(
    a: &ImportEplanPartsArgs,
    session: &mut ew_api::Session,
    input: &ew_api::catalog::ImportInput,
    fndefs: &eplan::FndefMap,
    origin: ew_api::Origin,
    io: &mut Io<'_>,
) -> i32 {
    let import = match session.eplan_parts(input, fndefs, a.as_of) {
        Ok(i) => i,
        Err(e) => {
            io.error(e.said_by_default());
            return 2;
        }
    };
    super::print_catalog_rows(&import.report, io);
    let updates = match session.update_parts_from_import(&import) {
        Ok(u) => u,
        Err(e) => {
            io.error(e);
            return 2;
        }
    };
    if let Some(plan) = &updates.plan {
        for c in &plan.copies {
            let fields: Vec<&str> = c.fields.iter().map(|f| f.member.as_str()).collect();
            let class = match c.class {
                ew_api::ChangeClass::Patch => "data only",
                ew_api::ChangeClass::Minor => "every connection point kept",
                ew_api::ChangeClass::Major => "connection points changed",
            };
            outln!(
                io,
                "copy {}: version {} -> {} ({class}): changes {}",
                c.copy,
                c.from,
                c.to,
                fields.join(", ")
            );
            for line in &c.summary {
                // A counted line has its words in the catalogue alone.
                outln!(io, "  {}", ew_api::catalogue().text_for(line, None));
            }
        }
        if !plan.devices.is_empty() {
            outln!(io, "devices using the changed copies: {}", plan.devices.len());
        }
    }
    for (number, lines) in &updates.stays {
        for line in lines {
            outln!(io, "{number}: {}", ew_api::catalogue().text_for(line, None));
        }
    }
    for (what, list) in [
        ("not in the project, left out", &updates.unmatched),
        ("carried by several copies, left alone", &updates.ambiguous),
    ] {
        if !list.is_empty() {
            outln!(io, "{what}: {}", list.join(", "));
        }
    }
    let Some(plan) = updates.plan else {
        outln!(
            io,
            "{} of the file's parts are in the project; nothing differs, nothing to update",
            updates.matched.len()
        );
        return 0;
    };
    let n = plan.copies.len();
    if !a.apply {
        outln!(
            io,
            "{n} part copies would change; nothing was written (give `--apply` to update them)"
        );
        return 0;
    }
    let result = session
        .preview_with(&plan.command, ew_api::Submit::from(origin))
        .and_then(|preview| session.commit(preview));
    if let Err(e) = result {
        io.error(e);
        return 2;
    }
    if let Err(e) = session
        .save()
        .map(|r| super::revision::warn_unreleased(r.unstable, &mut *io.err))
    {
        io.error(save_failed(&e));
        return 2;
    }
    outln!(io, "{n} part copies updated in one step; saved");
    0
}
