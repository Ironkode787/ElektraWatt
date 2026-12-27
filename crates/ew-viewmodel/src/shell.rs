// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The shell model: all application state of the desktop shell and its one
//! mutating entry point, [`ShellModel::dispatch`].
//!
//! The model owns the settings, the optional open project (its `Session`, directory and access mode), the current
//! page, the banner, the palette and dialog state, and the record of committed `command.run` steps. It reaches the
//! project only through `ew_api::Session`. The egui frame (`ew-ui`) and the headless runner call `dispatch` for
//! every menu item, palette entry, shortcut and dialog result and read the getters to paint or to describe, so
//! anything the headless mode cannot do the shell does not do.

use std::cell::Cell;
use std::path::{Path, PathBuf};

use ew_api::commands::{Command as _, SetProfile};
use ew_api::output::{ExportOptions, ExportPages, PageRow, PageSelection, Uuid};
use ew_api::{AnyCommand, CmdError, CmdLog, CmdLogError, DynCommand, OpenError, OpenReport, Session};
use serde_json::{Map, Value, json};

use crate::actions;
use crate::canvas::{CanvasBackend, HEADLESS_PANE};
use crate::key;
use crate::layout::Layout;
use crate::navigator::PageNavigator;
use crate::properties::{MacroInsert, PasteChoice, TableImportCard, WiresCard};
use crate::settings::{self, Settings};
use crate::status;
use crate::strings;
use crate::strings::Key;

mod canvas_actions;
// A PLC card continued on pages of its own.
mod card_pages;
mod creation;
mod forms;
// The getters the window and the headless runner read.
mod getters;

pub mod plc;

pub mod fluid;

// The closed sets of a form field's choices.
pub mod choices;
mod clipboard;
// The library copies a command carries.
mod copies;
// The canvas context menu's entries that fit the thing under the pointer.
mod context_menu;
pub mod part_chooser;
pub mod parts;
pub mod parts_map;
pub mod parts_place_state;
pub mod schematic;
pub mod start;
// What File ▸ Import… takes and the state of its cards and jobs.
mod imports;
pub use imports::{DrawingKind, EplanKind, EplanStep};
// The collaboration state: the cloud environment, the merge driver and the state banner.
mod collab;
// The imports whose reading runs as a job.
mod read_jobs;
// Edit ▸ Bridge terminals.
mod bridge;
// The Preview tab, the renumber dialogs and the purge.
mod bulk;
mod delete;
mod find;
pub mod pages;
// The natural order of names.
pub(crate) mod natural;
// The export job, the notifications, the recovery dialog.
mod jobs;
pub(crate) use jobs::file_url_of;
pub mod cabinet;
pub use cabinet::features::GlandNote;
pub use cabinet::layout::PlaceCard;
// The message panel.
mod messages;
mod move_page;
mod navigation;
pub(crate) mod navigators;
pub(crate) use navigators::undrawn_port;
// The PLC and Fluid tabs' own entries: workspaces, guides, panels, pages and pickers of a discipline.
mod command_tabs;
mod palette;
// Swap cores, and Delete and F2 in navigator trees.
mod row_ops;
mod table;
pub use start::recent::{LastOpened, RecentRow, StartPage, StartsFrom};
pub mod symbol_document;
pub mod what_picker;
pub use start::templates::{NewProjectDialog, StartLine, TemplateRow, TemplatesDialog};
pub mod outputs;
pub mod properties;
// A navigator table's export and import.
mod table_file;
pub(crate) mod tools;
// Where the outcome of an act of the window is said.
mod said;
// What a change of a potential did to its wires.
mod potentials;
// The typed readers of the selection.
mod selected;
// What the form What comes in here holds and how it fills itself.
mod supply_rows;
// The entries a cylinder sensor's menus and rows offer.
mod sensor_menu;
// What a placing draws after its first box: a card's further shares, a valve terminal's further parts.
mod placed_shares;
// A valve terminal's parts as the window changes them.
mod terminal_parts;
// The step of the history a commit makes: its name, and several commands as one step.
mod steps;
// The history panel and context restore.
mod undo_panel;
// The wiring tools' host duties.
mod wiring;
mod workspaces;
// The user's keymap and the keymap editor.
mod keymaps;

// The ways out of a project, and what they ask first.
pub mod leave;
// The text a person types, held until its field takes it.
pub mod typed;
// The one-time tips, the glossary pane and the wire-colour view.
mod glossary;
mod tips;
mod wire_colours;
// The file dialogs' prompts.
mod prompts;
// The revision dialogs' view state.
mod revision_state;
// The title-block paths a cell shows and the people it can print.
mod title_block_paths;
// The words of what the library operations refuse.
mod refusals;
// The words of a kept preview's refusal.
mod preview_refusal;
// The frame: the state every area uses, with the methods that use only it.
mod frame;
// The whole and an area's lens: the views of the shell, and the areas' states.
mod whole;
pub(crate) use frame::Frame;
pub use glossary::GlossaryRow;
use leave::Holder;
pub use parts::macros::MacroVariable;
pub use prompts::{PickKind, Prompt, PromptSpec};
pub use tips::Tip;
use whole::Areas;
pub(crate) use whole::Whole;

pub use bulk::PURGE_LISTED;
pub use creation::{PAGE_TYPES, STRUCTURE_KINDS};
pub use forms::{FormDialog, FormField, FormRow, FormTable, NO_TICK, TICK, TICKED};
pub use navigation::{Focus, ListPages, RECENT_PAGES, SessionCalls, Stop};
pub use navigators::{Chip, DragSource, FindingLook, MAX_CHIPS, ShownRow};
pub use revision_state::RevisionStep;
pub use row_ops::NavRename;
pub use schematic::bond::BOND_KINDS;
pub use schematic::drawing::TextPopup;
pub use tools::SnapIndicator;

/// Who drives the shell: the window or the headless runner. They share `dispatch`; the modes differ only where a
/// person can be asked (a dialog) and a script cannot.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    /// The window: a missing parameter becomes a prompt, unsaved changes become a dialog.
    Gui,
    /// No window: a missing parameter fails the step, unsaved changes fail it unless `discard` is `true`.
    Headless,
}

/// Where the application's read-only resources are (the installation, or the source tree of a development build).
/// The application binary finds them; a missing one disables only the feature that needs it.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Resources {
    /// The sample project directory (`sample.ew`, CC0, NFR-DOC-04): Open sample project, the tutorials, the
    /// wizard's live preview.
    pub sample_dir: Option<PathBuf>,
    /// The starter content (`fndefs`, `forms`, `symbols`) that the QElectroTech import references.
    pub content_dir: Option<PathBuf>,
    /// The built user guide (`index.html` and its pages), which F1 opens in the system browser.
    pub docs_dir: Option<PathBuf>,
    /// The generated third-party notices (`THIRD-PARTY-NOTICES.txt`), shown in the notices dialog.
    pub notices_file: Option<PathBuf>,
    /// The bundled `PRIVACY.md`, which the privacy buttons open; without it they open the repository's
    /// copy ([`crate::about::PRIVACY_URL`]).
    pub privacy_file: Option<PathBuf>,
}

/// Where the shell keeps its files outside projects.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ShellConfig {
    /// The directory of `settings.toml`; `None` when the environment names none (settings are not persisted).
    pub config_dir: Option<PathBuf>,
    /// The directory of the session journals; `None` for the store's default (the OS state directory).
    pub state_dir: Option<PathBuf>,
    /// The application version (the store's identity and the transcript header).
    pub app_version: String,
    /// The user's projects folder, where a tutorial makes its practice project (under `Tutorials`); `None` when the
    /// environment names none (a headless run asks for a folder).
    pub projects_dir: Option<PathBuf>,
    /// The read-only resources.
    pub resources: Resources,
    /// The library tiers the shell's sessions open: the Macros and Libraries navigators, Save as
    /// macro… and the parts picker read them. `None`: the tiers of the settings folder `config_dir` (My parts is then
    /// that folder's), and without a settings folder the compiled-in libraries only, with no file read.
    pub libraries: Option<ew_api::library::LibraryTiers>,
}

impl ShellConfig {
    /// The configuration of the environment: `EW_CONFIG_DIR` when set (journals then go to its `state`
    /// subdirectory, so a test never writes outside its own directory), else the platform directories.
    pub fn from_env(app_version: &str) -> ShellConfig {
        let overridden = config_dir_overridden();
        let config_dir = settings::default_config_dir();
        let state_dir = if overridden {
            config_dir.as_ref().map(|d| d.join("state"))
        } else {
            None
        };
        // Overridden, the projects folder sits in the configuration directory too.
        let projects_dir = if overridden {
            config_dir.as_ref().map(|d| d.join("projects"))
        } else {
            settings::default_projects_dir()
        };
        ShellConfig {
            config_dir,
            state_dir,
            app_version: app_version.to_owned(),
            projects_dir,
            resources: Resources::default(),
            libraries: None,
        }
    }

    /// The configuration of a headless run: `EW_CONFIG_DIR` when set, else no settings directory at all, so
    /// that a script neither reads nor writes the user's own settings and recent projects (its journals still
    /// go to the store's default state directory, where recovery looks for them).
    pub fn isolated_from_env(app_version: &str) -> ShellConfig {
        if config_dir_overridden() {
            ShellConfig::from_env(app_version)
        } else {
            ShellConfig {
                config_dir: None,
                state_dir: None,
                app_version: app_version.to_owned(),
                projects_dir: None,
                resources: Resources::default(),
                libraries: None,
            }
        }
    }

    /// A configuration inside `dir`: settings in `dir`, journals in `dir/state`, the projects folder `dir/projects`.
    pub fn in_dir(dir: &Path, app_version: &str) -> ShellConfig {
        ShellConfig {
            config_dir: Some(dir.to_path_buf()),
            state_dir: Some(dir.join("state")),
            app_version: app_version.to_owned(),
            projects_dir: Some(dir.join("projects")),
            resources: Resources::default(),
            libraries: None,
        }
    }

    /// The same configuration with these library tiers.
    #[must_use]
    pub fn with_libraries(mut self, libraries: Option<ew_api::library::LibraryTiers>) -> ShellConfig {
        self.libraries = libraries;
        self
    }

    /// The same configuration with these resources.
    #[must_use]
    pub fn with_resources(mut self, resources: Resources) -> ShellConfig {
        self.resources = resources;
        self
    }
}

/// The screen the window shows ([`Whole::screen`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    /// The first-run flow.
    FirstRun,
    /// The company-standard wizard.
    Wizard,
    /// Parts, the one place for parts and symbols (doc 07 §5), over the project.
    Parts,
    /// The open project: its pages, navigators and panes.
    Project,
    /// The start page, with no project open.
    Start,
}

impl Screen {
    /// Every screen, in [`Screen::place`]'s order: what a test walks to be sure that no screen is left out.
    pub const ALL: [Screen; 5] = [
        Screen::FirstRun,
        Screen::Wizard,
        Screen::Parts,
        Screen::Project,
        Screen::Start,
    ];

    /// The screen's place in [`Screen::ALL`]. The match is exhaustive: a screen added to the enum fails the build here,
    /// and the test of the list fails until it is in it.
    pub const fn place(self) -> usize {
        match self {
            Screen::FirstRun => 0,
            Screen::Wizard => 1,
            Screen::Parts => 2,
            Screen::Project => 3,
            Screen::Start => 4,
        }
    }
}

/// What a dispatched action did.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Outcome {
    /// The action ran.
    Done,
    /// The action is disabled now; the text says why (a key of the shell's with its arguments, rendered by
    /// [`strings::render`]).
    Refused {
        /// Why.
        reason: ew_api::Text,
    },
    /// The action ran and failed, or its parameters were wrong.
    Failed {
        /// What went wrong, without file system paths: worded in the window's language when it is made, so a state that
        /// keeps it ([`strings::Kept::said`]) drops it on a language switch.
        message: String,
    },
}

impl Outcome {
    /// The refusal whose reason is the text of `reason_key`.
    pub fn refused(reason_key: Key<'static>) -> Self {
        Self::Refused {
            reason: reason_key.into(),
        }
    }
}

/// How the open project can be used.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AccessMode {
    /// This session holds the project's lock and may save.
    Edit,
    /// Reading only, for the reason whose text key this is.
    ReadOnly {
        /// The key of the reason text.
        reason_key: Key<'static>,
    },
}

/// An action that waits for the user's answer to an unsaved-changes dialog.
#[derive(Clone, PartialEq, Debug)]
pub struct Pending {
    /// The action to run again with `discard` set (or after a save).
    pub action: &'static str,
    /// Its parameters.
    pub params: Value,
    /// The toast of Cancel, where Cancel drops something done meanwhile (a report import read while the project
    /// changed); `None`: Cancel says nothing.
    pub cancelled: Option<Key<'static>>,
}

/// A group of the import card: the kinds of findings of one severity.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ImportGroup {
    /// The key of the group's heading: what its findings ask of the reader.
    pub heading_key: Key<'static>,
    /// One kind a row, the most frequent first: its count and its rule's code.
    pub kinds: Vec<(usize, String)>,
}

impl ImportGroup {
    /// The group's heading in the window's language.
    pub fn heading(&self) -> &'static str {
        strings::text(self.heading_key)
    }

    /// The group's rows in the window's language: the count and the rule's title.
    pub fn rows(&self) -> Vec<String> {
        self.kinds
            .iter()
            .map(|(count, rule)| {
                let title = ew_api::checks::messages::title(rule, strings::rule_language())
                    .or_else(|| ew_api::checks::rule(rule).map(|r| r.meta().title()))
                    .unwrap_or_else(|| rule.clone());
                strings::format(key!("import-card-row"), &[&count.to_string(), &title])
            })
            .collect()
    }
}

/// A dialog of the shell.
#[derive(Clone, PartialEq, Debug)]
pub enum Dialog {
    /// Help, About.
    About,
    /// Help, Keyboard shortcuts.
    Shortcuts,
    /// Save, Discard or Cancel before an action that would lose changes.
    ConfirmDiscard {
        /// What runs after the answer.
        pending: Pending,
        /// Whether the changes are the symbol editor's draft (Save symbol, Discard, Cancel), not the project's.
        symbol: bool,
    },
    /// Page, Go to page or cell: a folio or a cell typed by the user.
    GotoPage {
        /// The text of the field.
        text: String,
    },
    /// Help, Third-party notices.
    Notices,
    /// A dialog that start alone opens.
    Start(start::dialogs::StartDialog),
    /// A dialog that pages alone opens.
    Pages(pages::dialogs::PagesDialog),
    /// A dialog that outputs alone opens.
    Outputs(outputs::dialogs::OutputsDialog),
    /// View, Workspace, Save layout as: a name typed by the user.
    SaveWorkspace {
        /// The text of the field.
        text: String,
    },
    /// Page ▸ New page, Insert ▸ Structure node, Insert ▸ External reference: the fields of the
    /// action, which Enter dispatches.
    Form(FormDialog),
    /// Recover unsaved changes: opened with the read-only project when an editing open
    /// found the journal of a session that ended with unsaved changes. Recover (`journal.recover`), Open read-only
    /// (`journal.keep`, Escape) or Discard… (`file.discard_journal`); after a failed recovery only the last two.
    Recovery {
        /// The project's directory name.
        name: String,
        /// The unsaved transactions of the journal.
        transactions: usize,
        /// Whether the project on disk is still the journal's base.
        base_matches: bool,
        /// The time of the last change, epoch milliseconds (the window shows it; never in the transcript).
        last_change_ms: u64,
        /// Why the last Recover failed.
        failed: Option<Key<'static>>,
    },
    /// Tools, Purge unused images: the image files that go, which undo does not bring back;
    /// Purge (`project.assets.purge` with `confirm`) or Cancel (Escape).
    ConfirmPurge {
        /// The unused image files that are deleted, in their order.
        files: Vec<String>,
        /// The assets they hold (the parameter of the purge).
        assets: Vec<String>,
    },
    /// A dialog that parts alone opens.
    Parts(parts::dialogs::PartsDialog),
    /// Export DXF… into a folder that holds an earlier DXF set (doc 09 §4.9): its files go, with a person's later
    /// edits to them, which undo does not bring back; Replace (`file.export_dxf` with `confirm`) or Cancel (Escape).
    ConfirmReplaceDxf {
        /// The folder as `file.export_dxf` takes it (never printed).
        dir: String,
        /// Its name.
        folder: String,
        /// The earlier set's files that go.
        files: usize,
    },
    /// File ▸ Import… of EPLAN data: the Data Portal terms notice, the parts an EDZ or a parts XML holds, or
    /// the mappings that fit a report spreadsheet.
    ImportEplan {
        /// The file (never printed).
        path: String,
        /// Its file name.
        name: String,
        /// The step.
        step: EplanStep,
    },
    /// Closing the view of a station not made yet (doc 10 §6): Close without making it, or Cancel. Nothing of the
    /// station is written before Create, so closing loses what was chosen.
    DiscardStation,
    /// A dialog that schematic alone opens.
    Schematic(schematic::dialogs::SchematicDialog),
    /// A dialog that plc alone opens.
    Plc(plc::dialogs::PlcDialog),
    /// A dialog that fluid alone opens.
    Fluid(fluid::dialogs::FluidDialog),
}

/// Where a card was opened: the property grid, the find pane's replace, or the parts table import (the transcript's
/// `origin`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum CardOrigin {
    /// A card that properties alone opens: an edit of the property grid.
    Properties(properties::dialogs::PropertiesCardOrigin),
    /// A replace of the find pane: the query whose hits it writes, so that a stale card runs it again.
    Find {
        /// The query.
        query: crate::find::FindQuery,
        /// The number of hits the replace writes.
        hits: usize,
    },
    /// The Pages navigator's reorder (`pages.reorder`): the card in the Pages pane, with the preview's folio
    /// changes `"<old> → <new>"` in position order.
    Reorder {
        /// The notices of `page.reorder`'s preview, by key: [`reorder_line`](crate::properties::reorder_line) words them
        /// where the card is drawn.
        notices: Vec<ew_api::Text>,
    },
    /// A finding's quick fix (`messages.fix`): the card in the Messages pane, always previewed.
    QuickFix {
        /// The rule ID of the finding.
        rule: String,
    },
    /// The card of a `Bulk` command a dialog built: Page, Renumber pages… (`page.renumber`) and Tools, Renumber
    /// devices… (`numbering.renumber`); its targets and changes are the number of entity changes. Draw ▸ Bond's
    /// `bond.create` (FT row 7 of the G-PP triage) uses the same card with its own reason. Move to page's card says in
    /// `rows`, one line each in the tab's notices, what the move leaves on the page (the selected texts and boxes), and
    /// in `lead` what moves where; Update library's says in `rows` what changes, each part's lines under its name.
    Bulk {
        /// What the command leaves as it stands, or what it changes, one notice each.
        rows: Vec<crate::preview::PreviewNotice>,
        /// What the command does, which the summary leads with, then what its count of items is made of; a keyed text,
        /// worded where the summary is drawn ([`Whole::preview_summary`]).
        lead: Option<ew_api::Text>,
        /// The structure node the window made for the command, with the revision right after (Move layout's New
        /// location): Apply folds the command's undo step into the node's while nothing came between, Cancel takes the
        /// node back; `None` for every other card.
        made: Option<(ew_api::output::Uuid, u64)>,
        /// The card's title key when its command wraps another (a valve terminal's positions with its plugs in
        /// `FixAll`); `None` uses the command's own title.
        title: Option<Key<'static>>,
    },
    /// A gesture of a navigator's table: the card in the navigator's pane, with the gesture's cells, so that
    /// `table.resolve` and `table.drop` rebuild the command and a stale card retargets its rows.
    Table {
        /// The gesture, with its title.
        gesture: crate::navigators::table::TableGesture,
    },
    /// A card that parts alone opens: a macro's insertion.
    Parts(parts::dialogs::PartsCardOrigin),
    /// The paste choice: a paste whose fragment carries another version of a held library copy; the card in
    /// the Preview tab lists the copies and offers Use the project's copy and Update the project's copy (`paste.resolve`).
    /// It previews nothing: its result is the refusal, so Apply stays blocked.
    PasteVersions(Box<PasteChoice>),
    /// The `library.update` card that "Update the project's copy" opens from the pasted fragment's documents:
    /// after its Apply commits, the shell arms the pending paste of `text` again (two commands, two undo steps).
    PasteUpdate {
        /// The clipboard text of the pending paste.
        text: String,
    },
    /// A table round trip's file read against a navigator's table (`navigator.import_table`): the card in the Preview tab with the counts and the per-cell list; Apply commits the import's one
    /// `fields.set_many`.
    TableImport(Box<TableImportCard>),
    /// Route (`layout.route`) over routes a person drew: the card in the Preview tab with the plan's
    /// lead line and one row per connection left unrouted; Apply commits the plan's `layout.apply`.
    Route {
        /// "Route: folio 101. 5 wires get a new route. This includes 2 broken wires that you drew. Nothing has changed yet."
        lead: ew_api::Text,
        /// One row per connection left unrouted, with its reason.
        rows: Vec<ew_api::Text>,
        /// The page's folio (`101`), which the toast names the page by.
        folio: String,
        /// How many wires the plan routes.
        routed: usize,
        /// The routes the plan lays, by connection, as points in page nm: what the canvas draws as the card's ghost,
        /// read once from the plan's `layout.apply` where the card is made.
        ghost: Vec<(ew_api::output::Uuid, Vec<(i64, i64)>)>,
    },
    /// A card that cabinet alone opens: Route on a panel page, Arrange and route, another cabinet for an enclosure's
    /// device.
    Cabinet(cabinet::dialogs::CabinetOrigin),
    /// Renumber wires… (`numbering.renumber_wires`, doc 08 §5.4): the card in the Preview tab with its scope and tick,
    /// which plan it again, its lines and its lead; Apply commits the one renumber.
    Wires(Box<WiresCard>),
    /// A card that pages alone opens: a copy of pages.
    Pages(pages::dialogs::PagesCardOrigin),
    /// A card that fluid alone opens: Drive a cylinder….
    Fluid(fluid::dialogs::FluidCardOrigin),
}

impl CardOrigin {
    /// The transcript's word (`properties`, `find`, `reorder`, `fix`, `bulk`).
    pub fn word(&self) -> &'static str {
        match self {
            CardOrigin::Properties(origin) => origin.word(),
            CardOrigin::Find { .. } => "find",
            CardOrigin::Reorder { .. } => "reorder",
            CardOrigin::QuickFix { .. } => "fix",
            CardOrigin::Bulk { .. } => "bulk",
            CardOrigin::Table { .. } => "table",
            CardOrigin::Parts(origin) => origin.word(),
            CardOrigin::PasteVersions(_) => "paste",
            CardOrigin::PasteUpdate { .. } => "update",
            CardOrigin::TableImport(_) => "table-import",
            CardOrigin::Route { .. } => "route",
            CardOrigin::Cabinet(origin) => origin.word(),
            CardOrigin::Wires(_) => "wires",
            CardOrigin::Pages(origin) => origin.word(),
            CardOrigin::Fluid(origin) => origin.word(),
        }
    }

    /// The lead of a copy of pages' card, which the Preview tab's summary line says; `None` for another card.
    pub(crate) fn pages_lead(&self) -> Option<&ew_api::Text> {
        match self {
            CardOrigin::Pages(origin) => Some(origin.lead()),
            _ => None,
        }
    }

    /// What a card says first in the Preview tab's notices, one line each: a copy of pages' card, the Drive card's
    /// Details (doc 11 §7.1 rule 13); `None` for another card.
    pub(crate) fn notice_rows(&self) -> Option<&[ew_api::Text]> {
        match self {
            CardOrigin::Pages(origin) => Some(origin.rows()),
            CardOrigin::Fluid(fluid::dialogs::FluidCardOrigin::Drive(drive)) => Some(&drive.details),
            _ => None,
        }
    }

    /// The keys of the command's notices that the card's own rows say before Apply, which the Preview tab leaves out:
    /// the Drive card's Details say what its toast and the sensors' notice say after Apply.
    pub(crate) fn retold(&self) -> &'static [&'static str] {
        match self {
            CardOrigin::Fluid(fluid::dialogs::FluidCardOrigin::Drive(_)) => {
                &["notice-drive-added", "notice-sensors-added"]
            }
            _ => &[],
        }
    }

    /// The macro's insertion that the card is for, if it is a macro's card.
    pub(crate) fn macro_insert(&self) -> Option<&MacroInsert> {
        match self {
            CardOrigin::Parts(origin) => origin.macro_insert(),
            _ => None,
        }
    }
}

/// A marker line of the history (view state, never a `History` entry): an export, a recovery.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct HistoryMarker {
    /// The revision it belongs after.
    pub rev: u64,
    /// The text (`Exported PDF to sample.pdf`), worded where it is shown.
    pub text: ew_api::Text,
}

/// A request to the window to open a page of the user guide in the system browser (F1).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DocRequest {
    /// The page and heading below the book's output directory (`how-to/application-window.html#start-page`).
    pub target: String,
    /// The `file://` URL, when the built book is installed; `None` when it is not.
    pub url: Option<String>,
    /// The file `url` opens, below the book's directory (`nl/how-to/application-window.html` in a Dutch window that has
    /// the Dutch book); `None` when the book is not installed (the headless transcript's `doc`).
    pub page: Option<String>,
}

/// A request to the window to ask the user for a path and then dispatch `action` again with it as `param`.
#[derive(Clone, PartialEq, Debug)]
pub struct PromptRequest {
    /// The action to dispatch with the answer.
    pub action: &'static str,
    /// What to ask for.
    pub prompt: Prompt,
    /// The name of the parameter that carries the answer (`dir`, `path`).
    pub param: &'static str,
    /// The other parameters of the action (the `discard` of an Open that already passed the dialog).
    pub params: Value,
    /// The file name a save dialog proposes where the action knows one (a list's, the project's drawings', as the
    /// package names them); `None`: the prompt's own ([`Prompt::spec`]).
    pub file_name: Option<String>,
}

/// The command palette, while it is open.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct PaletteState {
    /// The text of the field.
    pub query: String,
    /// The index of the selected entry among the entries of the query.
    pub selected: usize,
    /// The open parameter form; the list is hidden while it is open.
    pub form: Option<crate::palette::PaletteForm>,
}

/// A status bar note ([`Whole::status_note`]): its text, the project's epoch and revision it was made at, and the
/// page it speaks of (`None`: every page).
type StatusNote = (strings::Kept, Option<u64>, Option<u64>, Option<Uuid>);

/// One `command.run` step that committed, as the command log writes it.
#[derive(Clone, PartialEq, Debug)]
pub struct RecordedCommand {
    /// The command name.
    pub cmd: String,
    /// Its parameters as written in the script.
    pub params: Value,
    /// Whether it is folded into the step before it ([`Whole::fold_since`]): Undo and Redo take both.
    pub folded: bool,
}

/// The committed `command.run` steps of the project of this run.
#[derive(Default)]
struct Record {
    /// The directory the steps belong to; opening another directory starts a new record.
    dir: Option<PathBuf>,
    /// Committed and not undone, in commit order.
    steps: Vec<RecordedCommand>,
    /// Taken back by undo, most recent last; redo restores them.
    undone: Vec<RecordedCommand>,
    /// `steps` as they were at the last save: what the project on disk holds. A close or a discard puts the steps
    /// back to this, so what a reopen finds is what the record says, whatever was undone past a save.
    saved_steps: Vec<RecordedCommand>,
}

impl Record {
    /// Undo took the last step back, with what was folded into it.
    fn take_back(&mut self) {
        while let Some(step) = self.steps.pop() {
            let folded = step.folded;
            self.undone.push(step);
            if !folded {
                break;
            }
        }
    }

    /// Redo laid the last step taken back again, with what was folded into it.
    fn lay_again(&mut self) {
        self.steps.extend(self.undone.pop());
        while self.undone.last().is_some_and(|s| s.folded) {
            self.steps.extend(self.undone.pop());
        }
    }
}

/// A project that was opened and its access decided.
struct Opened {
    session: Session,
    report: OpenReport,
    access: AccessMode,
    banner: Option<said::Banner>,
    /// The leftover journal that made it read-only: (transactions, base matches, last change in epoch ms).
    recovery: Option<(usize, bool, u64)>,
    /// An unsure lock that asks "Edit this project here?": (user, host, last seen in epoch ms).
    edit_here: Option<(Option<String>, Option<String>, Option<u64>)>,
}

struct Project {
    session: Session,
    /// The number of this project session in the shell's lifetime (the canvas's session key: revisions restart
    /// with every session).
    epoch: u64,
    dir: PathBuf,
    name: String,
    access: AccessMode,
    labels: Vec<String>,
    /// The rows of the derived page order (`Session::page_rows`), once per revision.
    rows: Vec<PageRow>,
    /// The sections by number with their titles, once per revision: the Pages tree lists a section that holds no
    /// page yet.
    sections: Vec<(u16, String)>,
}

/// The spacing of a terminal row in grid steps until the user sets another: three, the least pitch at which the
/// terminals' numbers and the strip's designation stand clear of the neighbours' leads.
const TERMINAL_SPACING_DEFAULT: u32 = 3;

/// All state of the application shell: the frame, which every area uses, and the state of each area (ADR-0035
/// amendment 5). It derefs to [`Whole`](whole::Whole), the shell as the whole sees it, which derefs to [`Frame`].
pub struct ShellModel {
    /// What every area uses and what knows no area.
    frame: Frame,
    /// The state of each area, its own.
    areas: Areas,
}

/// One `dispatch` in the dispatch log: the action and its parameters as given, who dispatched it, the outcome's word
/// (`done`, `refused`, `failed`) and a refusal's reason key. A failure's message is not kept (it is worded).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DispatchEntry {
    /// The action ID as dispatched.
    pub action: String,
    /// The parameters as dispatched.
    pub params: Value,
    /// Dispatched by another action's handler (the outer entry stands before it); `false`: by the window, a dialog's
    /// answer or a script.
    pub nested: bool,
    /// `done`, `refused` or `failed`.
    pub outcome: &'static str,
    /// The reason key of a refusal.
    pub reason: Option<&'static str>,
}

/// A maker of [`ew_api::IdSource`]s for `Frame::set_id_source_for_tests` (a debug build's).
#[cfg(debug_assertions)]
pub type IdSourceFactory = fn() -> Box<dyn ew_api::IdSource + Send>;

/// The directory's own name, never its path.
fn dir_name(dir: &Path) -> String {
    dir.file_name()
        .map_or_else(|| "project".to_owned(), |n| n.to_string_lossy().into_owned())
}

/// The open project of a handler whose every action the gate lets run only with a project open (each of their
/// enable checks begins with `actions::enabled::project_open`, as `writable` does): no path reaches it without one,
/// and the refusal it would give is the gate's.
fn gated(project: &Option<Project>) -> Result<&Project, Outcome> {
    project
        .as_ref()
        .ok_or(Outcome::refused(key!("reason-no-project")))
}

/// [`gated`] for a handler that changes the project.
fn gated_mut(project: &mut Option<Project>) -> Result<&mut Project, Outcome> {
    project
        .as_mut()
        .ok_or(Outcome::refused(key!("reason-no-project")))
}

fn failed(key: Key<'_>, args: &[&str]) -> Outcome {
    Outcome::Failed {
        message: strings::format(key, args),
    }
}

fn flag(p: &Map<String, Value>, name: &str) -> bool {
    p.get(name).and_then(Value::as_bool).unwrap_or(false)
}

/// A string parameter: `Ok(None)` when absent, `Err` when present with another type.
fn string_param<'a>(p: &'a Map<String, Value>, name: &str) -> Result<Option<&'a str>, Outcome> {
    match p.get(name) {
        None => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.as_str())),
        Some(_) => Err(failed(key!("error-bad-param"), &[name])),
    }
}

/// The banner of a project open read-only because of a damaged library copy: the device that uses
/// it, the copy's part and its library when an installed library holds it; a copy no device names by its own words and
/// the record that names it, and one that no record names with the Save As that leaves it out. When
/// no installed library holds a damaged copy, it says so instead of naming the update.
fn damaged_banner(damaged: &ew_api::DamagedCopy) -> said::Banner {
    if !damaged.in_library {
        return damaged_banner_no_library(damaged);
    }
    match damaged {
        ew_api::DamagedCopy {
            device: Some(device),
            part: Some((part, library)),
            ..
        } => said::Banner::of(key!("banner-damaged-copy"), &[device, part, library]),
        ew_api::DamagedCopy {
            device: Some(device),
            part: None,
            ..
        } => said::Banner::of(key!("banner-damaged-copy-unnamed"), &[device]),
        // Every copy a Save As leaves out.
        ew_api::DamagedCopy {
            words,
            left_out: true,
            left_out_words,
            ..
        } => match left_out_copies(left_out_words) {
            Some(all) => said::Banner::of(key!("banner-damaged-copies-left-out"), &[&all]),
            None => said::Banner::of(
                key!("banner-damaged-copy-left-out"),
                &[&tools::rejected_words(words)],
            ),
        },
        ew_api::DamagedCopy { words, .. } => said::Banner::of(
            key!("banner-damaged-copy-record"),
            &[&tools::rejected_words(words)],
        ),
    }
}

/// [`damaged_banner`] when no installed library holds a damaged copy: the banner says so and offers
/// no update. A copy no library holds has no part number to name.
fn damaged_banner_no_library(damaged: &ew_api::DamagedCopy) -> said::Banner {
    match damaged {
        ew_api::DamagedCopy {
            device: Some(device), ..
        } => said::Banner::of(key!("banner-damaged-copy-unnamed-no-library"), &[device]),
        ew_api::DamagedCopy {
            words,
            left_out: true,
            left_out_words,
            ..
        } => match left_out_copies(left_out_words) {
            Some(all) => said::Banner::of(key!("banner-damaged-copies-left-out-no-library"), &[&all]),
            None => said::Banner::of(
                key!("banner-damaged-copy-left-out-no-library"),
                &[&tools::rejected_words(words)],
            ),
        },
        ew_api::DamagedCopy { words, .. } => said::Banner::of(
            key!("banner-damaged-copy-record-no-library"),
            &[&tools::rejected_words(words)],
        ),
    }
}

/// Two or more damaged copies a Save As leaves out, in words joined by commas; `None` for one.
fn left_out_copies(words: &[ew_api::Text]) -> Option<String> {
    if words.len() < 2 {
        return None;
    }
    let joined = ew_api::comma_joined(words.to_vec())?;
    Some(tools::rejected_words(&joined))
}

fn open_error_key(e: &OpenError) -> Key<'static> {
    match e {
        OpenError::Io { .. } => key!("openerr-io"),
        OpenError::NotADirectory(_) => key!("openerr-not-dir"),
        OpenError::Format(_) => key!("openerr-format"),
        OpenError::Migration(_) => key!("openerr-migration"),
        OpenError::NoProject(_) => key!("openerr-no-project"),
        OpenError::Model { .. } => key!("openerr-model"),
        OpenError::Takeover(_) => key!("openerr-takeover"),
        OpenError::Exists(_) => key!("openerr-exists"),
        #[allow(unreachable_patterns)]
        _ => key!("openerr-other"),
    }
}

/// The user-facing reason of an [`OpenError`]: maps common `io::ErrorKind` variants to localized text without
/// leaking local filesystem paths or Rust `Debug` names.
pub(super) fn open_error_text(e: &OpenError) -> String {
    match e {
        OpenError::Io { error, .. } => {
            use std::io::ErrorKind as K;
            let k = match error.kind() {
                K::NotFound => key!("openerr-io-not-found"),
                K::PermissionDenied => key!("openerr-io-permission"),
                K::AlreadyExists => key!("openerr-io-already-exists"),
                K::InvalidInput => key!("openerr-io-invalid-input"),
                K::TimedOut => key!("openerr-io-timed-out"),
                _ => key!("openerr-io"),
            };
            strings::text(k).to_owned()
        }
        // The format this version reads and the one the project needs.
        OpenError::Refused(ew_api::FormatRefusal::NewerReader { min_reader, reader }) => {
            strings::format(key!("openerr-newer-reader"), &[min_reader, reader])
        }
        // The two stamps as the manifest writes them.
        OpenError::Refused(ew_api::FormatRefusal::Stamps { format, min_reader }) => {
            strings::format(key!("openerr-stamps"), &[format, min_reader])
        }
        // A project record that is there but does not read is no folder without a project: its file and line.
        OpenError::NoProject(_) => match e.damaged_project() {
            Some((file, line)) => {
                strings::format(key!("openerr-project-damaged"), &[file, &line.to_string()])
            }
            None => strings::text(open_error_key(e)).to_owned(),
        },
        // A refused `.ewz`: what its reader found, as an extract says it.
        OpenError::Ewz(e) => strings::render(&ew_api::ewz_refusal(e)),
        _ => strings::text(open_error_key(e)).to_owned(),
    }
}

#[cfg(test)]
mod choice_word_tests {
    use crate::strings::{self, choice_text, choice_words};

    /// Every value of the closed sets the window shows through `choice_text` has
    /// its `choice-<value>` in en-GB and nl-NL: every `enum(…)` and `bool` of an `ACTIONS` signature, whatever its
    /// form plan, the form dialogs' choices (New page's types, New structure node's aspects, the yes-or-no fields,
    /// Renumber devices…' scopes and schemes, Save as macro's kinds, the revision forms' roles), the sheet's
    /// kinds and every page type of the format (the Properties pane's Kind). The en-GB words are the ones derived
    /// before; the Dutch ones their own.
    #[test]
    fn every_closed_choice_has_its_words_in_both_locales() {
        let mut values: Vec<String> = Vec::new();
        for meta in crate::actions::ACTIONS {
            for p in crate::actions::parse_signature(meta.params).unwrap_or_default() {
                if p.ty == "bool" {
                    values.extend(["false".to_owned(), "true".to_owned()]);
                } else if let Some(list) = p.ty.strip_prefix("enum(").and_then(|t| t.strip_suffix(')')) {
                    values.extend(list.split('|').map(str::to_owned));
                }
            }
        }
        // The page types of the format, from its committed schema (`report` included: generated pages show it).
        let page: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schemas/0.1/page.schema.json"),
            )
            .unwrap(),
        )
        .unwrap();
        let types: Vec<String> = page["$defs"]["PageType"]["oneOf"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|t| t["const"].as_str().map(str::to_owned))
            .collect();
        assert!(types.iter().any(|t| t == "report"), "{types:?}");
        values.extend(types);
        for set in super::choices::ALL {
            values.extend(set.iter().map(|v| (*v).to_owned()));
        }
        let nl: std::collections::BTreeSet<&str> = strings::sources("nl-NL")
            .flat_map(str::lines)
            .filter_map(|l| l.split_once(" = ").map(|(k, _)| k))
            .collect();
        let mut missing = std::collections::BTreeSet::new();
        for v in &values {
            // A list New page… offers is named by its kind (`creation::report_kind_words`), not by a choice key.
            if ew_api::output::page_report_kinds().contains(&v.as_str()) {
                continue;
            }
            // The QET grid is named by its pitch in the project's mark (`status::qet_grid_words`), not by a choice key.
            if v == "qet_10px" {
                continue;
            }
            let key = format!("choice-{}", v.replace('_', "-"));
            if !strings::has_key(&key) {
                missing.insert(format!("en-GB: {key}"));
            }
            if !nl.contains(key.as_str()) {
                missing.insert(format!("nl-NL: {key}"));
            }
            // The accessory has one English word, "End bracket" (16a §8 item 4); the connection
            // grids read as the status bar writes them, "4 mm" and "2.65 mm"; a drawing's unit is its symbol, "mm";
            // Supply's systems name their conductors, "Single phase: L, N, PE"; a file's form reads "Excel" and "CSV";
            // a tag scheme of page and counter shows its example, "Page and counter (203.1)".
            if !matches!(
                v.as_str(),
                "end_clamp"
                    | "mm4"
                    | "qet_10px"
                    | "mm"
                    | "cm"
                    | "dm"
                    | "um"
                    | "in"
                    | "ft"
                    | "yd"
                    | "xlsx"
                    | "csv"
                    | "page_counter"
            ) && !v.starts_with("supply_")
            {
                assert_eq!(choice_text(v), choice_words(v), "{v}");
            }
        }
        assert_eq!(missing, std::collections::BTreeSet::new());
        assert!(strings::set_locale("nl"));
        assert_eq!(choice_text("multi_line"), "Meerlijnschema");
        assert_eq!(choice_text("end_bracket"), "Eindsteun");
        assert_eq!(choice_text("true"), "Ja");
        // An open set's value (a symbol's name) keeps its derived words in any language.
        assert_eq!(choice_words("contact_no"), "Contact no");
        assert!(strings::set_locale("en"));
    }
}

#[cfg(test)]
mod dispatch_log_tests {
    use serde_json::json;

    use super::{DispatchEntry, ShellModel};

    fn entry(
        action: &str,
        params: serde_json::Value,
        nested: bool,
        outcome: &'static str,
        reason: Option<&'static str>,
    ) -> DispatchEntry {
        DispatchEntry {
            action: action.to_owned(),
            params,
            nested,
            outcome,
            reason,
        }
    }

    /// The log is off by default; on, it keeps every dispatch in the order the calls started
    /// (an action that dispatches another comes first, marked nested by the depth of the calls), with its parameters,
    /// the outcome's word and a refusal's reason key.
    #[test]
    fn the_dispatch_log_is_off_by_default_and_keeps_every_call_in_order() {
        let mut shell = ShellModel::for_tests();
        let _ = shell.dispatch("help.about", &json!({}));
        assert!(shell.take_dispatch_log().is_empty(), "off by default");
        shell.set_dispatch_log(true);
        let _ = shell.dispatch("help.about", &json!({}));
        let _ = shell.dispatch("no.such_action", &json!({}));
        let refused = shell.dispatch("edit.undo", &json!({}));
        let super::Outcome::Refused { reason: reason_key } = refused else {
            panic!("edit.undo without a project: {refused:?}");
        };
        shell.start_first_run_if_needed();
        let set = json!({"field": "ui_scale", "value": 1.25});
        let _ = shell.dispatch("first_run.set", &set);
        let _ = shell.dispatch("help.about", &json!({}));
        assert_eq!(
            shell.take_dispatch_log(),
            [
                entry("help.about", json!({}), false, "done", None),
                entry("no.such_action", json!({}), false, "failed", None),
                entry("edit.undo", json!({}), false, "refused", Some(reason_key.key())),
                entry("first_run.set", set, false, "done", None),
                entry("view.ui_scale", json!({"scale": 1.25}), true, "done", None),
                entry("help.about", json!({}), false, "done", None),
            ]
        );
        assert!(shell.take_dispatch_log().is_empty(), "taken");
        shell.set_dispatch_log(false);
        let _ = shell.dispatch("help.about", &json!({}));
        assert!(shell.take_dispatch_log().is_empty(), "off again");
    }
}

/// A text of `ew-api` (a key with its arguments) in the window's language, as a refusal is worded.
pub fn text_words(text: &ew_api::Text) -> String {
    tools::rejected_words(text)
}

/// Whether `EW_CONFIG_DIR` is set.
fn config_dir_overridden() -> bool {
    settings::env_path("EW_CONFIG_DIR").is_some()
}

impl ShellModel {
    /// A shell in `mode` with the settings of `config` (defaults, and a banner, when the file is bad).
    pub fn new(mode: Mode, config: ShellConfig) -> ShellModel {
        let mut banner = None;
        let settings = match &config.config_dir {
            Some(dir) => {
                let loaded = Settings::load(dir);
                if let Some(name) = &loaded.bad_copy {
                    banner = Some(said::Banner::of(key!("banner-settings-bad"), &[name]));
                }
                loaded.settings
            }
            None => Settings::default(),
        };
        // The texts in the UI language of the settings.
        strings::set_locale(&settings.language);
        // A refused keymap file is kept aside with a banner, and the preset applies.
        let mut keymap_keep_file = false;
        let user_keymap = match &config.config_dir {
            Some(dir) => match keymaps::load_user_keymap(dir, &settings.keymap) {
                Ok(k) => k,
                Err(trouble) => {
                    banner = banner.or(Some(trouble.banner));
                    keymap_keep_file = trouble.keep_file;
                    None
                }
            },
            None => None,
        };
        let workspace = settings.workspace.clone();
        let mut model = ShellModel {
            frame: Frame {
                mode,
                config,
                settings,
                project: None,
                banner,
                palette: None,
                recents: crate::palette::Recents::default(),
                keymap: keymaps::KeymapState {
                    user: user_keymap,
                    version: 0,
                    editor: crate::keymap::EditorState::default(),
                    keep_file: keymap_keep_file,
                },
                dialog: None,
                form_target: None,
                import: Box::default(),
                dialog_gen: 0,
                dialogs_opened: 0,
                dialog_opened: None,
                dialog_opening: false,
                under: None,
                dialog_refusal: None,
                reported: said::Reported::default(),
                prompt: None,
                record: Record::default(),
                origin_file: "ui-script".to_owned(),
                panes: workspaces::PaneLayoutState {
                    layout: Layout::schematic(),
                    bottom_closed: Vec::new(),
                    workspace,
                    version: 0,
                    changed_at: None,
                },
                help_under: None,
                status_note: None,
                area: None,
                navigator: PageNavigator::new(),
                navs: std::collections::BTreeMap::new(),
                structure_show_all_aspects: false,
                pages_table: None,
                rename: None,
                parts_map: None,
                chips: Vec::new(),
                chips_for: None,
                last_page: None,
                highlights: crate::highlight::Highlights::default(),
                picked_wires: None,
                focus: None,
                cache: navigation::PageCache::default(),
                calls: Cell::new(SessionCalls::default()),
                view: canvas_actions::CanvasViewState {
                    pane: HEADLESS_PANE,
                    ppp: 1.0,
                    sized: false,
                    grid_on: true,
                    frame_stats: false,
                    backend: CanvasBackend::Cpu,
                    error: None,
                },
                page_content_calls: Cell::new(0),
                page_text: None,
                epochs: 0,
                tools: crate::tools::ToolHost::new(),
                tool_epoch: 0,
                tool_typed: None,
                property_grid: crate::properties::PropertiesState::default(),
                find: crate::find::FindState::default(),
                clip: crate::clipboard::ClipboardState::default(),
                aliases: std::cell::RefCell::new(crate::alias::AliasTable::new()),
                id_source: None,
                hold_texts: true,
                id_tape: None,
                today: None,
                jobs: crate::jobs::JobsState::default(),
                notes: crate::notifications::NotificationLog::default(),
                markers: Vec::new(),
                messages: crate::navigators::messages::MessagesState::default(),
                preview: crate::preview::PreviewPane::default(),
                history: crate::undo_history::HistoryPane::default(),
                chrome: workspaces::ChromeState {
                    tab: crate::command_bar::Tab::Draw,
                    bar_collapsed: false,
                    rail_collapsed: false,
                },
                symbol_editor: None,
                parts_place: None,
                parts_alone: None,
                dispatch_log: None,
                dispatch_depth: 0,
                person: mode == Mode::Gui,
                revision: revision_state::RevisionState::default(),
                glossary: glossary::GlossaryState::default(),
                settings_cache: std::cell::RefCell::new(None),
                report_previews: std::cell::RefCell::new((1, std::collections::BTreeMap::new())),
                last_station: None,
                wire_colours: wire_colours::WireColourState::default(),
                collab: collab::CollabState::default(),
                typed: Vec::new(),
                stopped_at: None,
                unfinished: None,
                #[cfg(test)]
                test_dir: None,
            },
            areas: Areas::default(),
        };
        model.load_active_workspace();
        model
    }

    /// A window shell that a script drives (the visual driver): it lays out, opens dialogs and frames them
    /// as the window does ([`Mode::Gui`]), but no person is at it, so every `HumanOnly` submission from it is refused
    /// as a headless one is (a visual script opens, fills and frames the revision dialogs, and
    /// their confirm is refused). Whoever builds the shell decides this; nothing a script sends can change it.
    pub fn new_scripted(config: ShellConfig) -> ShellModel {
        let mut model = ShellModel::new(Mode::Gui, config);
        model.person = false;
        model
    }
}

impl ShellModel {
    /// A headless shell with settings in a fresh temporary directory, which goes with the shell (unit tests of this
    /// crate).
    #[cfg(test)]
    pub(crate) fn for_tests() -> ShellModel {
        let dir = ew_testdir::Tmp::new("ew-shell-test");
        let mut shell = ShellModel::new(Mode::Headless, ShellConfig::in_dir(dir.dir(), "0.0.0-test"));
        shell.test_dir = Some(dir);
        shell
    }
}

impl ShellModel {
    // -----------------------------------------------------------------------------------------------------------
    // Dispatch

    /// Runs one action of the registry; the one mutating entry point of the shell.
    ///
    /// Menu items, palette entries, shortcuts, dialog results and the headless runner all end here. A disabled action
    /// is [`Outcome::Refused`] with the reason key; a failing one is [`Outcome::Failed`] with an English message
    /// that carries no file system path.
    pub fn dispatch(&mut self, action: &actions::ActionId, params: &Value) -> Outcome {
        // The dispatch log keeps the calls in the order they started (an action that dispatches another comes first);
        // a call made while another runs is that one's handler's.
        let nested = self.dispatch_depth > 0;
        // A text a person typed is given before what comes next (doc 16 §4.9.1, T2).
        if !self.before_action(action, params) {
            return Outcome::refused(key!("reason-dialog-open"));
        }
        let held = self.owned_typed(action, params).map(|at| self.typed.remove(at));
        let slot = self.dispatch_log.as_mut().map(|log| {
            log.push(DispatchEntry {
                action: action.to_owned(),
                params: params.clone(),
                nested,
                outcome: "done",
                reason: None,
            });
            log.len() - 1
        });
        self.dispatch_depth += 1;
        let page_toasts = self
            .lens::<parts::State>()
            .symbol_editor()
            .is_none()
            .then(|| self.notes.newest_serial());
        let before = (
            self.project_epoch(),
            self.revision(),
            self.lens::<pages::State>().released_label(),
        );
        // A command of the project's window (any but the place's own, `parts.*`, and its card's, `preview.*`) run while
        // Parts shows over it (from the command search, a key, a script): where it changed what the window shows (a
        // pane in front, the tool, the page), which Parts hides, Parts gives way and the window shows what it did; with
        // changes not saved, Back asks first.
        let behind = (!parts::parts_place::belongs_to_parts(action))
            .then(|| self.lens::<parts::State>().behind_parts())
            .flatten();
        let outcome = self.dispatch_unlogged(action, params);
        if let Some(held) = held {
            self.settle_typed(held, params, &outcome);
        }
        self.lens_mut::<parts::State>().give_way(&outcome, behind);
        // The first change after a release opens the next revision (doc 15 §5.3): said where the change is made, of
        // the same project (another project opened, or this one opened again, is a new epoch and says nothing).
        self.lens_mut::<pages::State>().say_revision_opened(before);
        // A package fix's card gone, its dialog comes back.
        self.lens_mut::<outputs::State>().return_to_package();
        // The page's toasts leave the screen when the symbol editor takes the window: they speak of the page,
        // and their Undo would act there; the log keeps them.
        if let Some(last) = page_toasts
            && self.lens::<parts::State>().symbol_editor().is_some()
        {
            self.notes.clear_visible_to(last);
        }
        // A state banner follows its state, and the UI language.
        self.lens_mut::<start::State>().refresh_state_banner();
        // A preview card open over a panel page shows the page's surface whole.
        self.lens_mut::<cabinet::State>().sync_card_view();
        // The browser's picture follows its current row.
        self.lens_mut::<schematic::State>().refresh_picker_preview();
        // Tip 3 on an editing tool's, Paste's, a move's or a reorder's generated-page refusal.
        self.tip_for_outcome(action, params, &outcome);
        if outcome == Outcome::Done {
            self.dialog_refusal = None;
        }
        self.dispatch_depth -= 1;
        if self.dispatch_depth == 0 {
            if std::mem::take(&mut self.dialog_opening) {
                self.dialog_opened = self.dialog.clone();
            }
            self.under_back();
            self.finished();
        }
        if let Some(entry) = slot.and_then(|i| self.dispatch_log.as_mut()?.get_mut(i)) {
            (entry.outcome, entry.reason) = match &outcome {
                Outcome::Done => ("done", None),
                Outcome::Refused { reason: reason_key } => ("refused", Some(reason_key.key())),
                Outcome::Failed { .. } => ("failed", None),
            };
        }
        outcome
    }
}

impl ShellModel {
    /// [`ShellModel::dispatch`] without the dispatch log.
    fn dispatch_unlogged(&mut self, action: &actions::ActionId, params: &Value) -> Outcome {
        let Some(meta) = actions::find(action) else {
            return failed(key!("error-unknown-action"), &[action]);
        };
        let empty = Map::new();
        let p = match params {
            Value::Object(m) => m,
            Value::Null => &empty,
            _ => return failed(key!("error-params-object"), &[]),
        };
        // While the recovery dialog is open only its answers (and what observes or ends the run) go; the
        // others refuse (with their own reason when they are disabled anyway, as the script runner's check gives it),
        // and the recovery banner stays.
        if matches!(self.dialog, Some(Dialog::Recovery { .. })) && !meta.answers_recovery {
            return Outcome::Refused {
                reason: actions::enabled_with(meta, self, p)
                    .err()
                    .unwrap_or_else(|| key!("reason-dialog-open").into()),
            };
        }
        if !meta.keeps_banner {
            self.banner = None;
        }
        if let Err(reason_key) = actions::enabled_with(meta, self, p) {
            return Outcome::Refused { reason: reason_key };
        }
        // A parameter a start in the window left out is asked for, never answered with "Missing parameter".
        if let Some(out) = self.ask_for_parameters(meta, p) {
            return out;
        }
        // An alias `@n` in a parameter that takes a UUID or a reference resolves before the action reads it.
        let resolved = match crate::alias::resolve_params(&self.aliases.borrow(), &meta.alias_forms(), p) {
            Ok(r) => r,
            Err(alias) => return failed(key!("error-unknown-alias"), &[&alias]),
        };
        let p = resolved.as_ref().unwrap_or(p);
        if !meta.keeps_link_preview {
            self.tools.link_preview = None;
        }
        // A toast stays until it is dismissed, replaced by a toast of its key or pushed out by a fourth
        // (and, in the window, for 8 seconds); a later commit only expires its Undo (the rule that the next
        // committing action removed it gives way to the stack).
        // The project session and revision before the action, for the editing page.
        let before = self.epoch_rev();
        // The context before the action is kept for the history entries it commits.
        let context = self.take_context();
        let outer = self.notes.begin_action(before);
        // The dialog a button of it answers with this action closes when the action is done and leaves it as it was;
        // refused, it stays with the refusal in words (`run_said`).
        let answered = self.answered_dialog(action);
        let outcome = (meta.handler)(self, p);
        // A command may have set the project's mark: what is said from here writes it.
        self.sync_project_mark();
        self.keep_contexts(context);
        if outcome == Outcome::Done {
            self.close_answered(answered);
        }
        // The canvases follow the pages and the revision the action left (section 6.1), and a
        // busy tool is escaped when its canvas changed; the property grid fetches its sheet when its
        // key changed.
        self.sync_views();
        self.track_editing_page(before);
        self.sync_tool_context();
        self.lens_mut::<pages::State>().sync_frame_tool();
        self.lens_mut::<schematic::State>().after_commit();
        // The import's set counts the project's copies as the action left them.
        self.lens_mut::<parts::State>().count_set();
        // Draw sensor…'s next sensor on the pointer once the one before it is placed.
        self.lens_mut::<fluid::State>().next_sensor();
        self.say_aside();
        // The work the action lost, last: its toast stands above what the action made.
        self.say_lost();
        // A finished text edit returns to Select, the selection kept.
        self.lens_mut::<schematic::State>().after_text_edit();
        // A named pin returns to Select, or to the wire that waits for it.
        self.lens_mut::<schematic::State>().after_pin_named();
        // The junction editor follows the revision and the page.
        self.sync_junction_editor();
        // The grips of a selected black box.
        self.lens_mut::<schematic::State>().sync_box_grips();
        // The navigators follow the revision, the page and the selection.
        self.sync_navigators();
        self.lens_mut::<properties::State>().sync_properties();
        self.sync_find();
        // The Preview tab follows the card, the history panel the revision.
        self.sync_preview();
        self.sync_history();
        // A check toast whose revision is gone is taken off the screen.
        self.sync_check_toast();
        // The Macros navigator's detail follows its cursor.
        self.lens_mut::<parts::State>().sync_macros();
        self.lens_mut::<parts::State>().sync_library_copy();
        self.lens_mut::<parts::State>().sync_part_plan();
        // The live region's selection words follow the revision.
        self.sync_selection_announcement();
        self.notes.end_action(outer);
        outcome
    }
}

impl ShellModel {
    /// Runs `step` on the shell, says its outcome where the person looks and returns it. A banner that changed across
    /// the step was the shell's own (raised, replaced or cleared for its own reason): the banner this raised before is
    /// then forgotten. `drew_row` answers whether the Properties pane drew the row of a key in its last frame (a
    /// refusal it shows under that row is not said again; headless no row is drawn).
    pub fn run_said(
        &mut self,
        action: Option<&str>,
        step: impl FnOnce(&mut ShellModel) -> Outcome,
        drew_row: impl Fn(&str) -> bool,
    ) -> Outcome {
        let before = self.banner().map(str::to_owned);
        // The palette form's run is reported as its action, and the palette's run of
        // its selected action without a form as that action.
        let form = self.palette().and_then(|p| match &p.form {
            Some(f) => Some(f.action),
            None => match self.palette_entries().get(p.selected)?.run {
                crate::actions::PaletteRun::Action(id) => Some(id),
                _ => None,
            },
        });
        // What the screen shows before the step, so that a refusal the step said there itself is not said again.
        let toast = self.notifications().entries().next().map(|n| n.serial);
        let notice = self.tool_notice();
        let dialog = self.dialog().cloned();
        let generation = self.dialog_generation();
        self.reported.placed = None;
        self.reported.before = None;
        let outcome = step(self);
        let toast = self.reported.before.take().or(toast);
        let said_outcome = outcome.clone();
        let banner_changed = self.banner() != before.as_deref();
        if banner_changed {
            self.reported.message = None;
        }
        let said = banner_changed
            || self.notifications().entries().next().map(|n| n.serial) != toast
            || self.tool_notice().is_some_and(|n| Some(n) != notice)
            || (dialog.is_some()
                && self.dialog().is_some()
                && (self.dialog_generation() != generation || self.dialog() != dialog.as_ref()));
        self.report(outcome, action.or(form), said, drew_row);
        said_outcome
    }
}

impl Whole {
    /// `tool.finish`: Shift+Enter or a double click; a selected free text opens text edit instead.
    pub(crate) fn act_tool_finish(&mut self, _p: &Map<String, Value>) -> Outcome {
        let idle = self.tools.tool.name() == "select" && self.tools.tool.state() == "idle";
        if idle && self.lens::<schematic::State>().text_edit_target().is_ok() {
            crate::shell::whole::run_handler!(self, "text.edit", &Map::new())
        } else if idle && self.lens_mut::<schematic::State>().rename_pin_at_pointer() {
            // A double click on a pin of a drawn box renames it in place.
            Outcome::Done
        } else if idle && self.lens::<pages::State>().pointer_on_frame() {
            // A double click on the title block or the rulers changes the frame on the page (doc 09 §3.9).
            crate::shell::whole::run_handler!(self, "frame.edit", &Map::new())
        } else {
            self.send_tool(&crate::tools::CanvasEvent::Key(crate::tools::ToolKey::Finish))
        }
    }

    /// `text.input {text}`: the text typed into the tool.
    pub(crate) fn act_text_input(&mut self, p: &Map<String, Value>) -> Outcome {
        match string_param(p, "text") {
            Ok(Some(t)) => {
                self.tool_takes_typed();
                self.send_tool(&crate::tools::CanvasEvent::Text(t.to_owned()))
            }
            Ok(None) => failed(key!("error-missing-param"), &["text"]),
            Err(e) => e,
        }
    }

    /// `canvas.activate_alt`: `canvas.activate` with `alt` forced.
    pub(crate) fn act_canvas_activate_alt(&mut self, p: &Map<String, Value>) -> Outcome {
        let mut alt = p.clone();
        alt.insert("alt".into(), Value::Bool(true));
        self.act_activate_with(&alt)
    }
}

impl Whole {
    /// `tool.connect_on_move`: turns connect on move off or on again for the session (ADR-0007 amendment
    /// 3: on by default); the status bar says the new state with the key.
    pub(crate) fn act_tool_connect_on_move(&mut self, _p: &Map<String, Value>) -> Outcome {
        self.tools.connect_on_move = !self.tools.connect_on_move;
        // During a move the move's own prompt says the new state, beside its
        // readout, so no notice takes its place.
        if matches!(
            self.lens::<schematic::State>().tool_ghost(),
            Some(crate::tools::Ghost::Move { .. })
        ) {
            return Outcome::Done;
        }
        let state = if self.tools.connect_on_move {
            key!("hud-connect-on-move-on")
        } else {
            key!("hud-connect-on-move-off")
        };
        let key = crate::command_bar::key_name(self, "tool.connect_on_move");
        self.tools.notice = Some(strings::keyed(state, vec![key.into()]).into());
        self.tools.notice_sticky = false;
        Outcome::Done
    }

    /// `help.shortcuts`: the keymap editor opens with an empty search and nothing recording.
    pub(crate) fn act_help_shortcuts(&mut self, _p: &Map<String, Value>) -> Outcome {
        self.keymap.editor = crate::keymap::EditorState::default();
        self.open_dialog(Dialog::Shortcuts)
    }
}

impl Whole {
    /// `page.describe {folio?}`: the content of the page `folio` (default the page on show) as text, read
    /// from the page-content cache (one `page_tables` call when the (revision, folio) is not in it, none when it is);
    /// the script runner takes the text with [`Frame::take_page_text`]. Changes no state.
    pub(crate) fn act_page_describe(&mut self, p: &Map<String, Value>) -> Outcome {
        let folio = match string_param(p, "folio") {
            Err(e) => return e,
            Ok(Some(f)) => f.to_owned(),
            Ok(None) => match self.current_folio() {
                Some(f) => f.to_owned(),
                None => {
                    return Outcome::refused(key!("reason-no-page"));
                }
            },
        };
        if !self.page_rows().iter().any(|r| r.folio == folio) {
            return failed(key!("error-no-folio"), &[&folio]);
        }
        match self.page_for(&folio) {
            Ok(page) => {
                let mut text = crate::describe::page_describe(&page);
                // The bridges of the strips the page draws, asked only of a page that draws a terminal (a
                // terminal CP has a side) or a strip segment.
                let draws_strip = page.tables.cps.iter().any(|c| c.side.is_some())
                    || page.tables.reps.iter().any(|r| r.rep_type == "strip_segment");
                let bridges = match &self.project {
                    Some(p) if draws_strip => p.session.bridges(),
                    _ => Vec::new(),
                };
                for line in crate::describe::page_bridge_lines(&page, &bridges) {
                    text.push('\n');
                    text.push_str(&line);
                }
                // A generated page (a parts list and the other lists) prints its table's rows; a drawn page
                // asks nothing more of the session.
                let generated = self.page_rows().iter().any(|r| r.folio == folio && r.generated);
                let table = match &self.project {
                    Some(p) if generated => p.session.page_list_table(&folio),
                    _ => None,
                };
                for line in table.iter().flat_map(crate::describe::page_table_lines) {
                    text.push('\n');
                    text.push_str(&line);
                }
                self.page_text = Some(text);
                Outcome::Done
            }
            Err(message) => Outcome::Failed { message },
        }
    }
}

impl Whole {
    /// Opens `dialog`, and keeps it as it opened: what differs from that was typed or chosen in it ([`Whole::held`]).
    pub(crate) fn open_dialog(&mut self, dialog: Dialog) -> Outcome {
        self.palette = None;
        self.dialogs_opened += 1;
        self.dialog_gen = self.dialogs_opened;
        // A form that opens again over itself (a choice made in it gave it other rows) keeps what it is compared with.
        let again = matches!((&self.dialog, &dialog), (Some(Dialog::Form(a)), Dialog::Form(b)) if a.action == b.action);
        if !again {
            self.dialog_opened = Some(dialog.clone());
            self.dialog_opening = true;
        }
        self.dialog = Some(dialog);
        Outcome::Done
    }

    /// Opens again a dialog that waited with what was typed in it.
    pub(crate) fn return_dialog(&mut self, dialog: Dialog) -> Outcome {
        let out = self.open_dialog(dialog);
        self.dialog_opened = None;
        self.dialog_opening = false;
        out
    }

    /// The open dialog as it stands (its generation, itself and the path asked for) where a button of it answers it
    /// with `action` ([`crate::dialogs::DialogSpec::answered_by`]).
    fn answered_dialog(&self, action: &str) -> Option<(u64, Dialog, Option<PromptRequest>)> {
        let dialog = self.dialog.as_ref()?;
        crate::dialogs::spec(dialog, self)
            .answered_by(action)
            .then(|| (self.dialog_gen, dialog.clone(), self.prompt.clone()))
    }

    /// Closes the dialog `answered` kept before its action ran, when the action left it as it was: no other dialog in
    /// its place, no change to it, no path asked for first (the action runs again with the path).
    fn close_answered(&mut self, answered: Option<(u64, Dialog, Option<PromptRequest>)>) {
        if let Some((generation, dialog, prompt)) = answered
            && self.dialog_gen == generation
            && self.dialog.as_ref() == Some(&dialog)
            && self.prompt == prompt
        {
            self.dialog = None;
        }
    }
}

impl Whole {
    /// Ends the shell at the end of a run or of the window (also on a log-off): a clean project is closed, a dirty
    /// one keeps its journal. The journal of unsaved work is deleted only by a clean close or an explicit Discard;
    /// any other exit leaves it for the next open to offer (crash-recovery semantics, doc 05 section 8).
    pub fn shutdown(&mut self) {
        // A text still being typed goes into the project, and so into its journal.
        self.give_typed();
        self.flush_layout();
        // A running export is cancelled and waited for (it stops at its next page), so no job outlives the
        // shell and no sibling file is left by a killed thread. Its real end is recorded like any other: its entry,
        // its notification in the log, its marker (Quit cancels running jobs). A headless run waits for its
        // jobs before it gets here (`wait_jobs`).
        for (number, end) in self.jobs.stop_all() {
            let _ = self.finish_job(number, end);
        }
        // A print set still building is cancelled and waited for; it wrote no file.
        self.lens_mut::<outputs::State>().stop_print();
        self.end_project();
        self.area = None;
        self.focus = None;
        // The window's geometry, recorded only by a real window, is written once at its end, merged into the
        // file as it is on disk now: another instance may have changed other settings meanwhile.
        if self.mode == Mode::Gui
            && let (Some(geometry), Some(dir)) = (self.settings.window, &self.config.config_dir)
            && Settings::save_window(dir, geometry).is_err()
        {
            self.show_banner(key!("banner-settings-write"), &[]);
        }
    }
}

impl Whole {
    pub(crate) fn act_undo(&mut self) -> Outcome {
        self.step_history(false)
    }

    pub(crate) fn act_redo(&mut self) -> Outcome {
        self.step_history(true)
    }

    /// Undoes the last step of the history, or redoes the one undone when `redo`; the symbol editor has its own.
    fn step_history(&mut self, redo: bool) -> Outcome {
        if self.lens::<parts::State>().symbol_editor().is_some() {
            return self
                .lens_mut::<parts::State>()
                .act_symbol(if redo { "redo" } else { "undo" }, &Map::new());
        }
        // With something in flight on the pointer, the first Undo puts it away as Esc does and undoes nothing (it must not undo a
        // step on another page while the box still hangs there, and say nothing).
        if !self.history.quiet && self.tool_in_flight() {
            self.put_away_in_flight(redo);
            return Outcome::Done;
        }
        let frame: &mut Frame = self;
        let p = or_return!(gated_mut(&mut frame.project));
        let origin = Frame::origin_of(frame.mode, frame.person, &frame.origin_file);
        let before = p.session.history().cursor();
        // The pages the step touches as the project stands before it: an Undo takes away what it drew there.
        let named = if redo { Some(before) } else { before.checked_sub(1) };
        let drew = named
            .and_then(|i| p.session.history_view().rows.get(i).map(|r| r.pages.clone()))
            .unwrap_or_default();
        let stepped = if redo {
            p.session.redo(&origin)
        } else {
            p.session.undo(&origin)
        };
        match stepped {
            Ok(_) => {
                let after = p.session.history().cursor();
                // The first entry of the step undone or redone.
                let first = if redo {
                    (after > before).then_some(before)
                } else {
                    (after < before).then_some(after)
                };
                let crossed = first.and_then(|i| p.session.history().entries().get(i).map(|e| e.rev().0));
                if first.is_some() {
                    if redo {
                        frame.record.lay_again();
                    } else {
                        frame.record.take_back();
                    }
                }
                self.refresh_rows();
                // Parts' list follows the step (the stock's order, a part the project holds).
                self.lens_mut::<parts::State>().parts_refresh();
                // The tool's marks belong to the revision undone or redone (window check): the overlay
                // and the preview go; the next pointer or cursor move draws them again.
                self.tools.overlay = crate::tools::Overlay::default();
                self.tools.preview = None;
                // A box armed before the step that names records the step took away ends at the end of the dispatch
                // (`after_commit`).
                // Undo and Redo show the page the step changed.
                let pages = first.map(|i| self.step_pages(i, drew.clone()));
                self.crossed_step(crossed.zip(pages));
                if let Some(index) = first {
                    self.say_history_step(index, redo, drew);
                }
                // A terminal placement takes the strip's next designation again.
                self.tools.reread_designation = true;
                Outcome::Done
            }
            Err(CmdError::Exposure { .. }) => Outcome::refused(key!("reason-human-only-history")),
            Err(e) => tools::command_failed(&e, &Value::Null),
        }
    }
}

impl Whole {
    /// Escape (NFR-UX-07): closes the topmost popup or dialog (the palette, then a dialog, then the
    /// link preview); with none open it sends `Escape` to the active tool, and when the tool was in its first state
    /// a tool other than Select is replaced by Select and Select's selection is cleared. A banner has a button of its
    /// own, [`Whole::dismiss_banner`].
    ///
    /// `close` is the Close button of a dialog that is a place to work in: it gives what is typed there, where Escape
    /// discards it (doc 16 §4.9.1, T8).
    pub(crate) fn act_dismiss(&mut self, p: &Map<String, Value>) -> Outcome {
        // A text being typed goes first (doc 16 §4.9.1, T4).
        let typed = if flag(p, "close") {
            self.close_typed()
        } else {
            self.dismiss_typed()
        };
        if let Some(outcome) = typed {
            return outcome;
        }
        // Escape in Parts with nothing over it is its way back (doc 07 §5.2), which asks first while the part has
        // changes not saved; on the company-standard wizard it is its Close (doc 16 §9.2).
        if self.dialog.is_none() && self.palette().is_none() {
            match self.screen() {
                Screen::Parts => return self.lens_mut::<parts::State>().act_parts_back(&Map::new()),
                Screen::Wizard => return self.lens_mut::<start::State>().dismiss_wizard(),
                _ => {}
            }
        }
        // Escape in a parameter form returns to the palette's list.
        if self.close_palette_form() {
            return Outcome::Done;
        }
        // Escape while the keymap editor records ends the recording and leaves the dialog open.
        if matches!(self.dialog, Some(Dialog::Shortcuts)) && self.keymap.editor.recording.take().is_some() {
            return Outcome::Done;
        }
        // Escape and Cancel in the print pre-dialog cancel its build and print
        // nothing.
        if self.palette.is_none()
            && matches!(
                self.dialog,
                Some(Dialog::Outputs(outputs::dialogs::OutputsDialog::Print(_)))
            )
        {
            self.lens_mut::<outputs::State>().drop_print();
        }
        if self.palette.take().is_some()
            || self.dialog.take().is_some()
            // The notifications log is a popup.
            || std::mem::take(&mut self.notes.popup)
            // So is Show changes.
            || self.history.changes.take().is_some()
            || self.tools.picker.take().is_some()
            // Escape closes the Join chooser and leaves the target as it was.
            || self.tools.chooser.take().is_some()
            // Escape closes the parts import's column mapping step.
            || self.parts_map.take().is_some()
            || self.tools.junction_editor.take().is_some()
            || self.tools.link_preview.take().is_some()
        {
            return Outcome::Done;
        }
        // Escape in a station's view goes back to the page: the view's tab stays beside the page's (a station placed
        // on a page opens its view over that page; Escape returns to the drawing, as it closed the rack's dialog).
        if self.lens::<plc::State>().station_tab().is_some()
            && let Some(Focus::Canvas(g)) = self.focus
        {
            self.leave_station(g);
            return Outcome::Done;
        }
        if let Some(outcome) = self.lens_mut::<properties::State>().dismiss_properties() {
            return outcome;
        }
        // Escape in a navigator's table ends the cell edit or the pattern dialog, then the table card.
        if let Some(Focus::Navigator(k)) = self.focus
            && let Some(outcome) = self.dismiss_table(k)
        {
            return outcome;
        }
        // Escape in a navigator with an empty filter ends the strip editor's scope.
        if let Some(Focus::Navigator(k)) = self.focus
            && let Some(n) = self.generic_mut(k)
            && n.filter.is_empty()
            && n.scope.take().is_some()
        {
            return Outcome::Done;
        }
        // Escape in a navigator cancels the reorder card (and the quick-fix card;
        // And the table import card).
        if matches!(self.focus, Some(Focus::Navigator(_)))
            && self.property_grid.card().is_some_and(|c| {
                matches!(
                    c.origin,
                    crate::shell::CardOrigin::Reorder { .. }
                        | crate::shell::CardOrigin::QuickFix { .. }
                        | crate::shell::CardOrigin::TableImport(_)
                )
            })
        {
            self.property_grid.card = None;
            return Outcome::Done;
        }
        if let Some(outcome) = self.dismiss_find() {
            return outcome;
        }
        // Doc 16a §5.7: Escape with the focus in the Messages pane closes it (the focus returns to the canvas),
        // once a tool at work has had its Escape (the Select tool at rest).
        if self.focus == Some(Focus::Navigator(crate::navigators::NavKind::Messages))
            && self.tools.tool.name() == "select"
            && self.tools.tool.state() == "idle"
        {
            return self.dispatch("messages.show", &serde_json::json!({ "on": false }));
        }
        // Escape with a handle of the selected wire in the keyboard's focus gives the focus back to the wire, which
        // stays selected.
        if self.tools.handle.take().is_some() {
            return Outcome::Done;
        }
        self.dismiss_tool()
    }
}

impl Whole {
    /// The banner's own button.
    pub fn dismiss_banner(&mut self) {
        if self.banner.take().is_none() {
            self.lens_mut::<start::State>().dismiss_state_banner();
        }
    }
}

impl Whole {
    /// Answers a question about changes not saved with Save (save, then the pending action), Discard (the pending action
    /// without them) or Cancel (nothing): a way out's ([`Whole::answer_leave`]), or one of the drawing in Parts.
    pub fn answer_confirm(&mut self, answer: ConfirmAnswer) -> Outcome {
        if matches!(
            self.dialog,
            Some(Dialog::Start(start::dialogs::StartDialog::ConfirmJournalDiscard))
        ) {
            // The question about the earlier session's journal: Discard deletes it, anything else keeps it (and returns
            // to the recovery dialog it came from).
            self.dialog = None;
            return match answer {
                ConfirmAnswer::Discard => {
                    self.under = None;
                    self.dispatch("file.discard_journal", &json!({ "confirm": true }))
                }
                ConfirmAnswer::Save | ConfirmAnswer::Cancel => {
                    self.under_back();
                    Outcome::Done
                }
            };
        }
        let (holder, pending) = match self.dialog.clone() {
            Some(Dialog::ConfirmDiscard { pending, symbol }) => {
                (if symbol { Holder::Drawing } else { Holder::Project }, pending)
            }
            Some(Dialog::Parts(parts::dialogs::PartsDialog::ConfirmLeavePart {
                next: Some(pending),
                ..
            })) => (Holder::Parts, pending),
            _ => return Outcome::Done,
        };
        // What Parts holds is saved or dropped before whatever takes its place, in Parts too.
        if holder == Holder::Parts || actions::find(pending.action).is_some_and(|a| a.leaves_project) {
            return self.answer_leave(holder, answer, pending);
        }
        // An action of the drawing's own, which replaces the one in hand: Discard is the action's `discard`.
        self.dialog = None;
        let mut params = pending.params;
        self.under_back();
        match answer {
            ConfirmAnswer::Cancel => return Outcome::Done,
            ConfirmAnswer::Discard => {
                if let Value::Object(p) = &mut params {
                    p.insert("discard".into(), Value::Bool(true));
                }
            }
            ConfirmAnswer::Save => {
                if let Some(refused) = self.lens_mut::<parts::State>().keep_drawing_in_hand() {
                    return refused;
                }
            }
        }
        self.dispatch(pending.action, &params)
    }

    pub(crate) fn act_command_run(&mut self, p: &Map<String, Value>) -> Outcome {
        let cmd = match string_param(p, "cmd") {
            Err(e) => return e,
            Ok(Some(cmd)) => cmd.to_owned(),
            Ok(None) => return failed(key!("error-missing-param"), &["cmd"]),
        };
        let params = match p.get("params") {
            None | Some(Value::Null) => json!({}),
            Some(v @ Value::Object(_)) => v.clone(),
            Some(_) => return failed(key!("error-bad-param"), &["params"]),
        };
        // The one place a command is named by text: the script's step `command.run`.
        self.run_logged(&AnyCommand { name: cmd, params })
    }

    /// One command-log line through the session's own replay: reference resolution, preview and commit for bulk
    /// commands, one undo step, origin CmdLog; a committed step joins the record. The
    /// path of `command.run` and of the tool host's headless commits.
    fn run_logged(&mut self, cmd: &dyn DynCommand) -> Outcome {
        let AnyCommand { name: cmd, params } = match tools::kept_of(cmd) {
            Ok(any) => any,
            Err(e) => return tools::command_failed(&e, &Value::Null),
        };
        let text = format!(
            "{}\n{}\n",
            json!({"$schema": ew_api::CMDLOG_SCHEMA, "label": self.origin_file}),
            json!({"cmd": cmd, "params": params})
        );
        let log = match CmdLog::parse(&text) {
            Ok(log) => log,
            // The log of a kept command always reads; a fault of the program if not, the log's line kept for the log.
            Err(_) => return failed(key!("error-command-unrecorded"), &[]),
        };
        let file = self.origin_file.clone();
        let project = or_return!(gated_mut(&mut self.project));
        // The `library.embed` that a `plc.set_profile` naming a library's profile runs first, an undo step of its own, joins the record before it, so the recorded script replays without the library.
        let embed = (cmd == SetProfile::NAME)
            .then(|| params.get("profile").and_then(Value::as_str))
            .flatten()
            .and_then(|p| project.session.profile_embed(p))
            .map(|embed| tools::kept_of(&embed))
            .transpose();
        let embed = match embed {
            Ok(embed) => embed,
            Err(e) => return tools::command_failed(&e, &Value::Null),
        };
        let before = project.session.history().cursor();
        let result = project.session.run_script(&log, &file);
        let committed = project.session.history().cursor() > before;
        self.count(|c| c.run_script += 1);
        self.tools.refused_by = match &result {
            Err(CmdLogError::Failed { error, .. } | CmdLogError::Refused { error, .. }) => match error {
                ew_api::CmdError::Prevented { rule, .. } => Some(rule.to_string()),
                _ => None,
            },
            _ => None,
        };
        self.took_notices(&[]);
        for r in result.iter().flatten() {
            self.took_notices(&r.outcome.notices);
        }
        let outcome = match result {
            Ok(receipts) => {
                if let Some(primary) = receipts.last().and_then(|r| r.outcome.primary) {
                    self.tools.last_primary = serde_json::to_value(primary.1)
                        .ok()
                        .and_then(|v| v.as_str().map(str::to_owned));
                }
                Outcome::Done
            }
            // The one line's command error as every other shell path shows it; a malformed line or an
            // unresolved reference as the log prints it.
            Err(CmdLogError::Failed { error, .. } | CmdLogError::Refused { error, .. }) => self
                .lens_mut::<parts::State>()
                .command_refused(&error, tools::command_failed(&error, &params)),
            // An unresolved reference by its reason in the window's language.
            Err(CmdLogError::Reference { text: Some(why), .. }) => {
                failed(key!("error-command"), &[&tools::rejected_words(&why)])
            }
            // A reference no record answers (a script's tag form), or a line that does not read: the reason alone.
            Err(CmdLogError::Reference { .. }) => failed(key!("error-command-reference"), &[]),
            Err(_) => failed(key!("error-command-unrecorded"), &[]),
        };
        if committed && outcome == Outcome::Done {
            self.record.undone.clear();
            if let Some(embed) = embed {
                self.record.steps.push(RecordedCommand {
                    cmd: embed.name.to_string(),
                    params: embed.params,
                    folded: false,
                });
            }
            self.record.steps.push(RecordedCommand {
                cmd,
                params,
                folded: false,
            });
        }
        self.refresh_rows();
        outcome
    }
}

/// The answers of the unsaved-changes dialog.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ConfirmAnswer {
    /// Save, then go on.
    Save,
    /// Go on without saving.
    Discard,
    /// Stay.
    Cancel,
}
