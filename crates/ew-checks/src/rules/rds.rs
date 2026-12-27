// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! EW-RDS rules, pack EW-IEC81346 (doc 15 §4.2; numbering in doc 07; the parser and the identifier sets in
//! `ew-rds`, ADR-0026). The rules are EW-RDS-001, -002, -003, -007, -009 and -010.
//!
//! # Determinism
//!
//! Texts name devices by their derived tags and structure nodes by their sign and code; lists inside a message are in
//! natural order of their printed text. IDs enter only targets and fingerprints.

use std::collections::{BTreeMap, BTreeSet};

use ew_derive::{DeviceTag, MainFunction, Q};
use ew_ids::Id;
use ew_mltext::{Ident, natural_cmp};
use ew_rds::{
    Aspect, IdentifierSet, KnownCodes, LetterCheck, LetterCode, RdsSyntax, ReservedLetter,
    code_has_separators, parse_strict, spelling_key,
};
use ew_schema::{Device, Kind, Open, StructureNode};

use crate::engine::touched_ids;
use crate::finding::{Finding, Severity, Target};
use crate::rule::{Modes, Release, Rule, RuleKind, RuleMeta, Scope, ScopeKind, Touched};
use crate::rules::Named;
use crate::rules::core::{keeper_order, renumber_newer};
use crate::rules::term::{case_setting, full_tag};

/// EW-RDS-004 "Duplicate designation" (doc 15 §4.3): conflict, o r, error, project (the catalogue's p is
/// not declared at MVP).
pub const DUPLICATE_DESIGNATION: RuleMeta = RuleMeta {
    id: "EW-RDS-004",
    message: key!("rule-ew-rds-004"),
    code: "017004",
    kind: RuleKind::Conflict,
    modes: Modes::letters("or"),
    severity: Severity::Error,
    release_severity: None,
    scope: ScopeKind::Project,
    supersedes: &[],
    release: Release::Mvp,
};

/// EW-RDS-004: two devices print the same full designation (FR-NUM-016). Terminals are excluded: their
/// designation is unique per strip (EW-TERM-002). Designations compare under the project's case setting;
/// an unnumbered designation (it still contains `?`, EW-IMP-122) is skipped.
///
/// One finding per duplicated designation, targets every device of the group, no discriminator, with the fix "Renumber
/// the newer": the devices after the keeper of doc 15 §6.4 renumbered to free counters.
///
/// Deviations: the catalogue lists the scope as device, but the grouping is project-wide, so the rule is
/// evaluated once in the project scope. Prevent mode is not declared at MVP (ADR-0009
/// decision 3 is amended by the design pass): tag uniqueness on commit would need every derived tag on
/// each commit.
#[derive(Clone, Copy, Debug)]
pub struct DuplicateDesignation;

impl Rule for DuplicateDesignation {
    fn meta(&self) -> &'static RuleMeta {
        &DUPLICATE_DESIGNATION
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        if *scope != Scope::Project {
            return Vec::new();
        }
        let case = case_setting(q);
        let mut groups: BTreeMap<String, (String, Vec<Id<Device>>)> = BTreeMap::new();
        for (id, device) in q.devices().iter() {
            if device.aspects.terminal.is_some() {
                continue;
            }
            let tag = q.get::<DeviceTag>(id);
            let Some(tag) = tag.as_ref().as_ref() else {
                continue;
            };
            // An unnumbered designation, or none (an earth connection).
            if tag.full.contains('?') || tag.full.is_empty() {
                continue;
            }
            let key = match tag.full.parse::<Ident>() {
                Ok(ident) => ident.comparison_key(case).into_owned(),
                Err(_) => tag.full.clone(),
            };
            groups
                .entry(key)
                .or_insert_with(|| (tag.full.clone(), Vec::new()))
                .1
                .push(id);
        }
        groups
            .into_values()
            .filter(|(_, members)| members.len() > 1)
            .map(|(full, members)| {
                let mut group: Vec<Target> = members.iter().map(|m| Target::new(Kind::Device, *m)).collect();
                group.sort_by(|a, b| keeper_order(q, a, b));
                let count = members.len().to_string();
                let finding = Finding::new(&DUPLICATE_DESIGNATION, group.iter().copied(), "", full.clone())
                    .arg("tag", full)
                    .arg("count", count);
                match renumber_newer(q, &group) {
                    Some(fix) => finding.with_fix(fix),
                    None => finding,
                }
            })
            .collect()
    }
}

// ---------------------------------------------------------------------------------------------------------
// Shared helpers

/// The known structure codes of the project: every node's code and aliases, per aspect (FR-PRJ-017, FR-PRJ-028). A
/// node of an unknown aspect, or a code the registry refuses (a conflict the importer reports), is left out.
fn known_codes(q: &Q) -> KnownCodes {
    let mut known = KnownCodes::new();
    let mut nodes: Vec<(Id<StructureNode>, &StructureNode)> = q
        .structure_nodes()
        .iter()
        .map(|(id, n)| (id, n.as_ref()))
        .collect();
    nodes.sort_by_key(|(id, _)| *id);
    for (_, n) in &nodes {
        if let Open::Known(aspect) = n.aspect {
            let _ = known.add_code(aspect, n.code.as_str());
        }
    }
    for (_, n) in &nodes {
        if let Open::Known(aspect) = n.aspect {
            for alias in &n.aliases {
                let _ = known.add_alias(aspect, alias.as_str(), n.code.as_str());
            }
        }
    }
    known
}

/// A structure node as printed: its aspect's sign and its code (`+J-E-2416`).
fn node_text(n: &StructureNode) -> String {
    match n.aspect {
        Open::Known(aspect) => format!("{}{}", RdsSyntax::default().sign(aspect), n.code.as_str()),
        Open::Unknown(_) => n.code.as_str().to_owned(),
    }
}

/// The project's identifier set (ADR-0026 decision 5): the project's setting, else the pinned profile's; `None` for a
/// key no shipped set has.
fn identifier_set(q: &Q) -> Option<&'static IdentifierSet> {
    let key = q
        .project()
        .settings
        .identifier_set
        .as_ref()
        .map_or_else(|| q.profile().identifier_set.clone(), |k| k.as_str().to_owned());
    IdentifierSet::by_key(&key)
}

/// A device whose tag is its own letter code and counter: not a terminal (its tag is its strip's) and with a tag (an
/// earth connection has none, `ew_derive::layout::is_earth_connection`).
fn own_tag_device(q: &Q, device: Id<Device>) -> Option<std::sync::Arc<Device>> {
    let d = q.devices().get(device)?;
    (d.aspects.terminal.is_none() && !ew_derive::layout::is_earth_connection(q, d)).then(|| d.clone())
}

// ---------------------------------------------------------------------------------------------------------
// EW-RDS-001

/// EW-RDS-001 "Designation does not parse" (doc 15 §4.3): conflict, o r, error, device.
pub const DESIGNATION_DOES_NOT_PARSE: RuleMeta = RuleMeta {
    id: "EW-RDS-001",
    message: key!("rule-ew-rds-001"),
    code: "017001",
    kind: RuleKind::Conflict,
    modes: Modes::letters("or"),
    severity: Severity::Error,
    release_severity: None,
    scope: ScopeKind::Device,
    supersedes: &[],
    release: Release::Mvp,
};

/// EW-RDS-001: a device whose derived full designation does not parse under the strict IEC 81346 grammar
/// (`ew_rds::parse_strict`, with the project's structure codes as atomic tokens) (FR-NUM-001; D-03). Left out: a
/// terminal (its designation is its strip's with a connection point, EW-TERM-001 and -002 own the rest) and an
/// unnumbered tag (it contains `?`, EW-IMP-122 and the numbering commands own it). A frozen tag that deviates from the
/// scheme is EW-NUM-001's, which supersedes this rule for the device. One finding per device: target the device,
/// discriminator `parse`.
#[derive(Clone, Copy, Debug)]
pub struct DesignationDoesNotParse;

impl Rule for DesignationDoesNotParse {
    fn meta(&self) -> &'static RuleMeta {
        &DESIGNATION_DOES_NOT_PARSE
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        let Scope::Device(device) = *scope else {
            return Vec::new();
        };
        if own_tag_device(q, device).is_none() {
            return Vec::new();
        }
        let tag = q.get::<DeviceTag>(device);
        let Some(tag) = tag.as_ref().as_ref() else {
            return Vec::new();
        };
        if tag.full.contains('?') {
            return Vec::new();
        }
        let Err(e) = parse_strict(&tag.full, &RdsSyntax::default(), &known_codes(q)) else {
            return Vec::new();
        };
        // The parser's reason by a selector, its character apart, so each language words it.
        use ew_rds::ParseErrorKind as K;
        let (reason, c) = match e.kind {
            K::Empty => ("empty", None),
            K::MissingPrefix => ("prefix", None),
            K::UnexpectedCharacter(c) => ("unexpected", Some(c)),
            K::EmptyLevel => ("empty-level", None),
            K::InvalidCharacter(c) => ("invalid", Some(c)),
            K::Whitespace => ("whitespace", None),
            K::AspectOrder => ("order", None),
            K::RepeatedAspect => ("repeated", None),
            K::EmptyConnectionPoint => ("empty-cp", None),
            K::ConnectionPointWithoutProduct => ("cp-without-product", None),
            K::EmptySignal => ("empty-signal", None),
            _ => ("other", None),
        };
        vec![
            Finding::new(
                &DESIGNATION_DOES_NOT_PARSE,
                [Target::new(Kind::Device, device)],
                "parse",
                tag.full.clone(),
            )
            .arg("device", tag.full.clone())
            // A reason of a newer `ew-rds`, as it prints.
            .arg("detail", e.kind.to_string())
            .arg("reason", reason)
            .arg("char", c.map(|c| format!("{c:?}")).unwrap_or_default())
            .arg(
                "code",
                c.map(|c| format!("{:04X}", u32::from(c))).unwrap_or_default(),
            ),
        ]
    }
}

// ---------------------------------------------------------------------------------------------------------
// EW-RDS-002

/// EW-RDS-002 "Separator in a structure code" (doc 15 §4.3): hygiene, o, info, project.
pub const SEPARATOR_IN_CODE: RuleMeta = RuleMeta {
    id: "EW-RDS-002",
    message: key!("rule-ew-rds-002"),
    code: "017002",
    kind: RuleKind::Hygiene,
    modes: Modes::letters("o"),
    severity: Severity::Info,
    release_severity: None,
    scope: ScopeKind::Project,
    supersedes: &[],
    release: Release::Mvp,
};

/// EW-RDS-002: a structure node code that contains a prefix or separator character (`ew_rds::code_has_separators`),
/// so exported full designations are ambiguous to third-party parsers: `+J-E-2416` reads as location `J`, then
/// products `-E` and `-2416` (FR-CHK-027, STD RD-02; D-03). EW keeps codes atomic and never re-parses them; the
/// finding warns about exports. Online only, so it runs in `drafting` and `full`; `pre-delivery` switches it off. One
/// finding per node: target the node, discriminator `separator`.
#[derive(Clone, Copy, Debug)]
pub struct SeparatorInCode;

impl Rule for SeparatorInCode {
    fn meta(&self) -> &'static RuleMeta {
        &SEPARATOR_IN_CODE
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        if *scope != Scope::Project {
            return Vec::new();
        }
        let syntax = RdsSyntax::default();
        let mut rows: Vec<(String, Id<StructureNode>)> = q
            .structure_nodes()
            .iter()
            .filter(|(_, n)| code_has_separators(n.code.as_str(), &syntax))
            .map(|(id, n)| (node_text(n), id))
            .collect();
        rows.sort_by(|a, b| {
            natural_cmp(&a.0, &b.0)
                .then_with(|| a.0.cmp(&b.0))
                .then_with(|| a.1.cmp(&b.1))
        });
        rows.into_iter()
            .map(|(text, id)| {
                Finding::new(
                    &SEPARATOR_IN_CODE,
                    [Target::new(Kind::StructureNode, id)],
                    "separator",
                    text.clone(),
                )
                .arg("code", text)
            })
            .collect()
    }
}

// ---------------------------------------------------------------------------------------------------------
// EW-RDS-003

/// EW-RDS-003 "Letter code against function" (doc 15 §4.3): hygiene, o r, warning, device.
pub const LETTER_AGAINST_FUNCTION: RuleMeta = RuleMeta {
    id: "EW-RDS-003",
    message: key!("rule-ew-rds-003"),
    code: "017003",
    kind: RuleKind::Hygiene,
    modes: Modes::letters("or"),
    severity: Severity::Warning,
    release_severity: None,
    scope: ScopeKind::Device,
    supersedes: &[],
    release: Release::Mvp,
};

/// EW-RDS-003's parameter `frozen_severity` (doc 15 §4.3, ADR-0026 decision 6): the severity for a frozen tag. The
/// shipped value is the rule's own (warning for frozen and new tags alike).
pub const FROZEN_SEVERITY: Severity = Severity::Warning;

/// The letter a device's tag shows: in a tag of its own the letters after its last `-` and the page's digits, else, and
/// where such a tag has none there, its letter code. `None` for a tag of its own that starts with more letters than a
/// letter code has (PUMP1): a word, no letter code. A tag of the project is not another tool's name
/// ([`ew_schema::tag_letters`]), so what stands before its last `-` says nothing (`P-101`, `LS-201`).
fn shown_letter(tag: &ew_schema::TagSpec) -> Option<String> {
    let own = tag.frozen.as_ref().map_or("", |f| f.text.as_str());
    let last = own.rsplit('-').next().unwrap_or_default();
    let letters: String = (last.chars().skip_while(char::is_ascii_digit))
        .take_while(char::is_ascii_alphabetic)
        .collect();
    match letters.len() {
        0 => Some(tag.letter.to_string()),
        1..=3 => Some(letters),
        _ => None,
    }
}

/// EW-RDS-003: a device whose letter ([`shown_letter`]) is neither the letter nor an accepted alternative of its
/// category (its part's where the part has one and its main function is no black box, else its main function's) in the
/// project's identifier set (`IdentifierSet::check_letter`), with the set's letter as
/// the suggestion (FR-CHK-026, STD RD-03; D-03, EF-18). A frozen tag reports at [`FROZEN_SEVERITY`]. Left out: a
/// terminal, a device named with a word, a device without a main function, a main function of category `Assembly` (the
/// generic black-box and overview definitions name no function) and a category the set does not map. The shipped sets
/// are not verified against the standards (ADR-0026), and the message says so. One finding per device: target the device,
/// discriminator `letter`; a temperature switch with the letter T, for example, is told B (BT under the 2019 set).
#[derive(Clone, Copy, Debug)]
pub struct LetterAgainstFunction;

impl Rule for LetterAgainstFunction {
    fn meta(&self) -> &'static RuleMeta {
        &LETTER_AGAINST_FUNCTION
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        let Scope::Device(device) = *scope else {
            return Vec::new();
        };
        let Some(d) = own_tag_device(q, device) else {
            return Vec::new();
        };
        let Some(set) = identifier_set(q) else {
            return Vec::new();
        };
        let Some(f) = *q.get::<MainFunction>(device) else {
            return Vec::new();
        };
        let Some(def) = q.functions().get(f).and_then(|f| q.fndefs().get(f.def)) else {
            return Vec::new();
        };
        // Where the part is listed (`ew_schema::listed_under`), as the device browser files and letters it: a
        // contactor's main function is its coil (Relay), its part switches power. A black box keeps its function's: an
        // imported element's tag was drawn before any part said what it is.
        let black_box = def.item.contact_kind == ew_schema::ContactKind::BlackBox;
        let part = (!black_box).then(|| ew_derive::main_part(q, device)).flatten();
        let listed = part.as_ref().and_then(|p| {
            p.item.listed_under(|r| {
                q.fndefs()
                    .get(ew_ids::v5::lib_copy_id(r.library.as_uuid(), r.item.as_uuid()))
                    .map(|d| d.item.category.clone())
            })
        });
        let (category, group, _) = listed.as_ref().unwrap_or(&def.item.category);
        // The generic `Assembly/BlackBox` and `Assembly/Overview` definitions say nothing about what the device does.
        if category.as_str() == "Assembly" {
            return Vec::new();
        }
        let Some(letter) = shown_letter(&d.tag) else {
            return Vec::new();
        };
        let LetterCheck::Mismatch(row) = set.check_letter(category.as_str(), Some(group.as_str()), &letter)
        else {
            return Vec::new();
        };
        let tag = full_tag(q, device, ew_derive::text::record_name(ew_schema::Kind::Device));
        let severity = if d.frozen_tag().is_some() {
            FROZEN_SEVERITY
        } else {
            LETTER_AGAINST_FUNCTION.severity
        };
        vec![
            Finding::new(
                &LETTER_AGAINST_FUNCTION,
                [Target::new(Kind::Device, device)],
                "letter",
                tag.clone(),
            )
            .arg("device", tag)
            .arg("letter", letter)
            .arg("set", set.key().to_string())
            .arg("suggested", row.letter().as_str())
            .arg("verified", if row.verified() { "yes" } else { "no" })
            .with_severity(severity),
        ]
    }
}

// ---------------------------------------------------------------------------------------------------------
// EW-RDS-007

/// EW-RDS-007 "Reserved letters" (doc 15 §4.3): hygiene, o r, warning, device.
pub const RESERVED_LETTERS: RuleMeta = RuleMeta {
    id: "EW-RDS-007",
    message: key!("rule-ew-rds-007"),
    code: "017007",
    kind: RuleKind::Hygiene,
    modes: Modes::letters("or"),
    severity: Severity::Warning,
    release_severity: None,
    scope: ScopeKind::Device,
    supersedes: &[],
    release: Release::Mvp,
};

/// EW-RDS-007: a device's letter code with `I` or `O` in it, or whose class letter the project's identifier set
/// reserves (`IdentifierSet::reserved_letter_findings`) (FR-CHK-060, STD RD-07). A letter code that is not 1–3
/// upper-case letters is not a letter code of a set and is left out, as is a terminal. One finding per device with
/// every reason: target the device, discriminator `reserved`.
#[derive(Clone, Copy, Debug)]
pub struct ReservedLetters;

impl Rule for ReservedLetters {
    fn meta(&self) -> &'static RuleMeta {
        &RESERVED_LETTERS
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        let Scope::Device(device) = *scope else {
            return Vec::new();
        };
        let Some(d) = own_tag_device(q, device) else {
            return Vec::new();
        };
        let Some(set) = identifier_set(q) else {
            return Vec::new();
        };
        let Ok(letter) = d.tag.letter.as_str().parse::<LetterCode>() else {
            return Vec::new();
        };
        // The reasons as the arguments of their pieces of the pattern: the letters I or O (`io`, in letter order, then
        // their count) and the reserved class letter (`class`), any other reason by `other`.
        let mut io: Vec<ew_l10n::TextArg> = Vec::new();
        let mut class = String::new();
        let mut other = "no";
        let reasons = set.reserved_letter_findings(letter);
        for r in &reasons {
            match r {
                ReservedLetter::IOrO { letter: c, .. } => io.push(c.to_string().into()),
                ReservedLetter::ReservedClass(c) => class.push(*c),
                _ => other = "yes",
            }
        }
        if reasons.is_empty() {
            return Vec::new();
        }
        let tag = full_tag(q, device, ew_derive::text::record_name(ew_schema::Kind::Device));
        let io_count = io.len();
        vec![
            Finding::new(
                &RESERVED_LETTERS,
                [Target::new(Kind::Device, device)],
                "reserved",
                tag.clone(),
            )
            .arg("device", tag)
            .arg("letter", letter.as_str().to_owned())
            .arg(
                "io_form",
                match io_count {
                    0 => "none",
                    1 => "one",
                    _ => "many",
                },
            )
            .arg(
                "class_form",
                match (class.is_empty(), io_count == 0) {
                    (true, _) => "none",
                    (false, true) => "alone",
                    (false, false) => "after",
                },
            )
            .arg(
                "io",
                ew_l10n::List::new(io, text!("join-reserved-letters"), text!("join-reserved-letters")),
            )
            .arg("class", class)
            .arg("other", other)
            .arg("set", set.key().to_string()),
        ]
    }
}

// ---------------------------------------------------------------------------------------------------------
// EW-RDS-009

/// EW-RDS-009 "Confusable character" (doc 15 §4.3): conflict, o p r, error, device.
pub const CONFUSABLE_CHARACTER: RuleMeta = RuleMeta {
    id: "EW-RDS-009",
    message: key!("rule-ew-rds-009"),
    code: "017009",
    kind: RuleKind::Conflict,
    modes: Modes::letters("opr"),
    severity: Severity::Error,
    release_severity: None,
    scope: ScopeKind::Device,
    supersedes: &[],
    release: Release::Mvp,
};

/// The confusable characters of `text` by Unicode Technical Standard #39 ([`ew_mltext::ident_findings`]): each
/// non-ASCII character whose confusable skeleton is ASCII text other than itself, in an identifier that mixes scripts
/// or whose whole skeleton is ASCII, as `(U+XXXX, the text it looks like)`, in text order; `None` when there is none.
/// A genuinely non-Latin identifier gives `None`.
fn confusables(text: &str) -> Option<Vec<(String, String)>> {
    let out: Vec<(String, String)> = ew_mltext::ident_findings(text)
        .into_iter()
        .filter_map(|f| match f {
            ew_mltext::IdentFinding::Confusable { ch, prototype, .. } => {
                Some((format!("U+{:04X}", u32::from(ch)), prototype))
            }
            _ => None,
        })
        .collect();
    (!out.is_empty()).then_some(out)
}

/// The identifiers of a device that EW-RDS-009 reads, as `(what, text)`: its letter code, its frozen tag and, for a
/// terminal, its designation.
fn identifiers(d: &Device) -> Vec<(&'static str, String)> {
    let mut out = vec![("letter code", d.tag.letter.as_str().to_owned())];
    if let Some(f) = d.frozen_tag() {
        out.push(("frozen tag", f.text.as_str().to_owned()));
    }
    if let Some(t) = &d.aspects.terminal {
        out.push(("terminal designation", t.designation.as_str().to_owned()));
    }
    out
}

/// The EW-RDS-009 findings of one device.
fn confusable_findings(q: &Q, device: Id<Device>, d: &Device) -> Vec<Finding> {
    let mut out = Vec::new();
    let mut tag: Option<Named> = None;
    for (what, text) in identifiers(d) {
        let Some(chars) = confusables(&text) else {
            continue;
        };
        let tag = tag
            .get_or_insert_with(|| full_tag(q, device, ew_derive::text::record_name(ew_schema::Kind::Device)))
            .clone();
        // Each as its code point and the Latin letter it looks like, which each language words.
        let chars: Vec<ew_l10n::TextArg> = chars
            .iter()
            .map(|(code, latin)| text!("word-lookalike", code.to_string(), latin.to_string()).into())
            .collect();
        out.push(
            Finding::new(
                &CONFUSABLE_CHARACTER,
                [Target::new(Kind::Device, device)],
                what,
                tag.clone(),
            )
            .arg(
                "kind",
                match what {
                    "letter code" => "letter",
                    "frozen tag" => "frozen",
                    _ => "designation",
                },
            )
            .arg("text", text.clone())
            .arg("device", tag.clone())
            .arg("chars", crate::rules::listed(chars)),
        );
    }
    out
}

/// EW-RDS-009: a device identifier (the letter code, the frozen tag, a terminal's designation) that contains a
/// confusable character by the Unicode skeleton (UTS #39), such as a Cyrillic "А" in a tag or an en dash for a hyphen:
/// it mixes scripts or its skeleton is pure ASCII, so it is unreachable by search and breaks cross-references
/// (FR-I18N-011). A genuinely non-Latin identifier (a Cyrillic word that cannot pass for Latin text) is no finding. One
/// finding per identifier: target the device, discriminator the identifier's kind.
///
/// Prevent: a touched device whose identifier the batch created or changed and that is now confusable; a confusable
/// identifier the base already held does not refuse an edit.
#[derive(Clone, Copy, Debug)]
pub struct ConfusableCharacter;

impl Rule for ConfusableCharacter {
    fn meta(&self) -> &'static RuleMeta {
        &CONFUSABLE_CHARACTER
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        let Scope::Device(device) = *scope else {
            return Vec::new();
        };
        let Some(d) = q.devices().get(device) else {
            return Vec::new();
        };
        confusable_findings(q, device, d)
    }

    fn prevent(&self, before: &Q, after: &Q, touched: &Touched) -> Vec<Finding> {
        let mut out = Vec::new();
        for id in touched_ids::<Device>(touched, Kind::Device) {
            let Some(d) = after.devices().get(id) else {
                continue;
            };
            let held: BTreeSet<(&'static str, String)> = before
                .devices()
                .get(id)
                .map(|b| identifiers(b).into_iter().collect())
                .unwrap_or_default();
            let fresh: Vec<Finding> = confusable_findings(after, id, d)
                .into_iter()
                .filter(|f| {
                    identifiers(d)
                        .into_iter()
                        .find(|(w, _)| *w == f.discriminator)
                        .is_none_or(|t| !held.contains(&t))
                })
                .collect();
            out.extend(fresh);
        }
        out
    }
}

// ---------------------------------------------------------------------------------------------------------
// EW-RDS-010

/// EW-RDS-010 "Structure-code variants" (doc 15 §4.3): conflict, o r, warning, project.
pub const STRUCTURE_CODE_VARIANTS: RuleMeta = RuleMeta {
    id: "EW-RDS-010",
    message: key!("rule-ew-rds-010"),
    code: "017010",
    kind: RuleKind::Conflict,
    modes: Modes::letters("or"),
    severity: Severity::Warning,
    release_severity: None,
    scope: ScopeKind::Project,
    supersedes: &[],
    release: Release::Mvp,
};

/// EW-RDS-010: two or more structure nodes of one aspect whose codes differ only in separators or case
/// (`ew_rds::spelling_key`: `+JE2416` against `+J-E-2416`) (FR-PRJ-018; D-03). One finding per group: targets
/// every node of the group, discriminator `spelling`. The catalogue's merge quick fix waits for a structure-merge
/// command (none exists; §13.1).
#[derive(Clone, Copy, Debug)]
pub struct StructureCodeVariants;

impl Rule for StructureCodeVariants {
    fn meta(&self) -> &'static RuleMeta {
        &STRUCTURE_CODE_VARIANTS
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        if *scope != Scope::Project {
            return Vec::new();
        }
        type Members = Vec<(String, Id<StructureNode>)>;
        let mut groups: BTreeMap<(String, String), Members> = BTreeMap::new();
        for (id, n) in q.structure_nodes().iter() {
            let Open::Known(aspect) = n.aspect else {
                continue;
            };
            groups
                .entry((aspect_key(aspect), spelling_key(n.code.as_str())))
                .or_default()
                .push((node_text(n), id));
        }
        let mut rows: Vec<(String, Members)> = groups
            .into_values()
            .filter(|members| members.len() > 1)
            .map(|mut members| {
                members.sort_by(|a, b| {
                    natural_cmp(&a.0, &b.0)
                        .then_with(|| a.0.cmp(&b.0))
                        .then_with(|| a.1.cmp(&b.1))
                });
                (members[0].0.clone(), members)
            })
            .collect();
        rows.sort_by(|a, b| natural_cmp(&a.0, &b.0).then_with(|| a.0.cmp(&b.0)));
        rows.into_iter()
            .map(|(first, members)| {
                let texts: Vec<&str> = members.iter().map(|(t, _)| t.as_str()).collect();
                Finding::new(
                    &STRUCTURE_CODE_VARIANTS,
                    members
                        .iter()
                        .map(|(_, id)| Target::new(Kind::StructureNode, *id)),
                    "spelling",
                    first,
                )
                .arg("codes", texts.join(", "))
            })
            .collect()
    }
}

/// The aspect as a sort key.
fn aspect_key(aspect: Aspect) -> String {
    aspect.to_string()
}
