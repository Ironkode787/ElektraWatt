// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The rule system's own findings (doc 15 §4.2): EW-CORE-083 "Rule not evaluated" for a rule that panicked. It is an
//! integrity finding: never waivable, never pending, at warning online and error in release mode, so a silent rule
//! failure can never look like "no findings" (doc 15 §13 pitfall 5). The engine reports them ([`run`](crate::run),
//! [`prevent`](crate::prevent)); the registered rule reports nothing per scope.
//!
//! EW-CORE-086 "Not judged", an info: where a rule cannot judge for want of a datum of the project, a silent rule
//! would look like "no findings" as well.
//!
//! # Determinism
//!
//! Texts name the rule, the scope by its printed text (a folio, a tag, a potential name) and the pack's data file;
//! the panic's payload is left out, since it may print record IDs. IDs enter only targets and fingerprints.

use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};

use ew_derive::{
    FlowBfs, MainRep, PotentialId, PotentialNameOf, PotentialPartition, Q, StructureOf, folio_label,
};
use ew_ids::Id;
use ew_rds::Aspect;
use ew_schema::{ConnectionKind, Device, Function, Kind, Page, TagScheme};

use crate::finding::{Finding, Severity, Target};
use crate::rule::{Modes, Need, Release, Rule, RuleKind, RuleMeta, Scope, ScopeKind, Touched};
use crate::rules::Named;
use crate::rules::term::full_tag;

/// EW-CORE-083 "Rule not evaluated" (doc 15 §4.2): integrity, all modes, warning/error, project.
pub const RULE_NOT_EVALUATED: RuleMeta = RuleMeta {
    id: "EW-CORE-083",
    message: key!("rule-ew-core-083"),
    code: "105083",
    kind: RuleKind::Integrity,
    modes: Modes::letters("opr"),
    severity: Severity::Warning,
    release_severity: Some(Severity::Error),
    scope: ScopeKind::Project,
    supersedes: &[],
    release: Release::Mvp,
};

/// EW-CORE-083: a rule that could not be evaluated (FR-CHK-047). The shipped Rust rules have no operation limit, no
/// SQL and no formulas, so the cause at MVP is a caught panic: the engine evaluates every rule in every scope under
/// `catch_unwind`, and a rule that panics yields this finding instead of its findings in that scope, while every
/// other rule's findings stay as they are (P4-3). The tracked-read context is unwind-safe (ADR-0002 decision 4), so
/// the next query sees no state the panic left behind.
///
/// One finding per rule and scope: subject the rule's ID, target the scope's record (none for the project and a
/// potential), discriminator `<rule>:<scope kind>`. In prevent mode a panicking rule refuses the batch with this
/// finding: an edit that could not be validated is not committed.
#[derive(Clone, Copy, Debug)]
pub struct RuleNotEvaluated;

impl Rule for RuleNotEvaluated {
    fn meta(&self) -> &'static RuleMeta {
        &RULE_NOT_EVALUATED
    }

    fn run(&self, _q: &Q, _scope: &Scope) -> Vec<Finding> {
        Vec::new()
    }
}

/// EW-CORE-086 "Not judged" (doc 15 §4.2): completeness, o r, info, project.
pub const NOT_JUDGED: RuleMeta = RuleMeta {
    id: "EW-CORE-086",
    message: key!("rule-ew-core-086"),
    code: "105086",
    kind: RuleKind::Completeness,
    modes: Modes::letters("or"),
    severity: Severity::Info,
    release_severity: None,
    scope: ScopeKind::Project,
    supersedes: &[],
    release: Release::Mvp,
};

/// EW-CORE-086: where the check cannot judge for want of a datum of the project ([`Need`]), it says so, with what to
/// do; the rules it names are those whose [`Rule::needs`] holds the datum, a walk of the registry.
///
/// - **A location**, in a project that has an own one (`ew_derive::own_locations`): one finding per page without a location whose drawn devices take
///   theirs from it, naming those devices (targets the page and them, discriminator `location`, shown on the page),
///   and one per other device without one (target the device, discriminator `location`). A terminal and a child-tag
///   device take their strip's or parent's, a cable runs between locations, an earth connection is nothing to mount,
///   and a device with neither a function nor a part is nothing yet: none of them is named for itself.
/// - **A voltage** (doc 08 §14.5): the potentials that hold a supply mark, a source output or a PLC output whose part
///   does not say what it gives (`ew_derive::silent_channel`), are no return and have no
///   voltage by the flow, in one finding for the project (discriminator `voltage`) that names the first three in natural
///   order and targets the first: its definition, else the function of its mark or its source.
///
/// A datum a part lacks is not said here: Parts lists what each part lacks for each feature (`ew_derive::part_fields`).
#[derive(Clone, Copy, Debug)]
pub struct NotJudged;

/// How many devices a finding names; the rest are counted.
pub(super) const SHOWN_DEVICES: usize = 5;

impl Rule for NotJudged {
    fn meta(&self) -> &'static RuleMeta {
        &NOT_JUDGED
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        if *scope != Scope::Project {
            return Vec::new();
        }
        let mut out = without_location(q);
        out.extend(without_voltage(q));
        out
    }
}

/// How many potentials without a voltage a finding names; the rest are counted.
const SHOWN_POTENTIALS: usize = 3;

/// The voltage finding of [`NotJudged`].
fn without_voltage(q: &Q) -> Option<Finding> {
    let part = q.get::<PotentialPartition>(());
    let flow = q.get::<FlowBfs>(());
    let mut lacking: Vec<(String, PotentialId, Id<Function>, bool)> = part
        .potentials()
        .filter_map(|p| {
            let entry = flow.entries.get(&p.id)?;
            let returns = |t: &ew_derive::Attr<_>| ew_derive::is_return(&t.value);
            if entry.voltage.is_some() || entry.ptype.as_ref().is_some_and(returns) {
                return None;
            }
            // Only a potential that comes in or is made here: what lies behind it takes its voltage.
            let silent = || p.cps.iter().find(|cp| ew_derive::silent_channel(q, **cp));
            let (from, part_output) = match ew_derive::fed_from(q, p.id) {
                None => (silent()?.function, true),
                Some(_) if entry.distance != Some(0) => return None,
                Some(ew_derive::FedFrom::Feeds(feeds)) => match feeds.first()? {
                    ew_derive::Feed::Mark(mark) => (*mark, false),
                    // The 0 V of a source is a return, though nothing says of which kind.
                    ew_derive::Feed::Output(cp) if ew_derive::is_return_output(q, *cp) => return None,
                    ew_derive::Feed::Output(cp) => (cp.function, false),
                },
                Some(ew_derive::FedFrom::Through { .. }) => return None,
            };
            // A tube's or a bus line's point has no voltage to judge: a wire or a core stands on the potential.
            let wired = p.cps.iter().any(|cp| {
                q.idx().connections_at_cp(cp.function, cp.idx).any(|c| {
                    q.connections()
                        .get(c)
                        .is_some_and(|c| matches!(c.kind, ConnectionKind::Wire | ConnectionKind::Core(_)))
                })
            });
            wired.then(|| (super::pot::potential_name(q, p.id), p.id, from, part_output))
        })
        .collect();
    lacking.sort_by(|(a, ia, _, _), (b, ib, _, _)| {
        ew_mltext::natural_cmp(a, b)
            .then_with(|| a.cmp(b))
            .then_with(|| ia.cmp(ib))
    });
    let (_, first, from, _) = lacking.first()?.clone();
    let target = match first {
        PotentialId::Def(d) => Target::new(Kind::PotentialDef, d),
        PotentialId::Cp(_) => Target::new(Kind::Function, from),
    };
    let how = match (
        lacking.iter().all(|(_, _, _, o)| *o),
        lacking.iter().any(|(_, _, _, o)| *o),
    ) {
        (true, _) => "gives",
        (false, true) => "both",
        (false, false) => "voltage",
    };
    let more = lacking.len().saturating_sub(SHOWN_POTENTIALS);
    let shown = lacking
        .iter()
        .take(SHOWN_POTENTIALS)
        .map(|(n, _, _, _)| n.clone());
    Some(
        Finding::new(&NOT_JUDGED, [target], "voltage", text!("word-the-project"))
            // One finding for the project: a waiver of it does not follow which potential prints first.
            .keyed_on(&[])
            .arg("form", "voltage")
            .arg("how", how)
            .arg("potentials", named(shown, more))
            .arg("count", one_or_many(lacking.len()))
            .arg("more", counted(more))
            .arg("rules", rules_needing(Need::Voltage)),
    )
}

/// The first items of a list in a sentence: "A, B and C", or "A, B, C" where a count of the rest follows.
pub(super) fn named(
    items: impl IntoIterator<Item = impl Into<ew_l10n::TextArg>>,
    more: usize,
) -> ew_l10n::TextArg {
    if more > 0 {
        crate::rules::listed(items)
    } else {
        crate::rules::and_listed(items)
    }
}

/// The word a sentence chooses its singular or plural by.
pub(super) fn one_or_many(n: usize) -> &'static str {
    if n == 1 { "one" } else { "many" }
}

/// The count of the items a sentence does not name, the word `none` where it names every one.
pub(super) fn counted(more: usize) -> String {
    if more > 0 {
        more.to_string()
    } else {
        "none".to_owned()
    }
}

/// The rules that need `need`, each by its title and ID in each language ("Unplaced device (EW-LAY-001)"), in rule-ID
/// order.
fn rules_needing(need: Need) -> ew_l10n::TextArg {
    let names: Vec<ew_l10n::TextArg> = crate::registry::rules()
        .iter()
        .filter(|r| r.needs().contains(&need))
        .map(|r| {
            let id = r.meta().id;
            let titles = crate::messages::LANGUAGES.iter().filter_map(|lang| {
                let tag = lang.parse::<ew_mltext::LangTag>().ok()?;
                Some((tag, format!("{} ({id})", crate::messages::title(id, lang)?)))
            });
            ew_l10n::TextArg::Ml(ew_mltext::MlText::from_langs(titles))
        })
        .collect();
    crate::rules::and_listed(names)
}

/// Whether a device is named for itself when it has no location (see [`NotJudged`]).
fn wants_location(q: &Q, d: &Device) -> bool {
    d.aspects.terminal.is_none()
        && d.tag.scheme != TagScheme::Child
        && d.aspects.cable.is_none()
        && !ew_derive::layout::is_earth_connection(q, d)
        && (d.aspects.strip.is_some()
            || !d.parts.is_empty()
            || q.idx().functions_of_device(d.id).next().is_some())
}

/// The location findings of [`NotJudged`].
fn without_location(q: &Q) -> Vec<Finding> {
    // A project without an own location is told nothing: an external reference's location is another installation's
    // (`ew_derive::own_locations`), so a one-cabinet project that names where its field cables go is still one cabinet.
    if ew_derive::own_locations(q).is_empty() {
        return Vec::new();
    }
    let mut by_page: BTreeMap<Id<Page>, Vec<(Named, Id<Device>)>> = BTreeMap::new();
    let mut alone: Vec<(Named, Id<Device>)> = Vec::new();
    for (id, d) in q.devices().iter() {
        if !wants_location(q, d) || q.get::<StructureOf>(id).node(Aspect::Location).is_some() {
            continue;
        }
        let name = full_tag(q, id, ew_derive::text::record(Kind::Device));
        // A device that inherits its location takes the page's of its main representation.
        let page = (d.structure.location.is_none())
            .then(|| *q.get::<MainRep>(id))
            .flatten()
            .and_then(|r| q.reps().get(r).map(|r| r.page));
        match page {
            Some(p) => by_page.entry(p).or_default().push((name, id)),
            None => alone.push((name, id)),
        }
    }
    let rules = rules_needing(Need::Location);
    let mut out = Vec::new();
    for (page, mut devices) in by_page {
        devices.sort_by(|a, b| a.0.order(&b.0));
        let folio = q.pages().get(page).map(|p| folio_label(p)).unwrap_or_default();
        let more = devices.len().saturating_sub(SHOWN_DEVICES);
        let shown = devices.iter().take(SHOWN_DEVICES).map(|(n, _)| n.clone());
        let targets = std::iter::once(Target::new(Kind::Page, page))
            .chain(devices.iter().map(|(_, d)| Target::new(Kind::Device, *d)));
        out.push(
            Finding::new(&NOT_JUDGED, targets, "location", folio.clone())
                .keyed_on(&[Target::new(Kind::Page, page)])
                .on_page(page)
                .arg("form", "page")
                .arg("page", folio)
                .arg("devices", crate::rules::listed(shown))
                .arg("more", counted(more))
                .arg("rules", rules.clone()),
        );
    }
    for (name, device) in alone {
        out.push(
            Finding::new(
                &NOT_JUDGED,
                [Target::new(Kind::Device, device)],
                "location",
                name.clone(),
            )
            .arg("form", "device")
            .arg("device", name)
            .arg("rules", rules.clone()),
        );
    }
    out
}

/// The text of every data table a shipped pack's rules read, as (pack, file, text), in rule order: part of the pack's
/// definition whose SHA-256 a release records ([`pack_definition`](crate::pack_definition), doc 15 §3.9).
pub(crate) const DATA_SOURCES: &[(&str, &str, &str)] =
    &[("EW-POT", "data/pe_sizing.toml", crate::rules::pot::PE_SIZING_TOML)];

/// The scope as printed: "the project", a folio, a device's tag, a potential's name.
fn scope_text(q: &Q, scope: &Scope) -> Named {
    match *scope {
        Scope::Project => text!("word-the-project").into(),
        Scope::Page(p) => q.pages().get(p).map_or_else(
            || ew_derive::text::record(ew_schema::Kind::Page).into(),
            |page| text!("word-scope-folio", folio_label(page)).into(),
        ),
        Scope::Device(d) | Scope::Strip(d) | Scope::Cable(d) => {
            full_tag(q, d, ew_derive::text::record(ew_schema::Kind::Device))
        }
        Scope::Potential(p) => text!(
            "word-scope-potential",
            q.get::<PotentialNameOf>(p).name.text.to_string()
        )
        .into(),
        Scope::Module(d) => full_tag(q, d, text!("word-a-module")),
        Scope::Station(d) => full_tag(q, d, text!("word-a-station")),
        Scope::Cfg(c) => q.table::<ew_schema::PlcConfigProject>().get(c).map_or_else(
            || ew_derive::text::record(ew_schema::Kind::PlcConfigProject).into(),
            |c| text!("word-scope-configuration-project", c.name.to_string()).into(),
        ),
        Scope::Lnet(n) => q.table::<ew_schema::LogicalNet>().get(n).map_or_else(
            || text!("word-a-logical-bus-net").into(),
            |n| text!("word-scope-logical-net", n.name.to_string()).into(),
        ),
        Scope::Pnet(n) => q.table::<ew_schema::PhysicalNet>().get(n).map_or_else(
            || text!("word-a-physical-bus-net").into(),
            |n| text!("word-scope-physical-net", n.name.to_string()).into(),
        ),
    }
}

/// The scope's record as a target, if it has one.
fn scope_target(scope: &Scope) -> Option<Target> {
    match *scope {
        Scope::Project | Scope::Potential(_) => None,
        Scope::Page(p) => Some(Target::new(Kind::Page, p)),
        Scope::Device(d) | Scope::Strip(d) | Scope::Cable(d) | Scope::Module(d) | Scope::Station(d) => {
            Some(Target::new(Kind::Device, d))
        }
        Scope::Cfg(c) => Some(Target::new(Kind::PlcConfigProject, c)),
        Scope::Lnet(n) => Some(Target::new(Kind::LogicalNet, n)),
        Scope::Pnet(n) => Some(Target::new(Kind::PhysicalNet, n)),
    }
}

/// The EW-CORE-083 finding of `rule` panicking in `scope`. The scope's text is computed under `catch_unwind` too, so
/// a query that panics on the same data does not take the report down with it.
fn not_evaluated(q: &Q, rule: &'static RuleMeta, scope: &Scope) -> Finding {
    let text = catch_unwind(AssertUnwindSafe(|| scope_text(q, scope)))
        .unwrap_or_else(|_| text!("word-scope-of-kind", scope.kind().name()).into());
    Finding::new(
        &RULE_NOT_EVALUATED,
        scope_target(scope),
        format!("{}:{}", rule.id, scope.kind().name()),
        rule.id,
    )
    .arg("form", "scope")
    .arg("rule", rule.id)
    .arg("scope", text)
}

/// `rule.run(q, scope)` with a panic caught and reported as EW-CORE-083 (P4-3).
pub(crate) fn run_caught(rule: &dyn Rule, q: &Q, scope: &Scope) -> Vec<Finding> {
    match catch_unwind(AssertUnwindSafe(|| rule.run(q, scope))) {
        Ok(findings) => findings,
        Err(_) => vec![not_evaluated(q, rule.meta(), scope)],
    }
}

/// `rule.prevent(before, after, touched)` with a panic caught and reported as EW-CORE-083 in the project scope, which
/// refuses the batch.
pub(crate) fn prevent_caught(rule: &dyn Rule, before: &Q, after: &Q, touched: &Touched) -> Vec<Finding> {
    match catch_unwind(AssertUnwindSafe(|| rule.prevent(before, after, touched))) {
        Ok(findings) => findings,
        Err(_) => vec![
            Finding::new(
                &RULE_NOT_EVALUATED,
                [],
                format!("{}:prevent", rule.meta().id),
                rule.meta().id,
            )
            .arg("form", "prevent")
            .arg("rule", rule.meta().id)
            .with_severity(Severity::Error),
        ],
    }
}
