// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Rule engine, rule packs, the `RuleImpl` trait and registry, online checks as queries, offline check jobs,
//! waivers and quick fixes (ADR-0019, doc 15 §2–§4).
//!
//! # Shape (MVP engine)
//!
//! - **Rules.** A shipped rule is a [`Rule`]: static [`RuleMeta`] (ID, six-digit code, pack, kind, modes,
//!   severity and release severity, scope kind, supersessions; the source of a built rule's row, which leaves the
//!   catalogue of doc 15 §4 when the rule is built) and
//!   `run(&Q, &Scope) -> Vec<Finding>`, a pure function over the tracked-read context of `ew-derive`. A rule
//!   whose modes include prevent also implements [`Rule::prevent`], which compares the base and the
//!   candidate snapshot of a batch. Rules read through `Q` only: this crate does not enable `ew-model`'s
//!   `raw-read` (ARCH §3 rule 1; the raw-read rule of `cargo xtask rules`).
//! - **Packs** are the `pack` field of the metadata; the [`rules()`] registry lists every shipped Rust rule in
//!   ID order (ADR-0019 amendment 7). TOML packs, rhai and SQL rules, company and project packs follow.
//! - **Schemes** ([`Scheme`]) select rules; the [`CheckMode`] decides which rules can run (online, or
//!   release, which also reports prevent rules) and which severity column applies (doc 15 §3.2). Shipped:
//!   `drafting`, `pre-delivery`, `migration`, `full`.
//! - **Memoisation.** [`CheckOf`] is the query family `check_findings(rule, scope)` with policy Memo: in a
//!   session's memo store a rule re-runs in a scope only when something it read changed (doc 15 §3.3). The
//!   scope kinds are project, page, strip, device, cable and potential.
//! - **Runs.** [`run`] evaluates a scheme over a snapshot and applies effective severities, supersession,
//!   waivers (the typed `waiver` records, matched by rule and [`Fingerprint`]) and EW-CORE-081; the
//!   [`CheckReport`] is in canonical order (code, printed subject and message, fingerprint) and carries the totals and `ew check`'s exit code.
//!   [`prevent`] is the commit validator's entry (ADR-0009): `ew-api` installs it as the model's
//!   `PreventHook`.
//! - **Open items** ([`open_items`]): the open findings of the open-item rules
//!   ([`OPEN_ITEM_RULES`]) in release mode of the project's release scheme ([`release_scheme_of`]), through
//!   [`run_table_rules`], the path of [`run`] over a subset that returns a query cycle instead of panicking.
//! - **The release check** ([`release_check`]): the release scheme in release mode, the one check of whether a project
//!   is ready for the workshop, which the release gate and the package for the workshop ask (doc 13-package §8.6).
//! - **The release gate** ([`gate`]): the release check together with the gate-only
//!   EW-REL rules (mode `g`, which no plain run evaluates), with the saved generation's content digest handed in
//!   ([`GateInput`]); [`blockers`] are the release's refusal list, [`safety_waivers`] what a checker acknowledges, and
//!   [`pack_versions`] the `{id, version, sha256}` of every evaluated pack (doc 15 §3.9).
//!
//! # Example
//!
//! ```
//! use ew_checks::{CheckMode, PRE_DELIVERY, rules};
//!
//! assert!(rules().iter().any(|r| r.meta().id == "EW-TERM-002"));
//! let term002 = ew_checks::rule("EW-TERM-002").unwrap().meta();
//! assert!(PRE_DELIVERY.enabled(term002, CheckMode::Release));
//! assert_eq!(term002.code, "001002");
//! ```

#![forbid(unsafe_code)]

// `TEXTS`, `KEYS`, `SOURCES`, `text!` and `key!`, before the modules that name a key.
ew_l10n::texts!(crate);

mod engine;
mod finding;
mod gate;
pub mod messages;
mod open_items;
mod registry;
pub mod report;
mod rule;
pub mod rules;
mod scheme;

pub use engine::{
    CheckOf, CheckReport, Counts, Evidence, IntegrityItem, prevent, run, run_table_rules, run_with, scopes,
};
pub use finding::{Finding, FindingState, Fingerprint, QuickFix, Severity, Target, sort_findings};
pub use gate::{
    GateInput, PackVersion, SHIPPED_PACK_VERSION, blockers, gate, pack_definition, pack_versions,
    release_check, safety_waivers,
};
pub use messages::render;
pub use open_items::{OPEN_ITEM_RULES, OpenItemRule, open_item_of, open_items};
pub use registry::{rule, rules};
pub use rule::{Modes, Need, Release, Rule, RuleKind, RuleMeta, Scope, ScopeKind, Touched};
pub use scheme::{
    CHECKS_MEMBER, CheckMode, DRAFTING, FULL, MIGRATION, PRE_DELIVERY, SCHEMES, Scheme, project_scheme_name,
    release_scheme_of, scheme,
};
