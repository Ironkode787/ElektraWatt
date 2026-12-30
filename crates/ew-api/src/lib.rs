// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The `Session` facade shared by every front-end.
//!
//! v0 is the editing facade of ARCH §5.1: [`Session`] owns one project model and hands commands
//! to the commit pipeline of `ew-commands` ([`ew_commands::Engine`]): `execute` for interactive commands,
//! `preview` and `commit` for bulk ones, `undo`, `redo`, the history and the change feed. Front-ends set
//! the origin of their transactions; the exposure check, the normalisers and validation live in
//! `ew-commands`, so no front-end can bypass them.
//!
//! **Persistence**. [`Session::open`] opens a project directory through `ew-store` (lock,
//! roll-forward, verification, integrity findings, leftover journal); [`Session::create`] writes the
//! session's model as a new project. With a store attached, every committed transaction (execute, commit,
//! undo, redo) is journalled as its field-level diff (doc 05 §8.1), its touched keys join the dirty set,
//! and [`Session::save`] writes only the files of that set (doc 05 §5). [`Session::close`] is the clean
//! close; dropping a session releases the lock and keeps the journal for recovery.
//!
//! **Command logs** (doc 17 §3.5). [`Session::run_script`] replays a parsed [`CmdLog`] (`.ewcmd`, JSON Lines):
//! one transaction per line with origin [`Origin::CmdLog`], so one [`Session::undo`] takes back one line.
//!
//! **Page output** ([`output`]). [`Session::export_pdf`] and [`Session::export_svg`] run the export job: the
//! page views and one memoised `page_display_list` family per layer through the session's memo store, the page
//! phase on `ew_export::par_map`, then the PDF or SVG writer with the bundled fonts.
//!
//! The PDF export also runs as a job ([`Session::export_job`]): a snapshot with a cold `Q` on a
//! thread of [`ew_jobs`], with progress and cooperative cancel.
//!
//! **What only the window shows and edits** ([`window`]): the clipboard, find and replace, the history rows, the
//! cable-core swap and the PLC drop. [`output`] holds what both front ends reach, the property sheet and the
//! navigators included, because the command line's table export and import go through them; it never names
//! [`window`].
//!
//! **The release gate and the sign-off**. [`Session::release_gate`] runs the gate on the saved
//! generation with its content digest; [`Session::approve`] records the checker's sign-off (`revision.approve`, which
//! only it submits).
//!
//! **The release and the as-built archive**. [`Session::release`] runs the six steps of doc 05 §14.1
//! (gate, freeze, git commit, archive, tag, stamp) atomically; [`Session::incomplete_release`] finds the archive a
//! crashed release left, which [`Session::complete_release`] or [`Session::discard_incomplete_release`] settles.
//!
//! Not in v0: the memo snapshot in [`World`] and the job pool for previews, rule registration,
//! the save on a writer thread, and the undo history of a recovered session (FR-COL-028: a recovered
//! session opens dirty with an empty history).
//!
//! # Example
//!
//! ```
//! use ew_api::commands::CreatePage;
//! use ew_api::{Session, SessionOptions};
//!
//! let project = serde_json::from_str(
//!     r#"{"id":"7f0c2a91-5d3e-7b48-9a61-0e2f4c8d1b37","derivation_profile":"2027.1"}"#,
//! )
//! .unwrap();
//! let mut session = Session::from_records(project, [], [], SessionOptions::default()).unwrap();
//!
//! let cmd = CreatePage { number: Some(1), ..CreatePage::default() };
//! let receipt = session.execute(&cmd).unwrap();
//! assert_eq!(receipt.rev, session.world().rev);
//! assert!(session.is_dirty());
//!
//! session.undo(&ew_api::Origin::Gui).unwrap();
//! assert!(!session.is_dirty());
//! ```
//!
//! # Texts
//!
//! What the session refuses or names beyond the commands is a [`Text`] of this crate's text files
//! (`texts/<language>/<area>.ftl`, architecture §18), and a key it hands the window is checked as well. Code names a
//! key with `text!` or `key!`, checked when the code is built:
//!
//! ```
//! assert_eq!(ew_api::key!("table-no-record"), "table-no-record");
//! let refused = ew_api::text!("refusal-update-copies-save", "the disk is full");
//! assert_eq!(refused.english(), "the update could not be written: the disk is full");
//! ```
//!
//! A key the files lack fails the build:
//!
//! ```compile_fail
//! let _ = ew_api::text!("refusal-update-copies-saev", "the disk is full");
//! ```
//!
//! ```compile_fail
//! let _ = ew_api::key!("table-no-recrod");
//! ```
//!
//! A front end builds a command as its struct in [`commands`] and names it by the `Command` trait there:
//!
//! ```
//! use ew_api::commands::{Command as _, SetFields};
//! assert_eq!(SetFields::NAME, "fields.set");
//! ```
//!
//! A command of exposure `Internal` (`external.apply`, which only the session submits) has no path here:
//!
//! ```compile_fail
//! let _ = ew_api::commands::ApplyExternal::default();
//! ```
//!
//! Nor has `import.apply`, which the session builds from an import batch and submits from the origin `import`:
//!
//! ```compile_fail
//! let _ = ew_api::import::apply_command;
//! ```

#![forbid(unsafe_code)]

// `TEXTS`, `text_english`, `text!` and `key!`, before the modules that name a key.
ew_l10n::texts!(crate);

// The CSV and XLSX parts import with its column maps.
pub mod catalog;
// The JSON results of the `ew` subcommands and their published schemas.
pub mod cli_results;
mod cmdlog;
// DXF and DWG import and underlays.
pub mod dxf;
pub mod eplan;
// What an imported element is.
pub mod element_function;
mod external_change;
pub mod fmt;
pub mod geometry;
pub mod import;
mod library_ops;
mod macros;
pub mod migration;
mod new_project;
pub mod output;
// A copy of pages for a second installation (doc 06 §3.6).
mod document_pages;
mod page_copy;
pub mod part_box;
mod part_cable;
mod part_documents;
pub use document_pages::{PagePixels, document_page, document_pages, page_is_drawn, page_pixels};
pub use part_documents::{
    AddDocumentError, DocumentFileRow, DocumentRow, DocumentTarget, document_kinds, web_address_refusal,
};
mod part_editor;
mod part_pneumatic;
mod part_rows;
pub mod part_store;
mod part_terminal;
pub mod stock;
pub use part_rows::{DraftRow, DraftTable, HOLE_KIND, HOLE_SIZE, kinds_named, unit_of};
mod part_new;
mod part_offers;
pub mod part_pieces;
mod part_plc;
pub mod part_replace;
pub mod parts;
pub mod parts_many;
pub mod parts_set;
pub mod piece_symbols;
pub mod plc_exchange;
pub mod plugs;
pub mod qet_collection;
pub mod symbols;
pub mod window;
// The public queries of `ew query` and `--explain`.
pub mod queries;
// The release gate and the sign-off.
mod release;
// The atomic release and the as-built archive.
mod release_run;
// The rework list between a release and now.
mod rework;
// The label files.
mod labels;
// The package for the workshop.
mod package;
// Route on a panel page: the card of a cabinet's plan (doc 12 §12.5).
pub mod cabinet_route;
// The router the canvas tools call.
pub mod routing;
// `.ewz` opened read-only and the export of the saved generation.
mod transport;
// The tube workshop's offers: the Tube tool's tubes, a tube end's fittings, Propose fittings….
pub mod tubes;
pub mod verify;

use std::collections::BTreeSet;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

use ew_derive::{PageOrder, Q, ReportPagesProvider, short_tag};
use ew_memo::Oracle;
use ew_model::{AnyKey, Model, ModelError, PreventHook};
use ew_schema::{LibDocument, Project, Record};
use ew_store::{Changes, LockState, SaveReport, Store};

pub use cmdlog::{CmdLog, CmdLogError, SCHEMA as CMDLOG_SCHEMA};
/// The commands a caller outside the session may build, their parameter types and the `Command` trait: the form in
/// which the program builds a command (`AnyCommand::of(&commands::SetFields { … })`) and reads a kept one back
/// (`AnyCommand::parse::<commands::SetFields>()`). The `Internal` commands are not among them. It holds what
/// `ew-commands` itself defines: a member type of the schema (`Counting`, `IpDirection`, `Discipline`, `ColourSpec`,
/// `PartUse`, `LevelSpec`) has its one path in [`symbols::schema`].
pub use ew_commands::commands::outside as commands;
pub use ew_commands::commands::{
    BULK_ABOVE, ChangeClass, FieldChange, FluidRefusal, JoinWay, MAX_AXIS, MAX_FIRST, MIN_CELL,
    classify_update, left_worse, lost_work, next_in_series, parts_no_room,
};
/// The air values of a project that sets none (doc 11 §5.7 rule 14), in per cent: the leakage allowance and the load
/// share warned above, which Fluid settings… shows in its empty fields.
pub use ew_derive::air::{LEAKAGE as AIR_LEAKAGE, LOAD_WARNING as AIR_LOAD_WARNING};
/// The first free folio number after another inside a section's range, as the commands find a new page's; the numbers
/// of new pages made one after another, as a card's further pages and a valve terminal's parts take them.
pub use ew_derive::{folio_in_section, free_folios};
/// The headings the window offers the list kinds under, in their order.
pub use ew_reports::KindGroup as ReportKindGroup;
/// The name of a list kind and the words it is searched for by, in a shipped language: the window offers the kinds
/// by them; and the sentence of what gives a list of the kind its rows, the kind's hint, which an empty list's page
/// shows after "No rows yet."; and the heading the window offers a kind under.
pub use ew_reports::words::{
    fills_in as report_fills, kind_group as report_kind_group, kind_name as report_kind_name,
    kind_names as report_kind_names, kind_search_words,
};
pub use library_ops::{
    ApiError, AssignMode, CopyState, CpMap, UpdatePlan, VersionConflict, copies_updated, unreadable_profiles,
    updated_copies,
};
pub use macros::{InsertAt, MacroConflict, MacroError, MacroScope, MacroSpec, MacroValues, SavedMacro};
pub use page_copy::{CopyFolios, KeptNode, PageCopyPlan, PageCopySpec};
pub use part_cable::{CABLE_MARKINGS, CABLE_MEMBERS, CableRows, CoreRow, TickAndUnit};
pub use part_editor::{
    BusRow, DraftMessage, MAX_PORTS, OwnSymbolGap, PartDraftError, PartSheet, PinChange, RedrawnBox,
    RedrawnSymbol, bus_members, bus_words, identity_fields, mount_words, part_kind_plural, part_kinds,
    role_words,
};
pub use part_new::{NewPart, RemovedPart};
pub use part_offers::{Fit, OfferMisfit, OfferView, PartOffer, PartOfferQuery, PartPick, PartTarget};
pub use part_plc::{MAX_CHANNELS, PLC_MEMBERS, PlcRows, channel_kind_words, plc_role_words};

/// The reference of an image file as the asset store makes it ([`sniff_asset`] and the SHA-256 of the bytes): what a
/// front-end reads from a file the user picked or dropped before it asks `item.place` to store it.
/// It is a gate that brings an image in, so it applies the pixel limit ([`ew_schema::pixel_limit`]).
///
/// # Errors
///
/// The [`AssetError`] of bytes that are no SVG, PNG or JPEG file, or exceed a limit.
pub fn asset_ref_of(bytes: &[u8]) -> Result<AssetRef, AssetError> {
    use sha2::Digest;
    let (format, size) = ew_schema::sniff(bytes)?;
    ew_schema::pixel_limit(format, size)?;
    Ok(AssetRef {
        sha256: Sha256(sha2::Sha256::digest(bytes).into()),
        format,
        size,
    })
}

/// An image of the project that no drawing shows ([`Session::undrawn_images`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct UndrawnImage {
    /// Whether it is the company logo.
    pub logo: bool,
    /// The folios of the pages whose image items show it, in page order.
    pub folios: Vec<String>,
    /// Its width in pixels.
    pub width: u32,
    /// Its height in pixels.
    pub height: u32,
}

/// The check engine (`ew check`, the message panel, the migration report): rules, schemes, findings.
pub use ew_checks as checks;
pub use ew_derive::BINDABLE;
pub use ew_derive::part_fields;
pub use ew_derive::{BomMode, DeriveNote, MemoStore, StripSides};
/// The one rule of a numbering format a project keeps (the wizard's, Properties' and `settings.set`'s).
pub use ew_derive::{FormatIssue, format_issue};
pub use ew_derive::{LabelColumn, LabelSet, ReworkAction};
pub use ew_derive::{socket_mismatch, texts_clear};
/// The layout of a schematic page: the page as it sees it (`Session::page_draft`), its measure and its text placer
/// (docs/design/06a-drafting.md); the shell and the tests name it through `ew-api` (no workspace edge of their own).
pub use ew_drafting as drafting;
/// The three-way merge of one project file that `ew merge-driver` runs, with the reader's limits, the
/// shipped migration chain and the manifest reader that gives ours its format.
pub use ew_format::{
    FileMerge, Limits, MIGRATIONS, Manifest, MergeSide, holds_newer_records, merge_file, newer_than_reader,
};
pub use ew_format::{FormatStep, MigrationError, Migrations, Refusal as FormatRefusal, is_device_name};
/// The job runner: the shell names it through `ew-api` (no workspace edge of its own).
pub use ew_jobs;
/// The libraries: tiers, the `.ewlib` reader and writer, the index and search. The shell and the
/// CLI name them through `ew-api` (no workspace edge of their own).
pub use ew_library as library;
pub use ew_memo::Mismatch;
/// NFC normalisation (the form every `Ident` and text key takes): the shell names it through `ew-api` (no workspace
/// edge of its own).
pub use ew_mltext::{Found, found, to_nfc};
/// A structure aspect (`function`, `location` …): the window lists the nodes of one by `Session::structure_nodes`.
pub use ew_rds::Aspect;
/// The format this version writes, and the migration chain a project of an older format runs through at open:
/// `ew upgrade` names the format, and a test passes its own chain in [`StoreOptions`].
pub use ew_schema::FORMAT;
pub use ew_schema::HoleKind;
/// The project's revision label format (doc 15 §5.2, FR-REV-002): the new-project wizard checks the first label
/// against it, as `revision.create` does (EW-REL-004).
pub use ew_schema::LabelFormat;
/// A page's type, as the page rows carry it (`output::PageRow::kind`): the shell asks what a page is by it.
pub use ew_schema::PageType;
/// The party roles of a revision's author and checker (doc 03 `Party`): `ew revision approve --as <role>` names one.
pub use ew_schema::PartyRole;
/// A project's kind: a schematic project, a template (`Basic`) or a macro project (FR-PRJ-026).
pub use ew_schema::ProjectKind;
/// A list kind (doc 09 §2.4): the new-project wizard's standard layout names its report blocks by it.
pub use ew_schema::ReportKind;
/// A macro variable's type (doc 07 §2.7): the window names each by a word of its own, a match the compiler checks.
pub use ew_schema::VarType;
pub use ew_schema::next_by_last_number;
/// The number of a strip's next terminal, and of a part's or a symbol's next pin: one above the highest there is.
pub use ew_schema::next_terminal_number;
/// Assets (doc 05 §13.3): the reference a record stores, the sniffer and the base64 form of command parameters.
pub use ew_schema::{
    AssetError, AssetFormat, AssetRef, MAX_LOGO_BYTES, MAX_TYPEFACE_BYTES, Sha256, SvgHazard, base64_encode,
    pixel_limit, sniff as sniff_asset,
};
/// The conflict records a merge leaves (doc 05 §11.2): `ew merge resolve` selects them by kind and member.
pub use ew_schema::{Conflict, ConflictBody, FILE_CONFLICT_KIND};
/// The project's decimal separator (`settings.formatting.decimal_separator`): the shell writes millimetres
/// with it.
pub use ew_schema::{DecimalSeparator, Delimiter, FileForm, PotentialType};
/// The text styles (ADR-0032): what a new project starts with, the effective table, the faces, the groups and the
/// cap height the Text styles page shows and edits.
pub use ew_schema::{
    EffectiveStyle, MIN_CAP_HEIGHT, NOTICE_STYLE, TEXT_STYLE_MAX_SIZE, TEXT_STYLE_MIN_SIZE, TYPEFACES,
    TextStyleGroup, TextStyleSpec, TextWeight, Typeface, cap_height, effective_text_styles, em_for_cap,
    new_project_text_styles, standard_text_style, text_style_entry, text_style_group,
};
/// The read-only SQL projection (`ew sql`, the acceptance SQL, ADR-0017): views, sandbox, results.
pub use ew_sqlview as sql;
/// The summary of a crashed session's journal ([`OpenReport::recovery`]) and why a replay was refused
/// ([`Session::recovery_refusal`]): the CLI's `ew recover` and the shell name them through `ew-api`.
pub use ew_store::journal::{Collision, RecoveryInfo, ReplayError};
pub use ew_store::{
    Access, Clock, LockInfo, LockRecord, OpenError, OpenMode, OpenReport, OsVfs, PurgeError, PurgeFile,
    PurgePlan, ReadOnlyReason, RecoverError, SaveError, SaveStep, Standing, StoreOptions, SystemClock, Vfs,
    state_dir_in,
};
/// The as-built archive's layout and atomic write, and the git port of a release (doc 05 §14):
/// the CLI and the shell name them through `ew-api` (no workspace edge of their own); likewise `.ewz` transport
/// (doc 05 §12). The clock's civil date the window reads its date of today by.
pub use ew_store::{archive, clock, cloud, ewz, external, file, git};
pub use ew_zip as zip;
pub use external_change::{DiskPoll, ExternalApplied, ExternalError};
pub use labels::{
    LabelError, LabelFile, LabelProfile, LabelScope, LabelWhy, label_column_words, label_set_text,
};
pub use new_project::{
    NewJob, NewProjectKind, ProjectTemplate, SaveAsBasicError, TemplateSummary, generic_wire_sizes,
    plain_frame, shipped_frames, template_summary,
};
pub use package::{
    NoLength, NoLengthWhy, Package, PackageAsk, PackageError, PackageJob, PackageLack, PackageMember,
    PackagePlan, PlannedMember, write_package,
};
pub use release::{Approval, ApproveError, FOUR_EYES_RULE, Gate, GateError, RevisionStanding, role_name};
pub use release_run::{
    ArchiveOpenError, ArchiveRootWhy, Discarded, IncompleteReason, IncompleteRelease, IncompleteWhy,
    OpenedArchive, ReleaseContext, ReleaseError, ReleaseOptions, ReleasePlan, ReleaseTrouble, Released,
    TroubleKind,
};
pub use rework::{Rework, ReworkBase, ReworkError, ReworkRelease};
pub use transport::{EwzExport, ExportEwzError, ewz_refusal, export_ewz_refusal, extract_refusal};

/// The longest string of a command's parameters: a large file goes to its command in parts of this length
/// (`project.typeface.set`).
pub use ew_commands::MAX_PARAM_STRING;
pub use ew_commands::{
    AnyCommand, Change, ChangeKind, CmdError, CommandRegistry, DerivedChange, DerivedDiff, DynCommand,
    EntityChange, History, HistoryLimits, ModelDiff, Origin, Preview, Receipt, Restored, Submit, World,
};
/// A command's registered metadata, its cost and its exposure class: the property grid's guard that
/// builds only `Edit` commands and its edit policy read them through [`Session::command_meta`].
pub use ew_commands::{CommandMeta, Cost, Exposure, HistoryBlock};
/// A command's refusal by key: the window renders it in its language, the CLI prints its English.
pub use ew_commands::{
    asset_error_text, cause_text, comma_joined, ident_error_text, page_kind_words, path_error_text,
    schema_error_text, schema_reason, serde_error_text,
};
/// The ID source a session can be given (`ew-ids`).
pub use ew_ids::IdSource;
/// The tape of a session record's new IDs, whose source a session can be given (`ew-ids`).
pub use ew_ids::IdTape;
/// The system's source of new IDs, for a tool that makes new items beside any session (`ew symbol publish`); a
/// session's own is [`Session::ids`].
// mint: the door of a tool beside any session; each use is named by the rule `mints` again.
pub use ew_ids::SystemSource;
/// The types of [`IdSource`]'s methods, so that a test can supply its own source of new IDs
/// ([`SessionOptions::ids`]).
pub use ew_ids::{EntropyError, UnixTime};
/// A text by key: the window renders it in its language, the CLI prints its English.
pub use ew_l10n::{Text, TextArg, listed};

/// The text files of the session, of `ew-commands` and of `ew-derive` (the words of the domain's kinds), whose texts
/// reach a front end, as (language, the file's text): the window loads them beside its own.
pub fn text_sources() -> impl Iterator<Item = (&'static str, &'static str)> {
    SOURCES
        .iter()
        .chain(ew_commands::SOURCES)
        .chain(ew_derive::SOURCES)
        .copied()
}

/// Whether `key` is a key of the session's text files or of those of `ew-commands` and `ew-derive`: the window names
/// some of them too (a refusal, a part's field), and its `key!` checks them when the code is built.
pub const fn has_text(key: &str) -> bool {
    text_english(key).is_some()
        || ew_commands::text_english(key).is_some()
        || ew_derive::text_english(key).is_some()
}

/// The text of `key`, a key of the session's texts the code names (`key!`) or hands on, with `args`.
pub(crate) fn keyed(key: &'static str, args: Vec<TextArg>) -> Text {
    Text::checked_by_macro(key, text_english(key).unwrap_or("?"), Some(catalogue), args)
}

use ew_commands::commands::PurgeAssets;
use ew_commands::{Command as _, Engine, EngineOptions};

/// Options of a session.
pub struct SessionOptions {
    /// The origin of the transactions this front-end submits (GUI, CLI subcommand, MCP client, …).
    pub origin: Origin,
    /// The bounds of the undo stack.
    pub history: HistoryLimits,
    /// The source of new IDs; the system clock and OS entropy when `None`. Tests pass a seeded one.
    pub ids: Option<Box<dyn IdSource + Send>>,
    /// The prevent-rule hook; `None` installs the shipped prevent rules of `ew-checks` ([`ShippedPrevent`]).
    /// Tests that need an unchecked engine pass their own hook.
    pub prevent: Option<Box<dyn PreventHook>>,
    /// Whether [`Session::query`] memoises across requests (ADR-0002 amendment 4), and with oracle mode.
    pub memo: MemoMode,
    /// The library tiers [`Session::libraries`] opens; `None`: the compiled-in starter only, with
    /// an in-memory index and no file read (tests, `ew apply`). The GUI and the CLI pass
    /// [`library::LibraryTiers::for_user`].
    pub libraries: Option<library::LibraryTiers>,
    /// The date a new project is created on (`master.created`, [`Session::new_project`]), as the front-end read it
    /// (the window's today). `None` (tests, scripts): no date is written, so no output depends on the day it is made.
    /// The edited date a save writes is [`Session::set_today`]'s.
    pub today: Option<ew_schema::Date>,
    /// The workshop stock a new project from the built-in basic project starts with, as library items `(library,
    /// item)` in its order (Use this stock for new projects, doc 07 §2.5); empty, or none of them found: the starter's
    /// generic stock.
    pub stock: Vec<(ew_ids::Uuid, ew_ids::Uuid)>,
    /// Whether a new project's pages print wire numbers (New project's tick, doc 03 §5.1, [`Session::new_project`]):
    /// `None` keeps what a project whose pages are copied holds and starts every other new project without.
    pub wire_numbers: Option<bool>,
    /// The job's identity New project asks for ([`NewJob`]), written into a new project ([`Session::new_project`]);
    /// its empty members keep what the basic project holds.
    pub job: NewJob,
    /// Whether a new project from the built-in basic project writes a decimal comma (New project in a window that
    /// writes one); one made from a basic project directory keeps that project's mark.
    pub decimal_comma: bool,
    /// Whether an edit keeps the texts of its pages where they stood (docs/design/06a-texts-window.md §5.5 rule 8):
    /// the window and its headless twin do, a program that writes a page does not.
    pub hold_texts: bool,
}

/// How a session's derived values are evaluated (ADR-0002 decisions 2–3, amendment 4).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum MemoMode {
    /// Every [`Session::query`] is cold (request-scoped cache only).
    Off,
    /// The `Memo` families are memoised in the session's [`MemoStore`], advanced with push
    /// invalidation after every commit.
    #[default]
    On,
    /// As `On`, and every memoised read is also computed cold and compared (CI, debug sessions); read the
    /// mismatches with [`Session::take_oracle_mismatches`].
    Oracle,
}

impl Default for SessionOptions {
    fn default() -> SessionOptions {
        SessionOptions {
            origin: Origin::Gui,
            history: HistoryLimits::default(),
            ids: None,
            prevent: None,
            wire_numbers: None,
            memo: MemoMode::default(),
            hold_texts: false,
            libraries: None,
            today: None,
            stock: Vec::new(),
            job: NewJob::default(),
            decimal_comma: false,
        }
    }
}

impl std::fmt::Debug for SessionOptions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SessionOptions")
            .field("origin", &self.origin)
            .field("history", &self.history)
            .field("memo", &self.memo)
            .field("libraries", &self.libraries)
            .finish_non_exhaustive()
    }
}

/// A session's one source of new IDs ([`SessionOptions::ids`], else the system's): its engine mints from it, and so does
/// every new ID the session makes beside a command (a part's draft, My parts, a symbol's items, a new project), so a
/// session record's tape holds them all and a replay makes them again (doc 16 §3.11). A clone is the same source.
#[derive(Clone)]
pub struct SessionIds(Arc<std::sync::Mutex<Box<dyn IdSource + Send>>>);

impl SessionIds {
    fn of(source: Option<Box<dyn IdSource + Send>>) -> SessionIds {
        // mint: a session given no source of new IDs takes the system's (ADR-0004); it stays the session's one source.
        let source = source.unwrap_or_else(|| Box::new(ew_ids::SystemSource));
        SessionIds(Arc::new(std::sync::Mutex::new(source)))
    }

    /// A new UUIDv7 from this source.
    ///
    /// # Errors
    ///
    /// [`EntropyError`] when the source has no random bytes.
    pub fn try_next<T>(&self) -> Result<ew_ids::Id<T>, EntropyError> {
        ew_ids::V7Generator::new(self.clone()).try_next()
    }

    /// A new UUIDv7 from this source; a source without random bytes panics, as [`ew_ids::V7Generator::next`].
    pub(crate) fn next<T>(&self) -> ew_ids::Id<T> {
        ew_ids::V7Generator::new(self.clone()).next()
    }

    fn source(&self) -> std::sync::MutexGuard<'_, Box<dyn IdSource + Send>> {
        self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

impl IdSource for SessionIds {
    fn now(&mut self) -> UnixTime {
        self.source().now()
    }

    fn fill(&mut self, buf: &mut [u8]) -> Result<(), EntropyError> {
        self.source().fill(buf)
    }
}

impl std::fmt::Debug for SessionIds {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SessionIds")
    }
}

/// The shipped prevent rules of `ew-checks` as the model's commit validator (ADR-0009 decision 3, doc 15
/// §3.5): every session installs it unless [`SessionOptions::prevent`] names another hook.
///
/// It builds cold tracked-read contexts over the base and the candidate snapshot and asks
/// [`checks::prevent`] for the violations the batch creates; the first one (in finding order) rejects the
/// batch as `ModelError::Prevented`, which the command layer reports as [`CmdError::Prevented`] with the
/// rule ID and the message (for EW-TERM-002 the duplicate set and the remedy). Interactive and scripted edits
/// are validated strictly whatever the project's strictness (FR-CHK-011).
#[derive(Clone, Copy, Debug, Default)]
pub struct ShippedPrevent;

impl PreventHook for ShippedPrevent {
    fn check(
        &self,
        base: &Model,
        candidate: &Model,
        touched: &[AnyKey],
    ) -> Result<(), ew_model::PreventViolation> {
        self.check_reproducing(base, candidate, touched, &[])
    }

    /// The violations of the rules `reproduced` are left out: the batch reproduces states the base holds (a copy of
    /// pages), which the check reports in the copy as in the source.
    fn check_reproducing(
        &self,
        base: &Model,
        candidate: &Model,
        touched: &[AnyKey],
        reproduced: &[&str],
    ) -> Result<(), ew_model::PreventViolation> {
        let keys: Vec<(ew_schema::Kind, ew_schema::AnyId)> = touched.iter().map(|k| (k.0, k.1)).collect();
        let violations = checks::prevent(&Q::new(base), &Q::new(candidate), &keys);
        match violations.into_iter().find(|f| !reproduced.contains(&f.rule)) {
            None => Ok(()),
            Some(f) => Err(ew_model::PreventViolation {
                rule: f.rule.to_owned(),
                keys: f.targets.iter().map(|t| (t.kind, t.id)).collect(),
                text: Box::new(f.text),
            }),
        }
    }
}

/// The files of the project that its open did not read because `manifest.json` does not list them (EW-CORE-004: a
/// file added by hand, an orphan, a conflict copy), each as `<file>: <why>`, in the report's order: what every command
/// of the `ew` program says when it opens the project, so that such a file is never silently not read.
pub fn unread_files(report: &OpenReport) -> Vec<String> {
    report
        .findings
        .iter()
        .filter(|f| f.kind == ew_format::FindingKind::Orphan)
        .map(|f| match &f.file {
            Some(file) => format!("{file}: {}", f.message),
            None => f.message.clone(),
        })
        .collect()
}

/// The integrity findings of opening a project as items for [`checks::Evidence::integrity`]: every
/// store finding with a catalogue ID (EW-CORE-001 … 019 but 011, a registered rule over the model; doc 05 §6.3) at its
/// severity, located by its project-relative file and line. Notices without an ID (line endings, foreign edits) are
/// left out.
pub fn integrity_items(report: &OpenReport) -> Vec<checks::IntegrityItem> {
    use ew_format::Severity as S;
    report
        .findings
        .iter()
        .filter_map(|f| {
            let rule = f.kind.code()?;
            let location = match (&f.file, f.line) {
                (Some(file), Some(line)) => format!("{file}:{line}"),
                (Some(file), None) => file.to_string(),
                (None, _) => String::new(),
            };
            Some(checks::IntegrityItem {
                rule: rule.to_owned(),
                severity: match f.kind.severity() {
                    S::Error => checks::Severity::Error,
                    S::Warning => checks::Severity::Warning,
                    S::Info => checks::Severity::Info,
                },
                location,
                message: f.message.clone(),
            })
        })
        .collect()
}

/// The library copies the open dropped as damaged: a loader finding names the copy's file and the model
/// lacks the copy. In key order.
fn dropped_copies(q: &Q, report: &OpenReport) -> Vec<AnyKey> {
    use ew_format::{PathClass, classify, lib_dir};
    use ew_schema::{Kind, LibCopy, MacroDef};
    let held = |&(kind, id): &AnyKey| match kind {
        Kind::Part => q.parts().contains(id.cast()),
        Kind::Symbol => q.symbols().contains(id.cast()),
        Kind::Fndef => q.fndefs().contains(id.cast()),
        Kind::Form => q.forms().contains(id.cast()),
        Kind::Macro => q.table::<LibCopy<MacroDef>>().contains(id.cast()),
        Kind::Manufacturer => q.manufacturers().contains(id.cast()),
        Kind::PlcProfile => q.plc_profiles().contains(id.cast()),
        _ => true,
    };
    let mut dropped: Vec<AnyKey> = report
        .findings
        .iter()
        .filter_map(|f| match classify(f.file.as_ref()?.as_str()) {
            PathClass::LibDocument { dir, id } => Kind::ALL
                .into_iter()
                .find(|k| k.is_library() && lib_dir(*k) == Some(dir))
                .map(|k| (k, id)),
            _ => None,
        })
        .filter(|key| !held(key))
        .collect();
    dropped.sort();
    dropped.dedup();
    dropped
}

/// A library copy the open dropped as damaged and the device that names it ([`Session::damaged_copy`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DamagedCopy {
    /// The tag of the device that names the copy (`-101K1`); `None` for a record of no device.
    pub device: Option<String>,
    /// The copy's file, relative to the project folder (`lib/parts/<id>.json`): the finding's detail, never a user
    /// text's.
    pub file: String,
    /// The part the copy holds, as an installed library gives it: its part number and the library's name; `None` when
    /// no installed library holds it, or the copy is no part's.
    pub part: Option<(String, String)>,
    /// The copy in words, keyed for the reader's language: its kind word and its own name or key as
    /// an installed library gives them, else its kind, and the record that names it ("the library copy of form A3
    /// named by page 103").
    pub words: Text,
    /// Whether no record names the copy and the model passes its integrity check: only another library
    /// copy's link names it, or nothing does, so a Save As makes a project without it rather than being refused.
    pub left_out: bool,
    /// When [`DamagedCopy::left_out`]: every copy the open dropped that a Save As leaves out, each in words as
    /// [`DamagedCopy::words`] names the first, in key order; empty otherwise.
    pub left_out_words: Vec<Text>,
    /// Whether an installed library holds a readable document of the copy the banner names (of any
    /// copy the open dropped when [`DamagedCopy::left_out`], whose banner names them all): the banner then
    /// offers Update from library ([`Session::update_damaged_copies`]).
    pub in_library: bool,
}

/// What [`Session::update_damaged_copies`] did: the damaged library copies written from their
/// libraries and those no installed library holds a readable document of, each in words as
/// [`DamagedCopy::words`] names a copy, in key order. Both empty for a project without a damaged copy.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct CopiesUpdated {
    /// The copies written from their libraries, each with the version written ("… at version 0.1.1").
    pub updated: Vec<Text>,
    /// The copies left damaged.
    pub not_updated: Vec<Text>,
}

/// What [`Session::open`] does with a leftover journal of a crashed session (doc 05 §8.3).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Recovery {
    /// Keep it and report it ([`OpenReport::recovery`]): the caller asks the user. "Open without
    /// recovering" keeps the journal for 30 days.
    #[default]
    Keep,
    /// Replay it: the session opens dirty with the recovered transactions.
    Apply,
    /// Delete it.
    Discard,
}

/// The project directory a session saves to.
struct Persistence {
    store: Store,
    /// The keys put since the last save: the dirty set of the next save (doc 05 §5.1).
    unsaved: BTreeSet<AnyKey>,
    /// The records the steps on open changed (`ew_commands::normalise::steps_on_open`: the wires numbered, doc 08
    /// §5.7; the part uses told apart, doc 12 §2.3): written with the next save that writes an edit; no edit of their
    /// own, so they make nothing unsaved.
    numbered: BTreeSet<AnyKey>,
    /// Recovered changes that the history does not know about.
    recovered: bool,
    /// Why [`Recovery::Apply`] did not replay the crashed session's journal (collisions, an unreadable journal); the
    /// journal is kept and the disk state is open.
    refusal: Option<RecoverError>,
    /// Whether the user consented to converting a project migrated from an older format ([`Session::confirm_upgrade`]):
    /// in memory only, so a session closed before its save leaves the next open asking again.
    consented: bool,
    /// The upgrade's backup, once written ([`Session::upgrade_backup`]).
    backup: Option<std::path::PathBuf>,
    /// The external-change state: the held change, the cloud rechecks.
    watch: external_change::Watch,
    /// When the lock was last refreshed (at the open, then by [`Session::heartbeat_if_due`]).
    beat: std::time::SystemTime,
    /// The library copies the open dropped as damaged (a loader finding names the file, the model lacks the copy), in
    /// key order; none for a project Save As wrote.
    dropped: Vec<AnyKey>,
}

/// The run of `ew check --integrity` ([`Session::check_integrity`]): every rule it is given, nothing switched off;
/// its report names it `integrity`.
const INTEGRITY_RUN: checks::Scheme = checks::Scheme {
    name: "integrity",
    purpose: "project integrity; ew check --integrity",
    off: &[],
    lenient: false,
};

/// A save error by key, in the reader's language (its `Display` carries file system paths a person's text must not):
/// the window's save refusals and the details of the purge's and the update's.
pub fn save_error_text(e: &SaveError) -> Text {
    match e {
        SaveError::ReadOnly(_) => text!("saveerr-read-only"),
        SaveError::LockLost(_) => text!("saveerr-lock-lost"),
        SaveError::ExternalChange { .. } => text!("saveerr-external"),
        SaveError::Failed { .. } => text!("saveerr-failed"),
        SaveError::Incomplete { .. } => text!("saveerr-incomplete"),
        SaveError::PendingIncomplete { .. } => text!("saveerr-pending"),
        SaveError::GenerationLimit => text!("saveerr-generation-limit"),
        // A held external change.
        SaveError::ExternalCollisions => text!("saveerr-external-collisions"),
        SaveError::ExternalUnreadable => text!("saveerr-external-unreadable"),
        _ => text!("saveerr-other"),
    }
}

/// A purge refusal by key, which the window renders in its language; its English is the store's own text,
/// [`PurgeError`]'s.
pub fn purge_refusal(e: &PurgeError) -> Text {
    match e {
        PurgeError::ReadOnly(_) => text!("refusal-purge-read-only"),
        PurgeError::Quarantined(files) => text!(
            "refusal-purge-quarantined",
            files.iter().map(|f| f.as_str()).collect::<Vec<_>>().join(", ")
        ),
        PurgeError::Unsaved => text!("refusal-purge-unsaved"),
        PurgeError::Recovery => text!("refusal-purge-recovery"),
        PurgeError::Incomplete(_) => text!("refusal-purge-incomplete"),
        PurgeError::ExternalChange => text!("refusal-purge-external"),
        // One image has its own form.
        PurgeError::Stale(hashes) if hashes.len() == 1 => text!("refusal-purge-stale-one"),
        PurgeError::Stale(hashes) => text!("refusal-purge-stale", hashes.len().to_string()),
        PurgeError::Io { .. } => text!("refusal-purge-unreadable"),
        PurgeError::Save { error, .. } => text!("refusal-purge-save", save_error_text(error)),
        PurgeError::HumanOnly => text!("refusal-purge-human-only"),
    }
}

/// The most names an upgrade's backup tries: `.pre-<format>`, then `-2` up to this.
const UPGRADE_BACKUP_NAMES: u32 = 1_000;

/// Writes the backup of a project migrated from the older format `from`:
/// the generation as found ([`ewz::pack_as_found`], its manifest's bytes as read) at `<project folder>.pre-<from>.ewz`
/// beside the project folder, read back and verified ([`fmt::write_backup`]); past a name that holds another file,
/// at `.pre-<from>-2.ewz`, `-3` and so on; a name that holds these bytes is reused. Its path.
///
/// # Errors
///
/// [`SaveError::Failed`] at [`SaveStep::Backup`]: the generation cannot be packed, the backup cannot be written, or
/// every name is taken. Nothing of the project was written, and no backup is left.
fn write_upgrade_backup(store: &Store, from: &str) -> Result<std::path::PathBuf, SaveError> {
    let failed = |path: std::path::PathBuf, error: std::io::Error| SaveError::Failed {
        step: SaveStep::Backup,
        path,
        error,
    };
    let other = |path: &Path, e: &dyn std::fmt::Display| {
        failed(path.to_path_buf(), std::io::Error::other(e.to_string()))
    };
    let found = ewz::pack_as_found(store).map_err(|e| match e {
        ewz::PackError::Generation(ew_store::GenerationError::Io { path, error })
        | ewz::PackError::Io { path, error } => failed(path, error),
        e => other(store.root(), &e),
    })?;
    let vfs = &**store.vfs();
    let mut first = None;
    for n in 1..=UPGRADE_BACKUP_NAMES {
        let infix = if n == 1 {
            format!(".pre-{from}")
        } else {
            format!(".pre-{from}-{n}")
        };
        let target = fmt::beside(vfs, store.root(), &infix).map_err(|e| other(store.root(), &e))?;
        match fmt::write_backup(vfs, &target, &found.packed.bytes) {
            Ok(_) => return Ok(target),
            Err(fmt::RepairError::BackupTaken(_)) => {
                first.get_or_insert(target);
            }
            Err(fmt::RepairError::Backup { path, error }) => return Err(failed(path, error)),
            Err(e) => return Err(other(&target, &e)),
        }
    }
    let path = first.unwrap_or_else(|| store.root().to_path_buf());
    Err(failed(
        path,
        std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            format!("the first {UPGRADE_BACKUP_NAMES} names of the backup hold other files"),
        ),
    ))
}

/// What the window says of a terminal's two sides ([`Session::terminal_sides`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TerminalSides {
    /// The strip's tag.
    pub strip: String,
    /// What the strip's sides are by its wires.
    pub sides: StripSides,
    /// The terminal is drawn alone and has no wire yet: its row turns to its first wire.
    pub turns: bool,
    /// The CP index of its first side-1 clamp.
    pub side_1: u16,
    /// The CP index of its first side-2 clamp.
    pub side_2: u16,
}

/// A session's libraries, opened at their first use, with the error that made them fall back to the starter.
type OpenedLibraries = std::sync::OnceLock<(library::Registry, Option<library::LibraryError>)>;

/// The libraries of `tiers` opened, else the compiled-in starter with the reason (NFR-REL-11).
fn open_libraries(
    tiers: Option<&library::LibraryTiers>,
) -> (library::Registry, Option<library::LibraryError>) {
    match tiers {
        None => (library::Registry::starter_only(), None),
        Some(tiers) => match library::Registry::open(tiers) {
            Ok(r) => (r, None),
            Err(e) => (library::Registry::starter_only(), Some(e)),
        },
    }
}

/// The accessory kind the library part `(library, item)` says, at any version, as Libraries ▸ Update finds the item
/// behind a copy: what the step on open gives a copy that says none (`ew_commands::normalise::steps_on_open`). The
/// libraries open here at the first copy that asks, and the session then keeps them.
fn item_accessory_kind(
    libraries: &OpenedLibraries,
    tiers: Option<&library::LibraryTiers>,
    library: ew_ids::Uuid,
    item: ew_ids::Uuid,
) -> Option<ew_schema::AccessoryKind> {
    let reg = &libraries.get_or_init(|| open_libraries(tiers)).0;
    let found = reg.resolve(&ew_schema::LibRef {
        library: ew_ids::Id::from_uuid(library),
        item: ew_ids::Id::from_uuid(item),
        version_req: "*".to_owned(),
        extra: ew_schema::Extra::new(),
    });
    match found {
        Ok(LibDocument::Part(p)) if p.item.kind == ew_schema::PartKind::Accessory => p.item.accessory_kind,
        _ => None,
    }
}

/// One open project: the facade every front-end (GUI, `ew` CLI, scripts, MCP) talks to.
///
/// # Threads
///
/// A `Session` is not `Send` (nor `Sync`): its memo store ([`MemoStore`], [`MemoMode::On`] by default) shares
/// the `ew-memo` store with the `Q`s it hands out through an `Rc` and `RefCell`s. The thread that owns the
/// session, the UI thread (ARCH §2), drives it; work on other threads takes a snapshot ([`Session::world`],
/// O(1)) and derives from it with a cold `Q`. The intent is checked at compile time:
///
/// ```compile_fail
/// fn must_be_send<T: Send>() {}
/// must_be_send::<ew_api::Session>();
/// ```
pub struct Session {
    engine: Engine,
    /// The source of new IDs the engine mints from, for the session's own new IDs ([`Session::ids`]).
    ids: SessionIds,
    /// The report engine installed on every `Q` the session builds.
    reports: Arc<dyn ReportPagesProvider>,
    /// The project's directory as `reports` knows it: where it finds a release's archive.
    archives_beside: Arc<std::sync::OnceLock<std::path::PathBuf>>,
    /// The memo store of [`Session::query`] (`None`: [`MemoMode::Off`]).
    memo: Option<Rc<MemoStore>>,
    /// Whether an edit keeps the texts of its pages where they stood ([`SessionOptions::hold_texts`]).
    holds_texts: bool,
    persistence: Option<Persistence>,
    /// The origin's name for the journal.
    origin: String,
    /// The origin of the session's own submissions (the exposure of `project.assets.purge` is judged by it).
    submit_origin: Origin,
    /// The tiers of [`SessionOptions::libraries`], opened at the first [`Session::libraries`].
    library_tiers: Option<library::LibraryTiers>,
    /// The opened libraries, with the error that made [`Session::libraries`] fall back to the starter.
    libraries: OpenedLibraries,
    /// The release's housekeeping trouble not yet taken by the front-end ([`Session::take_release_troubles`]).
    release_troubles: std::cell::RefCell<Vec<release_run::ReleaseTrouble>>,
    /// The date a save with changes writes as the edited date ([`Session::set_today`]).
    today: Option<ew_schema::Date>,
}

impl std::fmt::Debug for Session {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Session")
            .field("engine", &self.engine)
            .finish_non_exhaustive()
    }
}

impl Session {
    /// A session over a loaded model; a project of an earlier version takes the steps on open first
    /// (`ew_commands::normalise::steps_on_open`: its wires numbered, doc 08 §5.7, its part uses told apart, doc 12 §2.3).
    pub fn new(model: Model, options: SessionOptions) -> Session {
        Session::numbered(model, options).0
    }

    /// [`Session::new`], with the keys of the records the steps on open changed.
    fn numbered(model: Model, options: SessionOptions) -> (Session, Vec<ew_model::AnyKey>) {
        Session::numbered_over(model, options, std::sync::OnceLock::new())
    }

    /// [`Session::numbered`] with the libraries `libraries` opened already, or still to open.
    fn numbered_over(
        model: Model,
        options: SessionOptions,
        libraries: OpenedLibraries,
    ) -> (Session, Vec<ew_model::AnyKey>) {
        let (model, numbered) = ew_commands::normalise::steps_on_open(
            model,
            &|library, item| item_accessory_kind(&libraries, options.libraries.as_ref(), library, item),
            &crate::output::starter_fndef_by_key,
        );
        // `Gui`, `Cli { .. }` give `gui`, `cli`: the variant name, for the journal's `origin`.
        let origin = format!("{:?}", options.origin)
            .chars()
            .take_while(char::is_ascii_alphanumeric)
            .collect::<String>()
            .to_ascii_lowercase();
        let provider = output::Provider::default();
        let archives_beside = Arc::clone(&provider.project);
        let reports: Arc<dyn ReportPagesProvider> = Arc::new(provider);
        let memo = match options.memo {
            MemoMode::Off => None,
            mode => {
                let store = MemoStore::new(&model).with_report_pages(Arc::clone(&reports));
                if mode == MemoMode::Oracle {
                    store.set_oracle(Oracle::Every);
                }
                Some(Rc::new(store))
            }
        };
        let ids = SessionIds::of(options.ids);
        let mut session = Session {
            holds_texts: options.hold_texts,
            ids: ids.clone(),
            today: None,
            library_tiers: options.libraries,
            libraries,
            release_troubles: std::cell::RefCell::new(Vec::new()),
            submit_origin: options.origin.clone(),
            reports,
            archives_beside,
            memo,
            persistence: None,
            origin,
            engine: Engine::new(
                model,
                EngineOptions {
                    history: options.history,
                    origin: options.origin,
                    ids: Some(Box::new(ids)),
                    prevent: Some(
                        options
                            .prevent
                            .unwrap_or_else(|| Box::new(ShippedPrevent) as Box<dyn PreventHook>),
                    ),
                    registry: None,
                },
            ),
        };
        session.give_page_hooks();
        (session, numbered)
    }

    /// Gives the engine the hooks that read the pages as they print, anew for a new memo store: the one that sets a
    /// move's interruption points, and the one that holds the pages' texts, where the session holds them.
    fn give_page_hooks(&mut self) {
        let pages = output::WindowTexts {
            memo: self.memo.clone(),
            reports: Arc::clone(&self.reports),
        };
        (self.engine).read_drawn_pages(Box::new(output::MovedPages {
            pages: pages.clone(),
            holds: self.holds_texts,
        }));
        if self.holds_texts {
            self.engine.hold_texts(Box::new(pages));
        }
    }

    /// The session's one source of new IDs, for a new ID made beside a command (a symbol's items, My parts).
    pub fn ids(&self) -> SessionIds {
        self.ids.clone()
    }

    /// A detached in-memory copy of the current model for read-only report previews.
    pub fn clone_detached(&self) -> Session {
        let copy = Session::new(self.engine.model().clone(), SessionOptions::default());
        if let Some(project) = self.archives_beside.get() {
            let _ = copy.archives_beside.set(project.clone());
        }
        copy
    }

    /// A session over records (`Model::from_records`: tables, indexes and the integrity check).
    pub fn from_records(
        project: Project,
        records: impl IntoIterator<Item = Record>,
        lib: impl IntoIterator<Item = LibDocument>,
        options: SessionOptions,
    ) -> Result<Session, ModelError> {
        Ok(Session::new(Model::from_records(project, records, lib)?, options))
    }

    /// The bytes of the asset with this hash, with its reference, if the project holds it (doc 05 §13.3: renderers
    /// resolve an image's bytes by hash).
    pub fn asset(&self, sha256: &ew_schema::Sha256) -> Option<(AssetRef, Arc<[u8]>)> {
        self.engine
            .model()
            .asset(sha256)
            .map(|a| (*a.reference(), Arc::clone(a.bytes())))
    }

    /// The images of the project that no drawing shows: a PNG or JPEG over the pixel
    /// limit ([`ew_schema::pixel_limit`]) that an earlier build took in, which the open keeps and never drops. Each is
    /// named by where it shows, the company logo or the folios of the pages whose image items show it; in hash order.
    pub fn undrawn_images(&self) -> Vec<UndrawnImage> {
        let q = self.query();
        let model = self.engine.model();
        let over = |sha: &ew_schema::Sha256| {
            let r = *model.asset(sha)?.reference();
            match ew_schema::pixel_limit(r.format, r.size) {
                Err(AssetError::TooManyPixels { width, height, .. }) => Some((width, height)),
                _ => None,
            }
        };
        // Where each image shows: `None` for the company logo, else a folio, in page order.
        let mut shows: Vec<(ew_schema::Sha256, Option<String>)> = Vec::new();
        if let Some(logo) = ew_schema::company_logo(&q.project().extra, |sha| q.logo_asset(sha)) {
            shows.push((logo.sha256, None));
        }
        let mut pages: Vec<(ew_ids::Id<ew_schema::Page>, ew_schema::Sha256)> = Vec::new();
        for (_, item) in q.page_items().iter() {
            if let ew_schema::PageItemKind::Image(image) = &item.kind {
                pages.push((item.page, image.asset));
            }
        }
        pages.sort();
        pages.dedup();
        for e in &q.get::<PageOrder>(()).entries {
            if let ew_derive::PageRef::Drawn(page) = e.page {
                for (_, sha) in pages.iter().filter(|(p, _)| *p == page) {
                    shows.push((*sha, Some(e.folio.clone())));
                }
            }
        }
        let mut found: std::collections::BTreeMap<ew_schema::Sha256, UndrawnImage> = Default::default();
        for (sha, folio) in shows {
            let Some((width, height)) = over(&sha) else {
                continue;
            };
            let image = found.entry(sha).or_insert_with(|| UndrawnImage {
                logo: false,
                folios: Vec::new(),
                width,
                height,
            });
            match folio {
                None => image.logo = true,
                Some(folio) => image.folios.push(folio),
            }
        }
        found.into_values().collect()
    }

    /// [`Session::undrawn_images`] one sentence each, keyed for the reader's language:
    /// the window's open banner and `ew`'s notices say the same words. Which image (the company logo, or the folios
    /// that show it), its size in pixels, that it is kept but not drawn, and the remedy.
    pub fn undrawn_image_notices(&self) -> Vec<Text> {
        let mut notices = Vec::new();
        for image in self.undrawn_images() {
            // The sides as counts, in the one form of a count ("65 536").
            let (w, h) = (
                crate::TextArg::Count(u64::from(image.width)),
                crate::TextArg::Count(u64::from(image.height)),
            );
            if image.logo {
                notices.push(text!("banner-logo-not-drawn", w.clone(), h.clone()));
            }
            match image.folios.len() {
                0 => {}
                1 => notices.push(text!("banner-image-not-drawn", image.folios.join(", "), w, h)),
                _ => notices.push(text!(
                    "banner-image-not-drawn-folios",
                    image.folios.join(", "),
                    w,
                    h
                )),
            }
        }
        notices
    }

    /// The libraries of [`SessionOptions::libraries`], opened (and reindexed where they changed) at
    /// the first call. When they cannot be opened the session falls back to the compiled-in starter
    /// ([`library::Registry::starter_only`]) and [`Session::library_error`] says why: a project never depends on
    /// its libraries (NFR-REL-11).
    pub fn libraries(&self) -> &library::Registry {
        &self.opened_libraries().0
    }

    /// Why [`Session::libraries`] holds only the starter, if opening the tiers failed.
    pub fn library_error(&self) -> Option<&library::LibraryError> {
        self.opened_libraries().1.as_ref()
    }

    /// The libraries for a write ([`library::Registry::write`], `create`, `take_over_stale`, `rebuild_index`); a
    /// library write is a Session operation, not a project command.
    pub fn libraries_mut(&mut self) -> &mut library::Registry {
        self.opened_libraries();
        &mut self.libraries.get_mut().expect("opened above").0
    }

    fn opened_libraries(&self) -> &(library::Registry, Option<library::LibraryError>) {
        self.libraries
            .get_or_init(|| open_libraries(self.library_tiers.as_ref()))
    }

    /// The part search over [`Session::libraries`], with `held` filled from the project's part copies
    /// (their library and item IDs; the caller's own `held` entries are kept).
    pub fn part_search(&self, q: &library::PartQuery) -> Vec<library::PartHit> {
        let mut q = q.clone();
        let query = self.query();
        q.held.extend(
            query
                .parts()
                .iter()
                .map(|(_, c)| (c.library_id.as_uuid(), c.item_id.as_uuid())),
        );
        q.held.sort_unstable();
        q.held.dedup();
        self.libraries().search(&q)
    }

    /// The current snapshot, O(1).
    pub fn world(&self) -> World {
        self.engine.world()
    }

    /// A tracked-read context over the current snapshot with the report engine installed, so that
    /// `page_order`, the TOC, Prev/Next and title blocks include the generated report pages (doc 09 §3.1,
    /// FR-REP-001). Request-scoped: build one per evaluation (a frame, an export pass).
    ///
    /// With [`MemoMode::On`] (the default) the `Q` memoises across requests in the session's memo store.
    pub fn query(&self) -> Q {
        match &self.memo {
            Some(memo) => memo.query(),
            None => self.query_over(&self.engine.world().model),
        }
    }

    /// The printed folio labels of the derived page order (`page_order`: drawn pages, section dividers and
    /// generated report pages), in order.
    pub fn page_labels(&self) -> Vec<String> {
        self.query()
            .get::<PageOrder>(())
            .entries
            .iter()
            .map(|e| e.folio.clone())
            .collect()
    }

    /// `unplaced(space)` (FR-LAY-013, doc 12 §2.6): each part use to place of the space's location without a
    /// placement, with whether its device waits for its place, in natural order of the device's full tag
    /// ([`ew_derive::layout::Unplaced`]). Empty for a space that is not in the project.
    pub fn unplaced(&self, space: ew_ids::Id<ew_schema::LayoutSpace>) -> Vec<ew_derive::layout::UnplacedUse> {
        self.query()
            .get::<ew_derive::layout::Unplaced>(space)
            .as_ref()
            .clone()
    }

    /// The session's memo store (statistics, memory, oracle mode); `None` with [`MemoMode::Off`].
    pub fn memo(&self) -> Option<&MemoStore> {
        self.memo.as_deref()
    }

    /// The oracle's mismatches since the last call ([`MemoMode::Oracle`]): memoised values that differ from
    /// a cold run, which is a memo-engine bug.
    pub fn take_oracle_mismatches(&self) -> Vec<Mismatch> {
        self.memo
            .as_deref()
            .map(MemoStore::take_mismatches)
            .unwrap_or_default()
    }

    /// [`Session::query`] over another snapshot (a preview's candidate model, an export fork): cold.
    pub fn query_over(&self, model: &Model) -> Q {
        Q::new(model).with_report_pages(Arc::clone(&self.reports))
    }

    /// Runs an interactive command through the commit pipeline (ARCH §5.2) from the session's origin.
    /// A bulk command is refused with [`CmdError::NeedsPreview`].
    pub fn execute(&mut self, cmd: &dyn DynCommand) -> Result<Receipt, CmdError> {
        self.approval_only(cmd.name(), &self.submit_origin)?;
        let before = self.engine.model().clone();
        let mut result = self.engine.execute(cmd);
        self.committed(&before, cmd.name());
        self.note_notice_overflow(&before, cmd.name(), &mut result);
        result
    }

    /// [`Session::execute`] with an explicit origin.
    pub fn execute_with(&mut self, cmd: &dyn DynCommand, submit: Submit) -> Result<Receipt, CmdError> {
        self.approval_only(cmd.name(), &submit.origin)?;
        let before = self.engine.model().clone();
        let mut result = self.engine.execute_with(cmd, submit);
        self.committed(&before, cmd.name());
        self.note_notice_overflow(&before, cmd.name(), &mut result);
        result
    }

    /// Prepares a command on a fork of the current snapshot: the candidate model, its ops, the read set,
    /// the entity and field diff and the affected pages. Nothing is committed. Synchronous in v0.
    ///
    /// `project.assets.purge` is refused here already when the purge would be refused (its file list is
    /// [`Session::purge_preview`]). `revision.approve` is refused here and in [`Session::execute`]: its parameters are
    /// the release gate's, so only [`Session::approve`] submits it.
    pub fn preview(&mut self, cmd: &dyn DynCommand) -> Result<Preview, CmdError> {
        self.approval_only(cmd.name(), &self.submit_origin)?;
        self.purge_gate(cmd.name())?;
        self.engine.preview(cmd)
    }

    /// [`Session::preview`] with an explicit submission.
    pub fn preview_with(&mut self, cmd: &dyn DynCommand, submit: Submit) -> Result<Preview, CmdError> {
        self.approval_only(cmd.name(), &submit.origin)?;
        self.purge_gate(cmd.name())?;
        self.engine.preview_with(cmd, submit)
    }

    /// The derived values a preview changes (doc 03 §8.6 "diff_query", v0 subset): the printed device tags
    /// and cross-reference texts that differ between the current snapshot (read through the session's memo
    /// store) and the preview's candidate (a cold read). A preview made on an older snapshot is compared
    /// with the current one; preview the command again after other commits.
    pub fn derived_diff(&self, preview: &Preview) -> DerivedDiff {
        ew_commands::derived_diff(&self.query(), &self.query_over(preview.candidate()))
    }

    /// What the window says of terminal `terminal`'s two sides (doc 08 §6.1): its strip's tag and what the strip's
    /// sides are by its wires ([`ew_derive::strip_sides`], the papers' reading), whether the terminal is drawn alone
    /// with no wire yet (it turns to its first), and the CP index of its first clamp of side 1 and of side 2. `None`
    /// for a device that is no terminal or one without a clamp on each side.
    pub fn terminal_sides(&self, terminal: ew_ids::Uuid) -> Option<TerminalSides> {
        let q = self.query();
        let t = ew_ids::Id::<ew_schema::Device>::from_uuid(terminal);
        let strip = q.devices().get(t)?.aspects.terminal.as_ref()?.strip;
        let sides = *ew_derive::strip_sides(&q).get(&strip)?;
        let functions: Vec<_> = q.idx().functions_of_device(t).collect();
        let first = |s: ew_schema::Side| {
            functions.iter().find_map(|f| {
                q.get::<ew_derive::FunctionCps>(*f)
                    .iter()
                    .filter(|c| c.side == Some(s.clone()))
                    .map(|c| c.idx)
                    .min()
            })
        };
        let wired = functions.iter().any(|f| !output::wires_of(&q, *f).is_empty());
        let alone = functions.iter().all(|f| {
            let reps: Vec<_> = q
                .idx()
                .reps_of_function(*f)
                .filter_map(|r| q.reps().get(r))
                .collect();
            !reps.is_empty() && reps.iter().all(|r| r.functions.len() == 1)
        });
        Some(TerminalSides {
            strip: ew_derive::short_tag(&q, strip),
            sides,
            turns: alone && !wired,
            side_1: first(ew_schema::Side::Side1)?,
            side_2: first(ew_schema::Side::Side2)?,
        })
    }

    /// The terminals the wires `connections` just made turn (doc 08 §6.3): a terminal that had no wire before them on any
    /// of its levels (a bridge is no wire), drawn by symbols of its own, whose wires land on the side they do not want
    /// (`ew_derive::asked_side`, read from the wire's far end: a device it reaches without a point, or an external point
    /// where a supply comes in), with the unwired terminals of its strip drawn in its row (the same height on its page).
    /// A block turns whole, so one wire of it that lies right keeps it as it is drawn. In ID order, each once.
    pub fn terminals_to_turn(&self, connections: &[ew_ids::Uuid]) -> Vec<ew_ids::Uuid> {
        use ew_schema::{ConnectionKind, Endpoint};
        let q = self.query();
        let partition = q.get::<ew_derive::PotentialPartition>(());
        let new = |c: &ew_ids::Id<ew_schema::Connection>| connections.contains(&c.as_uuid());
        // The wires on a terminal, whatever its level.
        let wires = |d: ew_ids::Id<ew_schema::Device>| -> Vec<ew_ids::Id<ew_schema::Connection>> {
            (q.idx().functions_of_device(d))
                .flat_map(|f| output::wires_of(&q, f))
                .map(|(_, c)| c)
                .collect()
        };
        // The terminals with a wire that lies wrong, with their strip and their row, and those with one that lies right.
        let mut wrong = std::collections::BTreeMap::new();
        let mut right = std::collections::BTreeSet::new();
        for id in connections {
            let Some(c) = q.connections().get(ew_ids::Id::from_uuid(*id)) else {
                continue;
            };
            if !matches!(c.kind, ConnectionKind::Core(_) | ConnectionKind::Wire) {
                continue;
            }
            for end in [&c.a, &c.b] {
                let Endpoint::Cp(f, i) = end else { continue };
                let Some(t) = q.functions().get(*f).and_then(|f| f.device) else {
                    continue;
                };
                let Some(strip) = q
                    .devices()
                    .get(t)
                    .and_then(|d| d.aspects.terminal.as_ref().map(|a| a.strip))
                else {
                    continue;
                };
                // Only a terminal whose wires are all among the new ones, drawn alone.
                let reps: Vec<_> = q
                    .idx()
                    .reps_of_function(*f)
                    .filter_map(|r| q.reps().get(r))
                    .collect();
                if !wires(t).iter().all(new) || reps.is_empty() || reps.iter().any(|r| r.functions.len() != 1)
                {
                    continue;
                }
                // The side the wire asks for, read from its far end.
                let here = ew_derive::CpRef::new(*f, *i);
                let Some(wanted) = partition
                    .potential_at(here.key())
                    .and_then(|p| {
                        q.get::<ew_derive::PhysicalWiresOf>(p.id)
                            .wires
                            .iter()
                            .find(|w| w.constituents.contains(&c.id))
                            .cloned()
                    })
                    // A point to another page asks for nothing: the terminal keeps the turn it is drawn in.
                    .filter(|w| {
                        w.ips.is_empty()
                            || w.ends
                                .iter()
                                .any(|e| e.cp != here && e.kind == ew_derive::EndKind::External)
                    })
                    .and_then(|w| ew_derive::asked_side(&q, t, here, &w))
                else {
                    continue;
                };
                let side = q
                    .get::<ew_derive::FunctionCps>(*f)
                    .iter()
                    .find(|p| p.idx == *i)
                    .and_then(|p| p.side.clone());
                if side == Some(wanted) {
                    right.insert(t);
                } else if side.is_some() {
                    wrong.insert(t, (strip, reps[0].page, reps[0].pos.y));
                }
            }
        }
        let mut out = std::collections::BTreeSet::new();
        for (t, (strip, page, y)) in wrong.into_iter().filter(|(t, _)| !right.contains(t)) {
            out.insert(t.as_uuid());
            // The unwired terminals of its strip in its row.
            for other_t in q.idx().terminals_of_strip(strip) {
                let alone = q.idx().functions_of_device(other_t).all(|g| {
                    let rs: Vec<_> = q
                        .idx()
                        .reps_of_function(g)
                        .filter_map(|r| q.reps().get(r))
                        .collect();
                    !rs.is_empty()
                        && rs
                            .iter()
                            .all(|r| r.functions.len() == 1 && r.page == page && r.pos.y == y)
                });
                if alone && wires(other_t).is_empty() {
                    out.insert(other_t.as_uuid());
                }
            }
        }
        out.into_iter().collect()
    }

    /// The printed number of every numbered wire, by its carrier connection, in the order of the wires (doc 08 §5.2).
    pub fn wire_numbers(&self) -> Vec<(ew_ids::Uuid, String)> {
        self.query()
            .get::<ew_derive::WireNumbers>(())
            .wires
            .iter()
            .filter_map(|w| Some((w.wire.as_uuid(), w.number.as_ref()?.label.clone())))
            .collect()
    }

    /// What a preview of `numbering.renumber_wires` changes (doc 08 §5.4): the wires in its scope, the numbers that
    /// change (one row of the wire list each) and the wire markers that change with them, as `(in scope, changed,
    /// markers)`; `None` for a preview of another command.
    pub fn renumber_wires_counts(&self, preview: &Preview) -> Option<(usize, usize, usize)> {
        let Ok(Some(cmd)) = preview.command().parse::<commands::RenumberWires>() else {
            return None;
        };
        let (before, after) = (self.query(), self.query_over(preview.candidate()));
        let changed = self.derived_diff(preview).wires;
        let (rb, ra) = (
            before.get::<ew_derive::WireRecordSet>(()),
            after.get::<ew_derive::WireRecordSet>(()),
        );
        let marker = |set: &[ew_derive::WireRecord], wire, i: usize| {
            set.iter()
                .find(|r| r.wire.id == wire)
                .map(|r| r.ends[i].marker.clone())
        };
        let markers = changed
            .iter()
            .map(|w| {
                (0..2)
                    .filter(|i| marker(&rb, w.key, *i) != marker(&ra, w.key, *i))
                    .count()
            })
            .sum();
        Some((cmd.wires_in_scope(&before), changed.len(), markers))
    }

    /// The two ends of each wire of `wires` (the connection a wire is known by, as [`Session::derived_diff`]'s wire
    /// numbers key it) in a preview's candidate, From then To, as the Renumber wires card names them (doc 08 §5.4,
    /// [`ew_derive::end_label`]), and of each tube, each with its port; `None` for a connection that is neither there.
    pub fn preview_wire_ends(&self, preview: &Preview, wires: &[ew_ids::Uuid]) -> Vec<Option<[String; 2]>> {
        let q = self.query_over(preview.candidate());
        let set = q.get::<ew_derive::WireRecordSet>(());
        wires
            .iter()
            .map(|w| {
                if let Some(r) = set.iter().find(|r| r.wire.id.as_uuid() == *w) {
                    return Some([0, 1].map(|i| {
                        ew_derive::end_label(&q, r, r.wire.ends[i].cp, &ew_derive::short_names(&q))
                    }));
                }
                let tubes = q.get::<ew_derive::TubeRows>(());
                let t = tubes.iter().find(|t| t.id.as_uuid() == *w)?;
                let short = ew_derive::short_names(&q);
                Some([&t.from, &t.to].map(|e| ew_l10n::Text::bare(e.arg(&q, &short)).english()))
            })
            .collect()
    }

    /// Commits a preview after the rebase check; re-runs the command if its reads changed.
    ///
    /// The preview of `project.assets.purge` runs the purge ([`Session::purge_assets`] with the listed hashes) and
    /// commits the command's marker line only when the files are removed.
    pub fn commit(&mut self, preview: Preview) -> Result<Receipt, CmdError> {
        if let Some(purge) = preview.command().parse::<PurgeAssets>()? {
            return self.commit_purge(preview, &purge);
        }
        let before = self.engine.model().clone();
        let name = preview.command().name.clone();
        let mut result = self.engine.commit(preview);
        self.committed(&before, &name);
        self.note_notice_overflow(&before, &name, &mut result);
        result
    }

    /// Appends the title-block notice overflow notice (`notice-titleblock-notice-cut`) whenever
    /// `project.company.set` or `project.settings.set` changes the notice or text styles and the notice is now cut
    /// in a title block or cover cell.
    fn note_notice_overflow(&self, before: &Model, cmd_name: &str, result: &mut Result<Receipt, CmdError>) {
        let Ok(receipt) = result.as_mut() else {
            return;
        };
        if cmd_name != commands::SetCompany::NAME && cmd_name != commands::SetProjectSettings::NAME {
            return;
        }
        let qb = Q::new(before);
        let qa = Q::new(self.engine.model());
        fn notice_of(q: &Q) -> Option<&serde_json::Value> {
            q.project()
                .extra
                .get(ew_schema::COMPANY_MEMBER)
                .and_then(|v| v.get("notice"))
        }
        let notice_changed = notice_of(&qb) != notice_of(&qa);
        let styles_changed = qb.project().settings.text_styles != qa.project().settings.text_styles;
        if (notice_changed || styles_changed) && self.notice_overflows() {
            receipt.outcome.notices.push(output::notice_cut_text());
        }
    }

    /// Undoes the last step as a new revision; returns the editor context to restore.
    ///
    /// `origin` is who asks: a step that holds a `HumanOnly` command (`project.checks.set`) is undone only from the GUI
    /// and a confirmed CLI subcommand (ADR-0008 amendment 3's note); a command log, script, MCP, plugin or
    /// Python origin gets [`CmdError::Exposure`] and the session is unchanged.
    ///
    /// # Errors
    ///
    /// [`CmdError::History`] when there is nothing to undo, a checkpoint blocks it or the model changed under the
    /// step; [`CmdError::Exposure`] when `origin` may not undo the step.
    pub fn undo(&mut self, origin: &Origin) -> Result<Restored, CmdError> {
        let before = self.engine.model().clone();
        let result = self.engine.undo(origin);
        self.committed(&before, "undo");
        result
    }

    /// Redoes the next step as a new revision, with [`Session::undo`]'s origin rule.
    ///
    /// # Errors
    ///
    /// [`CmdError::History`] when there is nothing to redo or the model changed under the step;
    /// [`CmdError::Exposure`] when `origin` may not redo the step.
    pub fn redo(&mut self, origin: &Origin) -> Result<Restored, CmdError> {
        let before = self.engine.model().clone();
        let result = self.engine.redo(origin);
        self.committed(&before, "redo");
        result
    }

    /// Names the newest undo step `label` in place of its command's name: what the person did, as the window words it (a
    /// text key of its menu entry, "Add accessory" for a `fields.set` of a strip's accessories); `false` when the newest
    /// entry is no applied step.
    pub fn label_last_step(&mut self, label: &str) -> bool {
        self.engine.label_last_step(label)
    }

    /// Folds the newest undo step into the one below it, so that one undo takes both back (a layout view's legend
    /// with the act that made the view, as the save's edited date with its edit); `false` when there are not two
    /// applied steps on top.
    pub fn fold_last_step(&mut self) -> bool {
        self.engine.fold_last_step()
    }

    /// [`Session::fold_last_step`], the step named as the newest one is: a move folded into the node made for it is
    /// undone, redone and listed as the move.
    pub fn fold_last_step_named_newest(&mut self) -> bool {
        self.engine.fold_last_step_named_newest()
    }

    /// The undo stack.
    pub fn history(&self) -> &History {
        self.engine.history()
    }

    /// The command registry: names, metadata and parameter schemas.
    pub fn registry(&self) -> &CommandRegistry {
        self.engine.registry()
    }

    /// Whether a command `name` submitted from `origin` passes its exposure class (a `HumanOnly` command only from the
    /// window): a form leaves out what it could not apply. `false` for an unregistered name.
    pub fn may_run(&self, name: &str, origin: &Origin) -> bool {
        self.registry()
            .get(name)
            .is_some_and(|e| e.meta().exposure.allows(origin))
    }

    /// The registered metadata of the command named `name` (a canonical name or an alias); `None` for an
    /// unregistered name.
    pub fn command_meta(&self, name: &str) -> Option<CommandMeta> {
        self.registry().get(name).map(|e| *e.meta())
    }

    /// Marks the current state as saved (the store calls this after a save).
    pub fn mark_saved(&mut self) {
        self.engine.mark_saved();
    }

    /// Whether the model differs from the last saved state: a project migrated from an older format differs until its
    /// first save in an editing session; a read-only one never saves it.
    pub fn is_dirty(&self) -> bool {
        self.engine.is_dirty()
            || self.persistence.as_ref().is_some_and(|p| {
                p.recovered || (p.store.migrated_from().is_some() && *p.store.access() == Access::Edit)
            })
    }

    // ---------------------------------------------------------------------------------------------------------
    // Persistence

    /// After a mutating call: takes the change feed's new entries,
    /// advances the memo store with their keys (push invalidation), adds them to the dirty set and journals
    /// the transaction (doc 05 §8.1).
    fn committed(&mut self, before: &Model, cmd: &str) {
        let changes = self.engine.drain_changes();
        if changes.is_empty() {
            // A transaction without row changes that brought an asset (a lost logo picked again; assets are only
            // ever added): journal it, so that a crash before the save does not lose its bytes, and bring the
            // memo store along, whose readers of the asset store answer differently now (the revision is the same).
            let arrived = self.engine.model().assets_stamp() != before.assets_stamp();
            if arrived && let Some(memo) = &self.memo {
                memo.advance(self.engine.model(), &[]);
            }
            if let (true, Some(p)) = (arrived, &mut self.persistence) {
                let _ = p
                    .store
                    .journal_commit(before, self.engine.model(), &[], cmd, &self.origin);
            }
            return;
        }
        let keys: Vec<AnyKey> = changes
            .iter()
            .flat_map(|c| c.touched_keys.iter().copied())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        if let Some(memo) = &self.memo {
            memo.advance(self.engine.model(), &keys);
        }
        let Some(p) = &mut self.persistence else {
            return;
        };
        p.unsaved.extend(keys.iter().copied());
        // A journal failure leaves the edit standing; the store reports the journal as unavailable.
        let _ = p
            .store
            .journal_commit(before, self.engine.model(), &keys, cmd, &self.origin);
    }

    /// Opens a project directory (doc 05 §6.1) and starts a session on it: read-write when the lock is
    /// ours, read-only otherwise ([`OpenReport::access`]). `recovery` says what happens to a leftover
    /// journal of a crashed session.
    ///
    /// # Errors
    ///
    /// [`OpenError`] when the project cannot be opened; integrity findings are in the report.
    pub fn open(
        dir: &Path,
        store: StoreOptions,
        options: SessionOptions,
        recovery: Recovery,
    ) -> Result<(Session, OpenReport), OpenError> {
        let opened = Store::open(dir, store)?;
        let (mut store, model, report) = (opened.store, opened.model, opened.report);
        // A project of an earlier version takes the steps on open before a crashed session's journal replays onto it:
        // that session stepped it so, and its edits carry those numbers (doc 08 §5.7, doc 12 §2.3).
        let libraries = std::sync::OnceLock::new();
        let (mut model, mut numbered) = ew_commands::normalise::steps_on_open(
            model,
            &|library, item| item_accessory_kind(&libraries, options.libraries.as_ref(), library, item),
            &crate::output::starter_fndef_by_key,
        );
        let mut unsaved = BTreeSet::new();
        let mut recovered = false;
        let mut refusal = None;
        if store.recovery().is_some() {
            match recovery {
                Recovery::Keep => {}
                Recovery::Discard => store.discard_recovery(),
                Recovery::Apply => match store.recover(&model) {
                    Ok(r) => {
                        model = r.model;
                        unsaved = r.keys;
                        recovered = true;
                    }
                    // Collisions or an unreadable journal: the journal is kept, the disk state opens and the
                    // refusal is reported (`Session::recovery_refusal`).
                    Err(e) => refusal = Some(e),
                },
            }
        }
        let (mut session, more) = Session::numbered_over(model, options, libraries);
        numbered.extend(more);
        let _ = session.archives_beside.set(store.root().to_path_buf());
        let dropped = dropped_copies(&session.query(), &report);
        session.persistence = Some(Persistence {
            beat: store.now(),
            store,
            unsaved,
            numbered: numbered.into_iter().collect(),
            recovered,
            refusal,
            consented: false,
            backup: None,
            watch: external_change::Watch::default(),
            dropped,
        });
        // This directory's stale release-run records (archive gone or released) go now.
        session.remove_stale_run_records();
        Ok((session, report))
    }

    /// Opens a project directory read-only for a reader such as `ew check` (doc 17 §3.1: readers take no
    /// lock and read one generation): no lock, no roll-forward, no journal; an `.ewz` given as `dir` opens from memory
    /// ([`Session::open_ewz`]). `app_version` names the program in the store's diagnostics.
    ///
    /// # Errors
    ///
    /// [`OpenError`] when the project cannot be opened; integrity findings are in the report.
    pub fn open_read_only(dir: &Path, app_version: &str) -> Result<(Session, OpenReport), OpenError> {
        Session::open_reader(dir, app_version, "check")
    }

    /// [`Session::open_read_only`] for the reader subcommand `subcommand` (`check`, `sql`), which names the
    /// origin of the session.
    ///
    /// # Errors
    ///
    /// [`OpenError`] when the project cannot be opened; integrity findings are in the report.
    pub fn open_reader(
        dir: &Path,
        app_version: &str,
        subcommand: &str,
    ) -> Result<(Session, OpenReport), OpenError> {
        Session::open_reader_with(dir, app_version, subcommand, MemoMode::default())
    }

    /// [`Session::open_reader`] with the memo mode of the session (`ew verify-derived` opens with
    /// [`MemoMode::Oracle`]). A path that names an `.ewz` ([`ewz::is_ewz`]: the extension `ewz`, not a directory) opens
    /// through [`Session::open_ewz_with`], so every reader takes one as its project.
    ///
    /// # Errors
    ///
    /// [`OpenError`] when the project cannot be opened ([`OpenError::Ewz`] for a refused `.ewz`); integrity findings
    /// are in the report.
    pub fn open_reader_with(
        dir: &Path,
        app_version: &str,
        subcommand: &str,
        memo: MemoMode,
    ) -> Result<(Session, OpenReport), OpenError> {
        if ewz::is_ewz(&ew_store::OsVfs, dir) {
            return Session::open_ewz_with(dir, StoreOptions::new(app_version), subcommand, memo);
        }
        let mut store = StoreOptions::new(app_version);
        store.mode = ew_store::OpenMode::ReadOnly;
        store.state_dir = None;
        let options = SessionOptions {
            origin: Origin::Cli {
                subcommand: subcommand.to_owned(),
                confirmed: false,
            },
            memo,
            ..SessionOptions::default()
        };
        Session::open(dir, store, options, Recovery::Keep)
    }

    /// Builds the read-only SQL projection of the current snapshot (ADR-0017 decision 3: `ew sql`, exports and
    /// release checks build it on their own fork at the opened generation, so it is fresh by construction).
    /// `checks` fills `api_v1_message`; `None` leaves it empty. `api_v1_meta` carries the revision, the store
    /// generation and this program's version.
    ///
    /// # Errors
    ///
    /// [`sql::BuildError`] when SQLite fails while the tables are written.
    pub fn sql_projection(
        &self,
        checks: Option<&checks::CheckReport>,
    ) -> Result<sql::Projection, sql::BuildError> {
        let world = self.world();
        let input = sql::BuildInput {
            rev: i64::try_from(world.rev.0).ok(),
            generation: self.store().and_then(|s| i64::try_from(s.generation()).ok()),
            ew_version: env!("CARGO_PKG_VERSION"),
            as_of: None,
            checks,
        };
        sql::Projection::build(&self.query(), &input)
    }

    /// The shipped check scheme the project names for a run in `mode` (`settings.extra.checks`, set by
    /// `project.checks.set`): `release_scheme` for [`checks::CheckMode::Release`] (the release gate and
    /// `ew check`), `active_scheme` for [`checks::CheckMode::Online`]. `None` when the project names none or
    /// names a scheme that does not ship (a newer or damaged file): the caller's default applies.
    pub fn project_check_scheme(&self, mode: checks::CheckMode) -> Option<&'static checks::Scheme> {
        checks::scheme(&self.project_check_scheme_name(mode)?)
    }

    /// The name the project gives the check scheme of a run in `mode` (the member [`Session::project_check_scheme`]
    /// reads), whether or not this build ships it; `None` when the project names none. `ew check` prints a notice for
    /// a name this build does not ship before it falls back to the mode's default. The lookup
    /// is `ew-checks`' ([`checks::project_scheme_name`]), which the open-items list shares.
    pub fn project_check_scheme_name(&self, mode: checks::CheckMode) -> Option<String> {
        checks::project_scheme_name(&self.query(), mode)
    }

    /// Runs the check scheme `scheme` in `mode` over the current snapshot through the session's memo store
    /// (doc 15 §3): the findings, the totals and `ew check`'s exit code ([`checks::CheckReport`]). With merge evidence the
    /// model does not hold ([`Session::merge_evidence`]), EW-CORE-013's groups join a run in a mode that runs the rule,
    /// online (the window: the message panel, its counts, the property grid's chips) and release.
    pub fn check(&self, scheme: &checks::Scheme, mode: checks::CheckMode) -> checks::CheckReport {
        self.check_over(&self.query(), scheme, mode, Vec::new())
    }

    /// [`Session::check`] with the integrity findings of opening the project joined (`opened`, [`integrity_items`]):
    /// `ew check`'s report, where in release mode the "n r" errors count and set the exit code (doc 15 §4.2).
    pub fn check_opened(
        &self,
        scheme: &checks::Scheme,
        mode: checks::CheckMode,
        opened: &OpenReport,
    ) -> checks::CheckReport {
        self.check_over(&self.query(), scheme, mode, integrity_items(opened))
    }

    /// [`Session::check`] over the snapshot of `q`, with the integrity findings `integrity` joined.
    pub(crate) fn check_over(
        &self,
        q: &Q,
        scheme: &checks::Scheme,
        mode: checks::CheckMode,
        integrity: Vec<checks::IntegrityItem>,
    ) -> checks::CheckReport {
        let evidence = checks::Evidence {
            integrity,
            merged: self.merge_evidence(),
            layout: self.layout_evidence(q, scheme, mode),
        };
        let mut report = checks::run_with(q, scheme, mode, evidence);
        new_project::offer_generic_stock(q, &mut report);
        report
    }

    /// The project-integrity check of `ew check --integrity` (FR-CHK-012):
    /// the store's integrity findings of opening it (`opened`) and every registered rule whose ID lies in EW-CORE-001
    /// to -019 (EW-CORE-011's conflict records and EW-CORE-013's collisions after a merge), in release mode, with merge
    /// evidence as [`Session::check`] takes it. Its exit code is 1 on any error.
    pub fn check_integrity(&self, opened: &OpenReport) -> checks::CheckReport {
        let q = self.query();
        let integrity: Vec<&'static dyn checks::Rule> = checks::rules()
            .iter()
            .copied()
            .filter(|r| {
                r.meta()
                    .id
                    .strip_prefix("EW-CORE-")
                    .and_then(|n| n.parse::<u32>().ok())
                    .is_some_and(|n| (1..=19).contains(&n))
            })
            .collect();
        let evidence = checks::Evidence {
            integrity: integrity_items(opened),
            merged: self.merge_evidence(),
            ..checks::Evidence::default()
        };
        match checks::run_table_rules(
            &q,
            &INTEGRITY_RUN,
            checks::CheckMode::Release,
            &integrity,
            evidence,
        ) {
            Ok(report) => report,
            Err(cycle) => panic!("{cycle}"),
        }
    }

    /// Whether the project carries merge evidence the model does not hold: its manifest is a merged one
    /// (`merged: true`), a merge or rebase is in progress in its git worktree, or [`Session::assume_merged`] was called
    /// (`ew check --integrity --after-merge`, the post-merge hook). Conflict records, the model's own evidence, are
    /// EW-CORE-013's rule's.
    pub fn merge_evidence(&self) -> bool {
        let Some(p) = self.persistence.as_ref() else {
            return false;
        };
        p.watch.after_merge
            || p.store.manifest().is_some_and(|m| m.merged)
            || git::merging(&**p.store.vfs(), p.store.root()).unwrap_or(false)
    }

    /// Counts the project as just merged for EW-CORE-013 ([`Session::merge_evidence`]): `ew check --integrity
    /// --after-merge`, which the post-merge hook runs.
    pub fn assume_merged(&mut self) {
        if let Some(p) = self.persistence.as_mut() {
            p.watch.after_merge = true;
        }
    }

    /// Writes the session's model as a new project into `dir` (a directory without a project) and keeps
    /// it as the session's project (Save As, doc 05 §5.5). Once the new project exists, the previous one is
    /// closed cleanly: its journal (the edits that are now saved in the new project) is deleted and its lock
    /// released, so reopening it neither offers to recover them nor opens it read-only. When the
    /// write fails, the previous project and its journal stay as they were.
    ///
    /// # Errors
    ///
    /// [`OpenError`] when the directory holds a project, the lock is held or the write fails.
    pub fn create(&mut self, dir: &Path, store: StoreOptions) -> Result<(), OpenError> {
        let model = self.engine.model().clone();
        let store = Store::create(dir, &model, store)?;
        let _ = self.archives_beside.set(store.root().to_path_buf());
        let previous = self.persistence.replace(Persistence {
            beat: store.now(),
            store,
            unsaved: BTreeSet::new(),
            numbered: BTreeSet::new(),
            recovered: false,
            refusal: None,
            consented: false,
            backup: None,
            watch: external_change::Watch::default(),
            dropped: Vec::new(),
        });
        if let Some(p) = previous {
            p.store.close();
        }
        self.engine.mark_saved();
        Ok(())
    }

    /// The first record, in the integrity check's order, that names a library copy the open
    /// dropped as damaged, as the device's tag, the copy's project-relative file and, from the installed libraries, the
    /// copy's part, with the copy and that record in words; when the model passes the check, the
    /// first copy the open dropped that no record names ([`DamagedCopy::left_out`]); `None` when there is neither. A
    /// project with a named one is read-only, and [`Session::create`] refuses it: a copy without the damaged file would
    /// not open.
    pub fn damaged_copy(&self) -> Option<DamagedCopy> {
        let model = self.engine.model();
        let (referrer, kind, copy) = match model.integrity_check() {
            Err(ModelError::Invariant { id, keys, .. }) => {
                let (&[referrer, (kind, copy)], true) = (keys.as_slice(), id == ew_model::REFS_RESOLVE)
                else {
                    return None;
                };
                (Some(referrer), kind, copy)
            }
            Err(_) => return None,
            // A dropped copy that only another copy's library link names, or nothing.
            Ok(()) => {
                let &(kind, copy) = self.persistence.as_ref()?.dropped.first()?;
                (None, kind, copy)
            }
        };
        let file = ew_format::FilePath::lib(ew_format::lib_dir(kind)?, copy).to_string();
        let q = self.query();
        let device = referrer.and_then(|referrer| match referrer.0 {
            ew_schema::Kind::Device => Some(referrer.1.cast()),
            ew_schema::Kind::Function => q.functions().get(referrer.1.cast()).and_then(|f| f.device),
            ew_schema::Kind::Representation => q
                .table::<ew_schema::Representation>()
                .get(referrer.1.cast())
                .and_then(|r| r.functions.iter().find_map(|f| q.functions().get(*f)?.device)),
            _ => None,
        });
        let device = device.map(|d| short_tag(&q, d));
        let installed = self.installed_document(kind, copy);
        let part = match &installed {
            Some((LibDocument::Part(c), library)) => Some((c.item.part_number.to_string(), library.clone())),
            _ => None,
        };
        let words =
            ew_commands::damaged_copy_words(model, kind, installed.as_ref().map(|(d, _)| d), referrer);
        // A Save As leaves out every dropped copy no record names, and names them all.
        let left_out_words = match referrer {
            Some(_) => Vec::new(),
            None => self
                .persistence
                .as_ref()
                .map(|p| p.dropped.as_slice())
                .unwrap_or_default()
                .iter()
                .map(|&(kind, copy)| {
                    let installed = self.installed_document(kind, copy);
                    ew_commands::damaged_copy_words(model, kind, installed.as_ref().map(|(d, _)| d), None)
                })
                .collect(),
        };
        // The update is offered for the copy the banner names, or for any copy of a banner that names them all.
        let in_library = match referrer {
            Some(_) => installed.is_some(),
            None => self.persistence.as_ref().is_some_and(|p| {
                p.dropped
                    .iter()
                    .any(|&(kind, copy)| self.installed_document(kind, copy).is_some())
            }),
        };
        Some(DamagedCopy {
            device,
            file,
            part,
            words,
            left_out: referrer.is_none(),
            left_out_words,
            in_library,
        })
    }

    /// Update from library of the damaged library copies: every copy the open dropped
    /// as damaged that an installed library holds is read and checked as `library.embed` reads a library's document,
    /// before anything is written, and the store then writes those copies over their damaged files in one save
    /// ([`Store::update_damaged_copies`]); a copy no library holds, or whose document the check refuses, stays damaged
    /// and is named. The session is not opened again: its caller opens the project again, writable when the integrity
    /// check passes.
    ///
    /// # Errors
    ///
    /// The refusal in words, nothing written: no copy can be updated from a library, the libraries' versions would
    /// leave a project that does not open, another session holds the project, the project is read-only for another
    /// reason or has other integrity findings, or the save fails.
    pub fn update_damaged_copies(&mut self) -> Result<CopiesUpdated, Text> {
        let dropped = self
            .persistence
            .as_ref()
            .map(|p| p.dropped.clone())
            .unwrap_or_default();
        if dropped.is_empty() {
            return Ok(CopiesUpdated::default());
        }
        let model = self.engine.model().clone();
        let mut engine = ew_commands::Engine::new(
            model.clone(),
            ew_commands::EngineOptions {
                prevent: Some(Box::new(crate::ShippedPrevent)),
                ..ew_commands::EngineOptions::default()
            },
        );
        let mut done = CopiesUpdated::default();
        let mut keys = BTreeSet::new();
        for &(kind, copy) in &dropped {
            let installed = self.installed_document(kind, copy);
            let words =
                ew_commands::damaged_copy_words(&model, kind, installed.as_ref().map(|(d, _)| d), None);
            let Some(value) = installed.and_then(|(doc, _)| serde_json::to_value(&doc).ok()) else {
                done.not_updated.push(words);
                continue;
            };
            // The library's current version is written, named by its version: the damaged copy's
            // own version cannot be read, so the change is not classified.
            let version = value["version"].as_str().unwrap_or_default().to_owned();
            let cmd = ew_commands::commands::EmbedLibraryCopies { copies: vec![value] };
            let Ok(cmd) = AnyCommand::of(&cmd) else {
                done.not_updated.push(words);
                continue;
            };
            match engine.execute(&cmd) {
                Ok(_) => {
                    keys.insert((kind, copy));
                    done.updated
                        .push(text!("refusal-words-copy-at-version", words, version));
                }
                // The library's version breaks a record of the project (an invariant or a prevent rule of the
                // engine's own check): the misfit, nothing written.
                Err(ew_commands::CmdError::Model(..) | ew_commands::CmdError::Prevented { .. }) => {
                    return Err(text!("refusal-update-copies-misfit"));
                }
                Err(_) => done.not_updated.push(words),
            }
        }
        let (Some(p), false) = (self.persistence.as_mut(), keys.is_empty()) else {
            let all = ew_commands::comma_joined(done.not_updated.clone());
            return all.map_or(Ok(done), |all| {
                Err(text!("refusal-update-copies-no-library", all))
            });
        };
        // The project must open after it: every violation left is one the copies still damaged explain.
        let missing: BTreeSet<AnyKey> = dropped.iter().filter(|k| !keys.contains(*k)).copied().collect();
        if ew_model::unexplained_by_dropped_copies(&engine.model().integrity_violations(), &missing).is_some()
        {
            return Err(text!("refusal-update-copies-misfit"));
        }
        match p.store.update_damaged_copies(engine.model(), &keys) {
            Ok(_) => Ok(done),
            Err(ew_store::SaveError::ReadOnly(ReadOnlyReason::LockedBy(_))) => {
                Err(text!("refusal-update-copies-locked"))
            }
            Err(ew_store::SaveError::ReadOnly(ReadOnlyReason::Integrity)) => {
                Err(text!("refusal-update-copies-findings"))
            }
            Err(ew_store::SaveError::ReadOnly(_)) => Err(text!("refusal-update-copies-read-only")),
            Err(e) => Err(text!("refusal-update-copies-save", save_error_text(&e))),
        }
    }

    /// The document of `kind` and the library's name of the installed item whose copy ID is `copy`: the
    /// words of a damaged copy, whose own file cannot be read.
    fn installed_document(
        &self,
        kind: ew_schema::Kind,
        copy: ew_ids::Id<()>,
    ) -> Option<(LibDocument, String)> {
        let item_id = |d: &LibDocument| d.copy_meta().map(|c| c.item_id);
        let libraries = self.libraries();
        libraries.libraries().into_iter().find_map(|info| {
            libraries
                .documents(info.id, kind)
                .into_iter()
                .find(|d| {
                    item_id(d).is_some_and(|i| ew_ids::v5::lib_copy_id::<()>(info.id, i.as_uuid()) == copy)
                })
                .map(|d| (d, info.name.clone()))
        })
    }

    /// Saves the current model (doc 05 §5.2): only the files of the transactions since the last save,
    /// nothing at all for an unchanged project. On success the history gets its saved marker.
    ///
    /// # Errors
    ///
    /// [`SaveError`]; without a project directory, [`SaveError::ReadOnly`] with
    /// [`ReadOnlyReason::Requested`]. After the commit point of this
    /// save ([`SaveError::Incomplete`] of a generation above the one before the call) the generation is
    /// decided: the session counts as saved and the store completes the save by roll-forward (at the next save or the
    /// next open). Every other error, [`SaveError::PendingIncomplete`] (an earlier save is
    /// still incomplete) included, wrote nothing of this model: the session stays dirty and keeps its dirty
    /// set for the next save.
    ///
    /// A project with changes saved by a session that has a date ([`Session::set_today`]) first takes that date as its
    /// edited date (`master.edited`, which the title block's Saved cell and an export's date print), folded into the
    /// last undo step (one undo takes it back with that edit), unless it holds that date already; a project saved
    /// without a change keeps its date.
    pub fn save(&mut self) -> Result<SaveReport, SaveError> {
        self.stamp_edited();
        let model = self.engine.model().clone();
        let Some(p) = &mut self.persistence else {
            return Err(SaveError::ReadOnly(ew_store::ReadOnlyReason::Requested));
        };
        // A held external change: nothing is written until it is applied or reads.
        Session::external_hold(p)?;
        // The first save of a migrated project after the consent: the backup, verified, before any project byte;
        // a read-only session writes neither.
        if p.consented
            && p.backup.is_none()
            && *p.store.access() == Access::Edit
            && let Some(from) = p.store.migrated_from()
        {
            p.backup = Some(write_upgrade_backup(&p.store, from)?);
            p.store.confirm_upgrade();
        }
        let before = p.store.generation();
        // The numbers the step on open gave go to disk with the first save that writes an edit.
        if !p.unsaved.is_empty() {
            p.unsaved.append(&mut p.numbered);
        }
        let result = p.store.save(&model, Changes::Keys(&p.unsaved));
        // Only edits that are on disk, or decided and durable in an intent, leave the dirty set:
        // never on the strength of an earlier save's outcome.
        let on_disk = match &result {
            Ok(_) => true,
            Err(SaveError::Incomplete { generation, .. }) => *generation > before,
            Err(_) => false,
        };
        if on_disk {
            p.unsaved.clear();
            p.recovered = false;
            self.engine.mark_saved();
        }
        result
    }

    /// The date the next saves with changes write as the project's edited date (a person's save: the window sets it
    /// for its Save and clears it after, so a save a step makes itself, as an approval's, keeps the date the
    /// sign-off covers; `ew`'s editing commands set `SOURCE_DATE_EPOCH`'s). `None`: no date is written.
    pub fn set_today(&mut self, today: Option<ew_schema::Date>) {
        self.today = today;
    }

    /// The edited date of a save ([`Session::save`]): the session's date on a project with changes that holds
    /// another one, stamped without pushing onto or emptying the redo stack.
    fn stamp_edited(&mut self) {
        let Some(today) = self.today else {
            return;
        };
        if self
            .persistence
            .as_ref()
            .is_none_or(|p| *p.store.access() != Access::Edit)
            || !self.is_dirty()
        {
            return;
        }
        let before = self.engine.model().clone();
        if self.engine.stamp_edited(today) {
            self.committed(&before, "fields.set");
        }
    }

    /// The user's consent to converting a project that opened migrated from an older format
    /// ([`OpenReport::migrated_from`]), kept in memory: the next [`Session::save`] first writes the
    /// backup `<project folder>.pre-<format>.ewz` beside the project folder (`-2`, `-3` and so on past a name that holds
    /// another file), read back and verified, and then saves in this version's format. A session closed before that
    /// save writes nothing, and the next open asks again. Nothing for a project that was not migrated.
    pub fn confirm_upgrade(&mut self) {
        if let Some(p) = &mut self.persistence {
            p.consented = true;
        }
    }

    /// The backup the first save after [`Session::confirm_upgrade`] wrote (or reused), once written.
    pub fn upgrade_backup(&self) -> Option<&Path> {
        self.persistence.as_ref().and_then(|p| p.backup.as_deref())
    }

    /// The lock heartbeat (doc 05 §7.2); call it every [`ew_store::HEARTBEAT`].
    ///
    /// # Errors
    ///
    /// An I/O error touching the lock.
    pub fn heartbeat(&mut self) -> std::io::Result<LockState> {
        match &mut self.persistence {
            Some(p) => p.store.heartbeat(),
            None => Ok(LockState::NotHeld),
        }
    }

    /// The heartbeat when [`ew_store::HEARTBEAT`] has passed since the last one: what the window's disk poll and a
    /// command log's lines call, so that a project open for an hour keeps its lock (doc 05 §7.2). An I/O error leaves
    /// the lock held, to be tried again at the next call.
    pub(crate) fn heartbeat_if_due(&mut self) {
        let Some(p) = self.persistence.as_mut() else {
            return;
        };
        let now = p.store.now();
        if now.duration_since(p.beat).is_ok_and(|d| d >= ew_store::HEARTBEAT) && p.store.heartbeat().is_ok() {
            p.beat = now;
        }
    }

    // ---------------------------------------------------------------------------------------------------------
    // The asset purge

    /// What `project.assets.purge` would delete now (the preview, doc 05 §13.3): the asset files of the project
    /// directory whose hash no project file and no undo or redo entry of this session mentions. A session without a
    /// project directory has no asset files: its plan is empty.
    ///
    /// # Errors
    ///
    /// [`PurgeError`]: a read-only session, unsaved changes, quarantined lines, a crashed session's journal, an
    /// incomplete save, an external change, an unreadable file.
    pub fn purge_preview(&self) -> Result<PurgePlan, PurgeError> {
        let Some(p) = self.persistence.as_ref() else {
            return Ok(PurgePlan::default());
        };
        if self.is_dirty() || !p.unsaved.is_empty() || p.recovered {
            return Err(PurgeError::Unsaved);
        }
        let keep = self.undo_assets()?;
        p.store.purge_plan(&keep)
    }

    /// Runs the asset purge (doc 05 §13.3): deletes the files of [`Session::purge_preview`], or only those of
    /// `only` (every one must still be purgeable, else [`PurgeError::Stale`] and nothing goes), through the save
    /// protocol, and records `project.assets.purge` as a marker line in the history. The model does not change.
    ///
    /// # Errors
    ///
    /// The refusals of [`Session::purge_preview`], [`PurgeError::Stale`], and [`PurgeError::Save`] when the save
    /// fails (an incomplete save above the old generation removed the files: the marker is recorded then too).
    pub fn purge_assets(
        &mut self,
        only: Option<&BTreeSet<ew_schema::Sha256>>,
    ) -> Result<(PurgePlan, SaveReport), PurgeError> {
        self.purge_files(only)
            .map(|(plan, report, _marker)| (plan, report))
    }

    /// The purge and its marker line; the receipt is the marker's (`Err` only if the engine refused the marker, which
    /// commits no ops; the files are removed then all the same).
    #[allow(clippy::type_complexity)]
    fn purge_files(
        &mut self,
        only: Option<&BTreeSet<ew_schema::Sha256>>,
    ) -> Result<(PurgePlan, SaveReport, Result<Receipt, CmdError>), PurgeError> {
        // `HumanOnly`: judged before any file is touched, by the session's origin.
        if !<PurgeAssets as ew_commands::Command>::meta()
            .exposure
            .allows(&self.submit_origin)
        {
            return Err(PurgeError::HumanOnly);
        }
        let dirty = self.is_dirty();
        let keep = self.undo_assets()?;
        let model = self.engine.model().clone();
        let before = self.persistence.as_ref().map_or(0, |p| p.store.generation());
        let result = match self.persistence.as_mut() {
            // No project directory: no asset files, nothing to purge.
            None => match only {
                Some(listed) if !listed.is_empty() => {
                    Err(PurgeError::Stale(listed.iter().copied().collect()))
                }
                _ => Ok((PurgePlan::default(), SaveReport::default())),
            },
            Some(p) if dirty || !p.unsaved.is_empty() || p.recovered => Err(PurgeError::Unsaved),
            Some(p) => p.store.purge(&model, &keep, only),
        };
        // The files that went (or go by roll-forward, after the commit point of an incomplete save).
        let listed = match &result {
            Ok((plan, _)) => plan.hashes(),
            Err(PurgeError::Save {
                error: SaveError::Incomplete { generation, .. },
                plan,
            }) if *generation > before => plan.hashes(),
            Err(_) => {
                return result.map(|(plan, report)| (plan, report, Err(CmdError::internal("unreachable"))));
            }
        };
        // The marker line, with the files that went as the command's parameters.
        let cmd = PurgeAssets {
            assets: Some(listed.iter().map(ToString::to_string).collect()),
        };
        let receipt = self
            .engine
            .preview(&cmd)
            .and_then(|preview| self.engine.commit(preview));
        result.map(|(plan, report)| (plan, report, receipt))
    }

    /// The asset hashes the undo and redo entries mention (kept by the purge).
    fn undo_assets(&self) -> Result<BTreeSet<ew_schema::Sha256>, PurgeError> {
        self.engine
            .history()
            .asset_mentions()
            .map_err(|e| PurgeError::Io {
                path: "the undo history".to_owned(),
                error: std::io::Error::other(e.to_string()),
            })
    }

    /// Refuses the preview of `project.assets.purge` when the purge would be refused.
    fn purge_gate(&self, name: &str) -> Result<(), CmdError> {
        if name != PurgeAssets::NAME {
            return Ok(());
        }
        self.purge_preview()
            .map(|_| ())
            .map_err(|e| CmdError::rejected(PurgeAssets::NAME, purge_refusal(&e)))
    }

    /// [`Session::commit`] of a `project.assets.purge` preview: the purge with the listed hashes.
    fn commit_purge(&mut self, preview: Preview, cmd: &PurgeAssets) -> Result<Receipt, CmdError> {
        let rejected = |e: PurgeError| CmdError::rejected(PurgeAssets::NAME, purge_refusal(&e));
        let listed = cmd.listed()?;
        // `HumanOnly`, judged by the preview's own origin too (the session's is judged in `purge_files`), so that the
        // guard does not rest on the engine refusing a non-human preview before it exists.
        let exposure = <PurgeAssets as ew_commands::Command>::meta().exposure;
        if !exposure.allows(preview.origin()) {
            return Err(CmdError::Exposure {
                command: PurgeAssets::NAME.into(),
                exposure,
                origin: preview.origin().clone(),
            });
        }
        drop(preview);
        match self.purge_files(listed.as_ref()) {
            Ok((_, _, receipt)) => receipt,
            Err(e) => Err(rejected(e)),
        }
    }

    /// The project directory's store, if the session has one.
    pub fn store(&self) -> Option<&Store> {
        self.persistence.as_ref().map(|p| &p.store)
    }

    /// Why [`Recovery::Apply`] did not replay the crashed session's journal at [`Session::open`]: the base moved and
    /// both sides changed a field ([`RecoverError::Replay`] with [`ReplayError::Collisions`]), the journal does not
    /// replay, or it could not be journalled again. `None` when it replayed, or with another [`Recovery`].
    pub fn recovery_refusal(&self) -> Option<&RecoverError> {
        self.persistence.as_ref().and_then(|p| p.refusal.as_ref())
    }

    /// "Discard" after the user confirmed it (`ew recover --discard`): deletes the summarised journal of a crashed
    /// session ([`OpenReport::recovery`]) and only that one; the other crashed sessions' journals stay and are offered
    /// at the next open, one at a time. Returns whether a journal was deleted.
    pub fn discard_recovery(&mut self) -> bool {
        let Some(p) = self.persistence.as_mut() else {
            return false;
        };
        if p.store.recovery().is_none() {
            return false;
        }
        p.store.discard_recovery();
        p.refusal = None;
        true
    }

    /// A clean close (doc 05 §8.1): deletes this session's journal and releases the lock. Unsaved changes
    /// are discarded; save first to keep them.
    pub fn close(self) {
        if let Some(p) = self.persistence {
            p.store.close();
        }
    }
}
