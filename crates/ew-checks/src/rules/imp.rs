// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The EW-IMP findings of the migration report (doc 14 §2.5): the import-only facts an importer recorded
//! in the project's import runs, read back as findings.
//!
//! Each code an importer emits is a rule of the pack `EW-IMP`, message class 160 (`EW-IMP-101` prints `160101`). A
//! rule reads the [`ImportRun`] that each lineage's `last_run` names and reports every entry of its code: the entry's
//! severity, message, targets and quick fix, its source location in words as the subject. The rules run in the
//! `migration` and `full` schemes only (`pre-delivery` switches them off), at the release mode. [`fold`] then keeps one
//! row per condition: an entry whose live counterpart reports the same targets is not listed, and the live finding
//! carries the import code as its origin (and the entry's fix when it has none).

use ew_derive::Q;
use ew_interop_api::{Arg, Say};
use ew_l10n::Text;
use ew_schema::{ImportLineage, ImportRun, Kind, RunSeverity};

use crate::finding::{Finding, QuickFix, Severity, Target};
use crate::rule::{Modes, Rule, RuleKind, RuleMeta, Scope, ScopeKind};
use crate::rules::term::full_tag;

/// The metadata of `EW-IMP-<n>` with its code `160<n>`.
const fn imp(
    id: &'static str,
    message: &'static str,
    code: &'static str,
    kind: RuleKind,
    severity: Severity,
) -> RuleMeta {
    RuleMeta {
        id,
        message,
        code,
        kind,
        modes: Modes::letters("r"),
        severity,
        release_severity: None,
        scope: ScopeKind::Project,
        supersedes: &[],
    }
}

use RuleKind::{Completeness as C, Conflict as X, Hygiene as H};
use Severity::{Error as E, Info as I, Warning as W};

/// The EW-IMP codes the importers emit (doc 14 §2.5's catalogue), with EW-IMP-010 and EW-IMP-011 of a re-import and
/// the three codes [`FOLDED`] pairs with a live rule.
pub const IMP: &[RuleMeta] = &[
    imp("EW-IMP-001", key!("rule-ew-imp-001"), "160001", C, E),
    imp("EW-IMP-002", key!("rule-ew-imp-002"), "160002", C, E),
    imp("EW-IMP-003", key!("rule-ew-imp-003"), "160003", C, E),
    imp("EW-IMP-004", key!("rule-ew-imp-004"), "160004", H, I),
    imp("EW-IMP-005", key!("rule-ew-imp-005"), "160005", C, W),
    imp("EW-IMP-006", key!("rule-ew-imp-006"), "160006", H, I),
    imp("EW-IMP-007", key!("rule-ew-imp-007"), "160007", H, I),
    imp("EW-IMP-008", key!("rule-ew-imp-008"), "160008", C, W),
    imp("EW-IMP-009", key!("rule-ew-imp-009"), "160009", X, W),
    imp("EW-IMP-010", key!("rule-ew-imp-010"), "160010", X, W),
    imp("EW-IMP-011", key!("rule-ew-imp-011"), "160011", X, W),
    imp("EW-IMP-101", key!("rule-ew-imp-101"), "160101", X, W),
    imp("EW-IMP-102", key!("rule-ew-imp-102"), "160102", X, W),
    imp("EW-IMP-103", key!("rule-ew-imp-103"), "160103", H, I),
    imp("EW-IMP-104", key!("rule-ew-imp-104"), "160104", X, W),
    imp("EW-IMP-105", key!("rule-ew-imp-105"), "160105", H, I),
    imp("EW-IMP-109", key!("rule-ew-imp-109"), "160109", H, I),
    imp("EW-IMP-114", key!("rule-ew-imp-114"), "160114", H, I),
    imp("EW-IMP-115", key!("rule-ew-imp-115"), "160115", X, W),
    imp("EW-IMP-116", key!("rule-ew-imp-116"), "160116", C, W),
    imp("EW-IMP-117", key!("rule-ew-imp-117"), "160117", H, I),
    imp("EW-IMP-118", key!("rule-ew-imp-118"), "160118", H, I),
    imp("EW-IMP-119", key!("rule-ew-imp-119"), "160119", C, W),
    imp("EW-IMP-120", key!("rule-ew-imp-120"), "160120", H, I),
    imp("EW-IMP-122", key!("rule-ew-imp-122"), "160122", C, I),
    // The EPLAN report spreadsheets (doc 14 §5.4).
    imp("EW-IMP-206", key!("rule-ew-imp-206"), "160206", C, W),
    imp("EW-IMP-207", key!("rule-ew-imp-207"), "160207", H, I),
    // The DXF and DWG imports (doc 14 §6). EW-IMP-256 is the symbol wizard's, in a draft's details only.
    imp("EW-IMP-251", key!("rule-ew-imp-251"), "160251", C, W),
    imp("EW-IMP-252", key!("rule-ew-imp-252"), "160252", H, W),
    imp("EW-IMP-253", key!("rule-ew-imp-253"), "160253", C, I),
    imp("EW-IMP-254", key!("rule-ew-imp-254"), "160254", C, I),
    imp("EW-IMP-255", key!("rule-ew-imp-255"), "160255", C, I),
    imp("EW-IMP-257", key!("rule-ew-imp-257"), "160257", H, I),
];

/// One EW-IMP rule: the entries of its code in the import runs.
#[derive(Clone, Copy, Debug)]
pub struct ImportEntries(pub &'static RuleMeta);

/// The registered rule of every code of [`IMP`], in its order.
pub static IMP_RULES: [ImportEntries; IMP.len()] = {
    let mut out = [ImportEntries(&IMP[0]); IMP.len()];
    let mut i = 1;
    while i < IMP.len() {
        out[i] = ImportEntries(&IMP[i]);
        i += 1;
    }
    out
};

/// The import runs the lineages name, in lineage order.
fn runs(q: &Q) -> Vec<std::sync::Arc<ImportRun>> {
    let runs = q.table::<ImportRun>();
    q.table::<ImportLineage>()
        .iter()
        .filter_map(|(_, l)| l.last_run.and_then(|r| runs.get(r)).cloned())
        .collect()
}

/// A run entry's source location in words: its folio, cell and item, else its file, with the row where the source is
/// a `table`. An item the source knows by an ID alone is named by the tag of the device it became (the first of
/// `targets`), or not at all.
fn place(
    q: &Q,
    location: Option<&ew_schema::RunLocation>,
    table: bool,
    targets: &[Target],
) -> ew_l10n::TextArg {
    let Some(l) = location else {
        return String::new().into();
    };
    let is_id = |item: &str| ew_ids::Uuid::parse_str(item.trim_matches(['{', '}'])).is_ok();
    let item: Option<ew_l10n::TextArg> = match &l.item {
        Some(item) if is_id(item) => (targets.iter())
            .find(|t| t.kind == Kind::Device)
            .map(|t| full_tag(q, t.id.cast(), ew_derive::text::record_name(Kind::Device)).into()),
        // An element's definition by its file, as its program shows it.
        Some(item) if item == "definition" => (l.member.as_deref())
            .and_then(|m| m.rsplit('/').next())
            .or(Some(item))
            .map(|m| m.to_owned().into()),
        item => item.clone().map(Into::into),
    };
    let parts: Vec<ew_l10n::TextArg> = [
        l.folio
            .as_ref()
            .map(|f| text!("word-scope-folio", f.to_string()).into()),
        l.cell.clone().map(Into::into),
        item,
    ]
    .into_iter()
    .flatten()
    .collect();
    if !parts.is_empty() {
        return crate::rules::listed(parts);
    }
    match l.line.filter(|_| table) {
        Some(row) => text!("word-scope-row", l.file.clone(), row.to_string()).into(),
        None => l.file.clone().into(),
    }
}

/// `f` worded by its re-import pattern's arguments: the record and the source file (EW-IMP-010, a record removed in
/// the source, and EW-IMP-011, a record changed in both: the entries of a re-import, which store neither a message
/// kind nor a sentence).
fn reimport_args(f: Finding, record: &str, file: &str) -> Finding {
    f.arg("record", record.to_owned()).arg("file", file.to_owned())
}

/// The words of an import finding in the reader's language: the text of the key `import-<kind>` with the finding's
/// arguments, each a number, a value of the source file as it is, or a word of the program the importer stored by
/// name (the text `import-word-<argument>-<word>`). A kind this build does not know (a run a newer build stored)
/// reads as the text `import-unknown`. A refused row of a parts table reads as its reason ([`rejected_row_reason`]) in
/// the report's frame ("row rejected: …").
pub fn import_text(say: &Say) -> Text {
    let words = kind_text(say);
    if say.kind.starts_with(REJECTED_ROW) {
        return keyed(key!("import-refusal-row")).with("why", ew_l10n::TextArg::Text(words));
    }
    words
}

/// The kinds of a parts table's refused row, which a report frames and a window names by its row.
const REJECTED_ROW: &str = "catalog-reject-";

/// Why a parts table's row was refused (a kind `catalog-reject-*`), without the report's frame: the window names the
/// row in its own sentence.
pub fn rejected_row_reason(say: &Say) -> Text {
    kind_text(say)
}

/// The text of the key `import-<kind>` with the finding's arguments ([`import_text`]), without a frame.
fn kind_text(say: &Say) -> Text {
    let Some(key) = crate::KEYS
        .iter()
        .copied()
        .find(|k| k.strip_prefix("import-") == Some(say.kind))
    else {
        return text!("import-unknown");
    };
    // A limit of an import is a size, a count or a ratio by what it bounds.
    let limit_form = match say.arg(<ew_interop_api::LimitWhat as ew_interop_api::Word>::ARG) {
        Some(Arg::Text(what)) => <ew_interop_api::LimitWhat as ew_interop_api::Word>::ALL
            .iter()
            .find(|w| ew_interop_api::Word::stored(**w) == what)
            .map(|w| w.form()),
        _ => None,
    };
    say.args.iter().fold(keyed(key), |text, &(name, ref arg)| {
        use ew_interop_api::LimitForm;
        let arg = match (arg, limit_form) {
            (Arg::Number(n), Some(LimitForm::Size)) if name == "limit" => ew_l10n::TextArg::Size(*n),
            (Arg::Number(n), Some(LimitForm::Count)) if name == "limit" => ew_l10n::TextArg::Count(*n),
            (Arg::Number(n), Some(LimitForm::Ratio)) if name == "limit" => ew_l10n::TextArg::Ratio(*n),
            _ => arg_of(say.kind, name, arg),
        };
        text.with(name, arg)
    })
}

/// The text of a key of this crate's catalogue.
fn keyed(key: &'static str) -> Text {
    Text::checked_by_macro(
        key,
        crate::text_english(key).unwrap_or(key),
        Some(crate::catalogue),
        Vec::new(),
    )
}

/// The finding a run or a draft stored in words: the `kind` and `args` it stores, else the `message` an older build
/// stored, as written, else nothing (the entries of a re-import, which the rule words from their record and file).
pub fn stored_text(
    kind: Option<&str>,
    message: &str,
    args: &std::collections::BTreeMap<String, Arg>,
) -> Option<Text> {
    match kind {
        Some(kind) => Some(match Say::from_stored(kind, args) {
            Some(say) => import_text(&say),
            None => text!("import-unknown"),
        }),
        None if message.is_empty() => None,
        None => Some(text!("words-as-written", message.to_owned())),
    }
}

/// An argument `name` of the kind `kind` as an argument of a text: a number as a number (a pattern may select on it), a
/// nested finding as its words, a member of a column map as the one text of that member, a word of the program (and only
/// an argument the kind declares a word) as the text of that word in the reader's language, anything else as it is.
fn arg_of(kind: &str, name: &str, arg: &Arg) -> ew_l10n::TextArg {
    match arg {
        Arg::Number(n) if Say::arg_class(kind, name) == Some(ew_interop_api::ArgClass::Size) => {
            ew_l10n::TextArg::Size(*n)
        }
        Arg::Number(n) => ew_l10n::TextArg::Number(i64::try_from(*n).unwrap_or(i64::MAX)),
        Arg::Say(nested) => {
            ew_l10n::TextArg::Text(match Say::from_stored(&nested.kind, &nested.arguments()) {
                Some(say) => import_text(&say),
                None => text!("import-unknown"),
            })
        }
        // A member of a column map is worded by the one text of that member, which the mapping form shows too.
        Arg::Text(t) if Say::arg_class(kind, name) == Some(ew_interop_api::ArgClass::Member) => {
            ew_l10n::TextArg::Text(
                if name == <ew_interop_api::ReportMember as ew_interop_api::ArgType>::NAME {
                    ew_derive::part_fields::report_member_text(t)
                } else {
                    ew_derive::part_fields::member_text(t, "")
                },
            )
        }
        Arg::Text(t) if Say::arg_class(kind, name) == Some(ew_interop_api::ArgClass::Word) => {
            // A record kind the importer names is worded as the program names it everywhere.
            if name == <ew_interop_api::Thing as ew_interop_api::ArgType>::NAME
                && let Some(record) = Kind::from_name(t)
            {
                return ew_l10n::TextArg::Text(ew_derive::text::record_name(record));
            }
            match word_key(name, t) {
                Some(text) => ew_l10n::TextArg::Text(text),
                None => t.as_str().into(),
            }
        }
        Arg::Text(t) if Say::arg_class(kind, name) == Some(ew_interop_api::ArgClass::Named) => {
            match ew_interop_api::Named::read(t) {
                Some(name) => ew_l10n::TextArg::Ml(name),
                None => t.as_str().into(),
            }
        }
        Arg::Text(t) => t.as_str().into(),
    }
}

/// The text of a word of the program, as a finding words it ([`arg_of`]): a reader that is no importer (an `.ewz`'s)
/// names its reasons by the same words.
pub fn word_text<W: ew_interop_api::Word>(word: W) -> Text {
    word_key(W::ARG, word.stored()).unwrap_or_else(|| text!("import-unknown"))
}

/// The text `import-word-<argument>-<word>`, where the catalogue has it.
fn word_key(arg: &str, word: &str) -> Option<Text> {
    let key = format!("import-word-{arg}-{word}");
    crate::KEYS.iter().copied().find(|k| *k == key).map(keyed)
}

/// The words of a refusal of a whole file in the reader's language: what is wrong ([`import_text`]) in the words of
/// its category (malformed, unsupported, a limit) or with its pointer (a strict import's first finding).
pub fn refusal_text(e: &ew_interop_api::ImportError) -> Text {
    use ew_interop_api::ImportError as E;
    let why = ew_l10n::TextArg::Text(import_text(e.say()));
    match e {
        E::LimitExceeded { say } => import_text(say),
        E::Malformed { line: Some(n), .. } => keyed(key!("import-refusal-malformed-at"))
            .with("line", ew_l10n::TextArg::Number(i64::from(*n)))
            .with("why", why),
        E::Malformed { .. } => keyed(key!("import-refusal-malformed")).with("why", why),
        E::Unsupported { .. } => keyed(key!("import-refusal-unsupported")).with("why", why),
        E::Said { file, row, line, .. } => {
            let row = match row {
                Some(r) => {
                    ew_l10n::TextArg::Text(keyed(key!("import-refusal-said-row")).with("row", r.as_str()))
                }
                None => "".into(),
            };
            let line = match line {
                Some(n) => ew_l10n::TextArg::Text(
                    keyed(key!("import-refusal-said-line"))
                        .with("line", ew_l10n::TextArg::Number(i64::from(*n))),
                ),
                None => "".into(),
            };
            keyed(key!("import-refusal-said"))
                .with("file", file.as_str())
                .with("row", row)
                .with("line", line)
                .with("why", why)
        }
    }
}

/// The words of a refusal of a file a plain read gives (an exchange file, a round trip's file): what is wrong
/// ([`refusal_text`]) after "the file cannot be read".
pub fn unreadable_text(e: &ew_interop_api::ImportError) -> Text {
    unreadable_with(refusal_text(e))
}

/// `why` after "the file cannot be read": the one frame of a file that a plain read does not take, whoever says why.
pub fn unreadable_with(why: Text) -> Text {
    keyed(key!("import-refusal-unreadable")).with("why", ew_l10n::TextArg::Text(why))
}

/// What the file `file`, chosen with others, gave: `count` parts.
pub fn file_holds_text(file: &str, count: usize) -> Text {
    keyed(key!("import-file-holds"))
        .with("file", file)
        .with("count", ew_l10n::TextArg::Number(count as i64))
}

/// `file`, chosen with others, was not read, and `why`.
pub fn file_not_read_text(file: &str, why: Text) -> Text {
    keyed(key!("import-file-not-read"))
        .with("file", file)
        .with("why", ew_l10n::TextArg::Text(why))
}

/// Why a file chosen with others was not read where it could not be opened.
pub fn file_unopened_text() -> Text {
    keyed(key!("import-file-unopened"))
}

/// `file`, chosen with others, is of a kind that is imported on its own.
pub fn file_alone_text(file: &str) -> Text {
    keyed(key!("import-file-alone")).with("file", file)
}

impl Rule for ImportEntries {
    fn meta(&self) -> &'static RuleMeta {
        self.0
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        if !matches!(scope, Scope::Project) {
            return Vec::new();
        }
        let mut out = Vec::new();
        for run in runs(q) {
            for (i, e) in run
                .entries
                .iter()
                .enumerate()
                .filter(|(_, e)| e.code == self.0.id)
            {
                let targets: Vec<Target> = (e.targets.iter())
                    .filter_map(|t| {
                        Some(Target {
                            kind: Kind::from_name(&t.kind)?,
                            id: t.id,
                        })
                    })
                    .collect();
                // A run of the report importer's version 1 stored counts of rows, not lines of the file.
                let table = run.source.format == ew_interop_api::REPORT_FORMAT && run.importer_version != "1";
                let place = place(q, e.location.as_ref(), table, &targets);
                let severity = match e.severity {
                    RunSeverity::Error => Severity::Error,
                    RunSeverity::Warning => Severity::Warning,
                    _ => Severity::Info,
                };
                let f = Finding::new(self.0, targets, format!("{}#{i}", run.id), place);
                // A re-import's entry is worded by its rule's pattern from the record and the file it names; every
                // other entry by the message kind it stores, an older run's by the sentence it stored.
                let reimport = matches!(e.code.as_str(), "EW-IMP-010" | "EW-IMP-011");
                let mut f = match e.location.as_ref().map(|l| (l.item.as_deref(), l.file.as_str())) {
                    Some((Some(record), file)) if reimport => reimport_args(f, record, file),
                    _ => match stored_text(e.kind.as_deref(), &e.message, &e.args) {
                        Some(text) => f.worded(text),
                        None => f.written(String::new()),
                    },
                }
                .with_severity(severity);
                if let Some(fix) = &e.fix {
                    f = f.with_fix(QuickFix {
                        label: stored_text(fix.kind.as_deref(), &fix.label, &fix.arguments())
                            .unwrap_or_else(|| text!("words-as-written", String::new())),
                        command: fix.command.clone(),
                        params: fix.params.clone(),
                    });
                } else if let Some(fix) = remedy(q, self.0.id, &f.targets) {
                    f = f.with_fix(fix);
                }
                out.push(f);
            }
        }
        out
    }
}

/// EW-IMP-124 "Drawing prints other pins than the part" (doc 14 §2.5): hygiene, o r, info, device.
pub const DRAWN_NUMBERS: RuleMeta = RuleMeta {
    modes: Modes::letters("or"),
    scope: ScopeKind::Device,
    ..imp("EW-IMP-124", key!("rule-ew-imp-124"), "160124", H, I)
};

/// EW-IMP-124: an imported element keeps the drawing it came with, and the numbers in it are not the pins its part
/// prints in the lists ([`ew_derive::imported_numbers`], those the drawing shows). No fact of an import run: it is so
/// from the choice of the part until the symbol is changed. One finding per device: target the device, discriminator
/// `drawn`.
#[derive(Clone, Copy, Debug)]
pub struct DrawnNumbers;

impl Rule for DrawnNumbers {
    fn meta(&self) -> &'static RuleMeta {
        &DRAWN_NUMBERS
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        let Scope::Device(device) = *scope else {
            return Vec::new();
        };
        let mut numbers = ew_derive::imported_numbers(q, device);
        numbers.retain(|n| n.shown);
        if numbers.is_empty() {
            return Vec::new();
        }
        let tag = full_tag(q, device, ew_derive::text::record_name(Kind::Device));
        vec![
            Finding::new(
                &DRAWN_NUMBERS,
                [Target::new(Kind::Device, device)],
                "drawn",
                tag.clone(),
            )
            .arg("device", tag)
            .arg(
                "drawn",
                ew_derive::names_and(numbers.iter().map(|n| n.drawn.as_str())),
            )
            .arg(
                "printed",
                ew_derive::names_and(numbers.iter().map(|n| n.printed.as_str())),
            ),
        ]
    }
}

/// The quick fix of an entry that names none, for the one rule whose remedy is deterministic:
/// EW-IMP-103's label kept as a frozen tag is unfrozen (`fields.set` of `tag.frozen` to null, the property grid's
/// Unfreeze), while the device's tag is still frozen. Every other EW-IMP rule's remedy asks for a judgement or a
/// value (a label to give, a record to delete, a version to keep), so it offers none.
fn remedy(q: &Q, rule: &str, targets: &[Target]) -> Option<QuickFix> {
    if rule != "EW-IMP-103" {
        return None;
    }
    let devices = q.devices();
    let ids: Vec<String> = targets
        .iter()
        .filter(|t| t.kind == Kind::Device)
        .filter(|t| devices.get(t.id.cast()).is_some_and(|d| d.frozen_tag().is_some()))
        .map(|t| t.id.to_string())
        .collect();
    (!ids.is_empty()).then(|| QuickFix {
        label: text!("fix-unfreeze-tag"),
        command: "fields.set".to_owned(),
        params: serde_json::json!({
            "kind": "device",
            "targets": ids,
            "path": "tag.frozen",
            "value": null,
        }),
    })
}

/// The fixed pairs of doc 14 §2.5's "one row per condition": an import code and the live rule that reports the same
/// condition while it is in the model.
pub const FOLDED: [(&str, &str); 3] = [
    ("EW-IMP-102", "EW-RDS-010"),
    ("EW-IMP-105", "EW-CORE-023"),
    ("EW-IMP-114", "EW-CORE-063"),
];

/// One row per condition (c): an import finding of a [`FOLDED`] pair whose targets equal a live finding's
/// of the pair's rule is left out; that live finding takes the import code as its origin, and the import's quick fix
/// when it has none.
pub fn fold(findings: Vec<Finding>) -> Vec<Finding> {
    let mut findings = findings;
    let mut folded = vec![false; findings.len()];
    for i in 0..findings.len() {
        let Some((imp, live)) = FOLDED.iter().find(|(imp, _)| *imp == findings[i].rule) else {
            continue;
        };
        let Some(j) = (0..findings.len())
            .find(|&j| findings[j].rule == *live && findings[j].targets == findings[i].targets)
        else {
            continue;
        };
        folded[i] = true;
        let fix = findings[i].fix.clone();
        let target = &mut findings[j];
        target.origin = Some(imp);
        if target.fix.is_none() {
            target.fix = fix;
        }
    }
    findings
        .into_iter()
        .zip(folded)
        .filter(|(_, gone)| !gone)
        .map(|(f, _)| f)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::page::UNSTYLED_TEXT_SIZE;
    use ew_ids::{Id, Uuid};

    fn meta(id: &str) -> &'static RuleMeta {
        IMP.iter().find(|m| m.id == id).expect("a registered code")
    }

    /// A finding of the kind `kind` with every argument its kind declares, each the text `<name>` in angle brackets.
    fn probe(kind: &str, names: &[(&str, ew_interop_api::ArgClass)]) -> Say {
        let args = names
            .iter()
            .map(|(n, _)| ((*n).to_owned(), Arg::Text(format!("<{n}>"))))
            .collect();
        Say::from_stored(kind, &args).expect("a declared kind")
    }

    /// Every message kind an importer can say has its words in both languages, and the words fill every argument the
    /// kind declares (a placeholder left unfilled would show as `{$name}`); the kinds are walked, no list is kept.
    #[test]
    fn every_import_message_kind_has_words_in_both_languages() {
        for (kind, names) in Say::kinds() {
            let say = probe(kind, names);
            for lang in crate::messages::LANGUAGES {
                let language = crate::messages::bundle(lang).expect("a shipped language");
                let key = format!("import-{kind}");
                assert!(language.has_message(&key), "{lang}: no text `{key}`");
                let said = language
                    .text(&import_text(&say), ew_l10n::render::OnError::Miss)
                    .unwrap_or_else(|| {
                        panic!("{lang}: `{key}` does not resolve with the arguments {names:?}")
                    });
                assert!(
                    !said.contains("{$") && !said.contains("{ $"),
                    "{lang} {key}: {said}"
                );
            }
        }
    }

    /// Every limit an importer can exceed is worded by what it bounds, in both languages: a size in the one form of a
    /// size ("32 MiB"), a count as a count, a ratio as a ratio ("200 : 1"), never a size as a count of bytes; and the
    /// Dutch frame takes the word with its article ("de grens voor het aantal rijen"). The limits are walked from their
    /// type.
    #[test]
    fn every_limit_reads_by_what_it_bounds_in_both_languages() {
        use ew_interop_api::{ImportError, LimitForm, LimitWhat, Word};
        let limit = 32 << 20;
        for what in <LimitWhat as Word>::ALL {
            let said = |lang: &str| {
                crate::messages::bundle(lang)
                    .and_then(|b| {
                        b.text(
                            &import_text(ImportError::limit(*what, limit).say()),
                            ew_l10n::render::OnError::Miss,
                        )
                    })
                    .expect("worded")
            };
            let words = match what.form() {
                LimitForm::Size => ew_l10n::render::size_words("en-GB", limit),
                LimitForm::Count => ew_l10n::render::count_words(limit),
                LimitForm::Ratio => ew_l10n::render::ratio_words(limit),
            };
            let (en, nl) = (said("en-GB"), said("nl-NL"));
            assert!(
                en.contains(&words) && nl.contains(&words),
                "{what:?}: {words} in {en} / {nl}"
            );
            let frame = "de invoer overschrijdt de grens voor ";
            assert!(
                [frame.to_owned() + "de ", frame.to_owned() + "het "]
                    .iter()
                    .any(|start| nl.starts_with(start)),
                "{what:?}: {nl}"
            );
        }
    }

    /// A text of the import findings that no declared kind has is dead: it is removed with its kind; a word of the
    /// program is dead when no kind declares the argument it is the value of.
    #[test]
    fn no_import_text_stands_without_its_kind() {
        let kinds: std::collections::BTreeSet<&str> = Say::kinds().map(|(k, _)| k).collect();
        let names: std::collections::BTreeSet<&str> = Say::kinds()
            .flat_map(|(_, names)| names.iter().map(|(name, _)| *name))
            .collect();
        for key in crate::KEYS {
            if let Some(word) = key.strip_prefix("import-word-") {
                let name = word.split('-').next().unwrap_or_default();
                assert!(
                    names.contains(name),
                    "`{key}` is the value of no argument of a message kind"
                );
            } else if let Some(kind) = key.strip_prefix("import-")
                && kind != "unknown"
                && !kind.starts_with("refusal-")
            {
                assert!(kinds.contains(kind), "`{key}` names no message kind");
            }
        }
    }

    /// Every word of the program an importer can hand over as an argument (a value of a type of `ew-interop-api` that
    /// names it: a limit, a unit, a reason) has its text in both languages, and its argument is declared by a kind; the
    /// words are walked from their types, so a word added without its text fails here. The names of record kinds are
    /// the program's own (`ew_derive::text::record_name`), kept nowhere twice.
    #[test]
    fn every_word_an_importer_hands_over_has_words_in_both_languages() {
        let names: std::collections::BTreeSet<&str> = Say::kinds()
            .flat_map(|(_, names)| names.iter().map(|(name, _)| *name))
            .collect();
        let words = ew_interop_api::words();
        assert!(!words.is_empty());
        for (arg, word) in words {
            assert!(
                names.contains(arg),
                "no kind declares the argument `{arg}` of the word `{word}`"
            );
            for lang in crate::messages::LANGUAGES {
                let language = crate::messages::bundle(lang).expect("a shipped language");
                let key = format!("import-word-{arg}-{word}");
                assert!(language.has_message(&key), "{lang}: no text `{key}`");
            }
        }
        for key in [
            "import-refusal-malformed-at",
            "import-refusal-malformed",
            "import-refusal-unsupported",
            "import-refusal-said",
            "import-refusal-said-row",
            "import-refusal-said-line",
            "import-refusal-row",
        ] {
            for lang in crate::messages::LANGUAGES {
                let language = crate::messages::bundle(lang).expect("a shipped language");
                assert!(language.has_message(key), "{lang}: no text `{key}`");
            }
        }
    }

    /// A refusal of a whole file is worded in the reader's language as a finding is: a limit by its word, a malformed
    /// input at its line, a strict import's first finding with its pointer.
    #[test]
    fn a_refusal_is_worded_in_both_languages() {
        use ew_interop_api::{ImportError, LimitWhat, RefuseSay, TablesSay, Thing};
        let words = |e: &ImportError| {
            (
                crate::messages::text(&refusal_text(e), "en-GB"),
                crate::messages::text(&refusal_text(e), "nl-NL"),
            )
        };
        assert_eq!(
            words(&ImportError::limit(LimitWhat::RowCount, 5)),
            (
                "input exceeds the row count limit of 5".to_owned(),
                "de invoer overschrijdt de grens voor het aantal rijen: 5".to_owned()
            )
        );
        assert_eq!(
            words(&ImportError::malformed(RefuseSay::NoHeaderRow, Some(3))),
            (
                "malformed input at line 3: no header row found in the table".to_owned(),
                "onjuiste invoer op regel 3: geen kopregel gevonden in de tabel".to_owned()
            )
        );
        assert_eq!(
            words(&ImportError::unsupported(RefuseSay::DxfNoUnit)),
            (
                "unsupported input: the drawing has no unit. Choose one.".to_owned(),
                "niet-ondersteunde invoer: de tekening heeft geen eenheid. Kies er een.".to_owned()
            )
        );
        let said = ImportError::Said {
            file: "parts.csv".to_owned(),
            row: Some("B".to_owned()),
            line: Some(3),
            say: TablesSay::unknown(Thing::PART, "P1").into(),
        };
        assert_eq!(
            words(&said),
            (
                "parts.csv, row “B”, line 3: row dropped: unknown part “P1”".to_owned(),
                "parts.csv, rij “B”, regel 3: rij overgeslagen: artikel “P1” is onbekend".to_owned()
            )
        );
    }

    /// A stored entry is worded by its kind and arguments; one an older build stored by its sentence as written; a
    /// kind this build does not know by the text of a newer version.
    #[test]
    fn a_stored_entry_is_worded_by_its_kind_or_its_old_sentence() {
        let entry = |kind: Option<&str>, message: Option<&str>| ew_schema::RunEntry {
            code: "EW-IMP-004".to_owned(),
            severity: RunSeverity::Info,
            defect: None,
            message: message.unwrap_or_default().to_owned(),
            kind: kind.map(str::to_owned),
            args: [("name".to_owned(), Arg::Text("wibble".to_owned()))].into(),
            location: None,
            targets: Vec::new(),
            fix: None,
            extra: Default::default(),
        };
        let stored = |e: &ew_schema::RunEntry| stored_text(e.kind.as_deref(), &e.message, &e.args);
        let nl = |e: ew_schema::RunEntry| crate::messages::text(&stored(&e).expect("worded"), "nl-NL");
        assert_eq!(
            nl(entry(Some("qet-element-unsupported"), None)),
            "niet-ondersteund element <wibble> weggelaten"
        );
        assert_eq!(
            nl(entry(None, Some("element <wibble> dropped"))),
            "element <wibble> dropped",
            "an older run's sentence stays as it was stored"
        );
        assert_eq!(
            nl(entry(Some("a-kind-of-a-newer-version"), None)),
            "Deze bevinding komt uit een nieuwere versie van ElektraWatt en kan in deze versie niet worden weergegeven."
        );
        assert!(stored(&entry(None, None)).is_none());
    }

    /// A word of the program an importer stored by name is worded in the reader's language, a value of the source is
    /// shown as it is.
    #[test]
    fn a_stored_word_is_worded_and_a_source_value_is_not() {
        let said = |kind: &str, name: &str, value: &str| {
            let args = [(name.to_owned(), Arg::Text(value.to_owned()))].into();
            import_text(&Say::from_stored(kind, &args).expect("a declared kind"))
        };
        let slanted = said("qet-wire-unrouted", "route_reason", "slanted");
        assert_eq!(
            crate::messages::text(&slanted, "en-GB"),
            "wire left unrouted: a segment is neither horizontal nor vertical"
        );
        assert_eq!(
            crate::messages::text(&slanted, "nl-NL"),
            "draad heeft geen route: een segment loopt niet horizontaal of verticaal"
        );
        let own = said("qet-element-unsupported", "name", "slanted");
        assert_eq!(
            crate::messages::text(&own, "nl-NL"),
            "niet-ondersteund element <slanted> weggelaten"
        );
    }

    /// An EW-IMP-114 entry and an EW-CORE-063 finding on the same page make one row, under EW-CORE-063
    /// with the import code as its origin and the import's quick fix; an entry on another page stays.
    #[test]
    fn an_entry_and_its_live_finding_on_the_same_records_make_one_row() {
        let page = |n: u128| Target::new(Kind::Page, Id::<()>::from_uuid(Uuid::from_u128(n)));
        let fix = QuickFix {
            label: text!("words-as-written", "apply style"),
            command: "fields.set".into(),
            params: serde_json::json!({}),
        };
        let findings = vec![
            Finding::new(meta("EW-IMP-114"), [page(1)], "r#0", "folio 1").with_fix(fix.clone()),
            Finding::new(meta("EW-IMP-114"), [page(2)], "r#1", "folio 2"),
            Finding::new(&UNSTYLED_TEXT_SIZE, [page(1)], "", "folio 1"),
        ];
        let rows = fold(findings);
        let rules: Vec<(&str, Option<&str>)> = rows.iter().map(|f| (f.rule, f.origin)).collect();
        assert_eq!(rules, [("EW-IMP-114", None), ("EW-CORE-063", Some("EW-IMP-114"))]);
        assert_eq!(rows[1].fix, Some(fix));
    }

    /// The re-import's codes read in Dutch: the Messages pane titles them in the window's language.
    #[test]
    fn the_re_import_codes_have_dutch_titles() {
        assert_eq!(
            crate::messages::title("EW-IMP-010", "nl-NL").as_deref(),
            Some("In de bron verwijderd, hier behouden")
        );
        assert_eq!(
            crate::messages::title("EW-IMP-011", "nl-NL").as_deref(),
            Some("In de bron en hier gewijzigd, hier behouden")
        );
        // The terminology table's words, the title block and the terminal strip.
        let nl = |rule| {
            (
                crate::messages::title(rule, "nl-NL"),
                crate::messages::hint(rule, "nl-NL"),
            )
        };
        assert_eq!(
            nl("EW-IMP-104"),
            (
                Some("Conflict in een titelblokwaarde per folio".to_owned()),
                Some(
                    "Maak de revisies aan waarnaar de folio's verwijzen en verwijder de waarden per pagina."
                        .to_owned()
                )
            )
        );
        assert_eq!(
            nl("EW-IMP-109"),
            (
                Some("Klemmenstrookdelen samengevoegd tot één klemmenstrook".to_owned()),
                Some(
                    "Er is geen actie nodig. Splits de klemmenstrook als de delen aparte klemmenstroken zijn."
                        .to_owned()
                )
            )
        );
    }
}
