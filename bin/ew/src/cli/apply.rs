// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `ew apply` and its preview, `ew update-copies`, `ew commands` and `ew schema`.

use ew_api::commands::{Command as _, SetProfile};

use super::*;

impl Leaf for ApplyCli {
    const EXITS: &'static [Exit] = &[
        exit(0, "every line commits"),
        exit(1, "a prevent or domain rule refuses a line"),
        exit(
            2,
            "usage, a malformed log, an unresolvable reference, a refused command, open, lock and save errors",
        ),
    ];
    const RESULT: Option<&'static str> = Some(results::ApplyResult::SCHEMA);

    fn check(&self) -> Result<(), clap::Error> {
        self.project_and_log().map(drop)
    }
}

pub(super) fn run_apply(a: &ApplyCli, io: &mut Io<'_>) -> i32 {
    let (project, log_file) = match a.project_and_log() {
        Ok(line) => line,
        Err(e) => return usage(&e, io),
    };
    let text = match std::fs::read_to_string(log_file) {
        Ok(t) => t,
        Err(e) => {
            io.error(format_args!("{}: {e}", log_file.display()));
            return 2;
        }
    };
    let log = match CmdLog::parse(&text) {
        Ok(l) => l,
        Err(e) => {
            io.error(&e);
            return i32::from(e.exit_code());
        }
    };
    // The origin names the log by its file name, never its path.
    let file = log_file.file_name().map_or_else(
        || log_file.to_string_lossy().into_owned(),
        |n| n.to_string_lossy().into_owned(),
    );
    let Some(dir) = project_dir(project.as_ref(), io) else {
        return 2;
    };
    if a.preview {
        return run_apply_preview(&dir, &log, &file, a.json, io);
    }
    let print_result = |committed: usize, saved: bool, io: &mut Io<'_>| {
        if a.json {
            out!(
                io,
                "{}",
                results::to_text(&results::ApplyResult {
                    schema: results::ApplyResult::SCHEMA.to_owned(),
                    lines: log.len(),
                    committed,
                    saved,
                    preview: None,
                })
            );
        }
    };
    let origin = ew_api::Origin::Cli {
        subcommand: "apply".to_owned(),
        confirmed: false,
    };
    // A log that pins an address profile reads the libraries of `ew lib` (the content's system
    // libraries, the user's), so that a line naming a library's profile embeds it first; any other log reads none.
    let tiers = log
        .commands()
        .any(|c| c.name == SetProfile::NAME)
        .then(|| {
            let system: Vec<PathBuf> = content_dir(io.env)
                .map(|d| d.join("libraries"))
                .into_iter()
                .collect();
            io.env.tiers(system, Vec::new())
        })
        .flatten();
    let store = io.env.store(env!("CARGO_PKG_VERSION"));
    let mut session = match open_for_writing_from(&dir, origin, store, tiers, io) {
        Ok((s, _)) => s,
        Err(code) => return code,
    };
    let result = session.run_script(&log, &file);
    let (code, committed) = replayed(&result, io);
    if code != 0 && (a.one_step || committed == 0) {
        if a.one_step && committed > 0 {
            errln!(
                io,
                "--one-step: nothing saved ({committed} lines were replayed and discarded)"
            );
        }
        session.close();
        print_result(committed, false, io);
        return code;
    }
    match session.save() {
        Ok(saved) => {
            warn_unreleased(saved.unstable, &mut *io.err);
            if a.json {
                print_result(committed, true, io);
            } else {
                outln!(io, "applied {committed} of {} lines; saved", log.len());
            }
            session.close();
            code
        }
        Err(e) => {
            io.error(save_failed(&e));
            session.close();
            2
        }
    }
}

impl Leaf for UpdateCopiesArgs {
    const EXITS: &'static [Exit] = &[
        exit(
            0,
            "every damaged library copy updated and the project opens for editing, or none damaged",
        ),
        exit(1, "refused, or a copy stays damaged"),
        exit(2, "usage, open and save errors"),
    ];
}

/// `ew update-copies`: every damaged library copy that a library of `ew lib` holds is
/// written from it, as the window's Update from library writes it, and the project opens again; a copy no library
/// holds is named. A refusal is printed in its words, nothing written.
pub(super) fn run_update_copies(a: &UpdateCopiesArgs, io: &mut Io<'_>) -> i32 {
    let Some(dir) = project_dir(a.project.as_ref(), io) else {
        return 2;
    };
    let system: Vec<PathBuf> = content_dir(io.env)
        .map(|d| d.join("libraries"))
        .into_iter()
        .collect();
    let Some(tiers) = io.env.tiers(system, a.company.clone()) else {
        io.error(NO_USER_DIRECTORIES);
        return 2;
    };
    let open = |io: &mut Io<'_>| {
        let options = ew_api::SessionOptions {
            origin: ew_api::Origin::Cli {
                subcommand: "update-copies".to_owned(),
                confirmed: false,
            },
            libraries: Some(tiers.clone()),
            ..ew_api::SessionOptions::default()
        };
        let store = io.env.store(env!("CARGO_PKG_VERSION"));
        ew_api::Session::open(&dir, store, options, ew_api::Recovery::Keep).map_err(|e| {
            io.error(format_args!("{}: {e}", dir.display()));
            2
        })
    };
    let (mut session, _) = match open(io) {
        Ok(opened) => opened,
        Err(code) => return code,
    };
    let done = session.update_damaged_copies();
    session.close();
    let done = match done {
        Ok(done) => done,
        Err(refusal) => {
            io.error(format_args!(
                "{}: {refusal}",
                dir.display(),
                refusal = refusal.english()
            ));
            return if refusal.key() == "refusal-update-copies-save" {
                2
            } else {
                1
            };
        }
    };
    for copy in &done.updated {
        outln!(io, "updated {copy} from its library", copy = copy.english());
    }
    for copy in &done.not_updated {
        errln!(
            io,
            "not updated, as no library on this computer holds a readable version: {copy}",
            copy = copy.english()
        );
    }
    // The project again: writable when the integrity check passes.
    let (session, report) = match open(io) {
        Ok(opened) => opened,
        Err(code) => return code,
    };
    session.close();
    if report.access != ew_api::Access::Edit {
        errln!(io, "the project still opens read-only");
        return 1;
    }
    if done.updated.is_empty() {
        outln!(io, "the project has no damaged library copy");
    } else {
        outln!(io, "the project opens for editing");
    }
    i32::from(!done.not_updated.is_empty())
}

/// The exit code of a replayed log and how many of its lines committed, its notices or its error printed: what a line
/// did beside its change (a valve put undrawn), as the window's toast says it.
fn replayed(result: &Result<Vec<ew_api::Receipt>, ew_api::CmdLogError>, io: &mut Io<'_>) -> (i32, usize) {
    match result {
        Ok(receipts) => {
            for n in receipts.iter().flat_map(|r| &r.outcome.notices) {
                io.notice(n.english());
            }
            (0, receipts.len())
        }
        Err(e) => {
            io.error(e);
            (i32::from(e.exit_code()), e.committed())
        }
    }
}

/// `ew apply --preview`: the replay on a read-only session (no lock, no journal, never saved), then the changes.
pub(super) fn run_apply_preview(dir: &Path, log: &CmdLog, file: &str, json: bool, io: &mut Io<'_>) -> i32 {
    let (mut session, _) = match open_reader(dir, "apply", io) {
        Ok(r) => r,
        Err(e) => {
            io.error(format_args!("{}: {e}", dir.display()));
            return 2;
        }
    };
    let before = session.world();
    let result = session.run_script(log, file);
    let (code, committed) = replayed(&result, io);
    let diff = match session.diff_from(&before) {
        Ok(d) => d,
        Err(e) => {
            io.error(format_args!("{e:?}"));
            return 2;
        }
    };
    if json {
        fn row<K: std::fmt::Display>(r: &ew_api::DerivedChange<K>) -> results::DerivedRowChange {
            results::DerivedRowChange {
                key: r.key.to_string(),
                before: r.before.clone(),
                after: r.after.clone(),
            }
        }
        let records = diff
            .model
            .changes
            .iter()
            .map(|c| results::RecordChange {
                change: format!("{:?}", c.change),
                kind: c.key.0.to_string(),
                id: c.key.1.to_string(),
                fields: c.fields.iter().map(ToString::to_string).collect(),
            })
            .collect();
        out!(
            io,
            "{}",
            results::to_text(&results::ApplyResult {
                schema: results::ApplyResult::SCHEMA.to_owned(),
                lines: log.len(),
                committed,
                saved: false,
                preview: Some(results::ApplyChanges {
                    records,
                    tags: diff.derived.tags.iter().map(row).collect(),
                    xrefs: diff.derived.xrefs.iter().map(row).collect(),
                    wires: diff.derived.wires.iter().map(row).collect(),
                    tubes: diff.derived.tubes.iter().map(row).collect(),
                }),
            })
        );
        return code;
    }
    outln!(
        io,
        "preview: {committed} of {} lines commit; {} records, {} tags, {} cross-references, {} wire \
         numbers and {} tube numbers change; nothing is saved",
        log.len(),
        diff.model.changes.len(),
        diff.derived.tags.len(),
        diff.derived.xrefs.len(),
        diff.derived.wires.len(),
        diff.derived.tubes.len()
    );
    for c in &diff.model.changes {
        let (kind, id) = c.key;
        let fields = if c.fields.is_empty() {
            String::new()
        } else {
            format!(": {}", c.fields.join(", "))
        };
        outln!(io, "{:?} {kind} {id}{fields}", c.change);
    }
    for t in &diff.derived.tags {
        outln!(io, "tag {}: {} -> {}", t.key, t.before, t.after);
    }
    for x in &diff.derived.xrefs {
        outln!(io, "xref {}: {} -> {}", x.key, x.before, x.after);
    }
    for w in &diff.derived.wires {
        outln!(io, "wire {}: {} -> {}", w.key, w.before, w.after);
    }
    for t in &diff.derived.tubes {
        outln!(io, "tube {}: {} -> {}", t.key, t.before, t.after);
    }
    code
}

impl Leaf for CommandsCli {
    const EXITS: &'static [Exit] = &[OK];
    const RESULT: Option<&'static str> = Some(results::CommandsResult::SCHEMA);
}

/// `ew commands [--json]`: the command registry, one line per command (name, exposure, cost, confirmation, undoable,
/// aliases), or its JSON result.
pub(super) fn run_commands(json: bool, io: &mut Io<'_>) -> i32 {
    let list = results::commands();
    if json {
        out!(io, "{}", results::to_text(&list));
        return 0;
    }
    for c in &list.commands {
        outln!(
            io,
            "{}\t{}\t{}\t{}\t{}\t{}",
            c.name,
            c.exposure,
            c.cost,
            c.confirmation,
            if c.undoable { "undoable" } else { "not undoable" },
            c.aliases.join(",")
        );
    }
    0
}

impl Leaf for SchemaCli {
    const EXITS: &'static [Exit] = &[OK, exit(2, "usage, an unknown schema name")];
}

/// `ew schema <name>`: the parameter schema of a command (or an alias), as the command registry generates it, or a
/// result schema (`ew.<command>-result/<n>`), as `ew_api::cli_results` generates it; the user guide's reference
/// publishes the same files (`cargo xtask gen`). An unknown name exits 2 naming it.
pub(super) fn run_schema(name: &str, io: &mut Io<'_>) -> i32 {
    let text = if name.starts_with("ew.") && name.contains("-result/") {
        results::schema_text(name)
    } else {
        results::command_schema_text(name)
    };
    match text {
        Some(t) => {
            out!(io, "{t}");
            0
        }
        None => {
            io.error(format_args!(
                "unknown schema `{}` (a command name of `ew commands`, or a result schema `ew.<command>-result/<n>`)",
                name.escape_debug()
            ));
            2
        }
    }
}
