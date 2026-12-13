// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `.ewz` in the session: an `.ewz` opened read-only from memory
//! ([`Session::open_ewz`], which every reader reaches through [`Session::open_reader`]), and the export of the saved
//! generation ([`Session::export_ewz`]).
//!
//! **Open.** The file is read whole (refused above 2 GiB) and checked by [`ewz::read`] (the layout, the bounds of
//! `ZipLimits::default()`, every listed file against the manifest's hash); its entries then go into an in-memory file
//! system ([`MemVfs`], as [`Session::open_archive`] does) and the project opens read-only from there: no lock, no
//! journal, no state directory, nothing written anywhere. A refused archive is [`OpenError::Ewz`], before any entry
//! is used.
//!
//! **Export.** [`ewz::pack_store`] of the session's store: the generation on disk, read back and verified
//! ([`ew_store::Store::read_generation`]), never the model in memory, so a dirty session exports its saved state and
//! says so ([`EwzExport::unsaved`]).

use std::fmt;
use std::path::Path;
use std::sync::Arc;

use ew_store::OsVfs;
use ew_store::ewz::{self, PackError};
use ew_store::mem::{DirSync, MemVfs};

use crate::{MemoMode, OpenError, OpenReport, Origin, Recovery, Session, SessionOptions, StoreOptions};

/// The root of an opened `.ewz` in its in-memory file system.
const ROOT: &str = "/ewz";

/// An `.ewz` of the session's saved generation ([`Session::export_ewz`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct EwzExport {
    /// The archive's bytes.
    pub bytes: Vec<u8>,
    /// The generation packed (the one on disk).
    pub generation: u64,
    /// The files packed: `manifest.json`, the files it lists and the git files present.
    pub files: usize,
    /// Whether the session holds changes that are not saved, which the archive therefore does not hold.
    pub unsaved: bool,
}

/// Why [`Session::export_ewz`] did not pack.
#[derive(Debug)]
pub enum ExportEwzError {
    /// The session has no project directory (a new project not saved yet).
    NoProject,
    /// The pack: see [`PackError`].
    Pack(PackError),
}

impl fmt::Display for ExportEwzError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ExportEwzError::NoProject => f.write_str("the project has no folder yet; save it first"),
            ExportEwzError::Pack(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for ExportEwzError {}

/// Why an `.ewz` is refused, in words: what the reader found, with the entry or the file it names; a name that is no
/// path an archive may hold is worded as the importers word one (`import-word-name_why-*`).
pub fn ewz_refusal(e: &ewz::EwzError) -> crate::Text {
    use ew_interop_api::ArchiveNameWhy as W;
    use ew_zip::ZipError as Z;
    use ewz::{EwzError as E, UnportableWhy as U};
    let name = |why: W, name: &str| {
        text!(
            "ewz-entry-name",
            ew_checks::rules::imp::word_text(why),
            name.escape_debug().to_string()
        )
    };
    match e {
        E::Io(_) => text!("ewz-unreadable"),
        E::TooLarge { .. } => text!(
            "ewz-too-large",
            crate::TextArg::Size(ew_zip::ZipLimits::default().max_total_bytes)
        ),
        E::Zip(Z::Name { name: n, why }) => name(crate::output::archive_name_why(*why), n),
        E::Unportable { name: n, why } => name(
            match why {
                U::Character => W::WindowsCharacter,
                U::TrailingDot => W::TrailingDot,
                U::DeviceName => W::DeviceName,
            },
            n,
        ),
        E::Zip(Z::Duplicate { name }) => text!("ewz-entry-twice", name.clone()),
        E::Zip(Z::TooLarge | Z::Limit { .. }) => text!("ewz-limit"),
        E::Zip(Z::Corrupt { name, .. }) => text!("ewz-entry-damaged", name.clone()),
        E::Zip(Z::Malformed { .. })
        | E::NoMimetype
        | E::NoManifest
        | E::Manifest(_)
        | E::Stored { .. }
        | E::Order { .. } => text!("ewz-form"),
        E::NotProjectFile { path: name } | E::NotListed { name } => {
            text!("ewz-not-project-file", name.clone())
        }
        E::Pending { path } => text!("ewz-pending", path.clone()),
        E::Hash { path } => text!("ewz-hash", path.clone()),
        E::Missing { path } => text!("ewz-missing", path.clone()),
    }
}

/// Why the project was not packed into an `.ewz`, in words: a file of the project by its path in the project, a file
/// that could not be read by why ([`crate::output::read_cause`]), an archive the reader would refuse as an `.ewz` is
/// refused ([`ewz_refusal`]).
pub fn export_ewz_refusal(e: &ExportEwzError) -> crate::Text {
    use ew_store::GenerationError as G;
    use ewz::{PackError as P, PackRefusal as R};
    match e {
        ExportEwzError::NoProject | ExportEwzError::Pack(P::Generation(G::NoManifest)) => {
            text!("ewz-pack-unsaved")
        }
        ExportEwzError::Pack(P::Generation(G::Incomplete)) => text!("ewz-pack-incomplete"),
        ExportEwzError::Pack(P::Generation(G::Changed { path })) => text!("ewz-pack-changed", path.clone()),
        ExportEwzError::Pack(P::ChangedSinceOpen { path }) => {
            text!("ewz-pack-changed-since-open", path.clone())
        }
        ExportEwzError::Pack(P::Generation(G::Pending { .. })) => text!("ewz-pack-merged"),
        ExportEwzError::Pack(P::Generation(G::Io { error, .. }) | P::Io { error, .. }) => {
            text!("ewz-pack-unreadable", crate::output::read_cause(error))
        }
        ExportEwzError::Pack(P::Refused(R::TooManyEntries(count))) => text!(
            "ewz-pack-too-many",
            crate::TextArg::Count(*count as u64),
            crate::TextArg::Count(ewz::MAX_ENTRIES as u64)
        ),
        ExportEwzError::Pack(P::Refused(R::NotAGitFile(name))) => text!("ewz-pack-not-git", name.clone()),
        ExportEwzError::Pack(P::Refused(R::Zip(z))) => crate::output::zip_refusal(z),
        ExportEwzError::Pack(P::Refused(R::Read(r))) => ewz_refusal(r),
    }
}

/// Why an extract of an `.ewz` did not happen, in words: the folder or the file it names by its name, never its path.
/// The one extract that leaves something behind ([`ewz::ExtractError::NotDurable`]) says so.
pub fn extract_refusal(e: &ewz::ExtractError) -> crate::Text {
    use ewz::ExtractError as X;
    let named = |path: &Path| {
        path.file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    };
    match e {
        X::Exists(p) => text!("ewz-extract-exists", named(p)),
        X::StagingExists(p) => text!("ewz-extract-staging", named(p)),
        X::Io { path, .. } => text!("ewz-extract-unwritable", named(path)),
        X::Verify(p) => text!("ewz-extract-verify", named(p)),
        X::NotDurable { target, .. } => text!("ewz-extract-not-durable", named(target)),
    }
}

impl Session {
    /// Opens the `.ewz` at `path` read-only from memory (see the module documentation). `app_version` names the
    /// program in the store's diagnostics.
    ///
    /// # Errors
    ///
    /// [`OpenError::Ewz`] for a file that is not a readable `.ewz`, else the open's [`OpenError`].
    pub fn open_ewz(path: &Path, app_version: &str) -> Result<(Session, OpenReport), OpenError> {
        Session::open_ewz_with(path, StoreOptions::new(app_version), "ewz", MemoMode::default())
    }

    /// [`Session::open_ewz`] for the reader subcommand `subcommand`, which names the origin of the session, with the
    /// memo mode `memo` and the store options `store` (a test's migration chain among them); the open sets their mode,
    /// state folder and file system to the read-only in-memory ones.
    ///
    /// # Errors
    ///
    /// As [`Session::open_ewz`].
    pub fn open_ewz_with(
        path: &Path,
        store: StoreOptions,
        subcommand: &str,
        memo: MemoMode,
    ) -> Result<(Session, OpenReport), OpenError> {
        let archive = ewz::read_file(&OsVfs, path).map_err(OpenError::Ewz)?;
        Session::open_in_memory(&archive.entries, store, subcommand, memo)
    }

    /// Opens a project from its files by relative path (`/` separators) read-only from memory, the
    /// [`Session::open_ewz_with`] path without the archive: `ew diff`'s `git:<rev>` side, whose files are the blobs of a
    /// revision. No lock, no journal.
    ///
    /// # Errors
    ///
    /// [`OpenError`] when the project does not open; integrity findings are in the report.
    pub fn open_in_memory(
        files: &std::collections::BTreeMap<String, Vec<u8>>,
        mut store: StoreOptions,
        subcommand: &str,
        memo: MemoMode,
    ) -> Result<(Session, OpenReport), OpenError> {
        let root = Path::new(ROOT);
        let vfs = Arc::new(MemVfs::new(DirSync::Explicit));
        vfs.put_dir(root);
        for (rel, data) in files {
            vfs.put(&ew_store::join(root, rel), data);
        }
        store.mode = ew_store::OpenMode::ReadOnly;
        store.state_dir = None;
        store.vfs = vfs;
        let options = SessionOptions {
            origin: Origin::Cli {
                subcommand: subcommand.to_owned(),
                confirmed: false,
            },
            memo,
            ..SessionOptions::default()
        };
        Session::open(root, store, options, Recovery::Keep)
    }

    /// The `.ewz` of the project's saved generation (see the module documentation).
    ///
    /// # Errors
    ///
    /// [`ExportEwzError`]: no project directory, a generation that does not read back (a file changed on disk, a save
    /// incomplete, a merged manifest), an archive the reader would refuse.
    pub fn export_ewz(&self) -> Result<EwzExport, ExportEwzError> {
        let store = self.store().ok_or(ExportEwzError::NoProject)?;
        let packed = ewz::pack_store(store).map_err(ExportEwzError::Pack)?;
        Ok(EwzExport {
            bytes: packed.bytes,
            generation: packed.generation,
            files: packed.files,
            unsaved: self.is_dirty(),
        })
    }
}
