// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The imports: a table of rows, a parts catalogue, a QElectroTech project, a CSV.

use super::*;
use ew_api::import::Said;

/// `ew import table`'s line for a refused file: `error: ` and the refusal with its first letter in lower case, as every
/// `ew` error line (for a read that panicked).
pub(super) fn import_table_error_line(e: &ew_api::output::TableImportError) -> String {
    let text = ew_api::import::Said::said_by_default(e);
    let mut chars = text.chars();
    let first = chars
        .next()
        .map(|c| c.to_lowercase().collect::<String>())
        .unwrap_or_default();
    error_line(format_args!("{first}{}", chars.as_str()))
}

impl Leaf for ImportTableArgs {
    const EXITS: &'static [Exit] = &[
        exit(0, "previewed, and with `--apply` applied and saved"),
        exit(
            2,
            "usage, open, read and save errors, a file without a table or of another project",
        ),
    ];
    const RESULT: Option<&'static str> = Some(results::ImportTableResult::SCHEMA);
}

/// `ew import table`: the preview of a round-trip file against the project, and with `--apply` its one
/// `fields.set_many` committed and the project saved.
pub(super) fn run_import_table(a: &ImportTableArgs, io: &mut Io<'_>) -> i32 {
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
    let options = ew_api::output::ImportTableOptions {
        table: a.table.clone(),
        preset: a.preset,
        take_file: a.take_file,
    };
    let origin = ew_api::Origin::Cli {
        subcommand: "import table".to_owned(),
        confirmed: false,
    };
    let mut session = if a.apply {
        match open_for_writing(&dir, origin.clone(), io) {
            Ok(s) => s,
            Err(code) => return code,
        }
    } else {
        match open_reader(&dir, "import table", io) {
            Ok((s, _)) => s,
            Err(e) => {
                io.error(format_args!("{}: {e}", dir.display()));
                return 2;
            }
        }
    };
    let file = a.file.file_name().map_or_else(
        || a.file.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    );
    let import = match ew_api::output::guard_table_read(&file, || {
        debug_panic("table-read", io.env);
        session.table_import(&bytes, &options)
    }) {
        Ok(i) => i,
        Err(e) => {
            errln!(io, "{}", import_table_error_line(&e));
            session.close();
            return 2;
        }
    };
    let mut applied = false;
    if a.apply && import.command.is_some() {
        if let Err(e) = session.apply_table_import(&import, ew_api::Submit::from(origin)) {
            io.error(e);
            session.close();
            return 2;
        }
        if let Err(e) = session.save().map(|r| warn_unreleased(r.unstable, &mut *io.err)) {
            io.error(save_failed(&e));
            session.close();
            return 2;
        }
        applied = true;
    }
    session.close();
    if a.json {
        out!(io, "{}", import_table_json(&import, applied));
    } else {
        out!(io, "{}", import_table_text(&import, a.apply, applied));
    }
    0
}

/// The sentences about the file as a whole, the reader's after the round trip's own.
fn table_notices(import: &ew_api::output::TableImport) -> Vec<String> {
    let said = import.said.iter().map(ew_api::import::said_by_default);
    import.notices.iter().cloned().chain(said).collect()
}

/// The text preview of `ew import table`: one line per changed cell, the notices, the findings, the missing rows and
/// the counts.
pub(super) fn import_table_text(import: &ew_api::output::TableImport, apply: bool, applied: bool) -> String {
    use std::fmt::Write as _;
    let mut out = String::new();
    for notice in table_notices(import) {
        let _ = writeln!(out, "{notice}");
    }
    for cell in &import.cells {
        let base = cell
            .base
            .as_ref()
            .map_or_else(String::new, |b| format!("exported \"{b}\", "));
        let reason = cell
            .reason
            .as_ref()
            .map_or_else(String::new, |r| format!(" ({r})", r = r.english()));
        let _ = writeln!(
            out,
            "{}, {}: {base}project \"{}\", file \"{}\": {}{reason}",
            cell.row_label,
            cell.column_label,
            cell.ew,
            cell.file,
            cell.outcome.word()
        );
    }
    for finding in &import.findings {
        let _ = writeln!(out, "{}: {}", finding.rule, finding.message);
    }
    if !import.missing.is_empty() {
        let _ = writeln!(out, "not in the file (kept): {}", import.missing.join(", "));
    }
    let c = import.counts();
    let end = match (apply, applied) {
        (_, true) => "applied in one step; saved",
        (true, false) => "nothing to apply",
        (false, false) if import.command.is_some() => {
            "a preview: nothing changed (give `--apply` to apply it)"
        }
        (false, false) => "a preview: nothing to apply",
    };
    let _ = writeln!(
        out,
        "{} changed, {} kept, {} conflicts, {} refused, {} unknown, {} missing; {end}",
        c.changed, c.kept, c.conflicts, c.refused, c.unknown, c.missing
    );
    out
}

/// The `--json` result of `ew import table` ([`results::ImportTableResult`]).
pub(super) fn import_table_json(import: &ew_api::output::TableImport, applied: bool) -> String {
    let c = import.counts();
    results::to_text(&results::ImportTableResult {
        schema: results::ImportTableResult::SCHEMA.to_owned(),
        table: import.table.clone(),
        three_way: import.three_way,
        notices: table_notices(import),
        changed: c.changed,
        kept: c.kept,
        conflicts: c.conflicts,
        refused: c.refused,
        unknown: c.unknown,
        cells: import
            .cells
            .iter()
            .map(|cell| results::ImportTableCell {
                row: cell.row.clone(),
                label: cell.row_label.clone(),
                column: cell.column.clone(),
                column_label: cell.column_label.clone(),
                base: cell.base.clone(),
                ew: cell.ew.clone(),
                file: cell.file.clone(),
                outcome: cell.outcome.word().to_owned(),
                reason: cell.reason.as_ref().map(ew_api::Text::english),
            })
            .collect(),
        findings: import
            .findings
            .iter()
            .map(|f| results::ImportTableFinding {
                rule: f.rule.to_owned(),
                row: f.row.clone(),
                column: f.column.clone(),
                message: f.message.clone(),
            })
            .collect(),
        missing: import.missing.clone(),
        command: import
            .command
            .as_ref()
            .map(|cmd| serde_json::json!({"cmd": cmd.name, "params": cmd.params})),
        applied,
        rev: import.rev,
    })
}

/// Reads the column map and the table of a mapped parts import (exit code 2 on failure).
pub(super) fn read_map_and_table(
    map: &Path,
    file: &Path,
    io: &mut Io<'_>,
) -> Result<(ew_api::catalog::ColumnMap, ew_api::catalog::ImportInput), i32> {
    let (map, left_out) = ew_api::catalog::read_column_map(map).map_err(|e| {
        io.error(format_args!("the column map: {}", e.said_by_default()));
        2
    })?;
    // A map saved before a field no column fills was refused is read without that field's column.
    for e in &left_out {
        io.warning(format_args!(
            "the column map: {}; its column is left out",
            ew_api::import::said_by_default(&e.say())
        ));
    }
    let input = ew_api::catalog::read_input(file, &ew_api::catalog::Limits::default()).map_err(|e| {
        io.error(e.said_by_default());
        2
    })?;
    Ok((map, input))
}

/// The counts of a mapped parts import, as text: into a library, or (`project`) into a project, which leaves a part it
/// holds with other content as it is.
pub(super) fn counts_text(i: &ew_api::catalog::PartsImport, project: bool) -> String {
    let c = i.counts();
    let other = if project { "held" } else { "updated" };
    format!(
        "{} new, {} {other}, {} unchanged, {} duplicate, {} rejected",
        c.new, c.updated, c.unchanged, c.duplicate, c.rejected
    )
}

/// The row counts of a mapped parts import, as its JSON result names them ([`counts_text`]).
pub(super) fn row_counts(i: &ew_api::catalog::PartsImport, project: bool) -> results::RowCounts {
    let c = i.counts();
    results::RowCounts {
        new: c.new,
        updated: if project { 0 } else { c.updated },
        held: project.then_some(c.updated),
        unchanged: c.unchanged,
        duplicate: c.duplicate,
        rejected: c.rejected,
    }
}

/// The report of a catalogue import, one JSON row per finding.
pub(super) fn report_rows(report: &ew_api::catalog::ImportReport) -> Vec<results::ReportRow> {
    report.entries.iter().map(results::ReportRow::from).collect()
}

/// Prints what became of the pieces and the pins of each part an import laid over a held one, a line each; what stays as
/// it was made is in the report.
pub(super) fn print_laid(import: &ew_api::catalog::PartsImport, io: &mut Io<'_>) {
    for row in &import.rows {
        for say in &row.laid {
            outln!(
                io,
                "{}: {}",
                row.part_number,
                ew_api::import::said_by_default(say)
            );
        }
    }
}

/// Prints the report of a catalogue import, one line per finding (unmapped columns, rejected rows, split part
/// numbers, aliases, new manufacturers, symbols not converted): `<code> <severity>: <where>: <message>`, where is
/// the table line when the finding has one, else its file.
pub(super) fn print_catalog_rows(report: &ew_api::catalog::ImportReport, io: &mut Io<'_>) {
    for e in &report.entries {
        let severity = results::ReportSeverity::from(e.severity).word();
        let at = match &e.location {
            Some(l) if l.line.is_some() => format!("line {}: ", l.line.unwrap_or_default()),
            Some(l) if !l.file.is_empty() => format!("{}: ", l.file),
            _ => String::new(),
        };
        outln!(
            io,
            "{} {severity}: {at}{}",
            e.code,
            ew_api::import::said_by_default(&e.say)
        );
    }
}

/// `ew import parts --map`: a supplier's table through a column map into the project.
pub(super) fn run_import_parts_mapped(a: &ImportPartsArgs, map: &Path, dir: &Path, io: &mut Io<'_>) -> i32 {
    let (map, input) = match read_map_and_table(map, &a.file, io) {
        Ok(r) => r,
        Err(code) => return code,
    };
    let master = match open_libraries(&a.company, io) {
        Ok(reg) => ew_api::catalog::manufacturer_master(&reg),
        Err(code) => return code,
    };
    let origin = ew_api::Origin::Cli {
        subcommand: "import parts".into(),
        confirmed: false,
    };
    let Ok(mut session) = open_for_writing(dir, origin.clone(), io) else {
        return 2;
    };
    let (import, cmd) = match session.catalog_parts(&input, &map, &master, a.as_of) {
        Ok(r) => r,
        Err(e) => {
            io.error(e.said_by_default());
            session.close();
            return 2;
        }
    };
    if !a.json {
        print_catalog_rows(&import.report, io);
    }
    let (mut created, mut skipped) = (0, 0);
    if let Some(cmd) = cmd {
        let receipt = match session
            .preview_with(&cmd, ew_api::Submit::from(origin))
            .and_then(|preview| session.commit(preview))
        {
            Ok(r) => r,
            Err(e) => {
                io.error(e);
                session.close();
                return 2;
            }
        };
        (created, skipped) = receipt.outcome.counts.map_or((0, 0), |c| (c.created, c.skipped));
        if let Err(e) = session.save().map(|r| warn_unreleased(r.unstable, &mut *io.err)) {
            io.error(save_failed(&e));
            session.close();
            return 2;
        }
    }
    if a.json {
        out!(
            io,
            "{}",
            results::to_text(&results::ImportPartsResult {
                schema: results::ImportPartsResult::SCHEMA.to_owned(),
                source: input.name().to_string(),
                created,
                skipped,
                rows: Some(row_counts(&import, true)),
                report: report_rows(&import.report),
            })
        );
    } else {
        outln!(
            io,
            "imported {}: {}; {created} created, {skipped} skipped; saved",
            input.name(),
            counts_text(&import, true)
        );
    }
    session.close();
    0
}

impl Leaf for ImportPartsArgs {
    const EXITS: &'static [Exit] = &[exit(0, "imported and saved"), USAGE_ETC];
    const RESULT: Option<&'static str> = Some(results::ImportPartsResult::SCHEMA);
}

pub(super) fn run_import_parts(a: &ImportPartsArgs, io: &mut Io<'_>) -> i32 {
    let Some(dir) = project_dir(a.project.as_ref(), io) else {
        return 2;
    };
    if let Some(map) = &a.map {
        return run_import_parts_mapped(a, map, &dir, io);
    }
    let origin = ew_api::Origin::Cli {
        subcommand: "import parts".into(),
        confirmed: false,
    };
    let Ok(mut session) = open_for_writing(&dir, origin.clone(), io) else {
        return 2;
    };
    let parts = match ew_api::import::read_parts_tables(&a.file, &session) {
        Ok(p) => p,
        Err(e) => {
            io.error(e.said_by_default());
            session.close();
            return 2;
        }
    };
    let receipt = match session
        .preview_with(&parts.params(), ew_api::Submit::from(origin))
        .and_then(|preview| session.commit(preview))
    {
        Ok(r) => r,
        Err(e) => {
            io.error(e);
            session.close();
            return 2;
        }
    };
    let (created, skipped) = receipt.outcome.counts.map_or((0, 0), |c| (c.created, c.skipped));
    if let Err(e) = session.save().map(|r| warn_unreleased(r.unstable, &mut *io.err)) {
        io.error(save_failed(&e));
        session.close();
        return 2;
    }
    if a.json {
        out!(
            io,
            "{}",
            results::to_text(&results::ImportPartsResult {
                schema: results::ImportPartsResult::SCHEMA.to_owned(),
                source: parts.source.to_string(),
                created,
                skipped,
                rows: None,
                report: Vec::new(),
            })
        );
    } else {
        outln!(
            io,
            "imported {}: {created} created, {skipped} skipped, 0 errors; saved",
            parts.source
        );
    }
    session.close();
    0
}

/// A text as one cell of a Markdown table: control characters and bidirectional controls escaped (`printable`), the
/// bar that would end the cell escaped.
pub(super) fn md_cell(text: &str) -> String {
    printable(text).replace('|', "\\|")
}

/// `stem`, or `stem-2`, `stem-3`, ... when `used` holds it already (the comparison ignores case, as a file system that
/// does would): two files of one batch never write to one project folder or one report.
pub(super) fn unique_stem(used: &mut std::collections::BTreeSet<String>, stem: &str) -> String {
    let mut candidate = stem.to_owned();
    let mut n = 1;
    while !used.insert(candidate.to_lowercase()) {
        n += 1;
        candidate = format!("{stem}-{n}");
    }
    candidate
}

/// `ew import qet --batch <dir> --out <dir>` (FR-IMP-023): every `.qet` of `dir` (by name) imported as a new project
/// `<out>/<stem>/` with its migration report `<out>/<stem>.report.md`, and the summary `<out>/summary.md` (also
/// printed). A file that cannot be imported, or whose report cannot be written, is a row of the summary, never the end
/// of the batch (a write error makes the exit code 2 at its end); `--strict` exits 1 when a project lost a
/// connection, has an error finding or was refused.
fn run_import_qet_batch(a: &ImportQetArgs, dir: &Path, library: &StarterLibrary, io: &mut Io<'_>) -> i32 {
    let Some(out) = &a.out else {
        io.error("`--batch` needs `--out <dir>` for the projects and reports");
        return 2;
    };
    // The symbol map of the folder binds every file of it (doc 14 §4.17).
    let library = match library
        .clone()
        .with_symbol_map_beside(&dir.join(ew_api::import::MAP_FILE))
    {
        Ok(l) => l,
        Err(e) => {
            io.error(e.said_by_default());
            return 2;
        }
    };
    let library = &library;
    let mut files: Vec<PathBuf> = match std::fs::read_dir(dir) {
        Ok(entries) => entries
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("qet")))
            .collect(),
        Err(e) => {
            io.error(format_args!("{}: {e}", dir.display()));
            return 2;
        }
    };
    files.sort();
    if files.is_empty() {
        io.error(format_args!("{}: no .qet files", dir.display()));
        return 2;
    }
    if let Err(e) = std::fs::create_dir_all(out) {
        io.error(format_args!("{}: {e}", out.display()));
        return 2;
    }
    let mut summary = String::from(
        "| Project | Result | Pages | Devices | Connections | Findings | Lost connections |\n|---|---|---|---|---|---|---|\n",
    );
    let (mut violated, mut refused) = (0usize, 0usize);
    let (mut used_stems, mut write_failed) = (std::collections::BTreeSet::new(), false);
    for file in &files {
        let name = file
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let stem = unique_stem(
            &mut used_stems,
            &file
                .file_stem()
                .map_or_else(|| name.clone(), |n| n.to_string_lossy().into_owned()),
        );
        let row = |result: &str, c: Option<(usize, usize, usize, u32, u32)>| {
            let (name, result) = (md_cell(&name), md_cell(result));
            match c {
                Some((p, d, k, f, l)) => format!("| {name} | {result} | {p} | {d} | {k} | {f} | {l} |\n"),
                None => format!("| {name} | {result} | | | | | |\n"),
            }
        };
        let imported = std::fs::read(file)
            .map_err(|e| e.to_string())
            .and_then(|bytes| import_qet(&name, bytes, library).map_err(|e| e.said_by_default()));
        let imported = match imported {
            Ok(i) => i,
            Err(why) => {
                errln!(io, "{name}: refused: {why}");
                summary.push_str(&row(&format!("refused: {why}"), None));
                refused += 1;
                continue;
            }
        };
        let c = imported.counts();
        let report = imported.migration_report();
        let errors = imported
            .batch
            .report
            .entries
            .iter()
            .filter(|e| e.severity == Severity::Error)
            .count();
        let counts = Some((
            c.pages,
            c.devices,
            c.connections,
            report.total,
            report.lost_connections,
        ));
        let report_file = out.join(format!("{stem}.report.md"));
        if let Err(e) = write_report(
            &report_file,
            &report.render(ReportFormat::Markdown, &ew_api::import::said_by_default),
        ) {
            io.error(format_args!("{}: {e}", report_file.display()));
            write_failed = true;
            refused += 1;
            summary.push_str(&row("the report was not written", counts));
            continue;
        }
        let result = match imported.session {
            Ok(session) => {
                let target = out.join(&stem);
                match ew_api::import::create_project_from(
                    session,
                    &target,
                    io.env.store(env!("CARGO_PKG_VERSION")),
                ) {
                    Ok(unstable) => {
                        warn_unreleased(unstable, &mut *io.err);
                        "imported".to_owned()
                    }
                    Err(e) => {
                        errln!(io, "{name}: not written: {e}");
                        refused += 1;
                        format!("not written: {e}")
                    }
                }
            }
            Err(why) => {
                errln!(io, "{name}: the records do not make a project: {why}");
                refused += 1;
                "the records do not make a project".to_owned()
            }
        };
        if report.lost_connections > 0 || errors > 0 {
            violated += 1;
        }
        outln!(
            io,
            "{name}: {result}, {} findings, {} lost connections",
            report.total,
            report.lost_connections
        );
        summary.push_str(&row(&result, counts));
    }
    let total = files.len();
    summary.push_str(&format!(
        "\n{total} files: {} imported, {refused} refused or not written, {violated} with lost connections or error findings.\n",
        total.saturating_sub(refused)
    ));
    if let Err(e) = write_report(&out.join("summary.md"), &summary) {
        io.error(format_args!("{}: {e}", out.join("summary.md").display()));
        return 2;
    }
    outln!(io, "summary written to {}", out.join("summary.md").display());
    if write_failed {
        return 2;
    }
    i32::from(a.strict && (violated > 0 || refused > 0))
}

impl Leaf for ImportQetArgs {
    const EXITS: &'static [Exit] = &[
        exit(0, "imported, even with findings"),
        exit(
            1,
            "the model check failed, or `--strict` with lost connections or error findings",
        ),
        USAGE_ETC,
    ];
    const RESULT: Option<&'static str> = Some(results::ImportQetResult::SCHEMA);

    fn check(&self) -> Result<(), clap::Error> {
        if self.json && self.report.is_some() && self.report_out.is_none() {
            return Err(usage_error(
                &["import", "qet"],
                "`--json` prints the result on stdout: give the report a file with `--report-out <file>`",
            ));
        }
        Ok(())
    }
}

pub(super) fn run_import_qet(a: &ImportQetArgs, io: &mut Io<'_>) -> i32 {
    let content = a.content.clone().or_else(|| content_dir(io.env));
    let library = match &content {
        Some(dir) => match StarterLibrary::from_dir(dir) {
            Ok(l) => l,
            Err(e) => {
                io.error(format_args!("starter content: {e}"));
                return 2;
            }
        },
        // Without a content directory the import takes the compiled-in documents: no folio report is lost.
        None => StarterLibrary::compiled(),
    };
    if let Some(dir) = &a.batch {
        return run_import_qet_batch(a, dir, &library, io);
    }
    let Some(file) = &a.file else {
        io.error("give the QElectroTech project file, or `--batch <dir>`");
        return 2;
    };
    let bytes = match std::fs::read(file) {
        Ok(b) => b,
        Err(e) => {
            io.error(format_args!("{}: {e}", file.display()));
            return 2;
        }
    };
    let name = file.file_name().map_or_else(
        || file.to_string_lossy().into_owned(),
        |n| n.to_string_lossy().into_owned(),
    );
    // The symbol map beside the file binds its element definitions (doc 14 §4.17).
    let library = match library.with_symbol_map_beside(file) {
        Ok(l) => l,
        Err(e) => {
            io.error(e.said_by_default());
            return 2;
        }
    };
    if let Some(project) = &a.into {
        return run_reimport_qet(a, project, &name, bytes, &library, io);
    }
    let imported = match import_qet(&name, bytes, &library) {
        Ok(i) => i,
        Err(e) => {
            io.error(e.said_by_default());
            return 2;
        }
    };
    let c = imported.counts();
    let report = imported.migration_report();
    // With the report on stdout, stdout is exactly the report: the summary goes to stderr.
    let to_stderr = a.json || (a.report.is_some() && a.report_out.is_none());
    let say = |io: &mut Io<'_>, line: String| {
        if to_stderr {
            errln!(io, "{line}");
        } else {
            outln!(io, "{line}");
        }
    };
    say(
        io,
        format!(
            "imported {name}: {} pages, {} devices ({} strips, {} terminals), {} functions, {} representations, {} connections, {} junctions",
            c.pages,
            c.devices,
            c.strips,
            c.terminals,
            c.functions,
            c.representations,
            c.connections,
            c.junctions
        ),
    );
    say(
        io,
        format!(
            "report: {} findings, {} lost connections",
            report.total, report.lost_connections
        ),
    );
    if library.symbol_map_rows() > 0 {
        say(
            io,
            format!(
                "map: {} beside the file, {} rows; the report says what each row bound",
                ew_api::import::MAP_FILE,
                library.symbol_map_rows()
            ),
        );
    }
    if !report.live.is_empty() {
        let n: u32 = report.live.iter().map(|g| g.count).sum();
        say(io, format!("checks: {n} lenient findings"));
    }
    let mut code = 0;
    let lenient: u32 = report.live.iter().map(|g| g.count).sum();
    let (derived_pages, model_check_error) = match &imported.session {
        Ok(s) => {
            say(
                io,
                format!("derived: {} pages in page order", s.page_labels().len()),
            );
            (Some(s.page_labels().len()), None)
        }
        Err(msg) => {
            say(io, format!("model check failed: {msg}"));
            code = 1;
            (None, Some(msg.to_string()))
        }
    };
    // As `import csv --strict`, a failed `--strict` writes no project.
    let mut strict_failed = false;
    if a.strict {
        let errors = imported
            .batch
            .report
            .entries
            .iter()
            .filter(|e| e.severity == Severity::Error)
            .count();
        if report.lost_connections > 0 {
            errln!(io, "strict: {} lost connections", report.lost_connections);
            strict_failed = true;
        }
        if errors > 0 {
            errln!(io, "strict: {errors} error findings");
            strict_failed = true;
        }
        if strict_failed {
            code = 1;
        }
    }
    if let Some(fmt) = a.report {
        let text = report.render(fmt, &ew_api::import::said_by_default);
        match &a.report_out {
            Some(path) => match write_report(path, &text) {
                Ok(()) => say(io, format!("report written to {}", path.display())),
                Err(e) => {
                    io.error(format_args!("{}: {e}", path.display()));
                    return 2;
                }
            },
            None => out!(io, "{text}"),
        }
    }
    if a.out.is_some() && strict_failed {
        errln!(io, "strict: nothing was written");
    } else if let Some(out) = &a.out {
        match imported.session {
            Ok(session) => {
                match ew_api::import::create_project_from(
                    session,
                    out,
                    io.env.store(env!("CARGO_PKG_VERSION")),
                ) {
                    Ok(unstable) => {
                        say(io, format!("project written to {}", out.display()));
                        warn_unreleased(unstable, &mut *io.err);
                    }
                    Err(e) => {
                        io.error(e);
                        return 2;
                    }
                }
            }
            Err(_) => {
                io.error("the imported records do not make a project; nothing was written");
                return 2;
            }
        }
    }
    if a.json {
        out!(
            io,
            "{}",
            results::to_text(&results::ImportQetResult {
                schema: results::ImportQetResult::SCHEMA.to_owned(),
                source: name.clone(),
                counts: results::QetCounts {
                    pages: c.pages,
                    devices: c.devices,
                    strips: c.strips,
                    terminals: c.terminals,
                    functions: c.functions,
                    representations: c.representations,
                    connections: c.connections,
                    junctions: c.junctions,
                },
                findings: report.total,
                lost_connections: report.lost_connections,
                lenient_findings: lenient,
                derived_pages,
                model_check_error,
                report_out: a
                    .report
                    .and(a.report_out.as_ref())
                    .map(|p| p.display().to_string()),
            })
        );
    }
    code
}

/// `ew import qet <file> --into <project> [--apply]`: the file re-imported into its earlier
/// import in the project. Prints T6 when the import is matched by its items, T8 and the rows of the records added,
/// changed in the source, changed on both sides (each member with this project's and the file's value) and removed
/// in the source; without `--apply` nothing is written (T12), with it the re-import is one transaction, saved. Exit 2
/// when the file is refused or is not an earlier import of the project (T7).
pub(super) fn run_reimport_qet(
    a: &ImportQetArgs,
    project: &Path,
    name: &str,
    bytes: Vec<u8>,
    library: &StarterLibrary,
    io: &mut Io<'_>,
) -> i32 {
    use ew_api::import::{ReimportClass as C, member_text};
    let opened = if a.apply {
        let origin = ew_api::Origin::Cli {
            subcommand: "import qet".into(),
            confirmed: false,
        };
        open_for_writing(project, origin, io)
    } else {
        ew_api::Session::open_read_only(project, env!("CARGO_PKG_VERSION"))
            .map(|(s, _)| s)
            .map_err(|e| {
                io.error(format_args!("{}: {e}", project.display()));
                2
            })
    };
    let Ok(mut session) = opened else {
        return 2;
    };
    let detected = match session.detect_qet_lineage(name, bytes.clone(), library) {
        Ok(d) => d,
        Err(e) => {
            io.error(e.said_by_default());
            session.close();
            return 2;
        }
    };
    if let Some(question) = detected.question(name) {
        outln!(io, "{question}");
    }
    let reimport = match session.reimport_qet(name, bytes, library, detected.lineage()) {
        Ok(r) => r,
        Err(e) => {
            io.error(e.said_by_default());
            session.close();
            return 2;
        }
    };
    outln!(io, "{}", reimport.summary());
    for row in &reimport.plan.rows {
        let class = match row.class {
            C::Added => "added",
            C::SourceChanged => "changed in the source",
            C::Conflict => "changed on both sides",
            C::Removed => "removed in the source",
            C::EwChanged | C::Unchanged => continue,
        };
        outln!(io, "{class}: {}", row.record.english());
        for m in &row.members {
            outln!(
                io,
                "  {}: here {}, in {name} {}",
                m.path,
                member_text(m.ours.as_ref()),
                member_text(m.theirs.as_ref())
            );
        }
    }
    let writes = reimport.plan.writes();
    if !a.apply {
        if writes {
            outln!(io, "nothing was written: add --apply to commit the re-import");
        }
        session.close();
        return 0;
    }
    if let Err(e) = session.apply_reimport(reimport) {
        io.error(e);
        session.close();
        return 2;
    }
    if writes {
        if let Err(e) = session.save().map(|r| warn_unreleased(r.unstable, &mut *io.err)) {
            io.error(save_failed(&e));
            session.close();
            return 2;
        }
        outln!(io, "re-import applied; saved");
    } else {
        outln!(io, "nothing to apply");
    }
    session.close();
    0
}

impl Leaf for ImportCsvArgs {
    const EXITS: &'static [Exit] = &[
        exit(0, "written, with its findings"),
        exit(
            1,
            "nothing written: `--strict` refused error findings, or the records do not make a project",
        ),
        exit(
            2,
            "usage, starter content, an unreadable table, an `--out` that holds something, write errors",
        ),
    ];
    const RESULT: Option<&'static str> = Some(results::ImportCsvResult::SCHEMA);
}

/// `ew import csv`: the tables of the `ew` dialect in a directory with the starter content as a new
/// project in `--out`. Every finding is printed; `--strict` (the default) writes nothing when the import made error
/// findings (exit 1), `--lenient` writes the project with them.
pub(super) fn run_import_csv(a: &ImportCsvArgs, io: &mut Io<'_>) -> i32 {
    use ew_api::import::{CreateError, ImportMode, create_project, import_tables, read_tables};
    let Some(content) = a.content.clone().or_else(|| content_dir(io.env)) else {
        io.error(format_args!(
            "`import csv` needs the starter content (`--content <dir>` or EW_CONTENT_DIR): the tables name its \
             symbols, function definitions and forms; nothing was written"
        ));
        return 2;
    };
    let library = match StarterLibrary::from_dir(&content) {
        Ok(l) => l,
        Err(e) => {
            io.error(format_args!("starter content: {}: {e}", content.display()));
            return 2;
        }
    };
    let inputs = match read_tables(&a.tables) {
        Ok(i) => i,
        Err(e) => {
            io.error(e.said_by_default());
            return 2;
        }
    };
    let mode = if a.lenient {
        ImportMode::Lenient
    } else {
        ImportMode::Strict
    };
    let batch = match import_tables(&inputs, &library, mode) {
        Ok(b) => b,
        Err(e) => {
            io.error(e.said_by_default());
            return 2;
        }
    };
    let rows = table_report_rows(&batch.report.entries);
    // With `--json` stdout is the result: the human lines go to stderr.
    let say = |io: &mut Io<'_>, line: String| {
        if a.json {
            errln!(io, "{line}");
        } else {
            outln!(io, "{line}");
        }
    };
    for r in &rows {
        let severity = r.severity.word();
        let at = match (&r.file, r.line) {
            (Some(f), Some(l)) => format!("{}:{l}: ", printable(f)),
            (Some(f), None) => format!("{}: ", printable(f)),
            _ => String::new(),
        };
        say(
            io,
            format!("{} {severity}: {at}{}", r.code, printable(&r.message)),
        );
    }
    let errors = rows
        .iter()
        .filter(|r| r.severity == results::ReportSeverity::Error)
        .count();
    let tables = inputs.len();
    let (records, documents) = (batch.records.len(), batch.lib.len());
    let (code, written) = if !a.lenient && errors > 0 {
        io.error(format_args!(
            "the import made {} under `--strict` (the default); nothing was written",
            plural(errors, "error finding", "error findings")
        ));
        (1, false)
    } else {
        match create_project(&batch, &a.out, io.env.store(env!("CARGO_PKG_VERSION"))) {
            Ok(unstable) => {
                say(
                    io,
                    format!(
                        "imported {} into {}: {}, {}",
                        plural(tables, "table", "tables"),
                        a.out.display(),
                        plural(records, "record", "records"),
                        plural(documents, "library document", "library documents")
                    ),
                );
                warn_unreleased(unstable, &mut *io.err);
                (0, true)
            }
            Err(e @ CreateError::Model(_)) => {
                io.error(super::io::with_outcome(&e, "nothing was written"));
                (1, false)
            }
            Err(e) => {
                io.error(e);
                return 2;
            }
        }
    };
    if a.json {
        out!(
            io,
            "{}",
            results::to_text(&results::ImportCsvResult {
                schema: results::ImportCsvResult::SCHEMA.to_owned(),
                tables: inputs.iter().map(|i| i.name().to_owned()).collect(),
                mode: if a.lenient {
                    results::ImportCsvMode::Lenient
                } else {
                    results::ImportCsvMode::Strict
                },
                out: a.out.display().to_string(),
                written,
                records,
                documents,
                report: rows,
            })
        );
    }
    code
}

/// The findings of a table import as result rows, in the report's order.
pub(super) fn table_report_rows(entries: &[ew_api::import::ReportEntry]) -> Vec<results::TableReportRow> {
    entries.iter().map(results::TableReportRow::from).collect()
}
