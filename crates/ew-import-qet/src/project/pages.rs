// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Diagrams → pages, the project record and title-block lifting (doc 14 §4.9).
//!
//! - **Folio.** The `folio` attribute with `%id` (the diagram's position in `order`), `%total` (the diagram
//!   count) and `%autonum` (`auto_page_num`) substituted. A whole number is the folio number; QET's default
//!   `%id/%total` prints "6/18", so it becomes folio number 6 and one EW-IMP-009 finding lists the folios
//!   (doc 14 §4.9); any other text keeps its leading digits as the number (else the position) and the text
//!   as the folio label. A printed folio already taken by an earlier diagram keeps its text, gets the
//!   source key `qet:folio-order:<position>` and an EW-IMP-008 finding (the folio-uniqueness rule is a
//!   prevent rule, relaxed in lenient mode).
//! - **Frame and title block.** Each diagram's border and title-block template become forms of the
//!   project's import library ([`super::frames`]).
//! - **Tables.** QET's tables become report blocks; a folio holding only a table chain gives way to a
//!   page-oriented block and gets no page record ([`super::tables`]).
//! - **Lifting.** Title-block attributes and folio properties: the most frequent value of each name goes to
//!   the project (`Project.extra["qet.titleblock"]`, `["qet.properties"]`); a page whose value differs keeps it
//!   in `Page.extra` under the same member. A folio or project property that becomes a field of the project's own is
//!   kept in the field alone, not in `qet.properties` or `qet.project_properties`. A differing `author`, `date`, `indexrev` or custom property is an
//!   EW-IMP-104 finding (D-05) naming the folios per value.
//! - **Free texts, shapes and images** are page items ([`super::items`]).

use std::collections::{BTreeMap, BTreeSet};

use ew_ids::Id;
use ew_interop_api::{Code, QetSay, ReportEntry, Severity};
use ew_mltext::{Ident, MlText};
use ew_schema::{
    Date, Folio, FormDef, LibCopy, MasterData, Page, PageType, Party, PartyRole, Project, Record, Revision,
    RevisionState, Scale, Slot, StructureAssignment, StructureNode,
};
use ew_units::Grid;
use serde_json::{Value, json};

use super::builtins::Builtins;
use super::cx::{Findings, Ids};
use super::items::ItemsOut;
use super::model::{Border, QetDiagram, QetProject};
use super::{frames, tables};

/// The derivation profile of imported projects (the shipped profile).
pub const DERIVATION_PROFILE: &str = "2027.1";

/// One mapped diagram.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PageInfo {
    /// The page record ID.
    pub id: Id<Page>,
    /// The folio label as EW prints it (for report locations and tag inference).
    pub folio: String,
    /// The folio key of source keys (doc 14 §2.3): the printed folio, or `order-<position>` for a folio
    /// printed by an earlier diagram too.
    pub key: String,
}

/// What the page mapper emits.
#[derive(Clone, PartialEq, Debug)]
pub struct PagesOut {
    /// The project record.
    pub project: Project,
    /// Page records.
    pub records: Vec<Record>,
    /// Per diagram index.
    pub pages: Vec<PageInfo>,
    /// The frame and title-block forms the pages use.
    pub forms: Vec<LibCopy<FormDef>>,
}

/// The evaluated folio of a diagram: number, optional label, the printed text.
struct Evaluated {
    number: u32,
    label: Option<Ident>,
    printed: String,
}

/// Whether a diagram border is QET's default A4 border (17 columns of 60 px, 8 rows of 80 px).
pub(crate) fn is_qet_border(b: &Border) -> bool {
    b.cols == Some(17)
        && b.rows == Some(8)
        && b.colsize.is_some_and(|c| c.to_plain_string() == "60")
        && b.rowsize.is_some_and(|r| r.to_plain_string() == "80")
}

/// The title-block attributes whose per-folio conflicts are EW-IMP-104 (D-05).
const CONFLICT_NAMES: [&str; 3] = ["author", "date", "indexrev"];

/// Evaluates the `folio` attribute of a diagram at `position` (1-based, in `order`) of `total`.
fn evaluate_folio(
    d: &QetDiagram,
    position: usize,
    total: usize,
    default_formula: &mut Vec<String>,
) -> Evaluated {
    let raw = d.folio.trim();
    let auto = d
        .titleblock
        .iter()
        .find(|(n, _)| n == "auto_page_num")
        .map_or("", |(_, v)| v.as_str());
    let pos = position.to_string();
    let compact: String = raw.chars().filter(|c| !c.is_whitespace()).collect();
    if compact == "%id/%total" {
        default_formula.push(format!("{pos}/{total}"));
        return Evaluated {
            number: u32::try_from(position).unwrap_or(u32::MAX),
            label: None,
            printed: pos,
        };
    }
    let text = raw
        .replace("%total", &total.to_string())
        .replace("%autonum", auto)
        .replace("%id", &pos);
    let text = text.trim();
    if text.is_empty() {
        return Evaluated {
            number: u32::try_from(position).unwrap_or(u32::MAX),
            label: None,
            printed: pos,
        };
    }
    if let Ok(n) = text.parse::<u32>() {
        // "01" keeps its text as the label, so EW prints what QET printed.
        let plain = n.to_string() == text;
        return Evaluated {
            number: n,
            label: if plain { None } else { Ident::from_input(text).ok() },
            printed: text.to_owned(),
        };
    }
    let digits: String = text.chars().take_while(char::is_ascii_digit).collect();
    let number = digits
        .parse::<u32>()
        .unwrap_or_else(|_| u32::try_from(position).unwrap_or(u32::MAX));
    Evaluated {
        number,
        label: Ident::from_input(text).ok(),
        printed: text.to_owned(),
    }
}

/// An ISO `YYYY-MM-DD` date.
fn iso_date(s: &str) -> Option<Date> {
    let mut it = s.trim().splitn(3, '-');
    let y = it.next()?.parse::<u16>().ok()?;
    let m = it.next()?.parse::<u8>().ok()?;
    let d = it.next()?.parse::<u8>().ok()?;
    Date::new(y, m, d).ok()
}

/// The structure node of the title-block value `value` (`=P01`, `+AQ60`) in `aspect` (`function` for `=`, `location`
/// for `+`, its `sign`): one atomic code after the sign; `None` for another value, which the cell keeps as text.
fn structure_node(ids: &Ids, aspect: &str, sign: char, value: &str) -> Option<StructureNode> {
    let code = value.trim().strip_prefix(sign)?;
    if code.is_empty() || code.contains(['=', '+', '&', '#', '%']) {
        return None;
    }
    // Composed (NFC), as every text a foreign file brings: a code whose accent the file writes as a character of its
    // own is the composed one's node.
    let code = Ident::from_input(code).ok()?;
    let code = code.as_str();
    let key = format!("qet:structure:{aspect}:{code}");
    let id: Id<StructureNode> = ids.id(&key);
    serde_json::from_value(json!({
        "id": id.to_string(),
        "aspect": aspect,
        "code": code,
        "source_ref": ids.source_ref(&key),
    }))
    .ok()
}

/// The most folio labels one EW-IMP-104 message lists per value.
const MAX_FOLIOS_LISTED: usize = 10;

/// What one name holds over the folios while lifting.
struct NameState<'a> {
    /// The first value seen.
    first: &'a str,
    /// Whether every value seen equals `first`.
    all_equal: bool,
    /// The number of folios that have the name.
    present: usize,
    /// The folios (diagram indexes) per value.
    folios_per_value: BTreeMap<&'a str, Vec<usize>>,
}

/// The result of [`lift`]: the project member, the member per page, and the number of (folio, name)
/// visits it made (at most twice the number of entries: one pass to collect, one to distribute).
pub(crate) struct Lifted {
    pub(crate) project: serde_json::Map<String, Value>,
    pub(crate) pages: Vec<serde_json::Map<String, Value>>,
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) visits: usize,
}

/// Lifts the per-folio values `per_page` (diagram index → name → value) of one member (`qet.titleblock` or
/// `qet.properties`, doc 14 §4.9): a name whose value is equal on **all** folios goes to the project; every
/// other name stays on the pages that have it. Differing values of a name that `conflict` accepts are one
/// EW-IMP-104 finding naming the folios per value. One pass over the entries collects, one distributes.
pub(crate) fn lift(
    property_set: ew_interop_api::PropertySet,
    per_page: &[BTreeMap<String, String>],
    folios: &[String],
    conflict: impl Fn(&str) -> bool,
    findings: &mut Findings,
) -> Lifted {
    let mut visits = 0usize;
    let mut states: BTreeMap<&str, NameState<'_>> = BTreeMap::new();
    for (i, m) in per_page.iter().enumerate() {
        for (name, value) in m {
            visits += 1;
            let st = states.entry(name.as_str()).or_insert_with(|| NameState {
                first: value.as_str(),
                all_equal: true,
                present: 0,
                folios_per_value: BTreeMap::new(),
            });
            st.present += 1;
            st.all_equal &= value.as_str() == st.first;
            st.folios_per_value.entry(value.as_str()).or_default().push(i);
        }
    }
    let mut project = serde_json::Map::new();
    let mut pages = vec![serde_json::Map::new(); per_page.len()];
    for (name, st) in states {
        if st.all_equal && st.present == per_page.len() {
            project.insert(name.to_owned(), Value::String(st.first.to_owned()));
            continue;
        }
        for (value, idxs) in &st.folios_per_value {
            for &i in idxs {
                visits += 1;
                pages[i].insert(name.to_owned(), Value::String((*value).to_owned()));
            }
        }
        if st.folios_per_value.len() > 1 && conflict(name) {
            let list = st
                .folios_per_value
                .iter()
                .map(|(v, idxs)| {
                    let mut fs: Vec<&str> = idxs
                        .iter()
                        .take(MAX_FOLIOS_LISTED)
                        .map(|&i| folios.get(i).map_or("?", String::as_str))
                        .collect();
                    if idxs.len() > MAX_FOLIOS_LISTED {
                        fs.push("…");
                    }
                    format!("{v:?} ×{} ({})", idxs.len(), fs.join(", "))
                })
                .collect::<Vec<_>>()
                .join("; ");
            findings.file_level(
                Code::imp(104),
                Severity::Warning,
                QetSay::PerFolioValueDiffers {
                    property_set,
                    name: ew_interop_api::Datum::from_file(name),
                    distinct: st.folios_per_value.len().into(),
                    list: ew_interop_api::Datum::from_file(list),
                },
            );
        }
    }
    Lifted {
        project,
        pages,
        visits,
    }
}

/// Maps the diagrams of `project` to pages and builds the project record `project_id`; title-block logos
/// join `assets`.
pub fn map(
    project: &QetProject,
    ids: &Ids,
    project_id: Id<Project>,
    builtins: &Builtins,
    used: &mut BTreeSet<String>,
    assets: &mut ItemsOut,
    findings: &mut Findings,
) -> PagesOut {
    let total = project.diagrams.len();
    // Positions in QET's folio order: `order`, then document order.
    let mut by_order: Vec<usize> = (0..total).collect();
    by_order.sort_by_key(|&i| (project.diagrams[i].order.unwrap_or(i64::MAX), i));
    let mut position = vec![0usize; total];
    for (p, &i) in by_order.iter().enumerate() {
        position[i] = p + 1;
    }

    let mut default_formula: Vec<String> = Vec::new();
    let mut printed_seen: BTreeSet<String> = BTreeSet::new();
    let mut evaluated = Vec::with_capacity(total);
    let mut infos = Vec::with_capacity(total);
    for (i, d) in project.diagrams.iter().enumerate() {
        let e = evaluate_folio(d, position[i], total, &mut default_formula);
        let (folio_key, key) = if printed_seen.insert(e.printed.clone()) {
            (e.printed.clone(), format!("qet:folio:{}", e.printed))
        } else {
            let key = format!("qet:folio-order:{}", position[i]);
            let page: Id<Page> = ids.id(&key);
            let loc = findings.loc(Some(&e.printed), None, Some(d.line));
            findings.entry(
                ReportEntry::new(
                    Code::FOREIGN_VALUE,
                    Severity::Warning,
                    QetSay::FolioKeptAsFound {
                        folio: ew_interop_api::Datum::from_file(&e.printed),
                    },
                )
                .at(loc)
                .on(ew_schema::Kind::Page, page.as_uuid()),
            );
            (format!("order-{}", position[i]), key)
        };
        infos.push(PageInfo {
            id: ids.id(&key),
            folio: e.printed.clone(),
            key: folio_key,
        });
        evaluated.push((e, key));
    }
    if !default_formula.is_empty() {
        findings.file_level(
            Code::imp(9),
            Severity::Warning,
            QetSay::DefaultFolioLabel {
                count: default_formula.len().into(),
                example: ew_interop_api::Datum::from_file(default_formula.first().map_or("", String::as_str)),
            },
        );
    }

    // Lifting.
    let folios: Vec<String> = infos.iter().map(|p| p.folio.clone()).collect();
    let tb: Vec<BTreeMap<String, String>> = project
        .diagrams
        .iter()
        .map(|d| d.titleblock.iter().cloned().collect())
        .collect();
    let props: Vec<BTreeMap<String, String>> = project
        .diagrams
        .iter()
        .map(|d| d.properties.iter().cloned().collect())
        .collect();
    let Lifted {
        project: tb_project,
        pages: tb_pages,
        ..
    } = lift(
        ew_interop_api::PropertySet::TitleBlock,
        &tb,
        &folios,
        |n| CONFLICT_NAMES.contains(&n),
        findings,
    );
    let Lifted {
        project: pr_project,
        pages: pr_pages,
        ..
    } = lift(
        ew_interop_api::PropertySet::FolioProperty,
        &props,
        &folios,
        |_| true,
        findings,
    );

    // QET's own title-block variables become fields of the project and the pages that the title block prints
    // (doc 14 §4.9): a page's `=` and `+` its structure, and the values every folio shares the open revision's
    // label, the designer and the drawing number.
    let mut nodes: BTreeMap<String, StructureNode> = BTreeMap::new();
    let mut structures: Vec<StructureAssignment> = Vec::with_capacity(total);
    for m in &tb {
        let mut s = StructureAssignment::default();
        for (var, aspect, sign) in [("plant", "function", '='), ("locmach", "location", '+')] {
            let Some(node) = m.get(var).and_then(|v| structure_node(ids, aspect, sign, v)) else {
                continue;
            };
            let slot = Some(Slot::Node(node.id));
            match aspect {
                "function" => s.function = slot,
                _ => s.location = slot,
            }
            nodes
                .entry(node.code.as_str().to_owned() + aspect)
                .or_insert(node);
        }
        structures.push(s);
    }
    let shared = |name: &str| {
        tb_project
            .get(name)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|v| !v.is_empty())
    };
    let revision = shared("indexrev").and_then(|l| Ident::from_input(l).ok());
    let designer = shared("author").map(MlText::neutral);
    let drawing_id = shared("filename").and_then(|f| Ident::from_input(f).ok());
    let edited = ["saveddate", "saveddate-us"].iter().find_map(|n| {
        project
            .properties
            .iter()
            .find(|(k, _)| k.as_str() == *n)
            .and_then(|(_, v)| iso_date(v))
    });
    let titled = project.title.as_deref().is_some_and(|t| !t.trim().is_empty());
    let own = own_fields(project);
    // A folio property that is a field of the project's own lives in the field alone (doc 09 §2.10): `qet.properties`
    // keeps the others.
    let not_fields = |m: &serde_json::Map<String, Value>| -> serde_json::Map<String, Value> {
        m.iter()
            .filter(|(name, _)| !own.iter().any(|f| f.name == **name))
            .map(|(n, v)| (n.clone(), v.clone()))
            .collect()
    };
    let fielded = |d: usize, name: &str| {
        let written = match name {
            "plant" => structures.get(d).is_some_and(|s| s.function.is_some()),
            "locmach" => structures.get(d).is_some_and(|s| s.location.is_some()),
            "indexrev" => revision.is_some(),
            "author" => designer.is_some(),
            "filename" => drawing_id.is_some(),
            "projecttitle" => titled,
            "saveddate" | "saveddate-eu" | "saveddate-us" => edited.is_some(),
            _ => {
                // A variable of the project's own, where the diagram has a value: its field.
                return own
                    .iter()
                    .find(|f| f.name == name && f.values.get(d).is_some_and(Option::is_some))
                    .map(|f| f.path());
            }
        };
        frames::FIELDS
            .iter()
            .find(|(n, _)| *n == name)
            .filter(|_| written)
            .map(|(_, path)| (*path).to_owned())
    };
    let frames = frames::build(
        project,
        ids,
        Id::from_uuid(project_id.as_uuid()),
        builtins,
        used,
        assets,
        findings,
        &fielded,
    );
    let facts: Vec<tables::DiagramFacts> = (0..total)
        .map(|i| tables::DiagramFacts {
            page: infos[i].id,
            number: evaluated[i].0.number,
            folio: infos[i].folio.clone(),
            form: frames.per_diagram.get(i).copied().flatten(),
        })
        .collect();
    let tables = tables::map(project, &facts, ids, findings);

    let mut records = Vec::with_capacity(total);
    for (i, d) in project.diagrams.iter().enumerate() {
        if tables.replaced.contains(&i) {
            continue;
        }
        let (e, key) = &evaluated[i];
        let form = facts[i].form;
        let mut extra = BTreeMap::new();
        if let Some(m) = tb_pages.get(i).filter(|m| !m.is_empty()) {
            extra.insert("qet.titleblock".to_owned(), Value::Object(m.clone()));
        }
        if let Some(m) = pr_pages.get(i).map(not_fields).filter(|m| !m.is_empty()) {
            extra.insert("qet.properties".to_owned(), Value::Object(m));
        }
        if !d.folio.trim().is_empty() && d.folio.contains('%') {
            extra.insert("qet.folio".to_owned(), Value::String(d.folio.clone()));
        }
        records.push(Record::Page(Page {
            id: infos[i].id,
            v: 1,
            folio: Folio {
                section: None,
                number: e.number,
                label: e.label.clone(),
                extra: BTreeMap::new(),
            },
            kind: PageType::MultiLine,
            structure: structures[i].clone(),
            form,
            title: if d.title.trim().is_empty() {
                MlText::default()
            } else {
                MlText::neutral(d.title.trim())
            },
            description_override: None,
            scale: Scale::NotToScale,
            grid: Grid::QET_10PX,
            user_props: own
                .iter()
                .filter(|f| f.page)
                .filter_map(|f| f.value(f.values.get(i).and_then(Option::as_ref)))
                .collect(),
            source_ref: Some(ids.source_ref(key)),
            extra,
        }));
    }
    records.extend(tables.records);
    records.extend(nodes.into_values().map(Record::StructureNode));
    if let Some(label) = revision {
        let key = "qet:revision";
        records.push(Record::Revision(Revision {
            id: ids.id(key),
            v: 1,
            label,
            date: None,
            author: None,
            checker: None,
            description: MlText::default(),
            state: RevisionState::Open,
            page_notes: Vec::new(),
            withdraws: None,
            source_ref: Some(ids.source_ref(key)),
            reason: MlText::default(),
            release: None,
            sign_off: None,
            extra: BTreeMap::new(),
        }));
    }

    // The project record.
    let mut pextra = BTreeMap::new();
    if !tb_project.is_empty() {
        pextra.insert("qet.titleblock".to_owned(), Value::Object(tb_project));
    }
    let pr_project = not_fields(&pr_project);
    if !pr_project.is_empty() {
        pextra.insert("qet.properties".to_owned(), Value::Object(pr_project));
    }
    let mut kept = serde_json::Map::new();
    for (name, value) in &project.properties {
        match name.as_str() {
            // Where the file lived on the author's machine: imports never learn paths (doc 14 §2.1).
            "savedfilepath" => findings.file_level(
                Code::DROPPED_BY_DESIGN,
                Severity::Info,
                QetSay::SavedFilePathDropped,
            ),
            // A variable that is a field of the project's own lives in the field alone (doc 09 §2.10).
            _ if own.iter().any(|f| f.name == *name) => {}
            _ => {
                kept.insert(name.clone(), Value::String(value.clone()));
            }
        }
    }
    if !kept.is_empty() {
        pextra.insert("qet.project_properties".to_owned(), Value::Object(kept));
    }
    let mut settings_extra = BTreeMap::new();
    if let Some(format) = xref_format(project, findings) {
        settings_extra.insert("xref_format".to_owned(), format);
    }
    for (name, n) in &project.unmapped_top_level {
        findings.file_level(
            Code::DROPPED_BY_DESIGN,
            Severity::Info,
            QetSay::TopLevelNotImported {
                name: ew_interop_api::Datum::from_file(name),
                count: (*n).into(),
            },
        );
    }
    let description = project
        .title
        .as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(MlText::neutral)
        .unwrap_or_default();
    let project = Project {
        id: project_id,
        v: 1,
        master: MasterData {
            description,
            edited,
            drawing_id,
            ..MasterData::default()
        },
        // The designer, whom the Author cell prints while no revision names one.
        parties: designer
            .map(|name| Party {
                role: PartyRole::Author,
                name,
                address: None,
                personal_data: true,
                extra: BTreeMap::new(),
            })
            .into_iter()
            .collect(),
        supply: None,
        control_voltage: None,
        rated_consumption: None,
        settings: ew_schema::ProjectSettings {
            // As a new project's: the pin numbers are high enough to read.
            text_styles: (ew_schema::new_project_text_styles().into_iter())
                .chain(frames::styles(&frames.sizes))
                .collect(),
            extra: settings_extra,
            ..Default::default()
        },
        languages: None,
        derivation_profile: Ident::from_input(DERIVATION_PROFILE)
            .unwrap_or_else(|_| unreachable!("a valid profile key")),
        kind: Default::default(),
        source_ref: Some(ids.source_ref(super::PROJECT_KEY)),
        user_prop_defs: own.iter().map(OwnField::definition).collect(),
        user_props: own
            .iter()
            .filter(|f| !f.page)
            .filter_map(|f| f.value(f.values.iter().flatten().next()))
            .collect(),
        basic_project: None,
        extra: pextra,
    };
    PagesOut {
        project,
        records,
        pages: infos,
        forms: frames.forms,
    }
}

/// The project's cross-reference format (`settings.xref_format`, doc 14 §4.8) from QET's own formulas, so that
/// a position prints as in QET: the folio-report `label` is the interruption-point item, the `slave_label` the
/// auxiliary's text and the `master_label` the items a master lists, one per line, as QET draws its contacts.
/// QET's variables (`%F`, `%f`, `%l`, `%c`, `%M`, `%LM`) are EW tokens as they stand. A file with neither
/// `<report>` nor `<xrefs>` gives `None` (the profile's format applies); what one leaves out is QET's default.
///
/// EW has one format for all masters, so the formulas most `<xref>` types share apply; every other type, a
/// `master_label` other than the report label, the prefixes, a cross display, the folio-bottom place and a
/// slave position other than below or above are reported (EW-IMP-009).
fn xref_format(project: &QetProject, findings: &mut Findings) -> Option<Value> {
    if project.report_label.is_none() && project.xrefs.is_empty() {
        return None;
    }
    let ip = project
        .report_label
        .clone()
        .unwrap_or_else(|| "%f-%l%c".to_owned());
    // The formulas most types share; a tie goes to the type written first.
    let shared = |x: &super::model::QetXref| (x.master_label.clone(), x.slave_label.clone());
    let mut best: Option<((String, String), usize)> = None;
    for x in &project.xrefs {
        let n = project.xrefs.iter().filter(|y| shared(y) == shared(x)).count();
        if best.as_ref().is_none_or(|(_, m)| n > *m) {
            best = Some((shared(x), n));
        }
    }
    let (master, slave) = best.map_or_else(|| (ip.clone(), "(%f-%l%c)".to_owned()), |(f, _)| f);
    let mut deviate = |say: QetSay| findings.file_level(Code::imp(9), Severity::Warning, say);
    for x in &project.xrefs {
        let kind = || ew_interop_api::Datum::from_file(x.kind.as_str());
        if shared(x) != (master.clone(), slave.clone()) {
            deviate(QetSay::XrefOwnFormulas {
                kind: kind(),
                own_master: ew_interop_api::Datum::from_file(&x.master_label),
                own_slave: ew_interop_api::Datum::from_file(&x.slave_label),
                master: ew_interop_api::Datum::from_file(&master),
                slave: ew_interop_api::Datum::from_file(&slave),
            });
        }
        if x.display != "contacts" {
            deviate(QetSay::XrefDisplayCross { kind: kind() });
        }
        if x.snap_to != "label" {
            deviate(QetSay::XrefSnapBottom { kind: kind() });
        }
        if !matches!(x.slave_pos.as_str(), "AlignBottom" | "AlignTop") {
            deviate(QetSay::XrefSlavePosition { kind: kind() });
        }
        for (contact, text) in &x.prefixes {
            deviate(QetSay::XrefPrefixNotPrinted {
                kind: kind(),
                contact: ew_interop_api::Datum::from_file(contact),
                text: ew_interop_api::Datum::from_file(text),
            });
        }
    }
    if !project.xrefs.is_empty() && master != ip {
        deviate(QetSay::XrefMastersFormat {
            master: ew_interop_api::Datum::from_file(&master),
            report: ew_interop_api::Datum::from_file(&ip),
        });
    }
    if let Some(f) = [&ip, &slave].into_iter().find(|f| f.contains("%f")) {
        findings.file_level(
            Code::imp(117),
            Severity::Info,
            QetSay::XrefFolioIndex {
                value: ew_interop_api::Datum::from_file(f),
            },
        );
    }
    Some(serde_json::json!({
        "name": "QElectroTech",
        "key": "qet-import",
        "ip": ip,
        "aux_to_main": slave,
        "main_to_aux": "{list}",
        "matrix": {"per_row": 1, "max": 0, "overflow": "…"},
    }))
}

/// A variable of the project's own of a QElectroTech project (`<properties>` of the project or a diagram, none of
/// QET's own and no title-block attribute), brought in as a field of the project's own (doc 14 §4.9, doc 09 §2.10).
struct OwnField {
    /// The variable's name, the field's name.
    name: String,
    /// The field's key, minted from the name.
    key: Ident,
    /// One value for each page (the diagrams differ, or not all name it), else one for the project.
    page: bool,
    /// Each diagram's value, by diagram index: the project's property, else the diagram's (QET's order).
    values: Vec<Option<String>>,
}

impl OwnField {
    /// The placeholder path a cell prints it by.
    fn path(&self) -> String {
        let scope = if self.page { "page" } else { "project" };
        format!("{scope}.prop.{}", self.key.as_str())
    }

    /// Its definition, of the kind text.
    fn definition(&self) -> ew_schema::UserPropDef {
        ew_schema::UserPropDef {
            key: self.key.clone(),
            label: MlText::neutral(&self.name),
            value_kind: ew_schema::UserPropKind::Text,
            scope: vec![if self.page {
                ew_schema::UserPropScope::Page
            } else {
                ew_schema::UserPropScope::Project
            }],
            extra: BTreeMap::new(),
        }
    }

    /// Its value `value`, none for an empty one.
    fn value(&self, value: Option<&String>) -> Option<ew_schema::UserPropValue> {
        value.filter(|v| !v.is_empty()).map(|v| ew_schema::UserPropValue {
            key: self.key.clone(),
            value: MlText::neutral(v),
            extra: BTreeMap::new(),
        })
    }
}

/// The variables of the project's own of `project`, in the order they first stand (see [`OwnField`]).
fn own_fields(project: &QetProject) -> Vec<OwnField> {
    let qets = |name: &str| {
        frames::BOUND.iter().any(|(n, _)| *n == name)
            || frames::FIELDS.iter().any(|(n, _)| *n == name)
            || frames::PATHS.contains(&name)
            || name == "projecttitle"
            || project
                .diagrams
                .iter()
                .any(|d| d.titleblock.iter().any(|(n, _)| n == name))
    };
    let mut names: Vec<&str> = Vec::new();
    for (name, _) in project
        .properties
        .iter()
        .chain(project.diagrams.iter().flat_map(|d| &d.properties))
    {
        if !qets(name) && !names.contains(&name.as_str()) {
            names.push(name);
        }
    }
    let mut out: Vec<OwnField> = Vec::new();
    for name in names {
        let values: Vec<Option<String>> = project
            .diagrams
            .iter()
            .map(|d| {
                project
                    .properties
                    .iter()
                    .chain(&d.properties)
                    .find(|(n, _)| n == name)
                    .map(|(_, v)| v.clone())
            })
            .collect();
        let first = values.first().cloned().flatten();
        let page = first.is_none() || values.iter().any(|v| *v != first);
        let key = ew_schema::UserPropDef::mint_key(name, |k| out.iter().any(|f| f.key.as_str() == k));
        let Ok(key) = Ident::from_input(&key) else {
            continue;
        };
        out.push(OwnField {
            name: name.to_owned(),
            key,
            page,
            values,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn diagram(folio: &str, order: i64) -> QetDiagram {
        QetDiagram {
            folio: folio.to_owned(),
            order: Some(order),
            ..QetDiagram::default()
        }
    }

    #[test]
    fn folios_evaluate() {
        let mut def = Vec::new();
        let e = evaluate_folio(&diagram("101", 1), 1, 3, &mut def);
        assert_eq!(
            (e.number, e.label.is_none(), e.printed.as_str()),
            (101, true, "101")
        );
        let e = evaluate_folio(&diagram("%id/%total", 2), 2, 3, &mut def);
        assert_eq!((e.number, e.printed.as_str()), (2, "2"));
        assert_eq!(def, ["2/3"]);
        let e = evaluate_folio(&diagram("12a", 3), 3, 3, &mut def);
        assert_eq!(
            (e.number, e.label.as_ref().map(|l| l.as_str()), e.printed.as_str()),
            (12, Some("12a"), "12a")
        );
        let e = evaluate_folio(&diagram("01", 3), 3, 3, &mut def);
        assert_eq!(
            (e.number, e.label.as_ref().map(|l| l.as_str()), e.printed.as_str()),
            (1, Some("01"), "01")
        );
        let e = evaluate_folio(&diagram("", 3), 3, 3, &mut def);
        assert_eq!(e.printed, "3");
    }

    fn maps(rows: &[&[(&str, &str)]]) -> Vec<BTreeMap<String, String>> {
        rows.iter()
            .map(|r| {
                r.iter()
                    .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                    .collect()
            })
            .collect()
    }

    #[test]
    fn only_values_equal_on_all_folios_are_lifted() {
        let per_page = maps(&[
            &[("author", "a"), ("plant", "p"), ("only1", "x")],
            &[("author", "b"), ("plant", "p")],
            &[("author", "a"), ("plant", "p")],
        ]);
        let folios: Vec<String> = ["1", "2", "3"].iter().map(|s| (*s).to_owned()).collect();
        let mut f = Findings::new("t.qet", 100);
        let l = lift(
            ew_interop_api::PropertySet::TitleBlock,
            &per_page,
            &folios,
            |n| n == "author",
            &mut f,
        );
        assert_eq!(l.project.keys().collect::<Vec<_>>(), ["plant"]);
        assert_eq!(l.pages[0].get("author"), Some(&Value::String("a".into())));
        assert_eq!(l.pages[0].get("only1"), Some(&Value::String("x".into())));
        assert_eq!(l.pages[1].get("author"), Some(&Value::String("b".into())));
        assert!(l.pages[1].get("plant").is_none());
        let (entries, _) = f.finish();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].code, Code::imp(104));
    }

    #[test]
    fn lifting_visits_each_entry_at_most_twice() {
        // 2,000 folios with 50 names each, half of them differing per folio: the visit count is linear in
        // the entries (a quadratic walk would visit names × folios × folios).
        let per_page: Vec<BTreeMap<String, String>> = (0..2_000)
            .map(|i| {
                (0..50)
                    .map(|k| {
                        let v = if k % 2 == 0 {
                            "same".to_owned()
                        } else {
                            format!("v{i}")
                        };
                        (format!("n{k}"), v)
                    })
                    .collect()
            })
            .collect();
        let folios: Vec<String> = (0..2_000).map(|i| i.to_string()).collect();
        let mut f = Findings::new("t.qet", 100);
        let l = lift(
            ew_interop_api::PropertySet::FolioProperty,
            &per_page,
            &folios,
            |_| true,
            &mut f,
        );
        let entries = 2_000 * 50;
        assert!(
            l.visits <= 2 * entries,
            "{} visits for {entries} entries",
            l.visits
        );
        assert_eq!(l.project.len(), 25);
    }

    #[test]
    fn iso_dates() {
        assert_eq!(iso_date("2025-04-14"), Date::new(2025, 4, 14).ok());
        assert_eq!(iso_date("14-04-2025"), None);
    }
}
