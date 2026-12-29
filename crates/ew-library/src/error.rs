// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! [`LibraryError`]: why a registry operation did not happen.

use std::fmt;
use std::time::SystemTime;

use ew_ids::Uuid;

/// Why a registry operation did not happen.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum LibraryError {
    /// A write to a system or community library, or a library created inside a read-only tier.
    ReadOnly,
    /// No installed library holds the library, the item, or the item at a version the reference accepts.
    NotFound,
    /// Another live session holds the library's lock (`library.lock`, doc 05 §7.1).
    Locked {
        /// The holder's OS user.
        holder: String,
        /// The holder's host.
        host: String,
        /// When the holder took the lock, RFC 3339 as the lock record states it.
        since: String,
    },
    /// The library's lock is stale (doc 05 §7.4: older than `lock.stale_after`, or a dead process on this host).
    /// A takeover needs the user's confirmation: the front end then calls
    /// [`Registry::take_over_stale`](crate::Registry::take_over_stale).
    Stale {
        /// The holder's OS user (empty for an unreadable lock record).
        holder: String,
        /// The holder's host (empty for an unreadable lock record).
        host: String,
        /// The lock file's modification time, the holder's last heartbeat.
        last_seen: Option<SystemTime>,
    },
    /// A write of other content under a published `(item, version)` (doc 05 §13.1: versions are immutable).
    Immutable {
        /// The item.
        item: Uuid,
        /// The version the library holds with other content.
        version: String,
    },
    /// A write of an item at a version older than the one the library holds: it would replace the newer version,
    /// and the library would then hold an older `(item, version)` whose content may differ from what projects
    /// embedded (doc 05 §13.1).
    Downgrade {
        /// The item.
        item: Uuid,
        /// The version written.
        version: String,
        /// The newer version the library holds.
        held: String,
    },
    /// A part document file refused by content or size before anything was written.
    Document(crate::DocumentError),
    /// A library directory or document that cannot be used, by its typed reason.
    Format(FormatError),
    /// The search index failed, with SQLite's message.
    Index(String),
    /// A file-system error, with its message.
    Io(String),
}

impl fmt::Display for LibraryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LibraryError::ReadOnly => {
                f.write_str("the library is read-only (system and community libraries)")
            }
            LibraryError::NotFound => f.write_str("no installed library holds it"),
            LibraryError::Locked { holder, host, since } => {
                write!(f, "the library is locked by {holder}@{host} since {since}")
            }
            LibraryError::Stale { holder, host, .. } => write!(
                f,
                "the library's lock of {holder}@{host} is stale; taking it over needs confirmation"
            ),
            LibraryError::Immutable { item, version } => write!(
                f,
                "item {item} is published at version {version} with other content; give the change a new version"
            ),
            LibraryError::Downgrade { item, version, held } => write!(
                f,
                "item {item} is held at version {held}; version {version} is older and would replace it"
            ),
            LibraryError::Document(e) => e.fmt(f),
            LibraryError::Format(m) => write!(f, "library format: {m}"),
            LibraryError::Index(m) => write!(f, "library index: {m}"),
            LibraryError::Io(m) => write!(f, "library I/O: {m}"),
        }
    }
}

impl std::error::Error for LibraryError {}

/// Why a library directory or document cannot be used ([`LibraryError::Format`]): each reason by its variant, so a
/// window words it; a message of a reader underneath (a shard's hash or parse, the manifest's) as that reader gives it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum FormatError {
    /// A document of a kind the library does not file.
    UnknownKind,
    /// A document without the identity a library files it by.
    NoIdentity,
    /// A document of another library than the one written to.
    OtherLibrary {
        /// The item.
        item: Uuid,
        /// The library the document names.
        names: Uuid,
        /// The library written to.
        library: Uuid,
    },
    /// A document whose serialisation the canonical encoding refuses.
    Invalid {
        /// The item.
        item: Uuid,
        /// The encoding's error (boxed: it is the largest a registry operation returns).
        error: Box<ew_schema::SchemaError>,
    },
    /// A document with no canonical record line, with the writer's message.
    Record(String),
    /// One item given twice in one write.
    Twice(Uuid),
    /// The library's `library.json` cannot be read or checked, with the reader's message.
    Manifest(String),
    /// The library's `library.json` names another library than the one opened.
    ManifestOtherLibrary,
    /// A records file is damaged (its hash or its lines), with the reader's message: repaired before a write.
    Shard(String),
    /// A records file a read meets is damaged (its hash or its lines), with the reader's message.
    Damaged(String),
    /// The item's line in its shard is one this reader cannot type (a newer format?): it is not replaced.
    Untyped(Uuid),
    /// A key a new library cannot have (1 to 64 of a-z, 0-9, `.`, `_`, `-`).
    Key(String),
    /// A new library without a name or a licence.
    NameLicence,
    /// The folder of a new library holds files already.
    NotEmpty(std::path::PathBuf),
}

impl fmt::Display for FormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FormatError::UnknownKind => f.write_str("a document of an unknown kind"),
            FormatError::NoIdentity => f.write_str("no identity"),
            FormatError::OtherLibrary { item, names, library } => {
                write!(f, "item {item} names library {names}, not {library}")
            }
            FormatError::Invalid { item, error } => write!(f, "item {item}: {error}"),
            FormatError::Record(m) | FormatError::Manifest(m) | FormatError::Damaged(m) => f.write_str(m),
            FormatError::Twice(item) => write!(f, "item {item} is given twice"),
            FormatError::ManifestOtherLibrary => f.write_str("library.json names another library"),
            FormatError::Shard(m) => write!(f, "{m}; the shard must be repaired before a write"),
            FormatError::Untyped(item) => write!(
                f,
                "item {item} has a line in its shard that this reader cannot type (a newer format?); it is not replaced"
            ),
            FormatError::Key(key) => {
                write!(f, "library key \"{key}\": use 1 to 64 of a-z, 0-9, '.', '_', '-'")
            }
            FormatError::NameLicence => f.write_str("a library needs a name and a licence"),
            FormatError::NotEmpty(dir) => write!(f, "{} is not empty", dir.display()),
        }
    }
}

impl From<std::io::Error> for LibraryError {
    fn from(e: std::io::Error) -> LibraryError {
        LibraryError::Io(e.to_string())
    }
}

impl From<rusqlite::Error> for LibraryError {
    fn from(e: rusqlite::Error) -> LibraryError {
        LibraryError::Index(e.to_string())
    }
}
