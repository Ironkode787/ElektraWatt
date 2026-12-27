// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Findings, their fingerprints and quick fixes (doc 15 §2.5, §2.6).

use std::fmt;

use ew_ids::Id;
use ew_l10n::{Text, TextArg};
use ew_mltext::natural_cmp;
use ew_schema::{AnyId, Kind, Page};
use sha2::{Digest, Sha256};

use crate::rule::RuleMeta;

/// The severity of a finding (doc 15 §2.3), ordered `Info < Warning < Error`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Severity {
    /// Information.
    Info,
    /// A warning.
    Warning,
    /// An error: blocks a release when unwaived.
    Error,
}

impl Severity {
    /// The lower-case name: `info`, `warning`, `error`.
    pub fn name(self) -> &'static str {
        match self {
            Severity::Info => "info",
            Severity::Warning => "warning",
            Severity::Error => "error",
        }
    }
}

impl fmt::Display for Severity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// The state of a finding (doc 15 §2.1). Only the states the MVP engine produces are modelled.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum FindingState {
    /// Open: counts towards the totals.
    Open,
    /// Covered by a waiver: keeps its severity but leaves the counts (doc 15 §3.2).
    Waived {
        /// The waiver's record ID, as stored.
        waiver: String,
    },
}

/// The 128-bit fingerprint of a finding (FR-CHK-044):
/// `first 128 bits of SHA-256("ew-fp/1" ‖ rule_id ‖ sorted target UUIDs ‖ discriminator)`, the UUIDs as
/// their 16 bytes. It holds only stable data, so a renumber or a move keeps it, and with it every waiver.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Fingerprint(pub u128);

impl Fingerprint {
    /// The fingerprint of `rule` over `targets` (sorted and deduplicated here) and `discriminator`.
    pub fn of(rule: &str, targets: &[AnyId], discriminator: &str) -> Fingerprint {
        let mut ids: Vec<AnyId> = targets.to_vec();
        ids.sort();
        ids.dedup();
        let mut h = Sha256::new();
        h.update(b"ew-fp/1");
        h.update(rule.as_bytes());
        for id in &ids {
            h.update(id.as_uuid().as_bytes());
        }
        h.update(discriminator.as_bytes());
        let digest = h.finalize();
        let mut first = [0u8; 16];
        first.copy_from_slice(&digest[..16]);
        Fingerprint(u128::from_be_bytes(first))
    }

    /// Parses the 32 lower- or upper-case hex digits of [`Display`](fmt::Display).
    pub fn parse(s: &str) -> Option<Fingerprint> {
        if s.len() != 32 {
            return None;
        }
        u128::from_str_radix(s, 16).ok().map(Fingerprint)
    }
}

impl fmt::Display for Fingerprint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:032x}", self.0)
    }
}

/// A record a finding is about: its kind and ID.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Target {
    /// The record kind.
    pub kind: Kind,
    /// The record ID.
    pub id: AnyId,
}

impl Target {
    /// The target `id` of kind `kind`.
    pub fn new<T>(kind: Kind, id: Id<T>) -> Target {
        Target { kind, id: id.cast() }
    }
}

/// A quick fix: a command proposal that runs as a preview and commits as one undoable transaction
/// (doc 15 §2.6, ADR-0008).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct QuickFix {
    /// The label by key (`fix-…` of the rule messages; the words as written for a fix an importer proposed): its
    /// English is the CLI's and the JSON's text, [`crate::messages::fix_label`] its words in a language.
    pub label: Text,
    /// The command name from the catalogue, for example `terminal.designate`.
    pub command: String,
    /// The command's parameters.
    pub params: serde_json::Value,
}

/// One finding (doc 15 §2.1, §2.5): what a rule reports about a set of records.
///
/// Findings sort by code, then their printed subject and message, then the fingerprint (doc 15 §3.9) and
/// hold no wall-clock data, so two platforms, and two fresh copies of one project, give identical finding lists.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Finding {
    /// The rule ID.
    pub rule: &'static str,
    /// The six-digit code.
    pub code: &'static str,
    /// The severity: the rule's (or a finding-specific one) as the rule reports it, the effective severity
    /// of the scheme once the engine has resolved it (doc 15 §3.2).
    pub severity: Severity,
    /// Open or waived.
    pub state: FindingState,
    /// The records concerned, sorted and distinct; the first is the primary target (the subject).
    pub targets: Vec<Target>,
    /// Stable data that tells findings of one rule over the same targets apart (a CP index, a field path);
    /// never a tag, folio, position or count.
    pub discriminator: String,
    /// What the message is about: a derived tag or a name (rendered when the rule ran), or words by key, which are
    /// rendered where the message is ([`subject_in`](Self::subject_in)).
    pub subject: TextArg,
    /// The page the finding is shown on, if any.
    pub page: Option<Id<Page>>,
    /// The message by key (doc 15 §3.8): the key of the rule's pattern in `texts/<lang>/rules.ftl` ([`RuleMeta::message`])
    /// with the arguments it reads by name, the printed values (derived tags, names and quantities as text, rendered
    /// when the rule ran) and words by key. [`message`](Self::message) is its en-GB rendering,
    /// [`crate::messages::render`] its rendering in a language.
    pub text: Text,
    /// A quick fix, where the rule offers one.
    pub fix: Option<QuickFix>,
    /// The part's missing datum the finding comes from, where it comes from one: the window offers Edit part… for it
    /// (doc 07 §5.7).
    pub part_lack: Option<ew_derive::part_fields::PartLack>,
    /// The severity at a release of a finding whose form's differs from its rule's (EW-LAY-018: a gland not placed is
    /// an error at a release, its other forms stay warnings); `None`: the rule's.
    pub release_severity: Option<Severity>,
    /// Whether the rule read library data of a confidence other than `verified` (FR-PRT-031, the marker,
    /// [`ew_derive::part_confidence`]): the finding is then marked as resting on unverified data.
    pub unverified_data: bool,
    /// The import code a live finding stands for in the migration report as well (one row per
    /// condition, [`crate::rules::imp::fold`]); `None` for every other finding.
    pub origin: Option<&'static str>,
    /// The decimal mark the project writes (`Some(true)` a comma, `Some(false)` a point), the one it sets or else its
    /// print language's, which the message writes its measured values with in every language. A run and prevent mode
    /// set it from the project; `None` on a finding no project's snapshot made, and the reader's language decides
    /// ([`crate::messages`]).
    pub decimal_comma: Option<bool>,
    /// The fingerprint.
    pub fingerprint: Fingerprint,
}

impl Finding {
    /// A finding of `rule` over `targets` with the rule's default severity, state open, no page and no fix.
    /// The targets are sorted and deduplicated; the fingerprint is computed from them and `discriminator`.
    pub fn new(
        rule: &'static RuleMeta,
        targets: impl IntoIterator<Item = Target>,
        discriminator: impl Into<String>,
        subject: impl Into<TextArg>,
    ) -> Finding {
        let mut targets: Vec<Target> = targets.into_iter().collect();
        targets.sort();
        targets.dedup();
        let discriminator = discriminator.into();
        let ids: Vec<AnyId> = targets.iter().map(|t| t.id).collect();
        Finding {
            rule: rule.id,
            code: rule.code,
            severity: rule.severity,
            state: FindingState::Open,
            fingerprint: Fingerprint::of(rule.id, &ids, &discriminator),
            targets,
            discriminator,
            subject: subject.into(),
            page: None,
            text: Text::checked_by_macro(
                rule.message,
                crate::text_english(rule.message).unwrap_or("?"),
                Some(crate::catalogue),
                Vec::new(),
            ),
            fix: None,
            part_lack: None,
            release_severity: None,
            unverified_data: false,
            origin: None,
            decimal_comma: None,
        }
    }

    /// The same finding with another severity.
    #[must_use]
    pub fn with_severity(mut self, severity: Severity) -> Finding {
        self.severity = severity;
        self
    }

    /// The same finding shown on `page`.
    #[must_use]
    pub fn on_page(mut self, page: Id<Page>) -> Finding {
        self.page = Some(page);
        self
    }

    /// The same finding with its fingerprint computed from `key` (and the discriminator) instead of every target:
    /// the display targets stay, the identity a waiver matches does not follow them. A potential's findings key on
    /// the potential's identity: a waiver survives a member added to or removed from it.
    #[must_use]
    pub fn keyed_on(mut self, key: &[Target]) -> Finding {
        let ids: Vec<AnyId> = key.iter().map(|t| t.id).collect();
        self.fingerprint = Fingerprint::of(self.rule, &ids, &self.discriminator);
        self
    }

    /// The same finding with the message argument `name` (a Fluent variable of the rule's pattern) set to `value`: a
    /// printed value, a number, words by key or a list of them; a second value of one name replaces the first.
    #[must_use]
    pub fn arg(mut self, name: &'static str, value: impl Into<TextArg>) -> Finding {
        self.text = self.text.with(name, value);
        self
    }

    /// The same finding worded by `words` as another part of the program wrote them (the store's integrity findings,
    /// the text an importer stored in the project), in every language.
    #[must_use]
    pub fn written(mut self, words: impl Into<String>) -> Finding {
        self.text = text!("words-as-written", words.into());
        self
    }

    /// The same finding worded by `text`, which another part of the program wrote by key (an import finding's
    /// words, [`crate::rules::imp::import_text`]).
    #[must_use]
    pub fn worded(mut self, text: Text) -> Finding {
        self.text = text;
        self
    }

    /// The same finding at `severity` at a release, whatever its rule's release severity and whatever severity the
    /// finding is reported at while drawing ([`CheckMode::finding_severity`](crate::CheckMode::finding_severity)).
    #[must_use]
    pub fn at_release(mut self, severity: Severity) -> Finding {
        self.release_severity = Some(severity);
        self
    }

    /// The same finding with a quick fix.
    #[must_use]
    pub fn with_fix(mut self, fix: QuickFix) -> Finding {
        self.fix = Some(fix);
        self
    }

    /// The same finding, coming from the part's missing datum `lack` (none where it is `None`).
    #[must_use]
    pub fn lacking(mut self, lack: Option<ew_derive::part_fields::PartLack>) -> Finding {
        self.part_lack = lack;
        self
    }

    /// The same finding, marked as resting on unverified data when `confidence` (what the rule read, through
    /// [`ew_derive::part_confidence`]) is not `verified`.
    #[must_use]
    pub fn reading(mut self, confidence: &ew_schema::Confidence) -> Finding {
        if *confidence != ew_schema::Confidence::Verified {
            self.unverified_data = true;
        }
        self
    }

    /// The message: the en-GB rendering of [`text`](Self::text), as `ew check` prints it.
    pub fn message(&self) -> String {
        crate::messages::render(self, crate::messages::DEFAULT_LANGUAGE)
    }

    /// The subject in `lang`, falling back to en-GB, as the message is rendered there.
    pub fn subject_in(&self, lang: &str) -> String {
        crate::messages::text(&text!("words-as-written", self.subject.clone()), lang)
    }

    /// The subject in en-GB: what `ew check` prints, and what the canonical order sorts by.
    pub fn subject_english(&self) -> String {
        self.subject_in(crate::messages::DEFAULT_LANGUAGE)
    }

    /// Whether the finding is open (not waived).
    pub fn is_open(&self) -> bool {
        self.state == FindingState::Open
    }

    /// The canonical order (doc 15 §3.9): the code, then the printed subject in natural order (then by
    /// bytes), then the message, and only then the fingerprint and the rule. Findings of one code thus print in an
    /// order that follows the project's content: the fingerprint follows record IDs, which are random in a new
    /// project, so it decides only between two findings that print alike.
    pub fn order_cmp(&self, other: &Finding) -> std::cmp::Ordering {
        self.order_by(
            &(self.subject_english(), self.message()),
            other,
            &(other.subject_english(), other.message()),
        )
    }

    /// [`order_cmp`](Self::order_cmp) with the two subjects and messages rendered in en-GB.
    fn order_by(
        &self,
        (subject, message): &(String, String),
        other: &Finding,
        theirs: &(String, String),
    ) -> std::cmp::Ordering {
        let (other_subject, other_message) = theirs;
        self.code
            .cmp(other.code)
            .then_with(|| natural_cmp(subject, other_subject))
            .then_with(|| subject.cmp(other_subject))
            .then_with(|| message.cmp(other_message))
            .then_with(|| self.fingerprint.cmp(&other.fingerprint))
            .then_with(|| self.rule.cmp(other.rule))
    }
}

/// Sorts findings in the canonical order ([`Finding::order_cmp`]), each subject and message rendered once, and drops
/// exact duplicates.
pub fn sort_findings(findings: &mut Vec<Finding>) {
    let mut keyed: Vec<((String, String), Finding)> = findings
        .drain(..)
        .map(|f| ((f.subject_english(), f.message()), f))
        .collect();
    keyed.sort_by(|(ak, a), (bk, b)| a.order_by(ak, b, bk));
    keyed.dedup_by(|(_, a), (_, b)| a == b);
    findings.extend(keyed.into_iter().map(|(_, f)| f));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(n: u128) -> AnyId {
        Id::from_uuid(ew_ids::Uuid::from_u128(n))
    }

    #[test]
    fn fingerprint_ignores_target_order_and_duplicates() {
        let a = Fingerprint::of("EW-TERM-002", &[id(1), id(2)], "");
        let b = Fingerprint::of("EW-TERM-002", &[id(2), id(1), id(2)], "");
        assert_eq!(a, b);
        assert_ne!(a, Fingerprint::of("EW-TERM-001", &[id(1), id(2)], ""));
        assert_ne!(a, Fingerprint::of("EW-TERM-002", &[id(1), id(2)], "x"));
        assert_ne!(a, Fingerprint::of("EW-TERM-002", &[id(1)], ""));
    }

    #[test]
    fn fingerprint_is_the_first_128_bits_of_sha256() {
        // SHA-256("ew-fp/1" ‖ "EW-X-001") with no targets and an empty discriminator.
        let fp = Fingerprint::of("EW-X-001", &[], "");
        let digest = Sha256::digest(b"ew-fp/1EW-X-001");
        let mut first = [0u8; 16];
        first.copy_from_slice(&digest[..16]);
        assert_eq!(fp.0, u128::from_be_bytes(first));
        assert_eq!(Fingerprint::parse(&fp.to_string()), Some(fp));
        assert_eq!(fp.to_string().len(), 32);
        assert_eq!(Fingerprint::parse("xyz"), None);
    }

    #[test]
    fn severities_order() {
        assert!(Severity::Info < Severity::Warning && Severity::Warning < Severity::Error);
        assert_eq!(Severity::Error.to_string(), "error");
    }
}
