// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Finding and opening the project, for reading and for writing, and the words of the refusals.

use super::*;

/// The nearest ancestor of `start` (itself included) that holds `manifest.json` (doc 17 §3.1).
pub(super) fn find_project(start: &Path) -> Option<PathBuf> {
    start
        .ancestors()
        .find(|d| d.join("manifest.json").is_file())
        .map(Path::to_path_buf)
}

/// The explicit project directory, else the one found from the current directory, for every subcommand but the readers
/// ([`reader_dir`]): an `.ewz` is refused with the text (it opens read-only).
pub(super) fn project_dir(explicit: Option<&PathBuf>, io: &mut Io<'_>) -> Option<PathBuf> {
    let dir = reader_dir(explicit, io)?;
    if ew_api::ewz::is_ewz(&ew_api::OsVfs, &dir) {
        errln!(io, "{}", ewz_refusal(&dir));
        return None;
    }
    Some(dir)
}

/// The refusal of a subcommand that is not a reader, given an `.ewz` as its project.
pub(super) fn ewz_refusal(path: &Path) -> String {
    error_line(format_args!("{}: {}", path.display(), ew_api::ewz::READ_ONLY))
}

/// The explicit project, else the directory found from the current directory, for a reader (`check`, `sql`, the row
/// and page exports, `export table`, `print`, `render`, `verify-derived`, `query`, `layout`, `fmt --check`, `upgrade
/// --check`): an `.ewz` is taken as it is and opened read-only from memory by `Session::open_reader`.
pub(super) fn reader_dir(explicit: Option<&PathBuf>, io: &mut Io<'_>) -> Option<PathBuf> {
    match explicit {
        Some(d) => Some(d.clone()),
        None => {
            let found = io.env.cwd().ok().and_then(|cwd| find_project(&cwd));
            if found.is_none() {
                io.error("no project directory given and none found above the current directory");
            }
            found
        }
    }
}

/// Opens the project in `dir` (or the `.ewz`) read-only for the reader `subcommand`, as
/// [`ew_api::Session::open_reader`] does, and names on stderr each file it did not read for want of a line in
/// `manifest.json` ([`warn_unread`]).
pub(super) fn open_reader(
    dir: &Path,
    subcommand: &str,
    io: &mut Io<'_>,
) -> Result<(ew_api::Session, ew_api::OpenReport), ew_api::OpenError> {
    let opened = ew_api::Session::open_reader(dir, env!("CARGO_PKG_VERSION"), subcommand)?;
    warn_unread(&opened.1, &mut *io.err);
    Ok(opened)
}

/// A `warning:` line on `out` for each file of the project that the open did not read because `manifest.json` does
/// not list it ([`ew_api::unread_files`]): a file added by hand is otherwise silently not there.
pub(super) fn warn_unread(report: &ew_api::OpenReport, out: &mut dyn std::io::Write) {
    for file in ew_api::unread_files(report) {
        let _ = writeln!(out, "{}", warning_line(printable(&file)));
    }
}

/// Opens the project read-only and builds its SQL projection (exit code 2 on failure).
pub(super) fn open_projection(
    project: Option<&PathBuf>,
    io: &mut Io<'_>,
) -> Result<ew_api::sql::Projection, i32> {
    open_projection_and_session(project, io).map(|(projection, _)| projection)
}

/// [`open_projection`] with the session it was built from (the metadata of `ew sql --format xlsx`).
pub(super) fn open_projection_and_session(
    project: Option<&PathBuf>,
    io: &mut Io<'_>,
) -> Result<(ew_api::sql::Projection, ew_api::Session), i32> {
    let dir = reader_dir(project, io).ok_or(2)?;
    let (session, opened) = match open_reader(&dir, "sql", io) {
        Ok(r) => r,
        Err(e) => {
            io.error(format_args!("{}: {e}", dir.display()));
            return Err(2);
        }
    };
    let report = session.check_opened(&ew_api::checks::PRE_DELIVERY, CheckMode::Release, &opened);
    let projection = session.sql_projection(Some(&report)).map_err(|e| {
        io.error(e);
        2
    })?;
    Ok((projection, session))
}

/// Opens the project in `dir` for writing with `origin`: refused (exit 2) when it opens read-only or a crashed
/// session left unsaved changes in its journal, which a new save would hide (doc 05 section 8.3).
pub(super) fn open_for_writing(
    dir: &Path,
    origin: ew_api::Origin,
    io: &mut Io<'_>,
) -> Result<ew_api::Session, i32> {
    open_for_writing_with(dir, origin, io.env.store(env!("CARGO_PKG_VERSION")), io)
}

/// [`open_for_writing`] with the store options given.
pub(super) fn open_for_writing_with(
    dir: &Path,
    origin: ew_api::Origin,
    store: ew_api::StoreOptions,
    io: &mut Io<'_>,
) -> Result<ew_api::Session, i32> {
    open_for_writing_items(dir, origin, store, io).map(|(session, _)| session)
}

/// [`open_for_writing_with`] that also returns the integrity findings of opening (EW-CORE-001 … 019), which the release
/// gate joins as `ew check` does.
pub(super) fn open_for_writing_items(
    dir: &Path,
    origin: ew_api::Origin,
    store: ew_api::StoreOptions,
    io: &mut Io<'_>,
) -> Result<(ew_api::Session, Vec<ew_api::checks::IntegrityItem>), i32> {
    open_for_writing_from(dir, origin, store, None, io)
}

/// [`open_for_writing_items`] with the session's library tiers: `ew apply`'s, so that a `plc.set_profile` of a
/// library's address profile embeds it first.
pub(super) fn open_for_writing_from(
    dir: &Path,
    origin: ew_api::Origin,
    store: ew_api::StoreOptions,
    libraries: Option<ew_api::library::LibraryTiers>,
    io: &mut Io<'_>,
) -> Result<(ew_api::Session, Vec<ew_api::checks::IntegrityItem>), i32> {
    let (session, opened) = open_editing_from(dir, origin, store, ew_api::Recovery::Keep, libraries, io)?;
    if opened.recovery.is_some() {
        errln!(io, "{}", journal_refusal(dir));
        session.close();
        return Err(2);
    }
    if let Some(from) = &opened.migrated_from {
        io.error(older_format(dir, from));
        session.close();
        return Err(2);
    }
    let items = ew_api::integrity_items(&opened);
    Ok((session, items))
}

/// Opens the project in `dir` for editing with `origin`, `recovery` saying what happens to a crashed session's
/// journal: refused (exit 2, [`read_only_refusal`]) when the open went read-only, which an editing open does silently
/// when another session holds the lock (a writer never acts read-only). A repair open
/// ([`ew_api::StoreOptions::repair`]) that integrity findings made read-only is let through: `ew fmt --repair` names a
/// crashed session's journal first and then the finding.
pub(super) fn open_editing(
    dir: &Path,
    origin: ew_api::Origin,
    store: ew_api::StoreOptions,
    recovery: ew_api::Recovery,
    io: &mut Io<'_>,
) -> Result<(ew_api::Session, ew_api::OpenReport), i32> {
    open_editing_from(dir, origin, store, recovery, None, io)
}

/// [`open_editing`] with the session's library tiers (`None`: the compiled-in libraries only).
pub(super) fn open_editing_from(
    dir: &Path,
    origin: ew_api::Origin,
    store: ew_api::StoreOptions,
    recovery: ew_api::Recovery,
    libraries: Option<ew_api::library::LibraryTiers>,
    io: &mut Io<'_>,
) -> Result<(ew_api::Session, ew_api::OpenReport), i32> {
    let repair = store.repair;
    let options = ew_api::SessionOptions {
        origin,
        libraries,
        ..ew_api::SessionOptions::default()
    };
    let (mut session, opened) = match ew_api::Session::open(dir, store, options, recovery) {
        Ok(r) => r,
        Err(e) => {
            let _ = writeln!(io.err, "{}", error_line(format_args!("{}: {e}", dir.display())));
            return Err(2);
        }
    };
    warn_unread(&opened, &mut *io.err);
    // A save with changes stamps the project's edited date: `SOURCE_DATE_EPOCH`'s, the CLI's one date (no wall-clock
    // fallback, so a run gives the same bytes on any day).
    session.set_today(super::export::session_today(io.env));
    match &opened.access {
        ew_api::Access::ReadOnly(ew_api::ReadOnlyReason::Integrity) if repair => {}
        ew_api::Access::ReadOnly(reason) => {
            // A damaged library copy a device uses is named, with the way out.
            let refusal = match (reason, session.damaged_copy()) {
                (
                    ew_api::ReadOnlyReason::Integrity,
                    Some(ew_api::DamagedCopy {
                        device: Some(device),
                        part,
                        ..
                    }),
                ) => {
                    let copy = match part {
                        Some((part, library)) => format!("the library copy of part {part} from {library}"),
                        None => "the library copy of its part".to_owned(),
                    };
                    error_line(format_args!(
                        "{}: the project opens read-only because the device {device} uses {copy}, which is damaged. \
                         Update the copy from its library first. Nothing was written.",
                        dir.display()
                    ))
                }
                // A copy no device names, by its own words and the record that names it.
                (ew_api::ReadOnlyReason::Integrity, Some(damaged)) => error_line(format_args!(
                    "{}: the project opens read-only because {} is damaged. Update the copy from its library first. \
                     Nothing was written.",
                    dir.display(),
                    damaged.words.english()
                )),
                _ => read_only_refusal(dir, reason),
            };
            let _ = writeln!(io.err, "{refusal}");
            session.close();
            return Err(2);
        }
        ew_api::Access::Edit => {}
    }
    // An image kept but not drawn is named as the window's open banner names it.
    for notice in undrawn_notices(&session) {
        let _ = writeln!(io.err, "{}", notice_line(notice));
    }
    Ok((session, opened))
}

/// The refusal of every writer (`apply`, `fmt`, `recover`, `import parts`, the human-only subcommands) whose open went
/// read-only (`ew recover` refuses a held lock with `ew apply`'s text). The reason is in words,
/// those the window uses, with no session ID, process ID or `@`.
pub(super) fn read_only_refusal(dir: &Path, reason: &ew_api::ReadOnlyReason) -> String {
    error_line(format_args!(
        "{}: the project opens read-only. {} Nothing was written.",
        dir.display(),
        read_only_words(reason)
    ))
}

/// A read-only reason in words. Text from the lock file and the system passes through [`printable`].
pub(super) fn read_only_words(reason: &ew_api::ReadOnlyReason) -> String {
    use ew_api::ReadOnlyReason as R;
    match reason {
        R::Requested => "It was opened read-only on request.".to_owned(),
        R::LockedBy(info) => match (&info.record, info.standing) {
            (Some(r), ew_api::Standing::Here) => format!(
                "It is open on this computer ({}, since {}). Close it there first.",
                printable(&r.user),
                printable(&r.started_at),
            ),
            (Some(r), ew_api::Standing::Elsewhere) => format!(
                "{} has it open on {}, since {}. Close it there first.",
                printable(&r.user),
                printable(&r.host),
                printable(&r.started_at),
            ),
            (Some(r), ew_api::Standing::Unsure | ew_api::Standing::Dead) => format!(
                "It may still be open on {} ({}, since {}). Open it in ElektraWatt, choose Edit here and close \
                 it again.",
                printable(&r.host),
                printable(&r.user),
                printable(&r.started_at),
            ),
            (None, _) => "It is in use. Try again later.".to_owned(),
        },
        R::NotWritable(message) => format!("The project folder cannot be written ({}).", printable(message)),
        R::Integrity => "It has integrity findings. `ew check` lists them.".to_owned(),
        R::Format(why) => format!("It was {why}."),
        R::LockLost(_) => {
            let s = ew_api::text!("saveerr-lock-lost").english();
            let mut chars = s.chars();
            match chars.next() {
                Some(first) => format!("{}{}.", first.to_uppercase(), chars.as_str()),
                None => s,
            }
        }
    }
}

/// Why a writer other than `ew upgrade` and `ew recover` does not write a project of an older format, which opens
/// migrated in memory: said before the unsaved-changes check and the save's
/// consent gate, naming the writer that converts it. `ew fmt --check` says it too.
pub(super) fn older_format(dir: &Path, from: &str) -> String {
    format!(
        "{}: the project is in the older format {from}. Convert it with `ew upgrade <project>` first. Nothing was \
         written.",
        dir.display()
    )
}

/// The refusal of every writer (`apply`, `fmt`, `import parts`, the human-only subcommands) while a crashed session's
/// journal holds unsaved changes, which a new save would hide (doc 05 section 8.3). It names the command that replays
/// or discards them, `ew recover`, and no follow-up number.
pub(super) fn journal_refusal(dir: &Path) -> String {
    error_line(format_args!(
        "{}: a crashed session left unsaved changes in its journal; replay or discard them first with `ew \
         recover`; nothing was written",
        dir.display()
    ))
}

/// The refusal of a typed confirmation that did not match.
pub(super) const NOT_CONFIRMED: &str = "not confirmed; nothing was changed";

/// The refusal of a save that failed, its error as the store gives it.
pub(super) fn save_failed(e: &impl std::fmt::Debug) -> String {
    format!("the save failed: {e:?}")
}

/// The refusal of a human-only subcommand without a terminal ([`Env::is_terminal`]): `why` says how it is confirmed,
/// `nothing` what was not done (`changed`, `removed`).
pub(super) fn human_only(why: &str, nothing: &str) -> String {
    error_line(format_args!(
        "HumanOnly: needs an interactive terminal ({why}); nothing was {nothing}"
    ))
}

/// `text` with its control characters and the Unicode bidirectional controls escaped: text from a project or state
/// file (a journal's command name, a finding about a file's content, a lock record's user) never reaches the terminal
/// as a control sequence, nor reorders the line it prints in (U+061C, U+200E, U+200F, U+202A to U+202E and U+2066 to
/// U+2069 print as `\u{…}`).
pub(super) fn printable(text: &str) -> String {
    text.chars()
        .map(|c| {
            if c.is_control() {
                c.escape_default().to_string()
            } else if is_bidi_control(c) {
                c.escape_unicode().to_string()
            } else {
                c.to_string()
            }
        })
        .collect()
}

/// Whether `c` is a Unicode bidirectional control (the Bidi_Control property).
pub(super) fn is_bidi_control(c: char) -> bool {
    matches!(
        c,
        '\u{061C}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'
    )
}
