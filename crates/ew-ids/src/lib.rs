// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Typed identifiers `Id<T>`: UUIDv7 for new records, UUIDv5 for instantiated, imported and generated ones.
//!
//! Implements ADR-0004 (`docs/adr/0004-identity-uuidv7-uuidv5.md`, with amendments 1–3), the identity
//! table of the domain model (§4.1) and the ID-related rules of the project format
//! (`docs/design/05-project-format-and-persistence.md` §2.2 sharding, §3.2 encoding, §3.3 line order).
//!
//! - [`Id<T>`]: a UUID typed by the record kind it names. Tags, folios and designations are properties,
//!   never identity.
//! - [`V7Generator`] mints **UUIDv7** for authored records by RFC 9562 §6.2 method 3: sub-millisecond
//!   clock bits in `rand_a`, 62 fresh random bits in `rand_b`, never a counter ([`v7`] module).
//! - [`IdTape`] keeps the UUIDv7 a recorded session minted and gives its replay the same ones back (doc 16 §3.11).
//! - The [`v5`] module computes the **UUIDv5** identities of ADR-0004: connection points, generated report
//!   pages, imported records, template functions, PLC channels, embedded library copies and committed
//!   routes.
//!
//! # What is persisted
//!
//! Only [`Id<T>`], as the canonical lower-case hyphenated UUID string (doc 05 §3.2), for example
//! `"c7a90e35-42d8-5f61-8b03-9d2e6f1a47c2"`. Deserialising is strict; [`Id::parse_lenient`] accepts the
//! other common UUID spellings for importers.
//!
//! # What is not persisted
//!
//! Computed v5 identities of connection points are never stored; only overrides that carry authored data are.
//!
//! # Features
//!
//! None. The seeded, reproducible UUIDv7 source of the tests is the dev-only crate `ew-testids` (doc 18
//! §2.2), so no package set compiles this crate a second way.
//!
//! # Example
//!
//! ```
//! use ew_ids::{Id, v5};
//!
//! struct Function;
//! struct Cp;
//!
//! let f: Id<Function> = Id::new_v7();
//! assert_eq!(f.as_uuid().get_version_num(), 7);
//!
//! // Connection points are computed, never stored: v5(function, idx).
//! let cp: Id<Cp> = v5::cp_id(f, 2);
//! assert_eq!(cp, v5::cp_id(f, 2));
//! assert_ne!(cp, v5::cp_id::<_, Cp>(f, 1));
//!
//! // Files carry the canonical string.
//! let text = f.to_string();
//! assert_eq!(text.parse::<Id<Function>>().unwrap(), f);
//! ```

#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod id;
mod tape;
pub mod v5;
pub mod v7;

pub use id::{ID_EXPECTED, Id, ParseIdError};
pub use tape::IdTape;
pub use uuid::Uuid;
pub use v7::{EntropyError, IdSource, SystemSource, UnixTime, V7Generator};
