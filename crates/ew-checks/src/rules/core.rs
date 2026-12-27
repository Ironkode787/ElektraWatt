// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! EW-CORE rules (doc 15 §4.2).

use ew_derive::{
    CellOf, CpRef, IpPairingQ, PairMode, Q, RepAnchorCell, XrefRelationOf, XrefTextOf, folio_label,
};
use ew_ids::Id;
use ew_mltext::MlText;
use ew_schema::{
    Conflict, ConflictBody, ConflictSide, Connection, DELETED_SIDE, Device, Endpoint, Function, FunctionKind,
    IpDirection, Kind, LayoutSpace, LengthSource, Primitive, RepType, Representation,
};
use ew_units::{Nm, Pt2};

use crate::finding::{Finding, Fingerprint, QuickFix, Severity, Target};
use crate::rule::{Modes, Release, Rule, RuleKind, RuleMeta, Scope, ScopeKind, Touched};
use crate::rules::Named;
use crate::rules::term::full_tag;
use ew_l10n::TextArg;

/// EW-CORE-033 "Cable without length" (doc 15 §4.2): completeness, o r, warning (release: error), cable. A new cable
/// has no length yet; that is an error only in the check for delivery (it was an error from the moment a cable
/// was made).
pub const CABLE_WITHOUT_LENGTH: RuleMeta = RuleMeta {
    id: "EW-CORE-033",
    message: key!("rule-ew-core-033"),
    code: "003033",
    kind: RuleKind::Completeness,
    modes: Modes::letters("or"),
    severity: Severity::Warning,
    release_severity: Some(Severity::Error),
    scope: ScopeKind::Cable,
    supersedes: &[],
    release: Release::Mvp,
};

/// EW-CORE-033: a fitted cable whose length source is `missing` (FR-CBL-009). A manual length and a length from
/// the cable part both count as a length; the part's own length is not verified yet.
#[derive(Clone, Copy, Debug)]
pub struct CableWithoutLength;

impl Rule for CableWithoutLength {
    fn meta(&self) -> &'static RuleMeta {
        &CABLE_WITHOUT_LENGTH
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        let Scope::Cable(cable) = *scope else {
            return Vec::new();
        };
        let missing = q
            .devices()
            .get(cable)
            .and_then(|d| d.aspects.cable.as_ref())
            .is_some_and(|c| c.length == LengthSource::Missing);
        if !missing || !ew_derive::is_fitted(q, cable) {
            return Vec::new();
        }
        let tag = full_tag(q, cable, text!("word-cable"));
        vec![
            Finding::new(
                &CABLE_WITHOUT_LENGTH,
                [Target::new(Kind::Device, cable)],
                "",
                tag.clone(),
            )
            .arg("cable", tag),
        ]
    }
}

/// EW-CORE-047 "Device not drawn or not connected" (doc 15 §4.2): completeness, o r, warning (release: error), device.
pub const DEVICE_NOT_IN_SCHEMATIC: RuleMeta = RuleMeta {
    id: "EW-CORE-047",
    message: key!("rule-ew-core-047"),
    code: "102047",
    kind: RuleKind::Completeness,
    modes: Modes::letters("or"),
    severity: Severity::Warning,
    release_severity: Some(Severity::Error),
    scope: ScopeKind::Device,
    supersedes: &[],
    release: Release::Mvp,
};

/// EW-CORE-047: a device with functions none of which has a representation on any page (FR-REV-007). A terminal or a
/// strip is left out (terminal diagrams and strip segments show them, not a schematic symbol); a device without
/// functions has nothing to draw. A cable is judged by its cores alone (doc 08 §7.8): one that connects nothing
/// (`cable_connects`) is reported, drawn or not, since the lists still count it; one that is not fitted is on no list.
/// A device with a part says that the parts list still counts it (the G-PP run's phantom `-?G1`: a device left behind
/// after its only representation was deleted). Target: the device; no discriminator.
#[derive(Clone, Copy, Debug)]
pub struct DeviceNotInSchematic;

impl Rule for DeviceNotInSchematic {
    fn meta(&self) -> &'static RuleMeta {
        &DEVICE_NOT_IN_SCHEMATIC
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        let Scope::Device(device) = *scope else {
            return Vec::new();
        };
        let Some(d) = q.devices().get(device) else {
            return Vec::new();
        };
        if d.aspects.terminal.is_some() || d.aspects.strip.is_some() {
            return Vec::new();
        }
        if d.aspects.cable.is_some() {
            if ew_derive::cable_connects(q, device) || !ew_derive::is_fitted(q, device) {
                return Vec::new();
            }
            let tag = full_tag(q, device, text!("word-cable"));
            let finding = Finding::new(
                &DEVICE_NOT_IN_SCHEMATIC,
                [Target::new(Kind::Device, device)],
                "",
                tag.clone(),
            )
            .arg("form", "cable")
            .arg("device", tag);
            return vec![finding];
        }
        let idx = q.idx();
        let functions: Vec<Id<Function>> = idx.functions_of_device(device).collect();
        // Doc 15 §4.2: a *schematic* representation. A panel-front view, a contact image or a strip segment is a
        // derived or layout view and does not draw the device in the schematic. A graphic counts. A
        // representation type of a newer format counts, so that a newer file raises no finding this release cannot
        // judge.
        let schematic = |r| {
            q.reps().get(r).is_some_and(|r| {
                !matches!(
                    r.rep_type,
                    RepType::ContactImage | RepType::PanelFront | RepType::StripSegment
                )
            })
        };
        if functions.is_empty() || functions.iter().any(|f| idx.reps_of_function(*f).any(schematic)) {
            return Vec::new();
        }
        let tag = full_tag(q, device, ew_derive::text::record_name(ew_schema::Kind::Device));
        // F17 of a test: the `?` in such a tag, where the page goes, said nothing; the text names it.
        let finding = Finding::new(
            &DEVICE_NOT_IN_SCHEMATIC,
            [Target::new(Kind::Device, device)],
            "",
            tag.clone(),
        )
        .arg("form", "device")
        .arg("device", tag)
        .arg(
            "part",
            if d.parts.is_empty() || !ew_derive::is_fitted(q, device) {
                "no"
            } else {
                "yes"
            },
        );
        // A valve on a valve terminal drawn as its positions: Draw its valves in the terminal.
        let finding = match drawn_terminal_of(q, device) {
            Some(terminal) => finding.with_fix(QuickFix {
                label: text!("fix-draw-valves"),
                command: "valve_terminal.draw_valves".to_owned(),
                params: serde_json::json!({ "terminal": terminal.to_string() }),
            }),
            None => finding,
        };
        vec![finding]
    }
}

/// The valve terminal that `device` sits on (its parent, or its parent's parent), when that terminal is drawn as its
/// positions on a page (a representation of one of its functions is a box with `slots`); `None` otherwise.
fn drawn_terminal_of(q: &Q, device: Id<Device>) -> Option<Id<Device>> {
    let parent = q.devices().get(device)?.parent?;
    let terminal = if ew_derive::is_fluid_terminal(q, parent) {
        parent
    } else {
        q.devices()
            .get(parent)?
            .parent
            .filter(|t| ew_derive::is_fluid_terminal(q, *t))?
    };
    let idx = q.idx();
    idx.functions_of_device(terminal)
        .any(|f| {
            idx.reps_of_function(f).any(|r| {
                q.reps()
                    .get(r)
                    .is_some_and(|r| r.box_.as_ref().is_some_and(|b| b.slots.is_some()))
            })
        })
        .then_some(terminal)
}

/// EW-CORE-051 "Unpaired interruption point" (doc 15 §4.2): completeness, o r, error, project.
pub const UNPAIRED_INTERRUPTION_POINT: RuleMeta = RuleMeta {
    id: "EW-CORE-051",
    message: key!("rule-ew-core-051"),
    code: "103051",
    kind: RuleKind::Completeness,
    modes: Modes::letters("or"),
    severity: Severity::Error,
    release_severity: None,
    scope: ScopeKind::Project,
    supersedes: &[],
    release: Release::Mvp,
};

/// EW-CORE-051: an interruption point without a partner (FR-CHK-017, doc 08 §3.5), read from the typed
/// pairing (`ip_pairing`): a member of a pairing group without a partner, and a point that is not external
/// but has no connection point (it can pair with nothing). An external point counts as paired. The
/// catalogue lists the scope as potential; the pairing is project-level, so the rule runs once in the
/// project scope. Target: the point's function; discriminator `unpaired` or `no-cp`, so the two cases of
/// one point stay apart and no name enters the fingerprint. Ambiguous star sources are EW-CORE-052; the
/// notice that a page lacks the pairing scope's node (the point still pairs, in the project-wide group) is
/// not a finding.
#[derive(Clone, Copy, Debug)]
pub struct UnpairedInterruptionPoint;

impl Rule for UnpairedInterruptionPoint {
    fn meta(&self) -> &'static RuleMeta {
        &UNPAIRED_INTERRUPTION_POINT
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        if *scope != Scope::Project {
            return Vec::new();
        }
        let pairing = q.get::<IpPairingQ>(());
        let finding = |f: Id<Function>, name: &str, discriminator: &str| {
            Finding::new(
                &UNPAIRED_INTERRUPTION_POINT,
                [Target::new(Kind::Function, f)],
                discriminator,
                text!("subject-ip", name.to_owned()),
            )
            .arg("form", discriminator.to_owned())
            .arg("name", name.to_owned())
        };
        let mut out = Vec::new();
        for (f, info) in &pairing.ips {
            if !info.external && info.cp.is_none() {
                out.push(finding(*f, &info.name, "no-cp"));
            }
        }
        for g in &pairing.groups {
            for u in &g.unpaired {
                // Where the mark stands (`102-C1`) and what it lacks, in a draughtsman's words: a target its one
                // source, a source its targets.
                let info = pairing.ips.get(u);
                let at = info
                    .and_then(|i| i.rep)
                    .and_then(|r| {
                        let page = q.pages().get(q.reps().get(r)?.page)?;
                        let folio = folio_label(page).to_string();
                        Some(match q.get::<RepAnchorCell>(r).as_ref() {
                            Some(cell) => format!("{folio}-{cell}"),
                            None => folio,
                        })
                    })
                    .unwrap_or_default();
                let role = match info.map(|i| (i.direction.clone(), i.star_source)) {
                    _ if at.is_empty() => "unpaired",
                    Some((_, true) | (IpDirection::Source, _)) => "source",
                    Some((IpDirection::Target, _)) => "target",
                    _ => "unpaired",
                };
                let name = &g.name;
                out.push(finding(*u, name, "unpaired").arg("form", role).arg("at", at));
            }
        }
        out
    }
}

/// EW-CORE-052 "Ambiguous interruption point" (doc 15 §4.2): conflict, o p r, error, project. Prevent mode (ADR-0009
/// amendment 1) is declared and wired: [`AmbiguousInterruptionPoint`]'s `prevent` refuses a batch that makes a
/// new ambiguity.
pub const AMBIGUOUS_INTERRUPTION_POINT: RuleMeta = RuleMeta {
    id: "EW-CORE-052",
    message: key!("rule-ew-core-052"),
    code: "103052",
    kind: RuleKind::Conflict,
    modes: Modes::letters("opr"),
    severity: Severity::Error,
    release_severity: None,
    scope: ScopeKind::Project,
    supersedes: &[],
    release: Release::Mvp,
};

/// EW-CORE-052: a star-mode pairing group that violates "at most one star source per name and scope"
/// (FR-CHK-017): more than one point flagged as star source, or none flagged and two or more source points.
/// The derivation picks the smallest ID as the source and pairs; the finding asks for the decision. One
/// finding per group: targets every member's function, discriminator `star-source`. An odd chain-mode group
/// leaves a point without a partner, which EW-CORE-051 reports.
///
/// Prevent (ADR-0009 amendment 1): a batch that touches an interruption-point function (in the base or the
/// candidate), a representation or the project settings, and leaves an ambiguous group the base did not hold, is
/// refused; an ambiguity the base already held does not refuse an edit.
#[derive(Clone, Copy, Debug)]
pub struct AmbiguousInterruptionPoint;

/// The EW-CORE-052 findings of a snapshot.
fn ambiguous_groups(q: &Q) -> Vec<Finding> {
    let pairing = q.get::<IpPairingQ>(());
    let mut out = Vec::new();
    for g in pairing.groups.iter().filter(|g| g.mode == PairMode::Star) {
        let count = |pred: &dyn Fn(&ew_derive::IpInfo) -> bool| {
            g.members
                .iter()
                .filter(|f| pairing.ips.get(f).is_some_and(pred))
                .count()
        };
        let flagged = count(&|i| i.star_source);
        let sources = count(&|i| i.direction == IpDirection::Source);
        // What is wrong (no ID tie-break in the text; the derivation still pairs from the smallest ID until the user
        // decides).
        let (form, count) = if flagged > 1 {
            ("flagged", flagged)
        } else if flagged == 0 && sources >= 2 {
            ("sources", sources)
        } else {
            continue;
        };
        // The arguments of the rule's pattern, so that EW-CORE-013 words this group in each language too.
        out.push(
            Finding::new(
                &AMBIGUOUS_INTERRUPTION_POINT,
                g.members.iter().map(|f| Target::new(Kind::Function, *f)),
                "star-source",
                text!("subject-ip", g.name.to_string()),
            )
            .arg("form", form)
            .arg("name", g.name.to_string())
            .arg("count", count.to_string()),
        );
    }
    out
}

impl Rule for AmbiguousInterruptionPoint {
    fn meta(&self) -> &'static RuleMeta {
        &AMBIGUOUS_INTERRUPTION_POINT
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        if *scope != Scope::Project {
            return Vec::new();
        }
        ambiguous_groups(q)
    }

    fn prevent(&self, before: &Q, after: &Q, touched: &Touched) -> Vec<Finding> {
        let is_ip = |q: &Q, f: Id<Function>| {
            q.functions()
                .get(f)
                .is_some_and(|f| matches!(f.kind, FunctionKind::Ip(_)))
        };
        let draws_ip = |q: &Q, r: Id<Representation>| {
            q.reps()
                .get(r)
                .is_some_and(|r| r.functions.iter().any(|f| is_ip(q, *f)))
        };
        let relevant = touched.iter().any(|(k, id)| match k {
            Kind::Function => is_ip(before, id.cast()) || is_ip(after, id.cast()),
            Kind::Representation => draws_ip(before, id.cast()) || draws_ip(after, id.cast()),
            Kind::Project => true,
            _ => false,
        });
        if !relevant {
            return Vec::new();
        }
        let held: Vec<(Fingerprint, String)> = ambiguous_groups(before)
            .into_iter()
            .map(|f| (f.fingerprint, f.message()))
            .collect();
        ambiguous_groups(after)
            .into_iter()
            .filter(|f| !held.contains(&(f.fingerprint, f.message().clone())))
            .collect()
    }
}

/// EW-CORE-081 "Waiver matches nothing" (doc 15 §4.2): hygiene, o r, info, project.
pub const WAIVER_MATCHES_NOTHING: RuleMeta = RuleMeta {
    id: "EW-CORE-081",
    message: key!("rule-ew-core-081"),
    code: "105081",
    kind: RuleKind::Hygiene,
    modes: Modes::letters("or"),
    severity: Severity::Info,
    release_severity: None,
    scope: ScopeKind::Project,
    supersedes: &[],
    release: Release::Mvp,
};

/// EW-CORE-081: a waiver whose fingerprint matches no finding. The finding depends on the findings of every
/// other rule, so the engine reports it after waiver matching ([`run`](crate::run)); the rule itself
/// reports nothing per scope.
#[derive(Clone, Copy, Debug)]
pub struct WaiverMatchesNothing;

impl Rule for WaiverMatchesNothing {
    fn meta(&self) -> &'static RuleMeta {
        &WAIVER_MATCHES_NOTHING
    }

    fn run(&self, _q: &Q, _scope: &Scope) -> Vec<Finding> {
        Vec::new()
    }
}

/// EW-CORE-023 "Title-block override" (doc 15 §4.2): hygiene, o r, info, page.
pub const TITLE_BLOCK_OVERRIDE: RuleMeta = RuleMeta {
    id: "EW-CORE-023",
    message: key!("rule-ew-core-023"),
    code: "101023",
    kind: RuleKind::Hygiene,
    modes: Modes::letters("or"),
    severity: Severity::Info,
    release_severity: None,
    scope: ScopeKind::Page,
    supersedes: &[],
    release: Release::Mvp,
};

/// EW-CORE-023: a title-block value overridden on one page (FR-REP-036, D-06). The page's
/// `description_override` replaces the bound project description in its title block; the only per-page
/// title-block override of schema v0; the override is quoted as the page prints it (`ew_derive::text_in` in the
/// project's language). One finding per page, target the page, discriminator
/// `description_override`, with the quick fix "Remove override" (`fields.set` of the member to null).
#[derive(Clone, Copy, Debug)]
pub struct TitleBlockOverride;

impl Rule for TitleBlockOverride {
    fn meta(&self) -> &'static RuleMeta {
        &TITLE_BLOCK_OVERRIDE
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        let Scope::Page(page) = *scope else {
            return Vec::new();
        };
        let Some(p) = q.pages().get(page) else {
            return Vec::new();
        };
        let Some(text) = p.description_override.as_ref() else {
            return Vec::new();
        };
        let folio = folio_label(p);
        let shown = ew_derive::text_in(text, ew_derive::print_language(q).as_ref()).to_owned();
        vec![
            Finding::new(
                &TITLE_BLOCK_OVERRIDE,
                [Target::new(Kind::Page, page)],
                "description_override",
                text!("word-scope-folio", folio.to_string()),
            )
            .arg("page", folio.to_string())
            .arg("text", shown)
            .on_page(page)
            .with_fix(QuickFix {
                label: text!("fix-drop-override"),
                command: "fields.set".to_owned(),
                params: serde_json::json!({
                    "kind": "page",
                    "targets": [page.to_string()],
                    "path": "description_override",
                    "value": null,
                }),
            }),
        ]
    }
}

/// The texts of a multilingual text: the neutral text, else every language's, in tag order.
fn ml_texts(t: &MlText) -> Vec<&str> {
    match t.as_neutral() {
        Some(s) => vec![s],
        None => t.languages().filter_map(|l| t.get(l)).collect(),
    }
}

/// EW-CORE-053 "Cross-reference cell invalid" (doc 15 §4.2): hygiene, o r, warning, page.
pub const XREF_CELL_INVALID: RuleMeta = RuleMeta {
    id: "EW-CORE-053",
    message: key!("rule-ew-core-053"),
    code: "103053",
    kind: RuleKind::Hygiene,
    modes: Modes::letters("or"),
    severity: Severity::Warning,
    release_severity: None,
    scope: ScopeKind::Page,
    supersedes: &[],
    release: Release::Mvp,
};

/// EW-CORE-053: a printed cross-reference whose target cell lies outside the frame or contains no graphics
/// of the target (FR-CHK-035, STD XR-05; D-14).
///
/// For every representation on the page whose cross-reference text shows a target (`xref_relation`,
/// `xref_text`): the target's anchor cell (from its anchor policy: the representation's override, else its
/// symbol copy's) must exist and lie inside the cells its graphics cover. The covered cells are the column
/// and row ranges of the cells of the four corners of the integer bounding box of the target's graphics
/// (the symbol's primitives as `graphic_centre` counts them, and a black box's outline and inner graphics),
/// transformed by the representation's orientation and position. A target whose graphics leave the drawing
/// area, or that has no graphics, is not judged (EW-LIB-002 owns symbols without graphics).
///
/// One finding per cross-reference: targets the source and the target representation, no discriminator,
/// so the fingerprint stays when the target moves between "outside the frame" and "empty cell" or a
/// renumber changes the printed item (doc 15 §2.5); shown on the page; the message starts with the printed
/// item, "3-B0: empty cell", and offers the quick fix `rep.set_anchor_policy` to the graphics centre.
/// The note of an auxiliary whose main function has no cross-reference main
/// representation is not reported yet.
#[derive(Clone, Copy, Debug)]
pub struct XrefCellInvalid;

impl Rule for XrefCellInvalid {
    fn meta(&self) -> &'static RuleMeta {
        &XREF_CELL_INVALID
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        let Scope::Page(page) = *scope else {
            return Vec::new();
        };
        let mut sources: Vec<Id<Representation>> = q.idx().reps_by_page(page).collect();
        sources.sort();
        sources.dedup();
        let mut out = Vec::new();
        for source in sources {
            let relation = q.get::<XrefRelationOf>(source);
            if relation.targets.is_empty() {
                continue;
            }
            let text = q.get::<XrefTextOf>(source);
            for t in &relation.targets {
                let Some(item) = text
                    .links
                    .iter()
                    .find(|l| l.rep == t.rep)
                    .and_then(|l| text.text.get(l.range.clone()))
                else {
                    continue;
                };
                let (form, cell_text) = match &t.cell {
                    None => ("outside", String::new()),
                    Some(cell) => ("empty", cell.to_string()),
                };
                // An empty cell is reported only where the cell holds none of the target's graphics.
                if let Some(cell) = &t.cell {
                    let Some((columns, rows)) = graphics_cells(q, t.rep) else {
                        continue;
                    };
                    if columns.contains(&cell.column) && rows.contains(&cell.row) {
                        continue;
                    }
                }
                let finding = Finding::new(
                    &XREF_CELL_INVALID,
                    [
                        Target::new(Kind::Representation, source),
                        Target::new(Kind::Representation, t.rep),
                    ],
                    "",
                    item.to_owned(),
                )
                .arg("item", item.to_owned())
                .arg("form", form)
                .arg("cell", cell_text)
                .with_fix(QuickFix {
                    label: text!("fix-anchor-graphics-centre"),
                    command: "rep.set_anchor_policy".to_owned(),
                    params: serde_json::json!({
                        "reps": [t.rep.to_string()],
                        "anchor": "graphic_centre",
                    }),
                });
                out.push(finding.on_page(page));
            }
        }
        out
    }
}

// The column and row ranges of the cells a representation's graphics cover on its page; `None` without
/// graphics, when a corner leaves the drawing area, or on overflow.
fn graphics_cells(
    q: &Q,
    rep: Id<Representation>,
) -> Option<(std::ops::RangeInclusive<u32>, std::ops::RangeInclusive<u32>)> {
    let r = q.reps().get(rep)?;
    let mut bb: Option<[i128; 4]> = None;
    let mut add = |x: i128, y: i128| {
        let b = bb.get_or_insert([x, y, x, y]);
        b[0] = b[0].min(x);
        b[1] = b[1].min(y);
        b[2] = b[2].max(x);
        b[3] = b[3].max(y);
    };
    // The symbol the page draws it with (a bus symbol's body is derived, doc 10 §2.7).
    let symbol = ew_derive::drawn(q, r).map(|(s, _)| s);
    let mut graphics: Vec<&Primitive> = Vec::new();
    if let Some(s) = &symbol {
        graphics.extend(s.graphics.iter());
    }
    if let Some(b) = &r.box_ {
        for p in &b.outline {
            add(i128::from(p.x.0), i128::from(p.y.0));
        }
        graphics.extend(b.inner.iter());
    }
    for g in graphics {
        let mut pt = |p: Pt2| add(i128::from(p.x.0), i128::from(p.y.0));
        match g {
            Primitive::Line(l) => {
                pt(l.from);
                pt(l.to);
            }
            Primitive::Polyline(p) => p.points.iter().for_each(|p| pt(*p)),
            Primitive::Polygon(p) => p.points.iter().for_each(|p| pt(*p)),
            Primitive::Rect(x) => {
                pt(x.rect.0.min());
                pt(x.rect.0.max());
            }
            Primitive::Ellipse(x) => {
                pt(x.rect.0.min());
                pt(x.rect.0.max());
            }
            Primitive::Arc(x) => {
                pt(x.rect.0.min());
                pt(x.rect.0.max());
            }
            Primitive::Image(x) => {
                pt(x.rect.0.min());
                pt(x.rect.0.max());
            }
            Primitive::Circle(c) => {
                let (x, y, rad) = (
                    i128::from(c.centre.x.0),
                    i128::from(c.centre.y.0),
                    i128::from(c.r.0),
                );
                add(x - rad, y - rad);
                add(x + rad, y + rad);
            }
            Primitive::Text(t) => pt(t.pos),
            Primitive::Unknown(_) => {}
        }
    }
    let [x0, y0, x1, y1] = bb?;
    let mut columns: Option<(u32, u32)> = None;
    let mut rows: Option<(u32, u32)> = None;
    for (x, y) in [(x0, y0), (x1, y0), (x0, y1), (x1, y1)] {
        let local = Pt2::new(Nm(i64::try_from(x).ok()?), Nm(i64::try_from(y).ok()?));
        let at = ew_derive::rep_point(r, ew_derive::page_grid(q, r.page), local)?;
        let cell = q.get::<CellOf>((r.page, at)).as_ref().clone()?;
        let c = columns.get_or_insert((cell.column, cell.column));
        c.0 = c.0.min(cell.column);
        c.1 = c.1.max(cell.column);
        let w = rows.get_or_insert((cell.row, cell.row));
        w.0 = w.0.min(cell.row);
        w.1 = w.1.max(cell.row);
    }
    let (columns, rows) = (columns?, rows?);
    Some((columns.0..=columns.1, rows.0..=rows.1))
}

/// EW-CORE-065 "Description lint" (doc 15 §4.2): hygiene, f r, warning, project; a rule of the EW-CORE pack's
/// 1.0 content.
pub const DESCRIPTION_LINT: RuleMeta = RuleMeta {
    id: "EW-CORE-065",
    message: key!("rule-ew-core-065"),
    code: "104065",
    kind: RuleKind::Hygiene,
    modes: Modes::letters("r"),
    severity: Severity::Warning,
    release_severity: None,
    scope: ScopeKind::Project,
    supersedes: &[],
    release: Release::V1_0,
};

/// EW-CORE-065: the descriptions of the project's parts (the BOM description, `Part.description`, "a noun
/// phrase, never ratings", FR-DEV-010) linted for ratings and unit formatting (FR-CHK-040; D-18, D-35, EF-25).
///
/// A **rating** is a number followed, with or without a space, by a rating unit (A, mA, kA, V, mV, kV, W,
/// kW, MW, VA, kVA, Hz, kHz, VDC, VAC; the unit compared case-insensitively): "10 A", "10A C", "24 V", "50hz". It belongs
/// in the technical data, so the finding (discriminator `rating`) says "move to technical data"; no command
/// edits a part copy's description yet, so it carries no quick fix. **Unit formatting** (discriminator
/// `unit-format`): a number glued to its unit ("10A", "50hz"), a known unit in the wrong case ("50 hz",
/// "0.75 MM²") and a space inside a unit ("0.75 mm ²"). The check of manufacturer spelling needs the
/// manufacturer master (FR-PRT-002), which is not modelled: it is not checked. One finding per part and
/// problem kind, target the part copy, listing every match of every language; the description it quotes is the one the
/// project's papers print (`ew_derive::text_in` in the project's language).
#[derive(Clone, Copy, Debug)]
pub struct DescriptionLint;

impl Rule for DescriptionLint {
    fn meta(&self) -> &'static RuleMeta {
        &DESCRIPTION_LINT
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        if *scope != Scope::Project {
            return Vec::new();
        }
        let mut out = Vec::new();
        let lang = ew_derive::print_language(q);
        for (id, copy) in q.parts().iter() {
            let part = &copy.item;
            let mut ratings: Vec<String> = Vec::new();
            let mut formats: Vec<String> = Vec::new();
            let texts = ml_texts(&part.description);
            for text in &texts {
                let lint = lint_description(text);
                for r in lint.ratings {
                    if !ratings.contains(&r) {
                        ratings.push(r);
                    }
                }
                for f in lint.formats {
                    if !formats.contains(&f) {
                        formats.push(f);
                    }
                }
            }
            let subject = part.part_number.as_str().to_owned();
            // The description as the project's papers print it, though the lint reads every language.
            let shown = ew_derive::text_in(&part.description, lang.as_ref());
            if !ratings.is_empty() {
                out.push(
                    Finding::new(
                        &DESCRIPTION_LINT,
                        [Target::new(Kind::Part, id)],
                        "rating",
                        subject.clone(),
                    )
                    .arg("form", "rating")
                    .arg("text", shown)
                    .arg("part", subject.clone())
                    .arg("matches", quoted(&ratings)),
                );
            }
            if !formats.is_empty() {
                out.push(
                    Finding::new(
                        &DESCRIPTION_LINT,
                        [Target::new(Kind::Part, id)],
                        "unit-format",
                        subject.clone(),
                    )
                    .arg("form", "unit-format")
                    .arg("text", shown)
                    .arg("part", subject.clone())
                    .arg("matches", quoted(&formats)),
                );
            }
        }
        out
    }
}

fn quoted(items: &[String]) -> String {
    items
        .iter()
        .map(|i| format!("\"{i}\""))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Rating units: a value with one of them is a rating.
const RATING_UNITS: [&str; 15] = [
    "A", "mA", "kA", "V", "mV", "kV", "W", "kW", "MW", "VA", "kVA", "Hz", "kHz", "VDC", "VAC",
];
/// Other units whose case and spacing are checked.
const OTHER_UNITS: [&str; 8] = ["mm", "mm²", "mm2", "cm", "m", "°C", "bar", "Nm"];

/// What [`lint_description`] found in one text.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct DescriptionFindings {
    /// The ratings, as written ("10 A", "50hz").
    pub ratings: Vec<String>,
    /// The unit-formatting problems, as written ("10A", "mm ²").
    pub formats: Vec<String>,
}

/// Lints one description text (see [`DescriptionLint`]). A number starts at a digit that does not follow a
/// letter, digit or decimal separator (so "VMPA1" and "5SY4204" hold none); it runs over digits with at most
/// one inner "." or ","; an optional single space follows, then the unit: a run of letters (with °, ², ³, µ,
/// Ω) that ends at a character that is neither a letter nor a digit.
pub fn lint_description(text: &str) -> DescriptionFindings {
    let chars: Vec<char> = text.chars().collect();
    let is_unit_char = |c: char| c.is_alphabetic() || matches!(c, '°' | '²' | '³' | 'µ' | 'Ω');
    let mut out = DescriptionFindings::default();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let starts = c.is_ascii_digit()
            && (i == 0 || !(chars[i - 1].is_alphanumeric() || matches!(chars[i - 1], '.' | ',')));
        if !starts {
            i += 1;
            continue;
        }
        let start = i;
        let mut j = i;
        let mut separator = false;
        while j < chars.len() {
            if chars[j].is_ascii_digit() {
                j += 1;
            } else if matches!(chars[j], '.' | ',')
                && !separator
                && chars.get(j + 1).is_some_and(char::is_ascii_digit)
            {
                separator = true;
                j += 1;
            } else {
                break;
            }
        }
        let number_end = j;
        let spaced = chars.get(j) == Some(&' ');
        let unit_start = if spaced { j + 1 } else { j };
        let mut k = unit_start;
        while k < chars.len() && is_unit_char(chars[k]) {
            k += 1;
        }
        let bounded = k > unit_start && chars.get(k).is_none_or(|c| !c.is_alphanumeric());
        if bounded {
            let unit: String = chars[unit_start..k].iter().collect();
            let exact = RATING_UNITS.contains(&unit.as_str()) || OTHER_UNITS.contains(&unit.as_str());
            let rating = RATING_UNITS.iter().any(|u| u.eq_ignore_ascii_case(&unit));
            let known = rating || OTHER_UNITS.iter().any(|u| u.eq_ignore_ascii_case(&unit));
            let written: String = chars[start..k].iter().collect();
            if rating {
                out.ratings.push(written.clone());
            }
            if known && (!spaced || !exact) {
                out.formats.push(written);
            }
            // A space inside the unit: "mm ²".
            if known && chars.get(k) == Some(&' ') && matches!(chars.get(k + 1), Some('²' | '³')) {
                out.formats.push(chars[start..k + 2].iter().collect());
            }
            i = k;
        } else {
            i = number_end.max(i + 1);
        }
    }
    out
}

/// An integrity rule's metadata: kind integrity, scope project, no supersessions.
const fn integrity(
    id: &'static str,
    message: &'static str,
    code: &'static str,
    modes: &'static str,
    severity: Severity,
) -> RuleMeta {
    RuleMeta {
        id,
        message,
        code,
        kind: RuleKind::Integrity,
        modes: Modes::letters(modes),
        severity,
        release_severity: None,
        scope: ScopeKind::Project,
        supersedes: &[],
        release: Release::Mvp,
    }
}

/// EW-CORE-008 "Dangling reference" (doc 15 §4.2): integrity, n r, error, project. The store reports the dangling
/// references of opening a project ([`INTEGRITY`]); the registered rule
/// [`DanglingReference`](crate::rules::device::DanglingReference) reports those a loaded model can hold. Its `n` is the
/// window's online check, as [`MERGE_COLLISION`]'s: `o r`.
pub const DANGLING_REFERENCE: RuleMeta = integrity(
    "EW-CORE-008",
    key!("rule-ew-core-008"),
    "100008",
    "or",
    Severity::Error,
);

/// EW-CORE-011 "Conflict records present" (doc 15 §4.2): integrity, n r, error, project. A registered rule over the
/// model's conflict table ([`ConflictRecords`]), no longer a row of [`INTEGRITY`].
pub const CONFLICT_RECORDS: RuleMeta = integrity(
    "EW-CORE-011",
    key!("rule-ew-core-011"),
    "100011",
    "r",
    Severity::Error,
);

/// EW-CORE-011: one finding per conflict record a merge left (doc 05 §11.2, §11.4), an error of release
/// mode, so the release gate blocks while one is left. A record-level conflict targets its record and names it in
/// words (its kind and tag, folio or ends, never its ID) with the members ours and theirs changed differently, or
/// the side that deleted it; a file-level one names its file and the side whose lines it holds. Discriminator
/// `record` or `file`. The conflict is resolved by `merge.resolve` (`ew merge resolve`) or by deleting the record.
#[derive(Clone, Copy, Debug)]
pub struct ConflictRecords;

impl Rule for ConflictRecords {
    fn meta(&self) -> &'static RuleMeta {
        &CONFLICT_RECORDS
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        if *scope != Scope::Project {
            return Vec::new();
        }
        let mut out = Vec::new();
        for (id, conflict) in q.table::<Conflict>().iter() {
            out.push(match &conflict.body {
                ConflictBody::Record {
                    kind, ours, theirs, ..
                } => {
                    let (target, words) = conflict_target(q, kind, id.cast());
                    let members = conflict.member_paths().join(", ");
                    let side = match (ours.as_str(), theirs.as_str()) {
                        (Some(DELETED_SIDE), _) => "ours-deleted",
                        (_, Some(DELETED_SIDE)) => "theirs-deleted",
                        _ => "differ",
                    };
                    let targets = Kind::from_name(kind).map(|k| Target::new(k, id));
                    let mut f = Finding::new(&CONFLICT_RECORDS, targets, "record", target)
                        .arg("form", "record")
                        .arg("side", side)
                        .arg("members", members);
                    for (name, value) in words {
                        f = f.arg(name, value);
                    }
                    f
                }
                ConflictBody::File { path, side, .. } => {
                    let side = match side {
                        ConflictSide::Ours => "ours",
                        ConflictSide::Theirs => "theirs",
                        ConflictSide::Unknown(_) => "other",
                    };
                    let (file_form, name) = conflict_file(q, path);
                    let subject = ew_l10n::Text::checked_by_macro(
                        key!("subject-conflict-file"),
                        "?",
                        Some(crate::catalogue),
                        Vec::new(),
                    )
                    .with("file", file_form)
                    .with("name", name.clone());
                    Finding::new(&CONFLICT_RECORDS, [], "file", subject)
                        .arg("form", "file")
                        .arg("side", side)
                        .arg("file", file_form)
                        .arg("name", name)
                }
            });
        }
        out
    }
}

/// EW-CORE-013 "Collision after a merge" (doc 15 §4.2, §6.4): integrity, n r, error, project. A registered rule over
/// the model, no longer a row of [`INTEGRITY`]. Doc 15's `n`, the
/// integrity run on open and after an external change, is the window's online check: `o r`.
pub const MERGE_COLLISION: RuleMeta = integrity(
    "EW-CORE-013",
    key!("rule-ew-core-013"),
    "100013",
    "or",
    Severity::Error,
);

/// The six uniqueness rules whose groups EW-CORE-013 reports after a merge (doc 15 §6.4): device tags, terminal
/// designations, wire numbers, interruption-point star sources, PLC addresses and PLC symbols.
pub const UNIQUENESS_RULES: [&str; 6] = [
    "EW-RDS-004",
    "EW-TERM-002",
    "EW-POT-015",
    "EW-CORE-052",
    "EW-PLC-001",
    "EW-PLC-007",
];

/// EW-CORE-013: after a merge, each group of records that one of the six [`UNIQUENESS_RULES`] finds sharing its key
/// (doc 15 §6.4). The rule reports only when the model carries merge evidence, its conflict records; the
/// session joins the groups for the evidence the model does not hold (a merged manifest, a merge or rebase in
/// progress, `ew check --integrity --after-merge`) through [`merge_collisions`]. One finding per group, its targets the
/// group's records, its discriminator the uniqueness rule's ID, its subject that rule's; the keeper is the record a
/// frozen tag holds, else the oldest ([`keeper_order`]). A group of device tags carries the fix "Renumber the newer device"
/// ([`renumber_newer`]); the five other rules report without a fix.
#[derive(Clone, Copy, Debug)]
pub struct MergeCollisions;

impl Rule for MergeCollisions {
    fn meta(&self) -> &'static RuleMeta {
        &MERGE_COLLISION
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        if *scope != Scope::Project || q.table::<Conflict>().is_empty() {
            return Vec::new();
        }
        merge_collisions(q)
    }
}

/// The findings of EW-CORE-013 over the snapshot of `q`, merge evidence assumed ([`MergeCollisions`]): every group of
/// the six uniqueness rules, in their order.
pub fn merge_collisions(q: &Q) -> Vec<Finding> {
    let mut out = Vec::new();
    for id in UNIQUENESS_RULES {
        let Some(rule) = crate::registry::rule(id) else {
            continue;
        };
        for scope in crate::engine::scopes(q, rule.meta().scope) {
            for f in rule.run(q, &scope) {
                if f.targets.len() < 2 {
                    continue;
                }
                let mut group = f.targets.clone();
                group.sort_by(|a, b| keeper_order(q, a, b));
                let keeper = if frozen(q, &group[0]) { "frozen" } else { "oldest" };
                let others = if group.len() > 2 { "many" } else { "one" };
                let mut finding =
                    Finding::new(&MERGE_COLLISION, group.iter().copied(), id, f.subject.clone());
                // The uniqueness finding's text, which each language words by that rule's pattern.
                finding = finding
                    .arg("collision", f.text.clone())
                    .arg("keeper", keeper)
                    .arg("others", others);
                if id == crate::rules::rds::DUPLICATE_DESIGNATION.id {
                    if let Some(fix) = renumber_newer(q, &group) {
                        finding = finding.with_fix(fix);
                    }
                }
                out.push(finding);
            }
        }
    }
    out
}

/// Whether the target is a device whose tag is frozen (doc 15 §6.4 keeper step 1).
fn frozen(q: &Q, t: &Target) -> bool {
    t.kind == Kind::Device
        && q.devices()
            .get(t.id.cast::<Device>())
            .is_some_and(|d| d.frozen_tag().is_some())
}

/// The keeper order of a group (doc 15 §6.4): (1) a device with a frozen tag first; (3) then the older
/// ID by its UUIDv7 time, bytes 0 to 5 of the ID (RFC 9562's 48-bit Unix milliseconds), an ID that is not a UUIDv7
/// (an imported or generated record's UUIDv5) counting as the oldest, then the full ID. Step (2), the merge base, is
/// A number published in the last release is not modelled yet.
pub fn keeper_order(q: &Q, a: &Target, b: &Target) -> std::cmp::Ordering {
    let time = |t: &Target| {
        let uuid = t.id.as_uuid();
        let bytes = uuid.as_bytes();
        if uuid.get_version_num() == 7 {
            u64::from_be_bytes([0, 0, bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5]])
        } else {
            0
        }
    };
    frozen(q, b)
        .cmp(&frozen(q, a))
        .then_with(|| time(a).cmp(&time(b)))
        .then_with(|| a.id.cmp(&b.id))
}

/// "Renumber the newer device" (doc 15 §6.4): `numbering.renumber` scoped to the
/// devices of a duplicated tag after the keeper (`group` in keeper order), each given the lowest counter its page and
/// letter leave free, as one previewed command. `None` when the group holds fewer than two devices.
pub fn renumber_newer(q: &Q, group: &[Target]) -> Option<QuickFix> {
    let devices: Vec<&Target> = group.iter().filter(|t| t.kind == Kind::Device).collect();
    let (keeper, newer) = devices.split_first()?;
    if newer.is_empty() || q.devices().get(keeper.id.cast::<Device>()).is_none() {
        return None;
    }
    let ids: Vec<String> = newer.iter().map(|t| t.id.to_string()).collect();
    Some(QuickFix {
        label: text!("fix-renumber-newer"),
        command: "numbering.renumber".to_owned(),
        params: serde_json::json!({
            "scope": {"selection": ids},
            "options": {"only_nonconforming": true, "close_gaps": false},
        }),
    })
}

/// The file of a file-level conflict: a page's file by its folio, a layout file by its space's name; any other file (a
/// root file, a device shard) by its path, which names no record. The selector and the name of the rule's pattern and of
/// the subject `subject-conflict-file`.
fn conflict_file(q: &Q, path: &str) -> (&'static str, String) {
    let id = |dir: &str| {
        path.strip_prefix(dir)?
            .strip_suffix(".jsonl")?
            .parse::<ew_ids::Uuid>()
            .ok()
            .map(Id::<()>::from_uuid)
    };
    if let Some(page) = id("pages/").and_then(|p| q.pages().get(p.cast())) {
        return ("page", folio_label(page).to_string());
    }
    if let Some(space) = id("layout/").and_then(|s| q.table::<LayoutSpace>().get(s.cast())) {
        if let Some(name) = &space.name {
            return ("layout", name.to_string());
        }
        return ("a-layout", String::new());
    }
    match path.split_once('/') {
        Some(("pages", _)) => ("a-page", String::new()),
        Some(("layout", _)) => ("a-layout", String::new()),
        Some(("imports", _)) => ("import", String::new()),
        _ => ("path", path.to_owned()),
    }
}

/// The record a conflict targets, in words: the project, a device by its tag, a page by its folio, a connection by its
/// ends and folio, a function by its device; any other record by its kind. With the arguments of the rule's pattern:
/// the selector `target` and the names it words.
fn conflict_target(q: &Q, kind: &str, id: Id<()>) -> (ew_l10n::Text, Vec<(&'static str, TextArg)>) {
    let tag = |d: Id<Device>| full_tag(q, d, text!("word-without-a-tag"));
    let end = |e: &Endpoint| match e {
        Endpoint::Cp(f, idx) => Named::from(ew_derive::cp_label(
            q,
            CpRef {
                function: *f,
                idx: *idx,
            },
        )),
        _ => ew_derive::text::record(Kind::Junction).into(),
    };
    let kind_words =
        Kind::from_name(kind).map_or_else(ew_derive::text::record_other, ew_derive::text::record);
    let (target, mut args): (&str, Vec<(&'static str, TextArg)>) = match Kind::from_name(kind) {
        Some(Kind::Project) => ("project", vec![]),
        Some(Kind::Device) => ("device", vec![("tag", tag(id.cast()).into())]),
        Some(Kind::Page) => match q.pages().get(id.cast()) {
            Some(p) => ("page", vec![("page", folio_label(p).to_string().into())]),
            None => ("other", vec![]),
        },
        Some(Kind::Function) => match q.functions().get(id.cast()).and_then(|f| f.device) {
            Some(d) => ("function", vec![("tag", tag(d).into())]),
            None => ("other", vec![]),
        },
        Some(Kind::Connection) => match q.table::<Connection>().get(id.cast()) {
            Some(c) => {
                let (from, to) = (end(&c.a), end(&c.b));
                match c.page.and_then(|p| q.pages().get(p)) {
                    Some(p) => (
                        "connection-on",
                        vec![
                            ("from", from.into()),
                            ("to", to.into()),
                            ("page", folio_label(p).to_string().into()),
                        ],
                    ),
                    None => ("connection", vec![("from", from.into()), ("to", to.into())]),
                }
            }
            None => ("other", vec![]),
        },
        _ => ("other", vec![]),
    };
    args.push(("target", target.into()));
    args.push(("kind", kind_words.into()));
    let subject = args.iter().fold(
        ew_l10n::Text::checked_by_macro(
            key!("subject-conflict-target"),
            "?",
            Some(crate::catalogue),
            Vec::new(),
        ),
        |t, (name, value)| t.with(name, value.clone()),
    );
    (subject, args)
}

/// The integrity rules EW-CORE-001 … 019 but 011 and 013 (doc 15 §4.2; detection in the store, doc 05 §6.3), which are
/// the registered [`ConflictRecords`] and [`MergeCollisions`].
/// They run on open (mode n, not
/// modelled) and, where the catalogue lists `r`, in release mode; the engine does not run them:
/// a run joins the store's findings ([`Evidence::integrity`](crate::Evidence::integrity)).
pub const INTEGRITY: &[RuleMeta] = &[
    integrity(
        "EW-CORE-001",
        key!("rule-ew-core-001"),
        "100001",
        "",
        Severity::Warning,
    ),
    integrity(
        "EW-CORE-002",
        key!("rule-ew-core-002"),
        "100002",
        "r",
        Severity::Error,
    ),
    integrity(
        "EW-CORE-003",
        key!("rule-ew-core-003"),
        "100003",
        "r",
        Severity::Error,
    ),
    integrity(
        "EW-CORE-004",
        key!("rule-ew-core-004"),
        "100004",
        "",
        Severity::Warning,
    ),
    integrity(
        "EW-CORE-005",
        key!("rule-ew-core-005"),
        "100005",
        "r",
        Severity::Error,
    ),
    integrity(
        "EW-CORE-006",
        key!("rule-ew-core-006"),
        "100006",
        "r",
        Severity::Error,
    ),
    integrity(
        "EW-CORE-007",
        key!("rule-ew-core-007"),
        "100007",
        "r",
        Severity::Error,
    ),
    DANGLING_REFERENCE,
    integrity(
        "EW-CORE-009",
        key!("rule-ew-core-009"),
        "100009",
        "r",
        Severity::Error,
    ),
    integrity(
        "EW-CORE-010",
        key!("rule-ew-core-010"),
        "100010",
        "",
        Severity::Info,
    ),
    integrity(
        "EW-CORE-012",
        key!("rule-ew-core-012"),
        "100012",
        "r",
        Severity::Error,
    ),
    integrity(
        "EW-CORE-014",
        key!("rule-ew-core-014"),
        "100014",
        "",
        Severity::Warning,
    ),
    integrity(
        "EW-CORE-015",
        key!("rule-ew-core-015"),
        "100015",
        "r",
        Severity::Error,
    ),
    integrity(
        "EW-CORE-016",
        key!("rule-ew-core-016"),
        "100016",
        "r",
        Severity::Info,
    ),
    integrity(
        "EW-CORE-017",
        key!("rule-ew-core-017"),
        "100017",
        "r",
        Severity::Error,
    ),
    integrity(
        "EW-CORE-018",
        key!("rule-ew-core-018"),
        "100018",
        "r",
        Severity::Error,
    ),
    integrity(
        "EW-CORE-019",
        key!("rule-ew-core-019"),
        "100019",
        "r",
        Severity::Error,
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    /// The rows are EW-CORE-001 to 019 in order, without 011, which moved to the registered `ConflictRecords`,
    /// and 013, which moved to the registered `MergeCollisions`.
    #[test]
    fn integrity_rules_are_numbered_in_class_100() {
        let numbers: Vec<usize> = (1..=19).filter(|n| *n != 11 && *n != 13).collect();
        assert_eq!(INTEGRITY.len(), numbers.len());
        for (m, n) in INTEGRITY.iter().zip(numbers) {
            assert_eq!(m.id, format!("EW-CORE-{n:03}"));
            assert_eq!(m.code, format!("100{n:03}"));
            assert!(!m.waivable(), "{}", m.id);
        }
        assert_eq!(
            (CONFLICT_RECORDS.id, CONFLICT_RECORDS.code),
            ("EW-CORE-011", "100011")
        );
        assert!(!CONFLICT_RECORDS.waivable());
        assert_eq!(
            (MERGE_COLLISION.id, MERGE_COLLISION.code),
            ("EW-CORE-013", "100013")
        );
        assert!(!MERGE_COLLISION.waivable());
    }
}
