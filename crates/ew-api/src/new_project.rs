// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! New projects (FR-PRJ-009, FR-PRJ-010; doc 07 §2.8, doc 05 §5.5): [`Session::new_project`] starts a
//! session over a project that has no directory yet, from the built-in basic project or from a company basic
//! project directory. The front-end writes it with [`Session::create`] (Save As into an empty directory).
//!
//! **The built-in basic project** holds the project record with the shipped defaults (the derivation profile of
//! this release, the identifier set EN 81346-2:2009, ADR-0026, the text-style overrides of
//! `ew_schema::NEW_PROJECT_TEXT_STYLES`, ADR-0032) and one empty page, folio 1; a new project (kind Schematic) holds
//! the shipped frames and title block and names them in its frame defaults ([`shipped_frames`]: the frame with the
//! grid for drawn pages), so its page prints on the program's frame; a template (kind Basic) gets its frames from the
//! wizard. **A company
//! basic project** is any project directory of kind [`NewProjectKind::Basic`] (the
//! company-standard wizard writes one): its records are copied with new identities, the set of `v5(new project ID,
//! source ID)` (doc 07 §2.8; library copies keep theirs, their IDs derive from library and item), and the
//! project record keeps its schemes, profiles and settings under a new project ID and the requested kind. A
//! reference between records follows the new IDs. Unknown records are carried over the same way.
//!
//! **The copy keeps the order of the IDs**: the smallest new ID goes to the smallest source ID, the next to the next,
//! so that of two copied records the one with the smaller ID in the basic project has the smaller ID in the copy. The
//! rules that take "the smallest ID" read it as "made first" (a device's main representation, doc 03 §5.1, and with
//! it the page in its tag; the source of a pair), and a copy derives what its original derives: one hash per record
//! would order them at random. A PLC channel's and a stored way's IDs stay derived from their module's and wire's
//! new IDs.
//!
//! **Its tubes are numbered per page**: a new project whose fluid settings name no line-tag scheme gets `page_counter`;
//! one whose basic project names a scheme keeps it, `none` included (doc 11 §2.4 rule 4).
//!
//! A project made from a directory records `Project.basic_project = {id, generation}`: the basic project's project
//! ID and its manifest generation when it was copied (doc 07 §2.8). The built-in basic
//! project is no directory and records nothing.
//!
//! **Save as basic project** (FR-MAC-011): [`Session::save_as_basic`] writes the session's model as a new
//! basic project directory under new identities, optionally without its pages, its devices or both.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ew_commands::{CmdError, DynCommand};
use ew_format::{self, EntryKind, Limits, Manifest};
use ew_ids::{Id, IdSource, Uuid, v5};
use ew_mltext::MlText;
use ew_model::{Asset, Model};
use ew_schema::{
    AssetFormat, AssetRef, BasicProjectRef, Extra, Folio, Page, PageType, Project, ProjectKind,
    ProjectSettings, Record, SchemaError, StructureAssignment,
};
use ew_store::mem::{DirSync, MemVfs};
use ew_store::{OpenError, Store, StoreOptions};
use ew_units::Grid;
use serde_json::Value;

use crate::commands::{
    CreatePage, DeleteEnclosure, DeleteSelection, EmbedLibraryCopies, KindName, RemovePlacement,
    SetProjectSettings, SetWorkshopStock, TargetRef,
};
use crate::output::{COVER_FRAME, GRID_FRAME, NOGRID_FRAME, SHIPPED_FORMS};
use crate::{Session, SessionOptions};

/// Where a new project starts.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ProjectTemplate<'a> {
    /// The built-in basic project.
    Builtin,
    /// A company basic project: a project directory, which is only read (no lock, no journal).
    Directory(&'a Path),
    /// A project directory without its pages and its devices (what the pages own and the wiring and panel layout of
    /// the devices go with them, as [`Session::save_as_basic`] leaves them out); the new project starts with one
    /// empty page, folio 1, of the type of the directory's first page (a company standard's title page).
    DirectoryWithoutPages(&'a Path),
}

/// What a template directory brings to a new project, as the New project dialog names it
/// ([`template_summary`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TemplateSummary {
    /// The pages that hold something (a symbol, a wire, a text, a box); an empty page is not counted.
    pub pages: usize,
    /// The devices.
    pub devices: usize,
    /// The sections.
    pub sections: usize,
    /// Whether it sets its own frames and title blocks (the frame defaults of the project settings).
    pub own_frames: bool,
    /// Whether it sets text styles of its own.
    pub text_styles: bool,
    /// The check level drawings must pass before they go out (`release_scheme`), when it names one.
    pub check_level: Option<String>,
    /// Whether the directory is a template (`Project.kind = Basic`), not a project.
    pub template: bool,
    /// Its project ID, which a project made from it records as `basic_project.id`.
    pub id: Uuid,
    /// Whether its pages print wire numbers (a project made with its pages keeps it, doc 03 §5.1).
    pub wire_numbers: bool,
}

/// What the project directory `dir` would bring to a new project. It is only read (no lock, no journal).
///
/// # Errors
///
/// [`OpenError`] when the directory cannot be read as a project, as [`Session::new_project`] reads it.
pub fn template_summary(dir: &Path) -> Result<TemplateSummary, OpenError> {
    let ((project, records, lib, _assets), _) = read_records(dir)?;
    let template = project.kind == ProjectKind::Basic;
    let id = project.id.as_uuid();
    let own_frames = project
        .settings
        .extra
        .contains_key(ew_commands::commands::FRAMES_MEMBER);
    let text_styles = !project.settings.text_styles.is_empty();
    let check_level = project
        .settings
        .extra
        .get(ew_checks::CHECKS_MEMBER)
        .and_then(|c| c.get("release_scheme"))
        .and_then(Value::as_str)
        .map(str::to_owned);
    let model = Model::from_records(project, records, lib).map_err(|error| OpenError::Model {
        error,
        findings: Vec::new(),
    })?;
    let session = Session::new(model, SessionOptions::default());
    let q = session.query();
    let idx = q.idx();
    let pages = q
        .pages()
        .ids()
        .filter(|&page| {
            idx.reps_by_page(page).next().is_some()
                || idx.connections_by_page(page).next().is_some()
                || idx.junctions_by_page(page).next().is_some()
                || idx.page_items_by_page(page).next().is_some()
                || idx.structure_boxes_by_page(page).next().is_some()
        })
        .count();
    Ok(TemplateSummary {
        pages,
        devices: q.devices().len(),
        sections: q.sections().len(),
        own_frames,
        text_styles,
        check_level,
        template,
        id,
        wire_numbers: q.get::<ew_derive::DrawingSettingsQ>(()).wire_numbers,
    })
}

/// A job's identity as New project asks it (doc 07 §2.8), written into the new project as its creation date is: each
/// member that is `Some` replaces what the basic project holds, `None` keeps it (a standard rarely holds one).
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct NewJob {
    /// The name on the drawings (`master.object_id`): the title block's Object, the cover's large line.
    pub object: Option<ew_mltext::Ident>,
    /// The job number (`master.project_ref`): the title block's Project, the cover's Project Reference.
    pub reference: Option<ew_mltext::Ident>,
    /// The drawing number (`master.drawing_id`): the title block's Drawing.
    pub drawing_id: Option<ew_mltext::Ident>,
    /// The customer's name (the first party of the role customer, added when there is none).
    pub customer: Option<MlText>,
    /// The end user's name (the first party of the role end user, added when there is none).
    pub end_user: Option<MlText>,
}

impl NewJob {
    /// Writes the members that are `Some` into `project`.
    fn write(&self, project: &mut Project) {
        let master = &mut project.master;
        for (own, member) in [
            (&self.object, &mut master.object_id),
            (&self.reference, &mut master.project_ref),
            (&self.drawing_id, &mut master.drawing_id),
        ] {
            if let Some(v) = own {
                *member = Some(v.clone());
            }
        }
        for (name, role) in [
            (&self.customer, ew_schema::PartyRole::Customer),
            (&self.end_user, ew_schema::PartyRole::EndUser),
        ] {
            let Some(name) = name else { continue };
            match project.parties.iter_mut().find(|p| p.role == role) {
                Some(party) => party.name = name.clone(),
                None => project.parties.push(ew_schema::Party {
                    role,
                    name: name.clone(),
                    address: None,
                    personal_data: false,
                    extra: Extra::new(),
                }),
            }
        }
    }
}

/// What kind of project [`Session::new_project`] makes.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum NewProjectKind {
    /// A schematic project, the result of "new project".
    #[default]
    Schematic,
    /// A basic project (`Project.kind = Basic`, FR-PRJ-026): what the company-standard wizard builds on.
    Basic,
}

/// The derivation profile a new project pins (the profile of this release, FR-PRJ-011).
const DERIVATION_PROFILE: &str = "2027.1";

/// The identifier set of the shipped defaults (ADR-0026).
const IDENTIFIER_SET: &str = "EN81346-2:2009";

/// Lends a `&mut dyn IdSource` to a [`V7Generator`] (a symbol draft's new items, [`crate::symbols`]).
pub(crate) struct ByRef<'s>(pub(crate) &'s mut (dyn IdSource + Send));

impl IdSource for ByRef<'_> {
    fn now(&mut self) -> ew_ids::UnixTime {
        self.0.now()
    }

    fn fill(&mut self, buf: &mut [u8]) -> Result<(), ew_ids::EntropyError> {
        self.0.fill(buf)
    }
}

/// The key of the shipped frame of the pages that hold no drawing on a set whose drawn pages take the shipped frame of
/// key `default`: the table of contents, the section dividers and the lists' pages (the company-standard wizard's
/// report blocks). The A4 frame without the grid when `default` is an A4 one, else `default` itself (the A3 frame has
/// no variant without the grid, doc 09 §3.8), so that the lists print on the set's paper as their blocks say.
pub fn plain_frame(default: &str) -> &str {
    if [GRID_FRAME, NOGRID_FRAME].contains(&default) {
        NOGRID_FRAME
    } else {
        default
    }
}

/// The `project.settings.set` of the member `frames` that puts a project's pages on the shipped frames ([`SHIPPED_FORMS`]): the frame
/// of key `default` for drawn pages, the cover frame for title pages, and for the table of contents and the section
/// dividers [`plain_frame`]; `None` when a shipped form does not parse.
pub fn shipped_frames(default: &str) -> Option<SetProjectSettings> {
    let id = |key: &str| {
        SHIPPED_FORMS.iter().find_map(|text| {
            let form: Value = serde_json::from_str(text).ok()?;
            (form.pointer("/meta/key").and_then(Value::as_str) == Some(key))
                .then(|| form.get("id").cloned())?
        })
    };
    let (default, cover, nogrid) = (id(default)?, id(COVER_FRAME)?, id(plain_frame(default))?);
    Some(SetProjectSettings {
        member: "frames".to_owned(),
        value: serde_json::json!({
            "default": default,
            "per_page_type": [
                { "page_type": "title_page", "form": cover },
                { "page_type": "table_of_contents", "form": nogrid },
                { "page_type": "section_divider", "form": nogrid },
            ],
        }),
        copies: Vec::new(),
    })
}

/// The options of a scratch session whose new IDs come from `ids`, a session's one source: what it makes is kept.
fn lent(ids: &crate::SessionIds) -> SessionOptions {
    SessionOptions {
        ids: Some(Box::new(ids.clone())),
        ..SessionOptions::default()
    }
}

/// `model` with the shipped frames embedded and named in its frame defaults ([`shipped_frames`], the frame with the
/// grid for drawn pages), through the commands a template's wizard runs; a new ID comes from `ids`, the new session's.
fn with_shipped_frames(model: Model, ids: &crate::SessionIds) -> Result<Model, OpenError> {
    let refused = |e: CmdError| OpenError::Format(format!("the shipped frames cannot be set: {e}"));
    let copies: Vec<Value> = SHIPPED_FORMS
        .iter()
        .filter_map(|text| serde_json::from_str(text).ok())
        .collect();
    let frames = shipped_frames(GRID_FRAME)
        .ok_or_else(|| OpenError::Format("a shipped frame does not parse".to_owned()))?;
    let mut scratch = Session::new(model, lent(ids));
    for cmd in [&EmbedLibraryCopies { copies } as &dyn DynCommand, &frames] {
        let preview = scratch.preview(cmd).map_err(refused)?;
        scratch.commit(preview).map_err(refused)?;
    }
    Ok(scratch.engine.model().clone())
}

/// The starter's generic stock (doc 07 §2.5 "The workshop stock", §9.2): every starter part of a kind the stock holds
/// (wire, ferrule or lug, marker, gland: [`ew_schema::STOCK_KINDS`]), in the order of those kinds and within a kind by
/// part number in natural order, as stock entries, with the documents that embed them and their closure.
pub(crate) fn generic_stock() -> (Vec<ew_schema::PartRef>, Vec<Value>) {
    let reg = crate::library::Registry::starter_only();
    let library = crate::library::starter_parts_library();
    let mut parts: Vec<ew_schema::LibCopy<ew_schema::Part>> = reg
        .documents(library, ew_schema::Kind::Part)
        .into_iter()
        .filter_map(|d| match d {
            ew_schema::LibDocument::Part(c) if c.item.kind.in_stock() => Some(c),
            _ => None,
        })
        .collect();
    parts.sort_by_cached_key(|c| {
        (
            ew_schema::STOCK_KINDS.iter().position(|k| *k == c.item.kind),
            ew_mltext::natural_key(c.item.part_number.as_str()),
            c.id,
        )
    });
    let mut copies: Vec<Value> = Vec::new();
    let mut seen: Vec<Uuid> = Vec::new();
    for c in &parts {
        let r = ew_schema::LibRef {
            library: c.library_id,
            item: c.item_id,
            version_req: "*".to_owned(),
            extra: Default::default(),
        };
        for doc in reg.closure(&r).unwrap_or_default() {
            let Some(id) = doc.copy_meta().map(|m| m.id) else {
                continue;
            };
            if !seen.contains(&id) {
                seen.push(id);
                copies.extend(serde_json::to_value(&doc).ok());
            }
        }
    }
    let stock = parts.iter().map(|c| ew_schema::PartRef::new(c.id)).collect();
    (stock, copies)
}

/// `model` with the starter's generic stock parts as its workshop stock ([`generic_stock`]), through the
/// command the Workshop stock of Parts runs; a new ID comes from `ids`, the new session's.
fn with_generic_stock(model: Model, ids: &crate::SessionIds) -> Result<Model, OpenError> {
    let refused = |e: CmdError| OpenError::Format(format!("the generic stock cannot be set: {e}"));
    let (stock, copies) = generic_stock();
    let mut scratch = Session::new(model, lent(ids));
    let cmd = SetWorkshopStock {
        stock,
        copies,
        cut_increment: None,
    };
    let preview = scratch.preview(&cmd).map_err(refused)?;
    scratch.commit(preview).map_err(refused)?;
    Ok(scratch.engine.model().clone())
}

/// `model` with the stock `options` keeps for new projects ([`SessionOptions::stock`], its items read from its
/// libraries), else the starter's generic stock ([`with_generic_stock`]); a new ID comes from `ids`, the new session's.
fn with_stock(model: Model, options: &SessionOptions, ids: &crate::SessionIds) -> Result<Model, OpenError> {
    let refused = |e: CmdError| OpenError::Format(format!("the stock for new projects cannot be set: {e}"));
    let mut scratch = Session::new(
        model,
        SessionOptions {
            libraries: options.libraries.clone(),
            ..lent(ids)
        },
    );
    let Some(cmd) = scratch.items_stock_command(&options.stock) else {
        return with_generic_stock(scratch.engine.model().clone(), ids);
    };
    let preview = scratch.preview(&cmd).map_err(refused)?;
    scratch.commit(preview).map_err(refused)?;
    Ok(scratch.engine.model().clone())
}

/// The generic stock's wire parts: each copy with its size and colour. The starter is the program's own, so they are
/// read once.
fn generic_wires() -> &'static [(Id<ew_schema::Part>, ew_schema::WireSection)] {
    static WIRES: std::sync::OnceLock<Vec<(Id<ew_schema::Part>, ew_schema::WireSection)>> =
        std::sync::OnceLock::new();
    WIRES.get_or_init(|| {
        let reg = crate::library::Registry::starter_only();
        (reg.documents(crate::library::starter_parts_library(), ew_schema::Kind::Part)
            .into_iter())
        .filter_map(|d| match d {
            ew_schema::LibDocument::Part(c) => Some((c.id, c.item.sections.wire?)),
            _ => None,
        })
        .collect()
    })
}

/// The sizes in mm² of the wires of the generic stock, the thinnest first, each once.
pub fn generic_wire_sizes() -> Vec<String> {
    let sizes: std::collections::BTreeSet<ew_units::Dec3> =
        generic_wires().iter().map(|(_, w)| w.csa).collect();
    sizes.iter().map(ToString::to_string).collect()
}

/// The finding of the wires without a part (EW-MFG-023) with Add the generic stock as its mend where that adds the
/// part of one of them; else its own, the stock to edit, stays.
pub(crate) fn offer_generic_stock(q: &ew_derive::Q, report: &mut crate::checks::CheckReport) {
    let rule = crate::checks::rules::pot::NO_WIRE_PART.id;
    let Some(finding) = report.findings.iter_mut().find(|f| f.rule == rule) else {
        return;
    };
    let stock = &q.project().settings.workshop.stock;
    let wires = ew_derive::wires_without_part(q);
    let adds = generic_wires().iter().any(|(copy, part)| {
        stock.iter().all(|r| r.copy != *copy)
            && wires.iter().any(|(_, csa, colour)| {
                let size = csa.area_mm2();
                size.is_some_and(|a| ew_schema::Csa::same_area(part.csa, a))
                    && part.colour.as_ref() == Some(colour)
            })
    });
    if adds {
        finding.fix = Some(crate::checks::rules::pot::add_generic_stock());
    }
}

impl Session {
    /// Add the generic stock: the `workshop.stock` command that keeps the project's stock in its order and adds the
    /// starter's generic stock parts it lacks after it ([`generic_stock`]); `None` when it holds them all.
    pub fn add_generic_stock_command(&self) -> Option<SetWorkshopStock> {
        let q = self.query();
        let held: Vec<ew_schema::PartRef> = q.project().settings.workshop.stock.clone();
        let (generic, copies) = generic_stock();
        let added: Vec<ew_schema::PartRef> = generic
            .into_iter()
            .filter(|g| held.iter().all(|h| h.copy != g.copy))
            .collect();
        if added.is_empty() {
            return None;
        }
        let stock: Vec<ew_schema::PartRef> = held.into_iter().chain(added).collect();
        Some(SetWorkshopStock {
            stock,
            copies,
            cut_increment: None,
        })
    }
}

fn kind_of(kind: NewProjectKind) -> ProjectKind {
    match kind {
        NewProjectKind::Schematic => ProjectKind::Schematic,
        NewProjectKind::Basic => ProjectKind::Basic,
    }
}

impl Session {
    /// A session over a new project, not yet in a directory: from the built-in basic project or from a company
    /// basic project directory (module documentation). The project ID is a new UUIDv7 from `options.ids` (the
    /// system clock and entropy when it is `None`). The session holds no store: write it with
    /// [`Session::create`], which marks it saved.
    ///
    /// # Errors
    ///
    /// [`OpenError`] when a basic project directory cannot be read (`Io`, `NotADirectory`, `NoProject`, `Format`)
    /// or its records do not form a model (`Model`).
    pub fn new_project(
        template: ProjectTemplate<'_>,
        kind: NewProjectKind,
        mut options: SessionOptions,
    ) -> Result<Session, OpenError> {
        // The session's one source of new IDs: the project's ID, the scratch sessions' below and the session's own.
        let ids = crate::SessionIds::of(options.ids.take());
        let id: Id<Project> = ids.next();
        options.ids = Some(Box::new(ids.clone()));
        let (project, records, lib, assets) = match template {
            ProjectTemplate::Builtin => {
                let (project, records, lib) = builtin(id, kind);
                (project, records, lib, Vec::new())
            }
            ProjectTemplate::Directory(dir) | ProjectTemplate::DirectoryWithoutPages(dir) => {
                from_directory(dir, id, kind)?
            }
        };
        // A new project is created on the session's date (a basic project's own date is not this project's).
        let mut project = project;
        // Whether its pages print wire numbers is its own choice, never the basic project's: only copied pages keep it.
        let wire_numbers = match (options.wire_numbers, template) {
            (Some(on), _) => Some(on),
            (None, ProjectTemplate::Directory(_)) => None,
            (None, _) => Some(false),
        };
        if let Some(on) = wire_numbers {
            let drawing = project
                .settings
                .extra
                .entry("drawing".to_owned())
                .or_insert_with(|| serde_json::json!({}));
            if let Some(d) = drawing.as_object_mut() {
                if on {
                    d.insert("wire_numbers".into(), serde_json::Value::Bool(true));
                } else {
                    d.remove("wire_numbers");
                }
            }
            if drawing.as_object().is_some_and(serde_json::Map::is_empty) {
                project.settings.extra.remove("drawing");
            }
        }
        if let Some(today) = options.today {
            project.master.created = Some(today);
        }
        options.job.write(&mut project);
        if options.decimal_comma && matches!(template, ProjectTemplate::Builtin) {
            project.settings.formatting.decimal_separator = Some(ew_schema::DecimalSeparator::Comma);
        }
        project
            .settings
            .fluid
            .line_tags
            .get_or_insert(ew_schema::LineTagScheme::PageCounter);
        let mut model = Model::from_records(project, records, lib).map_err(|error| OpenError::Model {
            error,
            findings: Vec::new(),
        })?;
        // The basic project's assets (its company logo) come along unchanged: they are named by content.
        for asset in assets {
            model.put_asset(asset);
        }
        if let (ProjectTemplate::Builtin, NewProjectKind::Schematic) = (template, kind) {
            model = with_shipped_frames(model, &ids)?;
        }
        // A project or a basic project made from the built-in one starts with the stock kept for new projects, else the
        // generic stock; one made from a basic project directory keeps that project's.
        if let ProjectTemplate::Builtin = template {
            model = with_stock(model, &options, &ids)?;
        }
        if let ProjectTemplate::DirectoryWithoutPages(_) = template {
            let refused =
                |e: CmdError| OpenError::Format(format!("the pages of the template cannot be left out: {e}"));
            // The first page's ID comes from the session's own source, so that one script makes one project.
            let mut scratch = Session::new(model, lent(&ids));
            // The page takes the type of the template's first page: a company standard's title page stays one.
            let kind = {
                let q = scratch.query();
                let pages = q.pages();
                pages
                    .ids()
                    .filter_map(|id| pages.get(id))
                    .min_by_key(|p| p.folio.number)
                    .map(|p| p.kind.clone())
                    .unwrap_or(PageType::MultiLine)
            };
            omit(&mut scratch, true, true).map_err(refused)?;
            let page = CreatePage {
                number: Some(1),
                kind,
                ..CreatePage::default()
            };
            scratch.execute(&page).map_err(refused)?;
            model = scratch.engine.model().clone();
        }
        Ok(Session::new(model, options))
    }

    /// A session over the libraries of `options` alone, no project open (Parts from the start page, doc 07 §5.8): its
    /// project is empty, held in memory only and never written; a part is read from the libraries and a new one saved
    /// into My parts ([`Session::new_part_in_my_parts`]). Its language is `language`, the window's, where given: a text
    /// of several languages (a part's description) reads in it as a project's reads in the project's.
    pub fn libraries_only(mut options: SessionOptions, language: Option<ew_mltext::LangTag>) -> Session {
        let ids = crate::SessionIds::of(options.ids.take());
        let (mut project, _, _) = builtin(ids.next(), NewProjectKind::Schematic);
        project.languages = language.map(|source| ew_schema::ProjectLanguages {
            source,
            translations: ew_schema::Set::default(),
            extra: ew_schema::Extra::new(),
        });
        options.ids = Some(Box::new(ids));
        let model = Model::from_records(project, [], [])
            .unwrap_or_else(|_| unreachable!("a project record without records is a model"));
        Session::new(model, options)
    }

    /// Save as basic project (FR-MAC-011): writes the session's model into `dir` (a directory without a
    /// project) as a new project of kind [`NewProjectKind::Basic`] under a new project ID (from the session's source of
    /// new IDs, [`Session::ids`]) and new record IDs, as [`Session::new_project`] copies a directory. Schemes, profiles, frames and
    /// forms, sections, structure, report blocks and library copies are kept; `omit_pages` leaves out every page
    /// (and what the pages own), `omit_devices` every device, function, representation and connection, the
    /// junctions, conductors and bonds of the wiring, and the panel layout's placements and enclosures (with their
    /// surfaces and carriers; the layout spaces stay with the structure). The omission runs `edit.delete` on a scratch session over a
    /// copy of the model, so the delete policies decide what goes along (a report block embedded in a page goes
    /// with the page; a block that lists omitted devices, such as the terminal diagram of one strip, stays and
    /// loses them from its list); the session itself, its history and its project directory are not touched. The
    /// new project records no `basic_project`.
    ///
    /// # Errors
    ///
    /// [`SaveAsBasicError::Omit`] when the delete is refused (a forbid link); [`SaveAsBasicError::Write`] when
    /// `dir` holds a project, the lock is held or the write fails.
    pub fn save_as_basic(
        &self,
        dir: &Path,
        omit_pages: bool,
        omit_devices: bool,
        store: StoreOptions,
    ) -> Result<(), SaveAsBasicError> {
        let mut scratch = Session::new(self.engine.model().clone(), lent(&self.ids));
        omit(&mut scratch, omit_pages, omit_devices).map_err(SaveAsBasicError::Omit)?;
        // The scratch model as files in memory, read back as a template: the copy of a directory, exactly.
        let mem = Arc::new(MemVfs::new(DirSync::Implicit));
        let mut in_memory = store.clone();
        in_memory.vfs = mem.clone();
        in_memory.state_dir = None;
        let root = Path::new("/basic.ew");
        Store::create(root, scratch.engine.model(), in_memory)
            .map_err(SaveAsBasicError::Write)?
            .close();
        let (template, _) = read_records_in_memory(&mem.files(root)).map_err(SaveAsBasicError::Write)?;
        let (mut project, records, lib, assets) =
            copy_template(template, self.ids.next(), NewProjectKind::Basic)
                .map_err(SaveAsBasicError::Write)?;
        project.basic_project = None;
        let mut model = Model::from_records(project, records, lib).map_err(|error| {
            SaveAsBasicError::Write(OpenError::Model {
                error,
                findings: Vec::new(),
            })
        })?;
        for asset in assets {
            model.put_asset(asset);
        }
        Store::create(dir, &model, store)
            .map_err(SaveAsBasicError::Write)?
            .close();
        Ok(())
    }
}

/// Leaves out of `scratch` every page (and what the pages own) when `omit_pages`, and every device, function,
/// representation and connection, the junctions, conductors and bonds of the wiring and the panel layout's placements
/// and enclosures when `omit_devices` ([`Session::save_as_basic`]), through `edit.delete`, so the delete policies
/// decide what goes along.
fn omit(scratch: &mut Session, omit_pages: bool, omit_devices: bool) -> Result<(), CmdError> {
    if omit_devices {
        // The panel layout goes with the devices: the placements, then the enclosures with their
        // surfaces and carriers (an enclosure keeps its device, `enclosure.device` forbid); the layout spaces
        // belong to the kept structure and stay.
        let (placements, enclosures) = {
            let q = scratch.query();
            (
                q.table::<ew_schema::Placement>().ids().collect::<Vec<_>>(),
                q.table::<ew_schema::Enclosure>().ids().collect::<Vec<_>>(),
            )
        };
        let layout: Vec<Box<dyn DynCommand>> = placements
            .into_iter()
            .map(|placement| Box::new(RemovePlacement { placement }) as Box<dyn DynCommand>)
            .chain(
                enclosures
                    .into_iter()
                    .map(|enclosure| Box::new(DeleteEnclosure { enclosure }) as Box<dyn DynCommand>),
            )
            .collect();
        for cmd in &layout {
            match scratch.execute(&**cmd) {
                Err(CmdError::NeedsPreview { .. }) => {
                    let preview = scratch.preview(&**cmd)?;
                    scratch.commit(preview)?;
                }
                other => {
                    other?;
                }
            }
        }
    }
    let targets: Vec<TargetRef> = {
        let q = scratch.query();
        let mut targets = Vec::new();
        let mut add = |kind: KindName, ids: Vec<Uuid>| {
            targets.extend(ids.into_iter().map(|id| TargetRef {
                kind,
                id: Id::from_uuid(id),
            }));
        };
        if omit_devices {
            add(KindName::Device, q.devices().ids().map(|i| i.as_uuid()).collect());
            add(
                KindName::Function,
                q.functions().ids().map(|i| i.as_uuid()).collect(),
            );
            add(
                KindName::Representation,
                q.reps().ids().map(|i| i.as_uuid()).collect(),
            );
            add(
                KindName::Connection,
                q.connections().ids().map(|i| i.as_uuid()).collect(),
            );
            add(
                KindName::Junction,
                q.junctions().ids().map(|i| i.as_uuid()).collect(),
            );
            add(
                KindName::Conductor,
                q.conductors().ids().map(|i| i.as_uuid()).collect(),
            );
            add(KindName::Bond, q.bonds().ids().map(|i| i.as_uuid()).collect());
        }
        if omit_pages {
            add(KindName::Page, q.pages().ids().map(|i| i.as_uuid()).collect());
        }
        targets
    };
    if !targets.is_empty() {
        let delete = DeleteSelection { targets };
        let preview = scratch.preview(&delete)?;
        scratch.commit(preview)?;
    }
    Ok(())
}

/// Why [`Session::save_as_basic`] wrote nothing.
#[derive(Debug)]
pub enum SaveAsBasicError {
    /// The pages or devices to leave out cannot be deleted (a forbid link).
    Omit(CmdError),
    /// The basic project cannot be written (or the copy cannot be read back).
    Write(OpenError),
}

impl std::fmt::Display for SaveAsBasicError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SaveAsBasicError::Omit(e) => write!(f, "the pages or devices cannot be left out: {e}"),
            SaveAsBasicError::Write(e) => write!(f, "the basic project cannot be written: {e}"),
        }
    }
}

impl std::error::Error for SaveAsBasicError {}

/// The built-in basic project: the record with the shipped defaults and the empty first page.
fn builtin(id: Id<Project>, kind: NewProjectKind) -> (Project, Vec<Record>, Vec<ew_schema::LibDocument>) {
    let project = Project {
        id,
        v: 1,
        master: ew_schema::MasterData::default(),
        parties: Vec::new(),
        supply: None,
        control_voltage: None,
        rated_consumption: None,
        settings: ProjectSettings {
            identifier_set: IDENTIFIER_SET.parse().ok(),
            // ADR-0032 decision 3: `cp.small` and `marker` at 7 QET px (1.32 mm cap height, above EW-CORE-061's
            // minimum); a company basic project is copied as it is.
            text_styles: ew_schema::new_project_text_styles(),
            ..ProjectSettings::default()
        },
        languages: None,
        derivation_profile: DERIVATION_PROFILE
            .parse()
            .unwrap_or_else(|_| unreachable!("the profile name is an identifier")),
        kind: kind_of(kind),
        source_ref: None,
        user_prop_defs: Vec::new(),
        user_props: Vec::new(),
        basic_project: None,
        extra: Extra::new(),
    };
    let page = Page {
        id: v5::imported_id(id.as_uuid(), "ew.builtin.page.1"),
        v: 1,
        folio: Folio {
            section: None,
            number: 1,
            label: None,
            extra: Extra::new(),
        },
        kind: PageType::MultiLine,
        structure: StructureAssignment::default(),
        form: None,
        title: MlText::default(),
        description_override: None,
        scale: ew_schema::Scale::default(),
        grid: Grid::QET_10PX,
        user_props: Vec::new(),
        source_ref: None,
        extra: Extra::new(),
    };
    (project, vec![Record::Page(page)], Vec::new())
}

/// The project directory's files below `root`, as the format's listing: project-relative paths with `/`.
fn list_files(root: &Path) -> Result<BTreeMap<String, EntryKind>, OpenError> {
    fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, EntryKind>) -> Result<(), OpenError> {
        let io = |path: &Path, error| OpenError::Io {
            path: path.to_path_buf(),
            error,
        };
        for entry in std::fs::read_dir(dir).map_err(|e| io(dir, e))? {
            let entry = entry.map_err(|e| io(dir, e))?;
            let path = entry.path();
            let kind = entry.file_type().map_err(|e| io(&path, e))?;
            let Ok(rel) = path.strip_prefix(root) else {
                continue;
            };
            let name = rel
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/");
            if kind.is_dir() {
                out.insert(name, EntryKind::Dir);
                walk(root, &path, out)?;
            } else if kind.is_file() {
                out.insert(name, EntryKind::File);
            } else if kind.is_symlink() {
                out.insert(name, EntryKind::Link);
            } else {
                out.insert(name, EntryKind::Other);
            }
        }
        Ok(())
    }
    if !root.is_dir() {
        return Err(OpenError::NotADirectory(root.to_path_buf()));
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out)?;
    Ok(out)
}

/// The records, library documents and assets of a basic project directory.
type Template = (Project, Vec<Record>, Vec<ew_schema::LibDocument>, Vec<Asset>);

/// Reads the typed records of a project directory without opening a store: no lock, no journal. A directory whose
/// files the format reader could not read in full is an error, not a partial template. Its assets are the asset
/// files whose bytes match their name and sniff as the format of their extension (doc 05 §13.3). Also returns the
/// manifest's generation (0 without a usable manifest).
fn read_records(dir: &Path) -> Result<(Template, u64), OpenError> {
    let limits = Limits::default();
    let listing = list_files(dir)?;
    let manifest_path = dir.join("manifest.json");
    let manifest = match std::fs::read(&manifest_path) {
        Ok(bytes) => Manifest::parse(&bytes, &limits).ok(),
        Err(_) => None,
    };
    let plan = ew_format::plan(manifest.as_ref(), &listing, &limits);
    let mut files = BTreeMap::new();
    for path in plan.read {
        let full: PathBuf = dir.join(path.as_str());
        let bytes = std::fs::read(&full).map_err(|error| OpenError::Io { path: full, error })?;
        files.insert(path, bytes);
    }
    load_template(manifest.as_ref(), &files, plan.findings, &limits)
}

/// Reads the typed records of a project held in memory: `all` maps project-relative paths to their bytes (what
/// [`ew_store::mem::MemVfs::files`] gives after a [`Store::create`]).
fn read_records_in_memory(all: &BTreeMap<String, Vec<u8>>) -> Result<(Template, u64), OpenError> {
    let limits = Limits::default();
    let manifest = all
        .get("manifest.json")
        .and_then(|bytes| Manifest::parse(bytes, &limits).ok());
    let listing: BTreeMap<String, EntryKind> = all.keys().map(|k| (k.clone(), EntryKind::File)).collect();
    let plan = ew_format::plan(manifest.as_ref(), &listing, &limits);
    let mut files = BTreeMap::new();
    for path in plan.read {
        let Some(bytes) = all.get(path.as_str()) else {
            return Err(OpenError::Format(format!(
                "the file {} of the basic project is missing",
                path.as_str()
            )));
        };
        files.insert(path, bytes.clone());
    }
    load_template(manifest.as_ref(), &files, plan.findings, &limits)
}

/// The template of the files a read plan named, and the manifest's generation.
fn load_template(
    manifest: Option<&Manifest>,
    files: &BTreeMap<ew_format::FilePath, Vec<u8>>,
    mut findings: Vec<ew_format::Finding>,
    limits: &Limits,
) -> Result<(Template, u64), OpenError> {
    let loaded = ew_format::load(manifest, files, limits);
    let unreadable = loaded.read_only;
    findings.extend(loaded.findings);
    if unreadable || findings.iter().any(|f| f.kind.forces_read_only()) {
        let first = findings
            .iter()
            .find(|f| f.kind.forces_read_only())
            .map_or_else(String::new, |f| format!(": {}", f.message));
        return Err(OpenError::Format(format!(
            "the basic project has files that cannot be read in full{first}"
        )));
    }
    let Some(project) = loaded.project else {
        return Err(OpenError::NoProject(findings));
    };
    let assets = loaded
        .opaque
        .iter()
        .filter_map(|(path, hash)| template_asset(path.as_str(), hash, files.get(path)?))
        .collect();
    let generation = manifest.map_or(0, |m| m.generation);
    Ok(((project, loaded.records, loaded.lib, assets), generation))
}

/// The asset of the file `path` with `bytes` hashing to `hash`, when it is an asset file of a known format whose name
/// is its hash.
fn template_asset(path: &str, hash: &[u8; 32], bytes: &[u8]) -> Option<Asset> {
    let ew_format::PathClass::Opaque(ew_format::OpaqueKind::Asset { sha256 }) = ew_format::classify(path)
    else {
        return None;
    };
    let format = AssetFormat::from_ext(path.rsplit_once('.')?.1)?;
    let (sniffed, size) = ew_schema::sniff(bytes).ok()?;
    (sha256 == *hash && sniffed == format).then(|| {
        Asset::new(
            AssetRef {
                sha256: ew_schema::Sha256(*hash),
                format,
                size,
            },
            bytes,
        )
    })
}

/// The most unsorted sets one record may need put in order again.
const MAX_SORTS: usize = 64;

/// Reads `value` back as a record. A set of IDs that the replacement left out of order (a set is sorted by its
/// elements' JSON text, doc 05 section 3.2) is put in order where the typed reader says so, and nowhere else:
/// an ordered list (the arms of a junction, the functions of a representation) keeps its order.
fn read_back(mut value: Value) -> Result<Record, OpenError> {
    let cannot =
        |why: String| OpenError::Format(format!("a record of the basic project cannot be copied: {why}"));
    for _ in 0..MAX_SORTS {
        match Record::from_value(value.clone()) {
            Ok(record) => return Ok(record),
            Err(SchemaError::UnsortedList { path }) => {
                let parent = path.rsplit_once('/').map_or("", |(parent, _)| parent);
                let Some(Value::Array(items)) = value.pointer_mut(parent) else {
                    return Err(cannot(format!("{path} is not in a list")));
                };
                let before = items.clone();
                items.sort_by_key(|i| i.to_string());
                if *items == before {
                    return Err(cannot(format!(
                        "the list at \"{parent}\" is not a set that sorting orders"
                    )));
                }
            }
            Err(e) => return Err(cannot(e.to_string())),
        }
    }
    Err(cannot("too many lists out of order".to_owned()))
}

/// Copies a basic project directory into a new project: new project ID, new record IDs, the requested kind, and
/// `basic_project` naming the directory's project and its manifest generation.
fn from_directory(dir: &Path, new_id: Id<Project>, kind: NewProjectKind) -> Result<Template, OpenError> {
    let (template, generation) = read_records(dir)?;
    let basic = template.0.id.cast();
    let (mut project, records, lib, assets) = copy_template(template, new_id, kind)?;
    project.basic_project = Some(BasicProjectRef {
        id: basic,
        generation,
        extra: Extra::new(),
    });
    Ok((project, records, lib, assets))
}

/// Copies a template under a new project ID: new record IDs (module documentation) and the requested kind.
fn copy_template(
    template: Template,
    new_id: Id<Project>,
    kind: NewProjectKind,
) -> Result<Template, OpenError> {
    let (project, records, lib, assets) = template;
    let json = |r: &Record| {
        serde_json::to_value(r)
            .map_err(|e| OpenError::Format(format!("a record of the basic project cannot be copied: {e}")))
    };
    // The record IDs to replace: the instantiated records. Library copies and the project itself are not among
    // them (the project record gets `new_id`).
    let mut map: BTreeMap<Uuid, Uuid> = BTreeMap::new();
    let values = records.iter().map(json).collect::<Result<Vec<Value>, _>>()?;
    let id_of = |v: &Value| {
        v.get("id")
            .and_then(Value::as_str)
            .and_then(|s| Uuid::parse_str(s).ok())
    };
    // A PLC channel's ID is derived from its module's, `v5(module, "channel", number)` (ADR-0004 amendment 2), and a
    // stored way's from its wire's, `v5(wire, "route")` (doc 12-3d §8.5). Of two channels of one module and number, or
    // two ways of one wire, one keeps the derived ID and the other is copied like any record, so the copy never holds
    // two records of one ID (EW-CORE-008 names the second channel).
    let derived = v5::derived_keepers(values.iter().zip(&records).filter_map(|(v, record)| {
        let id = id_of(v)?;
        match record {
            Record::Channel(c) => Some((
                id,
                (c.module.as_uuid(), Some(c.number)),
                v5::plc_channel_id::<(), ()>(Id::from_uuid(c.module.as_uuid()), c.number).as_uuid(),
            )),
            Record::CommittedRoute(r) => Some((
                id,
                (r.wire.as_uuid(), None),
                v5::route_id::<(), ()>(Id::from_uuid(r.wire.as_uuid())).as_uuid(),
            )),
            _ => None,
        }
    }));
    // The new IDs keep the order of the old ones (module documentation): the set of `v5(new project, old ID)`, handed
    // out in the old IDs' order.
    let olds: std::collections::BTreeSet<Uuid> = values
        .iter()
        .filter_map(id_of)
        .filter(|id| !derived.contains(id))
        .collect();
    let news: Vec<Uuid> = olds
        .iter()
        .map(|old| v5::imported_id::<()>(new_id.as_uuid(), &old.hyphenated().to_string()).as_uuid())
        .collect();
    map.extend(v5::in_order(olds, news));
    for (v, record) in values.iter().zip(&records) {
        let Some(old) = id_of(v).filter(|id| derived.contains(id)) else {
            continue;
        };
        let new: Option<Id<()>> = match record {
            Record::Channel(c) => map
                .get(&c.module.as_uuid())
                .map(|&module| v5::plc_channel_id(Id::<()>::from_uuid(module), c.number)),
            Record::CommittedRoute(r) => map
                .get(&r.wire.as_uuid())
                .map(|&wire| v5::route_id(Id::<()>::from_uuid(wire))),
            _ => None,
        };
        if let Some(new) = new {
            map.insert(old, new.as_uuid());
        }
    }
    let mut out = Vec::with_capacity(values.len());
    for mut v in values {
        remap(&mut v, &map);
        out.push(read_back(v)?);
    }
    // The project record: new identity and kind; references to old record IDs follow the map.
    let mut pv = json(&Record::Project(project))?;
    remap(&mut pv, &map);
    let Record::Project(mut project) = read_back(pv)? else {
        return Err(OpenError::Format(
            "the project record of the basic project cannot be copied".to_owned(),
        ));
    };
    project.id = new_id;
    project.kind = kind_of(kind);
    Ok((project, out, lib, assets))
}

/// Replaces every string (and object key) that is a mapped UUID. Arrays keep their order.
fn remap(v: &mut Value, map: &BTreeMap<Uuid, Uuid>) {
    let swap = |s: &str| -> Option<String> {
        Uuid::parse_str(s)
            .ok()
            .and_then(|u| map.get(&u))
            .map(|n| n.hyphenated().to_string())
    };
    match v {
        Value::String(s) => {
            if let Some(n) = swap(s) {
                *s = n;
            }
        }
        Value::Array(items) => items.iter_mut().for_each(|i| remap(i, map)),
        Value::Object(obj) => {
            let keys: Vec<String> = obj.keys().cloned().collect();
            for key in keys {
                if let Some(mut value) = obj.remove(&key) {
                    remap(&mut value, map);
                    obj.insert(swap(&key).unwrap_or(key), value);
                }
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const A: &str = "0190a000-0000-7000-8000-00000000000a";
    const B: &str = "0190a000-0000-7000-8000-00000000000b";
    const C: &str = "0190a000-0000-7000-8000-00000000000c";
    const D: &str = "0190a000-0000-7000-8000-00000000000d";

    /// A report block whose include and exclude sets are given in the order the remap left them.
    fn block(include: &[&str], exclude: &[&str]) -> Value {
        json!({
            "$k": "report_block",
            "id": "0190a000-0000-7000-8000-0000000000b1",
            "source": {"kind": "toc"},
            "manual": {"include": include, "exclude": exclude},
            // an ordered list beside the sets: its order is data, and it is not sorted
            "sort": [{"key": "zeta"}, {"key": "alpha"}, {"key": "mid"}],
            "form": "0190a000-0000-7000-8000-0000000000f1",
        })
    }

    /// A set of IDs that the remap left unsorted (a report block's include and exclude lists) is put in
    /// order at the typed reader's JSON pointer, while an ordered list beside it keeps its order.
    #[test]
    fn read_back_sorts_an_unsorted_id_set_and_keeps_ordered_lists() {
        let value = block(&[C, A, B], &[D, B]);
        // the reader refuses the value as it is: this is the branch under test
        let Err(SchemaError::UnsortedList { path }) = Record::from_value(value.clone()) else {
            panic!("the include list is out of order for the strict reader");
        };
        // the reader names the second element of whichever set it reads first
        assert!(
            ["/manual/include/1", "/manual/exclude/1"].contains(&path.as_str()),
            "{path}"
        );

        let Record::ReportBlock(b) = read_back(value).expect("read back") else {
            panic!("a report block");
        };
        let ids = |set: &ew_schema::Set<ew_schema::AnyId>| -> Vec<String> {
            set.as_slice()
                .iter()
                .map(|id| id.as_uuid().hyphenated().to_string())
                .collect()
        };
        assert_eq!(ids(&b.manual.include), [A, B, C], "the include set is sorted");
        assert_eq!(ids(&b.manual.exclude), [B, D], "the exclude set is sorted too");
        let keys: Vec<&str> = b.sort.iter().map(|k| k.key.as_str()).collect();
        assert_eq!(keys, ["zeta", "alpha", "mid"], "the ordered list keeps its order");
    }

    /// A record whose sets are in order is read as it is, and a value the reader refuses for another reason is
    /// an error that names the copy, not a panic.
    #[test]
    fn read_back_leaves_a_sorted_record_alone_and_reports_other_errors() {
        let Record::ReportBlock(b) = read_back(block(&[A, B], &[])).expect("read back") else {
            panic!("a report block");
        };
        assert_eq!(b.manual.include.as_slice().len(), 2);
        let err = read_back(json!({"$k": "report_block", "id": "not an id"})).expect_err("a bad record");
        assert!(err.to_string().contains("cannot be copied"), "{err}");
    }
}
