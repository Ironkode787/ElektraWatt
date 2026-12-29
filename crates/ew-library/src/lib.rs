// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Parts, symbol, form and macro libraries as canonical `.ewlib` text directories at every tier, a derived
//! SQLite FTS5 index per user, and embedding used items into projects.
//!
//! - **Tiers** ([`Tier`], [`LibraryTiers`]): system (the compiled-in [`starter`] as `ew-starter`, the
//!   compiled-in generic parts `ew-starter-parts`, and `content/libraries/*.ewlib`), community (`<data dir>/packs`), company (the settings' paths), user
//!   (`<data dir>/libraries`). System and community libraries refuse writes ([`LibraryError::ReadOnly`]).
//! - **The `.ewlib` directory** (doc 07 §2.2): `library.json` ([`LibManifest`]) written last, records in
//!   `parts/<xx>.<generation>.jsonl`, `symbols/`, `fndefs/`, `forms/`, `macros/` and
//!   `manufacturers.<generation>.jsonl`, one canonical line per item sorted by item ID, and content-addressed part
//!   documents under `assets/<sha256>.pdf|png|jpg` written before `library.json` ([`Registry::write_with_files`])
//!   and hash-verified on read ([`Registry::document`]). Reading follows the project loader: the limits of doc 05
//!   §3.6, regular files only, no links followed, the manifest's hashes checked; what fails is skipped with a finding.
//! - **The lock** ([`lock`]): `library.lock` with the project lock's record and stale rule; a stale lock is taken
//!   over only after the user confirmed ([`Registry::take_over_stale`]).
//! - **The index**: one SQLite file per user in the cache directory ([`INDEX_FILE`]), never on a share, never
//!   authoritative, reindexed per library when its generation or a file hash changes.
//! - **Search** ([`PartQuery`], [`ItemQuery`]): the rank tiers of doc 07 §4.3 and the tie-breaks.
//!
//! The index is never read by a command or a derivation: a project's outputs depend on its
//! embedded copies only (NFR-REL-11).

#![forbid(unsafe_code)]

mod document;
mod error;
mod index;
pub mod lock;
mod manifest;
mod record;
mod registry;
mod search;
pub mod starter;
mod starter_parts;
mod tiers;

pub use document::{DocumentError, DocumentFile, check_document, document_mb};
pub use error::{FormatError, LibraryError};
pub use index::{INDEX_FILE, IndexState};
pub use lock::LockPolicy;
pub use manifest::{LibManifest, MANIFEST};
pub use registry::{LibraryInfo, Registry, WriteReport, closure_refs, version_matches};
pub use search::{FnCompat, ItemHit, ItemQuery, PartHit, PartQuery, item_kind, item_kind_names, quantise};
pub use tiers::{LibraryTiers, Tier, cache_dir_in, data_dir_in, default_cache_dir, default_data_dir};

/// The key of the shipped system library of starter parts ([`ew_schema::starter::PARTS_KEY`]).
pub const STARTER_PARTS_KEY: &str = ew_schema::starter::PARTS_KEY;

/// The ID of the system library `ew-starter-parts`: `v5(ew_schema::starter::LIBRARY, "ew-starter-parts")`, the
/// directory `content/libraries/ew-starter-parts.ewlib` of the generic starter parts. It is compiled in
/// beside the starter, so every registry holds it; a directory library with this ID replaces the compiled-in
/// one.
pub fn starter_parts_library() -> ew_ids::Uuid {
    ew_schema::starter::parts_library()
}

/// The item ID of the manufacturer record "Generic" ([`ew_schema::starter::GENERIC_MANUFACTURER`]).
pub const STARTER_GENERIC_MANUFACTURER: ew_ids::Uuid = ew_schema::starter::GENERIC_MANUFACTURER;
