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

use ew_api::output::{ExportOptions, ExportPages, PageRow, PageSelection, Uuid};
use ew_api::{CmdError, CmdLog, CmdLogError, IdSource, OpenError, OpenReport, Origin, Session};
use serde_json::{Map, Value, json};

use crate::actions;
use crate::area::CanvasArea;
use crate::canvas::{CanvasBackend, HEADLESS_PANE};
use crate::first_run::FirstRun;
use crate::key;
use crate::layout::{Layout, PaneKind};
use crate::navigator::PageNavigator;
use crate::settings::{self, Settings, UI_SCALES, scale_index};
use crate::status;
use crate::strings;
use crate::strings::Key;
use crate::wizard::Wizard;

mod canvas_actions;
mod creation;
mod forms;

// The station view (the rack), its edits and drawing a station on pages.
pub mod station;

// The window's entries of the fluid commands.
mod fluid;

// The PLC exchange's import and export, the instrument list and the addressing preview.
pub mod plc_exchange;

// The closed sets of a form field's choices.
pub mod choices;
mod clipboard;
// The canvas context menu's entries that fit the thing under the pointer.
mod context_menu;
// Supply comes in here… on interruption points.
mod supply_in;
// The supply marks' Potential panel (H9).
mod supply_potential;
// The Draw tab's Supply: what comes in from the mains, as supply marks.
mod supply_place;
pub mod symbol_editor;
// The text and graphic tools' host duties.
mod drawing;
// File ▸ Import… of a DXF, a DWG or a PDF.
mod drawing_import;
pub use drawing_import::DrawingKind;
// File ▸ Import… of EPLAN data: an EDZ, a parts XML, a report spreadsheet.
mod eplan_import;
pub use eplan_import::{EplanKind, EplanStep};
// The imports whose reading runs as a job.
mod read_jobs;
// External change, cloud folders, .ewz, the upgrade, the merge driver
mod external;
pub(crate) use external::collision_count;
// Edit ▸ Bridge terminals.
mod bridge;
// G-PP triage row 7: Draw ▸ Bond.
mod bond;
// Draw ▸ Connect ▸ New cable… and Connect cores….
mod cables;
// The Preview tab, the renumber dialogs and the purge.
mod box_pins;
mod bulk;
// Copy pages… (doc 06 §3.6).
mod delete;
mod editing;
mod find;
mod interruption;
mod page_copy;
mod terminals;
// Joining an existing device from the window.
mod join;
pub(crate) use interruption::natural_cmp;
// The export job, the notifications, the recovery dialog.
mod jobs;
pub(crate) use jobs::file_url_of;
// Placing on a panel page.
mod layout;
// Surface…: the page of a face of a cabinet.
mod surfaces;
// The holes of a surface: Add hole here… and Hole tables
mod features;
pub use features::GlandNote;
pub use layout::PlaceCard;
// Output ▸ Workshop ▸ Drilling… (doc 13 §9).
mod drilling;
// The message panel.
mod messages;
mod move_page;
mod navigation;
mod navigators;
pub(crate) use navigators::undrawn_port;
// The PLC and Fluid tabs' own entries: workspaces, guides, panels, pages and pickers of a discipline.
mod command_tabs;
mod onboarding;
// Swap cores, and Delete and F2 in navigator trees.
mod row_ops;
// The strip editor's row gestures.
mod strip_editor;
mod table;
// A navigator table's export and import.
mod palette;
mod parts;
mod projects;
// The start page's model: the recent projects, the folders not found, what new projects start from.
mod recent;
pub use recent::{LastOpened, RecentRow, StartPage, StartsFrom};
pub mod stock;
mod templates;
pub mod text_styles;
pub use templates::{
    CHECK_LEVELS, NewProjectDialog, StartLine, TemplateRow, TemplatesDialog, level_sentence, level_words,
};
mod properties;
mod table_file;
mod title_block;
// The fields of the project's own: their Properties rows, New field of your own…, Rename… and Remove (doc 09 §2.10).
pub mod own_fields;
// Edit frame: the frame and its title block changed on the page (doc 09 §3.9).
pub mod frame_edit;
// List columns… and Rows of your own… of the list on show (doc 09 §3.8).
mod list_look;
pub(crate) mod tools;
// Where the outcome of an act of the window is said.
mod said;
// The typed readers of the selection.
mod selected;
// The history panel and context restore.
mod undo_panel;
// The wiring tools' host duties.
mod wiring;
// Arrange and route: its preview card and the page it shows.
mod arrange;
// Route on a panel page: the card of a cabinet's plan (doc 12 §12.5)
pub mod cabinet;
mod workspaces;
// The Macros and Libraries navigators, Save as macro… and Make variable.
mod macros;
pub mod part_dialog;
pub mod parts_many;
pub mod parts_place;
// The print pre-dialog.
pub mod print;
// The user's keymap and the keymap editor.
mod keymaps;
mod revision;
// Output ▸ Workshop ▸ Rework list….
pub mod labels;
pub mod rework;
// Output ▸ Workshop ▸ Package….
pub mod package;
// The one-time tips, the glossary pane and the wire-colour view.
mod glossary;
/// The start-up offer after a crash.
pub mod startup;
mod tips;
mod wire_colours;
// The file dialogs' prompts.
mod prompts;
pub use glossary::GlossaryRow;
pub use macros::MacroVariable;
pub use prompts::{PickKind, PromptSpec};
pub use station::{rack_position_text, rack_positions_text, rack_slot_text};
pub use tips::Tip;

pub use bond::BOND_KINDS;
pub use bulk::PURGE_LISTED;
pub use creation::{PAGE_TYPES, STRUCTURE_KINDS};
pub use drawing::TextPopup;
pub use forms::{FormDialog, FormField, FormRow, FormTable, TICK, TICKED};
pub use navigation::{Focus, ListPages, RECENT_PAGES, SessionCalls};
pub use navigators::{Chip, DragSource, FindingLook, MAX_CHIPS, ShownRow};
pub use parts::{MapColumn, MapKind, PartsMap, row_changes, row_chip, row_reason, row_sentence};
pub use revision::RevisionStep;
pub use row_ops::NavRename;
pub use supply_potential::{SupplyPanel, SupplyRow};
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

/// The screen the window shows ([`ShellModel::screen`]).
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
        /// What went wrong, in English, without file system paths.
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
    /// The group's heading: what its findings ask of the reader.
    pub heading: String,
    /// One row per kind, the most frequent first: the count and the rule's title.
    pub rows: Vec<String>,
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
    /// Discard the journal of an earlier session that ended with unsaved changes: the
    /// changes in it are lost.
    ConfirmJournalDiscard,
    /// New project (`file.new` in the window): the name, the folder, what the project starts from and whether its
    /// pages come along; Create or Cancel.
    NewProject(Box<NewProjectDialog>),
    /// Templates… (`templates.open`): the templates of the list with what each holds and the actions of the selected
    /// one; Close.
    Templates(Box<TemplatesDialog>),
    /// Project ▸ Text styles… (`text_styles.open`): the project's text styles by what they print, each with its height,
    /// typeface, bold and a sample; Standard sizes, Reset all, Close.
    TextStyles(Box<text_styles::TextStylesDialog>),
    /// Output ▸ Workshop ▸ Rework list… (`rework.show`): what it compares with, the work in one line, the rows;
    /// Export… and Close.
    Rework(Box<rework::ReworkDialog>),
    /// Output ▸ Workshop ▸ Labels… (`labels.show`): which labels, the files with their ticks, the label file's profile
    /// with Change…, the labels that do not fit; Export and Close.
    Labels(Box<labels::LabelsDialog>),
    /// Output ▸ Workshop ▸ Package… (`package.export`): what goes in, what stood in the release check, the revision,
    /// Without personal data and the file; Write (draft) package and Cancel.
    Package(Box<package::PackageDialog>),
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
        failed: Option<String>,
    },
    /// Tools, Purge unused images: the image files that go, which undo does not bring back;
    /// Purge (`project.assets.purge` with `confirm`) or Cancel (Escape).
    ConfirmPurge {
        /// The unused image files that are deleted, in their order.
        files: Vec<String>,
        /// The assets they hold (the parameter of the purge).
        assets: Vec<String>,
    },
    /// Remove… of Parts: the part taken out of My parts, which undo does not bring back; Remove (`parts.remove` with
    /// `confirm`) or Cancel (Escape), which returns to the part's sheet it was asked from.
    ConfirmRemovePart {
        /// Its part number.
        number: String,
    },
    /// Back of Parts with changes not saved: Save (`parts.back` with `save`), Discard (`parts.back` with `discard`)
    /// or Stay (Escape), which returns to the sheet. With `next`, another part opened (`parts.open`, `parts.new`) while
    /// the card of the open part's Save waits, or New part… while values typed into several parts are not saved: Save
    /// applies the card (saves the values) and Discard cancels it (drops them), the action's `card`, each then running
    /// the action.
    ConfirmLeavePart {
        /// The open part's heading: its number, or New part.
        number: String,
        /// The action that asked and its parameters, when it was another part's opening.
        next: Option<(&'static str, Map<String, Value>)>,
    },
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
    /// Choose part…: the part selection dialog, a 640-px form with the search, the filters, the result list
    /// and Choose.
    PartChoose(Box<part_dialog::PartChooser>),
    /// Output ▸ Print…: the print pre-dialog, its options beside the preview of the print
    /// set, which builds as a job; Print… and Open in PDF viewer hand the built set to the window's platform.
    Print(Box<print::PrintDialog>),
    /// Output ▸ Export PDF…: which pages, the Range of Print… ([`print::PageChoice`]), with Export…, which asks for the
    /// file.
    ExportPdf(Box<print::PageChoice>),
    /// The project changed on disk and the change collides with unsaved edits: each colliding field with its record
    /// in words, its base, mine and theirs, and the side chosen; Apply (the choices), All mine, All theirs, and Decide
    /// later (Escape: saves stay held, the banner says why).
    ExternalChange {
        /// The colliding fields.
        rows: Vec<external::CollisionRow>,
    },
    /// The first save of a project of an older format converts it: Upgrade and save writes the backup first, or
    /// Cancel.
    ConfirmUpgrade {
        /// The older format.
        from: String,
    },
    /// Project ▸ Import ▸ QElectroTech project: the import card. It says what Create project makes, gives a verdict
    /// and lists the kinds of findings by what they ask of the reader; Create project or Cancel, which writes
    /// nothing. (The card gives a conclusion, not only counts
    /// and page numbers, and its button is not "Apply".)
    ImportQet {
        /// The source's file name.
        file: String,
        /// What the import makes, in words: the folder and the counts of pages, devices and wires.
        summary: String,
        /// The verdict, in words.
        verdict: String,
        /// A note the reader needs before creating the project (the starter library was not found).
        note: Option<String>,
        /// The kinds of findings, grouped by what they ask of the reader.
        groups: Vec<ImportGroup>,
    },
    /// Project ▸ Import ▸ Re-import QElectroTech project: a file matched to an earlier import by its
    /// items (T6): Re-import or Cancel.
    ReimportMatch {
        /// The file (never printed).
        path: String,
        /// Its file name.
        file: String,
        /// The source name of the earlier import.
        source: String,
        /// The share of the file's items the earlier import holds, in per cent.
        percent: u32,
    },
    /// The re-import card: T8 and the rows of the records added, changed in the source, changed on
    /// both sides and removed in the source; Apply (one undo step) or Cancel (nothing changes).
    Reimport {
        /// The file's name.
        file: String,
        /// The summary (T8), or that there is nothing to re-import.
        summary: String,
        /// The rows, in words.
        rows: Vec<String>,
        /// Whether the re-import writes nothing (W52 F8): Apply is disabled.
        nothing: bool,
    },
    /// File ▸ Import… of a drawing: a new page, an underlay of the shown page, embedded or not, or Cancel.
    ImportDrawing {
        /// The file (never printed).
        path: String,
        /// Its file name.
        name: String,
        /// What it is.
        kind: DrawingKind,
        /// The shown page, which an underlay lies on; `None` without one.
        folio: Option<String>,
        /// The drawing names no unit: it is read in millimetres.
        unitless: bool,
        /// A DWG and no converter chosen yet: the dialog says what it needs.
        converter: bool,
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
    /// Which station takes a module placed on a page where none is drawn, in a project of several stations:
    /// a button per station, the last one a module was given to first; Cancel leaves it waiting.
    ChooseStation {
        /// The module.
        card: ew_api::output::Uuid,
        /// Its tag.
        tag: String,
        /// The stations that take modules, with their tags.
        stations: Vec<(ew_api::output::Uuid, String)>,
    },
    /// The PLC import's preview (doc 10 §4.4, §6): the changes, conflicts, removed and parked objects of an exchange
    /// file against a configuration project, by tab, with the choices of its conflicts and parked objects; Apply or
    /// Cancel.
    PlcImport(Box<crate::shell::plc_exchange::PlcImportCard>),
    /// File ▸ Open .ewz…: Extract and open (into a new folder beside it), Open read-only, or Cancel.
    OpenEwz {
        /// The `.ewz` (never printed).
        path: String,
        /// Its file name.
        name: String,
    },
    /// Set up merge driver: the repository's git configuration and the project's managed blocks, after the consent;
    /// Set up or Cancel.
    ConfirmGitSetup {
        /// The project folder's name, which the question names.
        folder: String,
    },
}

/// A marker line of the history (view state, never a `History` entry): an export, a recovery.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct HistoryMarker {
    /// The revision it belongs after.
    pub rev: u64,
    /// The text (`Exported PDF to sample.pdf`).
    pub text: String,
}

/// What the file dialog of the window must ask for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Prompt {
    /// An existing project directory (Open).
    OpenFolder,
    /// A new, empty directory (Save As, the wizard's template).
    NewFolder,
    /// A folder that new projects are made in (New project's Browse…).
    Folder,
    /// A PDF file name (Export).
    SavePdf,
    /// The folder a DXF set goes into, empty or holding a DXF set only (Output ▸ Export DXF…).
    SaveDxf,
    /// An existing QElectroTech project file (Import).
    OpenQet,
    /// An existing parts table, `parts.csv` (Import, Parts table).
    OpenPartsTable,
    /// An image file the asset store accepts: SVG, PNG or JPEG (Insert, Image).
    OpenImage,
    /// A font file of one typeface, TTF or OTF (Text styles' Choose a font file…).
    OpenFont,
    /// A DXF drawing of a part's front (the sheet's Import outline…).
    OpenOutline,
    /// An existing keymap file (the keymap editor's Import…).
    OpenKeymap,
    /// A keymap file name (the keymap editor's Export…).
    SaveKeymap,
    /// A table file name, XLSX or CSV (a navigator table's Export table…).
    SaveTable,
    /// An existing table file, XLSX or CSV (Import table…).
    OpenTable,
    /// An `.ewz` file name (File ▸ Export .ewz…).
    SaveEwz,
    /// An existing `.ewz` (`file.open_ewz`).
    OpenEwz,
    /// An existing QElectroTech project, `.ewz`, DXF, DWG or PDF (File ▸ Import…).
    OpenImport,
    /// The program of the ODA File Converter (a DWG import).
    OpenConverter,
    /// A symbol file to import into Parts' drawing.
    OpenSymbol,
    /// A symbol authoring file name (the drawing's Export draft).
    SaveSymbol,
    /// A PLC exchange file name of the chosen format, whose extension (`aml`, `xlsx`, `xml`) this holds (PLC
    /// exchange…'s export).
    SavePlcExchange(&'static str),
    /// An existing PLC exchange file, AML or a TIA tag workbook (PLC exchange…'s import).
    OpenPlcExchange,
    /// An as-built archive of a release, `.ewarchive` (Rework list…'s Archive file…).
    OpenArchive,
    /// A rework list file name, XLSX or CSV (Rework list…'s Export…).
    SaveRework,
    /// The folder the label files go into (Labels…' Export).
    LabelFolder,
    /// The file the package for the workshop is written to (Package…' Choose…).
    SavePackage,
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

/// A status bar note ([`ShellModel::status_note`]): its text, the project's epoch and revision it was made at, and the
/// page it speaks of (`None`: every page).
type StatusNote = (String, Option<u64>, Option<u64>, Option<Uuid>);

/// One `command.run` step that committed, as the command log writes it.
#[derive(Clone, PartialEq, Debug)]
pub struct RecordedCommand {
    /// The command name.
    pub cmd: String,
    /// Its parameters as written in the script.
    pub params: Value,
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

/// A project that was opened and its access decided.
struct Opened {
    session: Session,
    report: OpenReport,
    access: AccessMode,
    banner: Option<String>,
    /// The leftover journal that made it read-only: (transactions, base matches, last change in epoch ms).
    recovery: Option<(usize, bool, u64)>,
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

/// How far a single picked terminal steps off a terminal of its strip it would stand on, in grid steps, where the page
/// shows no pitch of that strip: the sample's cells hold their terminals two steps apart.
const TERMINAL_PICK_STEPS: u32 = 2;

/// All state of the application shell.
pub struct ShellModel {
    symbol_editor: Option<symbol_editor::SymbolEditor>,
    /// Parts, the one place for parts, while it is shown.
    parts: Option<Box<parts_place::PartsPlace>>,
    /// The libraries alone, the session of Parts opened with no project (from the start page); the place's only other
    /// session is the project's ([`ShellModel::parts_session`]).
    parts_alone: Option<Box<Session>>,
    /// How many parts Parts has opened: each opening's number, by which the window shows a part opened anew.
    parts_opened: u64,
    /// The Save of parts of his own whose card waits: what its Apply writes into My parts before it commits the card
    /// (doc 07 §3.1; the card's Cancel writes nothing).
    parts_save: Option<Box<ew_api::parts_many::OwnSave>>,
    symbol_editor_generation: u64,
    /// What the symbol editor's Copy and Cut hold, from one draft to the next.
    symbol_clipboard: symbol_editor::Clipboard,
    mode: Mode,
    config: ShellConfig,
    settings: Settings,
    project: Option<Project>,
    banner: Option<String>,
    palette: Option<PaletteState>,
    /// The palette's recents: the last 50 palette or shortcut invocations of this run.
    recents: crate::palette::Recents,
    /// The user's keymap, its version and the keymap editor.
    keymap: keymaps::KeymapState,
    dialog: Option<Dialog>,
    /// The record an open settings form of a row (Symbol policy…, Safety data…, Mode and safety…) is for.
    form_target: Option<ew_api::output::Uuid>,
    /// The key of the field of the project's own that the open Rename… form renames.
    field_renamed: Option<String>,
    /// The title block's cell whose Shows asked New field of your own…: the field made is given to it.
    frame_field_cell: Option<usize>,
    /// The import and re-import cards and their jobs; on the heap, as the first-run flow's state, so that a shell
    /// moved by value (a test holds many) stays small.
    import: Box<projects::ImportState>,
    /// Bumped on every opening of a dialog: the window gives a dialog opened again, even as the same kind, its first
    /// focus.
    dialog_gen: u64,
    /// Why the last action pressed in the open dialog did nothing, beside its buttons: the dialog's generation and
    /// the sentence. The next action that runs takes it away.
    dialog_refusal: Option<(u64, String)>,
    /// The banner [`ShellModel::run_said`] raised for a failure, and the action that failed.
    reported: said::Reported,
    prompt: Option<PromptRequest>,
    record: Record,
    quit: bool,
    origin_file: String,
    /// The first-run flow, the start-up offer and the company-standard wizard, on the heap.
    onboarding: Box<onboarding::OnboardingState>,
    /// The dock layout of the project view and the workspace it belongs to.
    panes: workspaces::PaneLayoutState,
    /// The documentation page F1 asked for and the window has not opened yet.
    doc_request: Option<DocRequest>,
    /// The Labels… or Package… dialog under the Label file… form, shown again when the form's Apply succeeds.
    labels_under: Option<Box<Dialog>>,
    /// A project the window opens in a second window of the program (a tutorial's practice project), taken once.
    window_request: Option<PathBuf>,
    /// The target of the last documentation request, kept for `ui.describe`.
    last_help: Option<String>,
    /// What the window names under the pointer in its last frame (`crate::help::pointer_topic`).
    help_under: Option<crate::help::HelpUnder>,
    /// A note the status bar's state field shows instead of "Ready" while the project it was made for is open at the
    /// revision it was made at: its text, the project's epoch and revision, and the page it speaks of, which shows it
    /// only while that page is on show (`None`: on every page).
    status_note: Option<StatusNote>,
    /// The open pages as tabs in one or two groups: each tab's canvas, view memory and history.
    area: Option<CanvasArea>,
    /// The page navigator.
    navigator: PageNavigator,
    /// The open navigators other than Pages, by kind.
    navs: std::collections::BTreeMap<crate::navigators::NavKind, crate::navigators::Navigator>,
    /// The Pages navigator in table mode, a generic navigator over `navigator_table(Pages)`.
    pages_table: Option<crate::navigators::Navigator>,
    /// The tree row whose label is being renamed.
    rename: Option<NavRename>,
    /// The column mapping step of the parts import.
    parts_map: Option<PartsMap>,
    /// The chips of the line "Not on this page" (doc 16a §6.24), and the (selection generation, page) they were made for.
    chips: Vec<navigators::Chip>,
    chips_for: Option<(u64, Option<crate::canvas::PageId>)>,
    /// The page the focused tab showed at the end of the last dispatch (a page switch moves the Pages cursor).
    last_page: Option<crate::canvas::PageId>,
    /// The window's potential and net highlights: view state.
    highlights: crate::highlight::Highlights,
    /// Where the keyboard focus is.
    focus: Option<Focus>,
    /// The page content of the current revision by folio.
    cache: navigation::PageCache,
    /// The viewer's `Session` reads, counted.
    calls: Cell<SessionCalls>,
    /// The canvas pane, grid, statistics overlay, backend and build error.
    view: canvas_actions::CanvasViewState,
    /// How many sheet display lists the shell has built (engine-statistics tests).
    page_content_calls: Cell<u64>,
    /// The text of the last `page.describe` step, taken by the script runner for the transcript line.
    page_text: Option<String>,
    /// The project sessions opened so far (the source of [`Project`]'s epoch).
    epochs: u64,
    /// The canvas tool host: the active tool, its overlay, the preview, the selection.
    tools: crate::tools::ToolHost,
    /// Active-tool replacement generation, independent of the replaceable host.
    tool_epoch: u64,
    /// The property grid: the sheet, the row cursor, the edit, the card and the toast.
    props: crate::properties::PropertiesState,
    /// The find pane: the query, the results, the cursor and the note.
    find: crate::find::FindState,
    /// The clipboard: the headless clipboard, and what a copy hands the window.
    clip: crate::clipboard::ClipboardState,
    /// The ID aliases `@n` of this session's machine text; never stored.
    aliases: std::cell::RefCell<crate::alias::AliasTable>,
    /// The source of new record IDs for the sessions the shell opens or creates: `None` (the system clock and OS
    /// entropy) except in a test that replays one script under different IDs (a debug build's).
    id_source: Option<fn() -> Box<dyn IdSource + Send>>,
    /// Today's date (`YYYY-MM-DD`) as the window last read it before an action; `None` headless. The shell never reads
    /// a clock: a form that offers a date (the PLC export's) starts with this one.
    today: Option<String>,
    /// The jobs (the PDF export) and the Jobs pane's entries.
    jobs: crate::jobs::JobsState,
    /// The look for the recent projects' folders and what it found (the start page's Not found line).
    recent_look: recent::RecentLook,
    /// The print pre-dialog's build, its built set and the print request for the window.
    print: print::PrintState,
    /// The visible toasts and the notifications log.
    notes: crate::notifications::NotificationLog,
    /// The history's marker lines of the open project session (exports, recoveries), by revision.
    markers: Vec<HistoryMarker>,
    /// The recovery dialog that Discard… replaced with its confirmation, the import card that the unsaved-changes
    /// question of its Apply replaced, or Parts that Remove from my parts library… replaced: Cancel returns
    /// to it.
    recovery_stash: Option<Dialog>,
    /// The message panel's view state: the editing page, the scheme of its table, the quick fixes' origin annotations.
    messages: crate::navigators::messages::MessagesState,
    /// The Preview tab's lists of the open card.
    preview: crate::preview::PreviewPane,
    /// The history panel and the contexts of the commits.
    history: crate::undo_history::HistoryPane,
    /// The command bar's tab and the collapse state of the command bar and the rail.
    chrome: onboarding::ChromeState,
    /// The Macros navigator's detail and the variables of the next Save as macro….
    macros: macros::MacroState,
    /// Every `dispatch` since the log was last taken, in call order, while the log is on (a visual run's evidence;
    /// off by default, so the window and the headless runner keep nothing).
    dispatch_log: Option<Vec<DispatchEntry>>,
    /// Whether a person drives this shell: the window's own shell ([`ShellModel::new`] in [`Mode::Gui`]). A headless
    /// shell and a window shell a script drives ([`ShellModel::new_scripted`], the visual driver) are not, and every
    /// `HumanOnly` submission from them is refused. Set at construction only; no action or parameter changes it.
    person: bool,
    /// The revision dialogs' view state (the gate's lines of the open dialog) and the integrity items of the opened
    /// project they run the gate with.
    revision: revision::RevisionState,
    /// The glossary pane's search text and row cursor.
    glossary: glossary::GlossaryState,
    /// The point a Potentials row's Define potential… pinned for its open form; none otherwise.
    potential_at: Option<ew_api::output::TableEnd>,
    /// The supply marks' Potential panel while it is open (H9).
    supply_panel: Option<supply_potential::SupplyPanel>,
    /// The reasoned potential of the one selected wire, kept for the revision and the wire it was read for.
    #[allow(clippy::type_complexity)]
    offer_cache: std::cell::RefCell<
        Option<(
            (u64, ew_api::output::Uuid),
            Option<ew_api::output::PotentialOffer>,
        )>,
    >,
    /// The stations' views (their slot checks included), kept for the revision they were made for by station, so the
    /// tabs' titles and the view on show read each once a revision.
    #[allow(clippy::type_complexity)]
    rack_cache: std::cell::RefCell<(
        u64,
        std::collections::BTreeMap<ew_api::output::Uuid, Option<ew_api::output::RackView>>,
    )>,
    /// What the station views on show draw ([`station::StationShown`]), kept for the state each was made for: one
    /// per group of tabs.
    #[allow(clippy::type_complexity)]
    station_cache: std::cell::RefCell<Vec<(station::StationKey, std::sync::Arc<station::StationShown>)>>,
    /// The package dialog a fix of one of its findings left for the fix's card, with the project epoch it was opened
    /// on, which opens again once that card is gone ([`ShellModel::return_to_package`]).
    package_after_fix: Option<(u64, package::PackageDialog)>,
    /// The project's settings rows the command search finds by their words, kept for the project session and the
    /// revision they were read for ([`palette::SettingRow`]): read once per change, not once per frame.
    #[allow(clippy::type_complexity)]
    settings_cache: std::cell::RefCell<Option<((u64, u64), std::sync::Arc<Vec<palette::SettingRow>>)>>,
    /// What the selection shows on a panel page (the ways of its wires, a duct's fullest piece), kept for the revision,
    /// the page and the selection it was worked out for: once per change, not once per frame.
    marks_cache: std::cell::RefCell<Option<(cabinet::MarksKey, std::sync::Arc<cabinet::SelectionMarks>)>>,
    /// The station a module was last given to (a rack opened, a module attached): the default of the station chooser.
    last_station: Option<ew_api::output::Uuid>,
    /// The wires whose reasoned potential was declined in this session: it is not offered again.
    declined_offers: std::collections::BTreeSet<ew_api::output::Uuid>,
    /// The wire-colour view's switch and its fetched Connections table.
    wire_colours: wire_colours::WireColourState,
    /// The cloud environment, the `ew` executable, the merge driver's status, a held change's banner.
    collab: external::CollabState,
    /// The settings directory of [`ShellModel::for_tests`], removed when the shell goes. The last field: the shell's
    /// files are closed before it.
    #[cfg(test)]
    test_dir: Option<ew_testdir::Tmp>,
}

/// One `dispatch` in the dispatch log: the action as given, the outcome's word (`done`,
/// `refused`, `failed`) and a refusal's reason key. A failure's message is not kept (the log never carries a path).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DispatchEntry {
    /// The action ID as dispatched.
    pub action: String,
    /// `done`, `refused` or `failed`.
    pub outcome: &'static str,
    /// The reason key of a refusal.
    pub reason: Option<&'static str>,
}

/// A maker of [`IdSource`]s for `ShellModel::set_id_source_for_tests` (a debug build's).
#[cfg(debug_assertions)]
pub type IdSourceFactory = fn() -> Box<dyn IdSource + Send>;

/// Whether the action `id` is one of the Parts place's own, by its namespace: the place's (`parts.*`) and its card's
/// (`preview.*`, the card of a Save stands beside the sheet). Such a command stays in Parts whatever it changes in the
/// project's window ([`ShellModel::dispatch`]).
fn belongs_to_parts(id: &str) -> bool {
    id.starts_with("parts.") || id.starts_with("preview.")
}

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
fn damaged_banner(damaged: &ew_api::DamagedCopy) -> String {
    if !damaged.in_library {
        return damaged_banner_no_library(damaged);
    }
    match damaged {
        ew_api::DamagedCopy {
            device: Some(device),
            part: Some((part, library)),
            ..
        } => strings::format(key!("banner-damaged-copy"), &[device, part, library]),
        ew_api::DamagedCopy {
            device: Some(device),
            part: None,
            ..
        } => strings::format(key!("banner-damaged-copy-unnamed"), &[device]),
        // Every copy a Save As leaves out.
        ew_api::DamagedCopy {
            words,
            left_out: true,
            left_out_words,
            ..
        } => match left_out_copies(left_out_words) {
            Some(all) => strings::format(key!("banner-damaged-copies-left-out"), &[&all]),
            None => strings::format(
                key!("banner-damaged-copy-left-out"),
                &[&tools::rejected_words("", Some(words))],
            ),
        },
        ew_api::DamagedCopy { words, .. } => strings::format(
            key!("banner-damaged-copy-record"),
            &[&tools::rejected_words("", Some(words))],
        ),
    }
}

/// [`damaged_banner`] when no installed library holds a damaged copy: the banner says so and offers
/// no update. A copy no library holds has no part number to name.
fn damaged_banner_no_library(damaged: &ew_api::DamagedCopy) -> String {
    match damaged {
        ew_api::DamagedCopy {
            device: Some(device), ..
        } => strings::format(key!("banner-damaged-copy-unnamed-no-library"), &[device]),
        ew_api::DamagedCopy {
            words,
            left_out: true,
            left_out_words,
            ..
        } => match left_out_copies(left_out_words) {
            Some(all) => strings::format(key!("banner-damaged-copies-left-out-no-library"), &[&all]),
            None => strings::format(
                key!("banner-damaged-copy-left-out-no-library"),
                &[&tools::rejected_words("", Some(words))],
            ),
        },
        ew_api::DamagedCopy { words, .. } => strings::format(
            key!("banner-damaged-copy-record-no-library"),
            &[&tools::rejected_words("", Some(words))],
        ),
    }
}

/// Two or more damaged copies a Save As leaves out, in words joined by commas; `None` for one.
fn left_out_copies(words: &[ew_api::Text]) -> Option<String> {
    if words.len() < 2 {
        return None;
    }
    let joined = ew_api::comma_joined(words.to_vec())?;
    Some(tools::rejected_words("", Some(&joined)))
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
            let key = format!("choice-{}", v.replace('_', "-"));
            if !strings::has_key(&key) {
                missing.insert(format!("en-GB: {key}"));
            }
            if !nl.contains(key.as_str()) {
                missing.insert(format!("nl-NL: {key}"));
            }
            // The accessory has one English word, "End bracket" (16a §8 item 4); the connection
            // grids read as the status bar writes them, "4 mm" and "QET 10 px"; a drawing's unit is its symbol, "mm";
            // Supply's systems name their conductors, "Single phase: L, N, PE"; a file's form reads "Excel" and "CSV".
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

    fn entry(action: &str, outcome: &'static str, reason: Option<&'static str>) -> DispatchEntry {
        DispatchEntry {
            action: action.to_owned(),
            outcome,
            reason,
        }
    }

    /// The log is off by default; on, it keeps every dispatch in the order the calls started
    /// (an action that dispatches another comes first), with the outcome's word and a refusal's reason key.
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
        let _ = shell.dispatch("first_run.set", &json!({"field": "ui_scale", "value": 1.25}));
        assert_eq!(
            shell.take_dispatch_log(),
            [
                entry("help.about", "done", None),
                entry("no.such_action", "failed", None),
                entry("edit.undo", "refused", Some(reason_key.key())),
                entry("first_run.set", "done", None),
                entry("view.ui_scale", "done", None),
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
    tools::rejected_words("", Some(text))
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
                    banner = Some(strings::format(key!("banner-settings-bad"), &[name]));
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
            field_renamed: None,
            frame_field_cell: None,
            import: Box::default(),
            dialog_gen: 0,
            dialog_refusal: None,
            reported: said::Reported::default(),
            prompt: None,
            record: Record::default(),
            quit: false,
            origin_file: "ui-script".to_owned(),
            onboarding: Box::default(),
            panes: workspaces::PaneLayoutState {
                layout: Layout::schematic(),
                bottom_closed: Vec::new(),
                workspace,
                version: 0,
                changed_at: None,
            },
            doc_request: None,
            labels_under: None,
            window_request: None,
            last_help: None,
            help_under: None,
            status_note: None,
            area: None,
            navigator: PageNavigator::new(),
            navs: std::collections::BTreeMap::new(),
            pages_table: None,
            rename: None,
            parts_map: None,
            chips: Vec::new(),
            chips_for: None,
            last_page: None,
            highlights: crate::highlight::Highlights::default(),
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
            props: crate::properties::PropertiesState::default(),
            find: crate::find::FindState::default(),
            clip: crate::clipboard::ClipboardState::default(),
            aliases: std::cell::RefCell::new(crate::alias::AliasTable::new()),
            id_source: None,
            today: None,
            jobs: crate::jobs::JobsState::default(),
            recent_look: recent::RecentLook::default(),
            print: print::PrintState::default(),
            notes: crate::notifications::NotificationLog::default(),
            markers: Vec::new(),
            recovery_stash: None,
            messages: crate::navigators::messages::MessagesState::default(),
            preview: crate::preview::PreviewPane::default(),
            history: crate::undo_history::HistoryPane::default(),
            chrome: onboarding::ChromeState {
                tab: crate::command_bar::Tab::Draw,
                bar_collapsed: false,
                rail_collapsed: false,
            },
            macros: macros::MacroState::default(),
            symbol_editor: None,
            parts: None,
            parts_alone: None,
            parts_opened: 0,
            parts_save: None,
            symbol_editor_generation: 0,
            symbol_clipboard: symbol_editor::Clipboard::default(),
            dispatch_log: None,
            person: mode == Mode::Gui,
            revision: revision::RevisionState::default(),
            glossary: glossary::GlossaryState::default(),
            potential_at: None,
            supply_panel: None,
            offer_cache: std::cell::RefCell::new(None),
            rack_cache: std::cell::RefCell::default(),
            settings_cache: std::cell::RefCell::new(None),
            package_after_fix: None,
            station_cache: std::cell::RefCell::new(Vec::new()),
            marks_cache: std::cell::RefCell::new(None),
            last_station: None,
            declined_offers: std::collections::BTreeSet::new(),
            wire_colours: wire_colours::WireColourState::default(),
            collab: external::CollabState::default(),
            #[cfg(test)]
            test_dir: None,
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

    /// Whether a person drives this shell (see [`ShellModel::new_scripted`]).
    pub fn is_person(&self) -> bool {
        self.person
    }

    /// The origin of the shell's model commands, undo and redo: the GUI only in the window a person drives, else the
    /// script's command log (`Origin::CmdLog`: the headless shell and a scripted window);
    /// `Session::undo` and `Session::redo` refuse a `HumanOnly` step from the latter, and every `HumanOnly`
    /// command submitted from it gets the exposure error.
    pub(super) fn origin(&self) -> Origin {
        Self::origin_of(self.mode, self.person, &self.origin_file)
    }

    /// [`ShellModel::origin`] from the fields it reads (for a caller that holds the project mutably).
    pub(super) fn origin_of(mode: Mode, person: bool, origin_file: &str) -> Origin {
        if mode == Mode::Gui && person {
            Origin::Gui
        } else {
            Origin::CmdLog {
                file: origin_file.to_owned(),
            }
        }
    }

    /// A headless shell with settings in a fresh temporary directory, which goes with the shell (unit tests of this
    /// crate).
    #[cfg(test)]
    pub(crate) fn for_tests() -> ShellModel {
        let dir = ew_testdir::Tmp::new("ew-shell-test");
        let mut shell = ShellModel::new(Mode::Headless, ShellConfig::in_dir(dir.dir(), "0.0.0-test"));
        shell.test_dir = Some(dir);
        shell
    }

    // -----------------------------------------------------------------------------------------------------------
    // Getters

    /// The mode.
    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// The configuration the shell was made with.
    pub fn config(&self) -> &ShellConfig {
        &self.config
    }

    /// The settings.
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Records the main window's geometry: kept in memory and written to `settings.toml` by
    /// [`ShellModel::shutdown`], not on every move.
    pub fn set_window(&mut self, geometry: crate::window::WindowGeometry) {
        self.settings.window = Some(geometry);
    }

    /// Whether a project is open.
    pub fn has_project(&self) -> bool {
        self.project.is_some()
    }

    /// Which screen the window shows (architecture §9.1): the first run while it lasts, else the company-standard
    /// wizard, else Parts (unless it stepped aside for a page), else the open project, else the start page.
    pub fn screen(&self) -> Screen {
        if self.first_run().is_some() {
            Screen::FirstRun
        } else if self.wizard().is_some() {
            Screen::Wizard
        } else if self.parts.as_deref().is_some_and(|p| !p.aside)
            && (self.has_project() || self.parts_alone.is_some())
        {
            Screen::Parts
        } else if self.has_project() {
            Screen::Project
        } else {
            Screen::Start
        }
    }

    /// The open project's session, for the dialogs' specs and describe lines.
    pub(crate) fn project_session(&self) -> Option<&ew_api::Session> {
        self.project.as_ref().map(|p| &p.session)
    }

    /// The open project's directory name (never its path).
    pub fn project_name(&self) -> Option<&str> {
        self.project.as_ref().map(|p| p.name.as_str())
    }

    /// How the open project can be used.
    pub fn access(&self) -> Option<AccessMode> {
        self.project.as_ref().map(|p| p.access)
    }

    /// Whether the open project can be changed and saved.
    pub fn is_writable(&self) -> bool {
        matches!(self.access(), Some(AccessMode::Edit))
    }

    /// Whether the open project has unsaved changes.
    pub fn is_dirty(&self) -> bool {
        self.project.as_ref().is_some_and(|p| p.session.is_dirty())
    }

    /// The printed folio labels of the open project's pages, in page order; empty without a project.
    pub fn page_labels(&self) -> &[String] {
        self.project.as_ref().map_or(&[], |p| p.labels.as_slice())
    }

    /// The number of pages.
    pub fn page_count(&self) -> usize {
        self.page_labels().len()
    }

    /// The 0-based index of the current page: the focused group's active tab's page in page order.
    pub fn page_index(&self) -> usize {
        self.current_page().and_then(|p| self.row_index(p)).unwrap_or(0)
    }

    /// The folio of the page in front; `None` off a page: a station's view in front (it shows no page), no project,
    /// or the tab's page gone. It never stands for another page (it was the first page's off a page).
    pub fn current_folio(&self) -> Option<&str> {
        if self.station_tab().is_some() {
            return None;
        }
        self.tab_folio()
    }

    /// The folio of the page a station's view in front stands on (the page it was opened from, whose catalogue it
    /// offers and to which it goes back); `None` without a station's view in front.
    pub fn station_page_folio(&self) -> Option<&str> {
        self.station_tab()?;
        self.tab_folio()
    }

    /// The folio of the page of the tab in front, a station's view's too; `None` where that page is not in the
    /// project.
    fn tab_folio(&self) -> Option<&str> {
        let index = self.row_index(self.current_page()?)?;
        self.page_labels().get(index).map(String::as_str)
    }

    /// The revision of the open project's model, which a rendered page image is tagged with.
    pub fn revision(&self) -> Option<u64> {
        self.project.as_ref().map(|p| p.session.world().rev.0)
    }

    /// Whether the open project has a step to undo.
    pub fn can_undo(&self) -> bool {
        if let Some(editor) = self.symbol_editor() {
            return editor.can_undo();
        }
        self.project
            .as_ref()
            .is_some_and(|p| p.session.history().cursor() > 0)
    }

    /// Whether the open project has a step to redo.
    pub fn can_redo(&self) -> bool {
        if let Some(editor) = self.symbol_editor() {
            return editor.can_redo();
        }
        self.project.as_ref().is_some_and(|p| {
            let h = p.session.history();
            h.cursor() < h.entries().len()
        })
    }

    /// The company-standard wizard, while it is open.
    pub fn wizard(&self) -> Option<&Wizard> {
        self.onboarding.wizard.as_ref()
    }

    /// The first-run flow, while it is open.
    pub fn first_run(&self) -> Option<&FirstRun> {
        self.onboarding.first_run.as_ref()
    }

    /// The dock layout of the project view.
    pub fn layout(&self) -> &Layout {
        &self.panes.layout
    }

    /// A number that changes when the shell replaces the layout (a workspace was loaded or reset): the frame
    /// rebuilds its dock tree from [`ShellModel::layout`] then.
    pub fn layout_version(&self) -> u64 {
        self.panes.version
    }

    /// The open project is read-only because an earlier session left a journal: it can be discarded.
    pub fn can_discard_journal(&self) -> bool {
        matches!(
            self.access(),
            Some(AccessMode::ReadOnly { reason_key }) if reason_key == key!("readonly-recovery")
        )
    }

    /// Shows `text` as the status bar's note of the page on show ([`ShellModel::status_note`]).
    pub(crate) fn note_status(&mut self, text: String) {
        let epoch = self.project.as_ref().map(|p| p.epoch);
        self.status_note = Some((text, epoch, self.revision(), self.focused_page_id()));
    }

    /// The status bar's note: shown once, until the project changes or another one opens, and a note of a page while
    /// that page is on show ("Moved 5 mm down: 4 devices" said of another page would not hold there).
    pub fn status_note(&self) -> Option<&str> {
        let (text, epoch, rev, page) = self.status_note.as_ref()?;
        (*epoch == self.project.as_ref().map(|p| p.epoch)
            && *rev == self.revision()
            && page.is_none_or(|p| self.focused_page_id() == Some(p)))
        .then_some(text.as_str())
    }

    /// The project a tutorial asked to open in a second window of the program, taken once by the window.
    pub fn take_window_request(&mut self) -> Option<PathBuf> {
        self.window_request.take()
    }

    /// The project waiting for a second window, if any (tests and the describe text).
    pub fn window_request(&self) -> Option<&Path> {
        self.window_request.as_deref()
    }

    /// The documentation page F1 asked for, taken once by the window.
    pub fn take_doc_request(&mut self) -> Option<DocRequest> {
        self.doc_request.take()
    }

    /// The documentation page F1 asked for while the window has not taken it (the headless mode never does).
    pub fn doc_request(&self) -> Option<&DocRequest> {
        self.doc_request.as_ref()
    }

    /// The target of the last documentation request (`how-to/application-window.html#start-page`).
    pub fn last_help(&self) -> Option<&str> {
        self.last_help.as_deref()
    }

    /// What the window names under the pointer (a button, a menu item, a row, a part of a screen), set by the window
    /// every frame: F1's first answer and the status bar's "F1: …" (`crate::help::pointer_topic`).
    pub fn help_under(&self) -> Option<&crate::help::HelpUnder> {
        self.help_under.as_ref()
    }

    /// Sets what the window names under the pointer, `None` over nothing it names (every frame; a view state, no
    /// action).
    pub fn set_help_under(&mut self, under: Option<crate::help::HelpUnder>) {
        self.help_under = under;
    }

    /// The banner, if one is showing: a message, else the banner of a state that holds (saves held by a change on disk,
    /// the cloud-synced folder).
    pub fn banner(&self) -> Option<&str> {
        self.banner.as_deref().or(self.collab.state_banner.as_deref())
    }

    /// The message banner alone (an action's failure or notice), without a state banner under it.
    pub fn message_banner(&self) -> Option<&str> {
        self.banner.as_deref()
    }

    /// Shows `text` as the banner (a failure of an action that raised none of its own).
    pub fn show_banner(&mut self, text: &str) {
        self.banner = Some(text.to_owned());
    }

    /// Says why an action the window ran did nothing, where the person is looking, when nothing on screen said it
    /// (a button that is not greyed but refused stayed silent): beside the open dialog's buttons, else as the
    /// toast and the status line a click on a greyed command gives ([`ShellModel::explain_disabled`]).
    pub fn say_refusal(&mut self, text: String) {
        if self.dialog.is_some() {
            self.dialog_refusal = Some((self.dialog_gen, text));
        } else {
            self.disabled_toast(text);
        }
    }

    /// Why the last action pressed in the open dialog did nothing ([`ShellModel::say_refusal`]).
    pub fn dialog_refusal(&self) -> Option<&str> {
        match (&self.dialog, &self.dialog_refusal) {
            (Some(_), Some((generation, text))) if *generation == self.dialog_gen => Some(text),
            _ => None,
        }
    }

    /// The window title: `<directory name> - ElektraWatt` (an open template: `Template <name> - ElektraWatt`), with
    /// `*` before it while the project is dirty.
    pub fn title(&self) -> String {
        match &self.project {
            None => strings::text(key!("window-title-start")).to_owned(),
            Some(p) => {
                let title = match self.editing_template() {
                    Some(name) => strings::format(key!("window-title-template"), &[&name]),
                    None => strings::format(key!("window-title"), &[&p.name]),
                };
                if p.session.is_dirty() {
                    format!("*{title}")
                } else {
                    title
                }
            }
        }
    }

    /// The palette, while it is open.
    pub fn palette(&self) -> Option<&PaletteState> {
        self.palette.as_ref()
    }

    /// The dialog that is open.
    pub fn dialog(&self) -> Option<&Dialog> {
        self.dialog.as_ref()
    }

    /// The generation of the dialog's opening: it changes whenever a dialog opens or is opened again (a collision dialog
    /// rebuilt by a second change), never while one is answered.
    pub fn dialog_generation(&self) -> u64 {
        self.dialog_gen
    }

    /// Whether the application should end (after `app.quit`).
    pub fn should_quit(&self) -> bool {
        self.quit
    }

    /// The path prompt the window must show, taken once.
    pub fn take_prompt(&mut self) -> Option<PromptRequest> {
        self.prompt.take()
    }

    /// The status-bar fields, left to right (doc 16a §5.8): with the notifications field
    /// while the log is not empty and, last, the job field while a job runs; `hide_job` leaves the job field out (the
    /// window's 200 ms rule: a job younger than that shows none; the describe text and the transcript pass `false`).
    pub fn status_fields(&self, hide_job: bool) -> Vec<String> {
        status::fields(self, hide_job)
    }

    /// The reason text of a read-only project.
    pub fn read_only_reason(&self) -> Option<&'static str> {
        match self.access() {
            Some(AccessMode::ReadOnly { reason_key }) => Some(strings::text(reason_key)),
            _ => None,
        }
    }

    /// The committed `command.run` steps of this run for `--record`, in commit order.
    pub fn recorded_commands(&self) -> &[RecordedCommand] {
        &self.record.steps
    }

    /// `text` with every UUID printed as its alias `@n`: the machine text of the transcript and of
    /// `ui.describe`. A UUID first seen here gets the next number (printing is an observation, so it takes `&self`; the
    /// table is a cell like the call counters).
    pub fn alias_text(&self, text: &str) -> String {
        crate::alias::alias_text(&mut self.aliases.borrow_mut(), text)
    }

    /// The UUID text (lower case) that alias `@n` names in this run, if the table holds it.
    pub fn alias_uuid(&self, n: usize) -> Option<String> {
        self.aliases.borrow().uuid(n).map(str::to_owned)
    }

    /// The alias number of `uuid` in this run, if it has been printed.
    pub fn alias_number(&self, uuid: &str) -> Option<usize> {
        self.aliases.borrow().number_of(uuid)
    }

    /// How many aliases this run has printed.
    pub fn alias_count(&self) -> usize {
        self.aliases.borrow().len()
    }

    /// Starts a new alias table: each headless script run starts one; a project opened or created within a run keeps
    /// the run's table.
    pub fn reset_aliases(&mut self) {
        self.aliases.get_mut().clear();
    }

    /// Names the script file for the origin of model commands (`Origin::CmdLog { file }`).
    pub fn set_origin_file(&mut self, name: &str) {
        self.origin_file = name.to_owned();
    }

    /// The sheet display list of one page through the session's memo store (phase 1 of the page view, spec section
    /// 5.3); runs on the thread that owns the model.
    ///
    /// # Errors
    ///
    /// The export job's message when the folio names no page.
    pub fn page_content(&self, folio: &str) -> Result<ExportPages, String> {
        let Some(p) = &self.project else {
            return Err(strings::text(key!("reason-no-project")).to_owned());
        };
        self.page_content_calls.set(self.page_content_calls.get() + 1);
        p.session
            .export_pages(&ExportOptions {
                pages: PageSelection::Folios(vec![folio.to_owned()]),
                // The canvas shows the page's underlays (FR-IMP-030) and its screen-only layer.
                underlays: true,
                screen: true,
                ..ExportOptions::default()
            })
            .map_err(|e| e.to_string())
    }

    // -----------------------------------------------------------------------------------------------------------
    // The palette (transient widget state)

    /// Sets the text of the go-to-page dialog's field.
    pub fn set_goto_text(&mut self, text: &str) {
        if let Some(Dialog::GotoPage { text: t }) = &mut self.dialog {
            *t = text.to_owned();
        }
    }

    // -----------------------------------------------------------------------------------------------------------
    // Dispatch

    /// Runs one action of the registry; the one mutating entry point of the shell.
    ///
    /// Menu items, palette entries, shortcuts, dialog results and the headless runner all end here. A disabled action
    /// is [`Outcome::Refused`] with the reason key; a failing one is [`Outcome::Failed`] with an English message
    /// that carries no file system path.
    pub fn dispatch(&mut self, action: &actions::ActionId, params: &Value) -> Outcome {
        // The dispatch log keeps the calls in the order they started (an action that dispatches another comes first).
        let slot = self.dispatch_log.as_mut().map(|log| {
            log.push(DispatchEntry {
                action: action.to_owned(),
                outcome: "done",
                reason: None,
            });
            log.len() - 1
        });
        let page_toasts = self.symbol_editor().is_none().then(|| self.notes.newest_serial());
        let (epoch, rev, released) = (self.project_epoch(), self.revision(), self.released_label());
        // A command of the project's window (any but the place's own, `parts.*`, and its card's, `preview.*`) run while
        // Parts shows over it (from the command search, a key, a script): where it changed what the window shows (a
        // pane in front, the tool, the page), which Parts hides, Parts gives way and the window shows what it did; with
        // changes not saved, Back asks first.
        let behind = (!belongs_to_parts(action)).then(|| self.behind_parts()).flatten();
        let outcome = self.dispatch_unlogged(action, params);
        if outcome == Outcome::Done
            && let Some(before) = behind
            && self.behind_parts().is_some_and(|now| now != before)
        {
            let _ = self.act_parts_back(&Map::new());
        }
        // The first change after a release opens the next revision (doc 15 §5.3): said where the change is made, of
        // the same project (another project opened, or this one opened again, is a new epoch and says nothing).
        if let Some(last) = released
            && self.project_epoch() == epoch
            && self.revision() != rev
            && let Some(open) = self.open_revision_label()
        {
            self.notify_revision_opened(&open, &last);
        }
        // A package fix's card gone, its dialog comes back.
        self.return_to_package();
        // The page's toasts leave the screen when the symbol editor takes the window: they speak of the page,
        // and their Undo would act there; the log keeps them.
        if let Some(last) = page_toasts
            && self.symbol_editor().is_some()
        {
            self.notes.clear_visible_to(last);
        }
        // A state banner follows its state, and the UI language.
        self.refresh_state_banner();
        // A preview card open over a panel page shows the page's surface whole.
        self.sync_card_view();
        // The browser's picture follows its current row.
        self.refresh_picker_preview();
        // Tip 3 on an editing tool's, Paste's, a move's or a reorder's generated-page refusal.
        self.tip_for_outcome(action, params, &outcome);
        if outcome == Outcome::Done {
            self.dialog_refusal = None;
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

    /// What the project's window shows that Parts hides while it shows its list and sheet: the panes in front (each
    /// pane the layout holds that is shown in its place, not the tabs behind it nor their order), the tool and the
    /// page; `None` while Parts does not show, or shows a drawing (which refuses the window's other commands itself).
    fn behind_parts(&self) -> Option<(Vec<PaneKind>, &'static str, usize)> {
        (self.screen() == Screen::Parts && self.symbol_editor().is_none()).then(|| {
            let layout = &self.panes.layout;
            let mut shown: Vec<PaneKind> = (layout.panes().into_iter())
                .filter(|p| layout.shown_in_place_of(*p) == Some(*p))
                .collect();
            shown.sort_by_key(|p| p.key());
            (shown, self.tool().name(), self.page_index())
        })
    }

    /// Turns the dispatch log on (an empty log) or off (the visual driver).
    pub fn set_dispatch_log(&mut self, on: bool) {
        self.dispatch_log = on.then(Vec::new);
    }

    /// The dispatches logged since the last call, oldest first; empty while the log is off.
    pub fn take_dispatch_log(&mut self) -> Vec<DispatchEntry> {
        self.dispatch_log.as_mut().map(std::mem::take).unwrap_or_default()
    }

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
        let outcome = (meta.handler)(self, p);
        self.keep_contexts(context);
        // The canvases follow the pages and the revision the action left (section 6.1), and a
        // busy tool is escaped when its canvas changed; the property grid fetches its sheet when its
        // key changed.
        self.sync_views();
        self.track_editing_page(before);
        self.sync_tool_context();
        self.after_commit();
        // A finished text edit returns to Select, the selection kept.
        self.after_text_edit();
        // A named pin returns to Select, or to the wire that waits for it.
        self.after_pin_named();
        // The junction editor follows the revision and the page.
        self.sync_junction_editor();
        // The grips of a selected black box.
        self.sync_box_grips();
        // The navigators follow the revision, the page and the selection.
        self.sync_navigators();
        self.sync_properties();
        self.sync_find();
        // The Preview tab follows the card, the history panel the revision.
        self.sync_preview();
        self.sync_history();
        // A check toast whose revision is gone is taken off the screen.
        self.sync_check_toast();
        // The Macros navigator's detail follows its cursor.
        self.sync_macros();
        self.sync_library_copy();
        // The live region's selection words follow the revision.
        self.sync_selection_announcement();
        outcome
    }

    /// `tool.finish`: Shift+Enter or a double click; a selected free text opens text edit instead.
    pub(crate) fn act_tool_finish(&mut self, _p: &Map<String, Value>) -> Outcome {
        let idle = self.tools.tool.name() == "select" && self.tools.tool.state() == "idle";
        if idle && self.text_edit_target().is_ok() {
            self.act_text_edit()
        } else if idle && self.rename_pin_at_pointer() {
            // A double click on a pin of a drawn box renames it in place.
            Outcome::Done
        } else if idle && self.pointer_on_frame() {
            // A double click on the title block or the rulers changes the frame on the page (doc 09 §3.9).
            self.act_frame_edit()
        } else {
            self.send_tool(&crate::tools::CanvasEvent::Key(crate::tools::ToolKey::Finish))
        }
    }

    /// `text.input {text}`: the text typed into the tool.
    pub(crate) fn act_text_input(&mut self, p: &Map<String, Value>) -> Outcome {
        match string_param(p, "text") {
            Ok(Some(t)) => self.send_tool(&crate::tools::CanvasEvent::Text(t.to_owned())),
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

    /// Whether a move connects its autoconnect proposals, for the session (`tool.connect_on_move`).
    pub fn connect_on_move(&self) -> bool {
        self.tools.connect_on_move
    }

    /// `tool.connect_on_move`: turns connect on move off or on again for the session (ADR-0007 amendment
    /// 3: on by default); the status bar says the new state with the key.
    pub(crate) fn act_tool_connect_on_move(&mut self, _p: &Map<String, Value>) -> Outcome {
        self.tools.connect_on_move = !self.tools.connect_on_move;
        // During a move the move's own prompt says the new state, beside its
        // readout, so no notice takes its place.
        if matches!(self.tool_ghost(), Some(crate::tools::Ghost::Move { .. })) {
            return Outcome::Done;
        }
        let state = if self.tools.connect_on_move {
            key!("hud-connect-on-move-on")
        } else {
            key!("hud-connect-on-move-off")
        };
        let key = crate::command_bar::key_name(self, "tool.connect_on_move");
        self.tools.notice = Some(strings::format(state, &[&key]));
        self.tools.notice_sticky = false;
        Outcome::Done
    }

    /// `help.shortcuts`: the keymap editor opens with an empty search and nothing recording.
    pub(crate) fn act_help_shortcuts(&mut self, _p: &Map<String, Value>) -> Outcome {
        self.keymap.editor = crate::keymap::EditorState::default();
        self.open_dialog(Dialog::Shortcuts)
    }

    /// `canvas.snapshot`, `canvas.preview_snapshot` and `view.snapshot`: only the window and the script runner take a
    /// snapshot.
    pub(crate) fn act_snapshot(&mut self, _p: &Map<String, Value>) -> Outcome {
        failed(key!("message-no-snapshot"), &[])
    }

    /// `ui.describe`: the description is read by the caller after the dispatch.
    pub(crate) fn act_ui_describe(&mut self, _p: &Map<String, Value>) -> Outcome {
        Outcome::Done
    }

    /// `script.expect_refused`: the script runner runs it before the dispatch; a direct dispatch does not know it.
    pub(crate) fn act_script_expect_refused(&mut self, _p: &Map<String, Value>) -> Outcome {
        failed(key!("error-unknown-action"), &["script.expect_refused"])
    }

    /// `script.expect_failed`: the script runner runs it before the dispatch; a direct dispatch does not know
    /// it.
    pub(crate) fn act_script_expect_failed(&mut self, _p: &Map<String, Value>) -> Outcome {
        failed(key!("error-unknown-action"), &["script.expect_failed"])
    }

    /// `page.describe {folio?}`: the content of the page `folio` (default the page on show) as text, read
    /// from the page-content cache (one `page_tables` call when the (revision, folio) is not in it, none when it is);
    /// the script runner takes the text with [`ShellModel::take_page_text`]. Changes no state.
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

    /// The text `page.describe` produced in the last step, once.
    pub fn take_page_text(&mut self) -> Option<String> {
        self.page_text.take()
    }

    pub(crate) fn open_dialog(&mut self, dialog: Dialog) -> Outcome {
        self.palette = None;
        // A modal dialog leaves the supply marks' Potential panel as Escape does (the marks stay without a
        // potential), so one Escape later closes the dialog and no panel hides behind it.
        self.supply_panel = None;
        self.dialog_gen += 1;
        self.dialog = Some(dialog);
        Outcome::Done
    }

    /// Whether the open dialog is the form of `action`.
    pub(super) fn in_form_of(&self, action: &str) -> bool {
        matches!(&self.dialog, Some(Dialog::Form(f)) if f.action == action)
    }

    /// A refusal: it stays under the fields when the form of `action` is open.
    pub(super) fn form_failed(&mut self, action: &str, message: String) -> Outcome {
        if let Some(Dialog::Form(f)) = &mut self.dialog
            && f.action == action
        {
            f.error = Some(message.clone());
        }
        Outcome::Failed { message }
    }

    /// The end of an action of the form of `action`: a failure stays in its dialog, a success closes it.
    pub(super) fn form_done(&mut self, action: &str, out: Outcome) -> Outcome {
        match out {
            Outcome::Failed { message } => self.form_failed(action, message),
            Outcome::Done => {
                if self.in_form_of(action) {
                    self.dialog = None;
                }
                Outcome::Done
            }
            other => other,
        }
    }

    /// A missing path parameter: a prompt for the window, a failed step for a script.
    fn need_path(
        &mut self,
        action: &'static str,
        prompt: Prompt,
        param: &'static str,
        p: &Map<String, Value>,
    ) -> Outcome {
        match self.mode {
            Mode::Headless => failed(key!("error-missing-param"), &[param]),
            Mode::Gui => {
                let mut rest = p.clone();
                rest.remove(param);
                self.prompt = Some(PromptRequest {
                    action,
                    prompt,
                    param,
                    params: Value::Object(rest),
                    file_name: None,
                });
                Outcome::Done
            }
        }
    }

    /// A missing path of a file to write: as [`Self::need_path`], its save dialog proposing `name`.
    fn need_path_named(
        &mut self,
        action: &'static str,
        prompt: Prompt,
        p: &Map<String, Value>,
        name: String,
    ) -> Outcome {
        let out = self.need_path(action, prompt, "path", p);
        if let Some(request) = &mut self.prompt {
            request.file_name = Some(name);
        }
        out
    }

    /// A record named by parameter `name`: its UUID, or a reference (`tag:-201U1`, `id:<uuid>`).
    fn record_param(&self, p: &Map<String, Value>, name: &str) -> Result<Uuid, Outcome> {
        let text = match string_param(p, name)? {
            Some(t) => t.trim(),
            None => return Err(failed(key!("error-missing-param"), &[name])),
        };
        if let Ok(id) = text.parse::<Uuid>() {
            return Ok(id);
        }
        let project = self
            .project
            .as_ref()
            .ok_or(Outcome::refused(key!("reason-no-project")))?;
        project
            .session
            .resolve_reference(text)
            .map_err(|_| failed(key!("error-bad-param"), &[name]))
    }

    /// Today's date as the window passed it, parsed; `None` headless.
    fn today_date(&self) -> Option<ew_api::catalog::Date> {
        self.today.as_deref().and_then(|t| t.parse().ok())
    }

    /// Tells the shell today's date (`YYYY-MM-DD`), which the window reads before it runs an action; the shell never
    /// reads a clock.
    pub fn set_today(&mut self, date: String) {
        self.today = Some(date);
    }

    /// The date format the open project shows and takes its dates in (`Formatting::date_format`; dd-mm-yyyy when it
    /// names none, ISO without a project). Every date field of the window reads and writes through it (a dd-mm-yyyy project must
    /// not ask for YYYY-MM-DD).
    pub fn date_format(&self) -> ew_api::catalog::DateFormat {
        self.project
            .as_ref()
            .map_or(ew_api::catalog::DateFormat::Iso8601, |p| {
                p.session.query().project().settings.formatting.date_format()
            })
    }

    /// The hint of a date field: "A date, such as 31-12-2026", in the project's format.
    pub fn date_hint(&self) -> String {
        strings::format(key!("hint-date"), &[&self.date_format().example()])
    }

    /// The source of new record IDs for every session the shell opens or creates from now on (a debug build
    /// only; `None`: the system clock and OS entropy, as in the product, which never sets one). A guard runs one
    /// script under an ascending and a descending source: a shell output ordered by UUID then differs. The product's IDs stay UUIDv7 from the system (ADR-0004); this is no seeded ID source for the shell.
    #[cfg(debug_assertions)]
    pub fn set_id_source_for_tests(&mut self, make: Option<IdSourceFactory>) {
        self.id_source = make;
    }

    /// The open project's current snapshot (a debug build only): the flow compares the model's
    /// records before an edit and after its undo.
    #[cfg(debug_assertions)]
    pub fn world_for_tests(&self) -> Option<ew_api::World> {
        self.project.as_ref().map(|p| p.session.world())
    }

    /// Ends the shell at the end of a run or of the window (also on a log-off): a clean project is closed, a dirty
    /// one keeps its journal. The journal of unsaved work is deleted only by a clean close or an explicit Discard;
    /// any other exit leaves it for the next open to offer (crash-recovery semantics, doc 05 section 8).
    pub fn shutdown(&mut self) {
        self.flush_layout();
        // A running export is cancelled and waited for (it stops at its next page), so no job outlives the
        // shell and no sibling file is left by a killed thread. Its real end is recorded like any other: its entry,
        // its notification in the log, its marker (Quit cancels running jobs). A headless run waits for its
        // jobs before it gets here (`wait_jobs`).
        for (number, end) in self.jobs.stop_all() {
            let _ = self.finish_job(number, end);
        }
        // A print set still building is cancelled and waited for; it wrote no file.
        self.stop_print();
        match self.project.take() {
            Some(p) if p.session.is_dirty() => drop(p),
            Some(p) => p.session.close(),
            None => {}
        }
        self.area = None;
        self.focus = None;
        // The window's geometry, recorded only by a real window, is written once at its end, merged into the
        // file as it is on disk now: another instance may have changed other settings meanwhile.
        if self.mode == Mode::Gui
            && let (Some(geometry), Some(dir)) = (self.settings.window, &self.config.config_dir)
            && Settings::save_window(dir, geometry).is_err()
        {
            self.banner = Some(strings::text(key!("banner-settings-write")).to_owned());
        }
    }

    fn save_settings(&mut self) {
        if let Some(dir) = &self.config.config_dir
            && self.settings.save(dir).is_err()
        {
            self.banner = Some(strings::text(key!("banner-settings-write")).to_owned());
        }
    }

    pub(crate) fn act_undo(&mut self) -> Outcome {
        self.step_history(false)
    }

    pub(crate) fn act_redo(&mut self) -> Outcome {
        self.step_history(true)
    }

    /// Undoes the last step of the history, or redoes the one undone when `redo`; the symbol editor has its own.
    fn step_history(&mut self, redo: bool) -> Outcome {
        if self.symbol_editor().is_some() {
            return self.act_symbol(if redo { "redo" } else { "undo" }, &Map::new());
        }
        // With something in flight on the pointer, the first Undo puts it away as Esc does and undoes nothing (it must not undo a
        // step on another page while the box still hangs there, and say nothing).
        if !self.history.quiet && self.tool_in_flight() {
            self.put_away_in_flight(redo);
            return Outcome::Done;
        }
        let p = or_return!(gated_mut(&mut self.project));
        let origin = Self::origin_of(self.mode, self.person, &self.origin_file);
        let before = p.session.history().cursor();
        // A Terminal… row is one step for Undo and Redo: the steps between its ends are taken together.
        let extra = match self.tools.row_steps {
            Some((first, end)) if !redo && before == end => end - first - 1,
            Some((first, end)) if redo && before == first => end - first - 1,
            _ => 0,
        };
        // The pages the step touches as the project stands before it: an Undo takes away what it drew there.
        let named = if redo {
            Some(before)
        } else {
            before.checked_sub(1 + extra)
        };
        let drew = named
            .and_then(|i| p.session.history_view().rows.get(i).map(|r| r.pages.clone()))
            .unwrap_or_default();
        let stepped = if redo {
            p.session.redo(&origin)
        } else {
            p.session.undo(&origin)
        };
        for _ in 0..extra {
            if stepped.is_err() {
                break;
            }
            let more = if redo {
                p.session.redo(&origin)
            } else {
                p.session.undo(&origin)
            };
            if more.is_err() {
                break;
            }
            if redo {
                if let Some(step) = self.record.undone.pop() {
                    self.record.steps.push(step);
                }
            } else if let Some(step) = self.record.steps.pop() {
                self.record.undone.push(step);
            }
        }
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
                        if let Some(step) = self.record.undone.pop() {
                            self.record.steps.push(step);
                        }
                    } else if let Some(step) = self.record.steps.pop() {
                        self.record.undone.push(step);
                    }
                }
                self.refresh_rows();
                // Parts' list follows the step (the stock's order, a part the project holds).
                self.parts_refresh();
                // The tool's marks belong to the revision undone or redone (window check): the overlay
                // and the preview go; the next pointer or cursor move draws them again.
                self.tools.overlay = crate::tools::Overlay::default();
                self.tools.preview = None;
                // A box armed before the step that names records the step took away ends at the end of the dispatch
                // (`after_commit`); so does the supply marks' Potential panel, whose marks the step may have
                // taken.
                self.supply_panel = None;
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

    pub(crate) fn act_ui_scale(&mut self, p: &Map<String, Value>) -> Outcome {
        let Some(scale) = p.get("scale").and_then(Value::as_f64) else {
            return failed(key!("error-missing-param"), &["scale"]);
        };
        let scale = scale as f32;
        if scale_index(scale).is_none() {
            return failed(key!("error-bad-param"), &["scale"]);
        }
        self.settings.ui_scale = UI_SCALES[scale_index(scale).unwrap_or(0)];
        self.save_settings();
        self.sync_canvas_ui_scale();
        Outcome::Done
    }

    pub(crate) fn act_palette(&mut self, p: &Map<String, Value>) -> Outcome {
        let query = or_return!(string_param(p, "query"));
        if self.palette.is_some() && query.is_none() {
            self.palette = None;
        } else {
            self.dialog = None;
            self.palette = Some(PaletteState {
                query: query.unwrap_or("").to_owned(),
                selected: 0,
                form: None,
            });
        }
        Outcome::Done
    }

    /// An action only the window runs (`ui.app_menu`, `ui.context_menu`: menus only the window draws, which it opens
    /// itself from a key, the palette or a script) dispatched to the shell, which has no menu to open: refused in words.
    pub(crate) fn act_window_only(&mut self) -> Outcome {
        Outcome::refused(key!("reason-window-only"))
    }

    /// Escape (NFR-UX-07): closes the topmost popup or dialog (the palette, then a dialog, then the
    /// link preview); with none open it sends `Escape` to the active tool, and when the tool was in its first state
    /// a tool other than Select is replaced by Select and Select's selection is cleared. A banner has a button of its
    /// own, [`ShellModel::dismiss_banner`].
    pub(crate) fn act_dismiss(&mut self) -> Outcome {
        // Escape in the supply marks' Potential panel places the marks without a potential (H9). A modal dialog
        // stands over the panel, so Escape closes the dialog first (doc 16a §6.29).
        if self.dialog.is_none() && self.supply_panel.take().is_some() {
            return Outcome::Done;
        }
        // Escape in Parts with nothing over it is its way back (doc 07 §5.2), which asks first while the part has
        // changes not saved.
        if self.dialog.is_none() && self.palette().is_none() && self.screen() == Screen::Parts {
            return self.act_parts_back(&Map::new());
        }
        // Escape in the confirmation that Discard… opened returns to the recovery dialog.
        // And Escape in the unsaved-changes question of the import card's Apply returns to the card.
        if matches!(
            self.dialog,
            Some(
                Dialog::ConfirmJournalDiscard
                    | Dialog::ConfirmDiscard { .. }
                    | Dialog::ConfirmRemovePart { .. }
                    | Dialog::ConfirmLeavePart { .. }
            )
        ) && let Some(stashed) = self.recovery_stash.take()
        {
            self.dialog_gen += 1;
            self.dialog = Some(stashed);
            return Outcome::Done;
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
        if self.palette.is_none() && matches!(self.dialog, Some(Dialog::Print(_))) {
            self.drop_print();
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
        if self.station_tab().is_some()
            && let Some(Focus::Canvas(g)) = self.focus
        {
            self.leave_station(g);
            return Outcome::Done;
        }
        if let Some(outcome) = self.dismiss_properties() {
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
            && self.props.card().is_some_and(|c| {
                matches!(
                    c.origin,
                    crate::properties::CardOrigin::Reorder { .. }
                        | crate::properties::CardOrigin::QuickFix { .. }
                        | crate::properties::CardOrigin::TableImport(_)
                )
            })
        {
            self.props.card = None;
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

    /// The banner's own button.
    pub fn dismiss_banner(&mut self) {
        if self.banner.take().is_none() {
            self.dismiss_state_banner();
        }
    }

    /// Answers the unsaved-changes dialog with Save (save, then the pending action), Discard (the pending action with
    /// `discard`) or Cancel (nothing).
    pub fn answer_confirm(&mut self, answer: ConfirmAnswer) -> Outcome {
        if matches!(self.dialog, Some(Dialog::ConfirmJournalDiscard)) {
            // The question about the earlier session's journal: Discard deletes it, anything else keeps it (and returns
            // to the recovery dialog it came from).
            self.dialog = None;
            let stashed = self.recovery_stash.take();
            return match answer {
                ConfirmAnswer::Discard => self.dispatch("file.discard_journal", &json!({ "confirm": true })),
                ConfirmAnswer::Save | ConfirmAnswer::Cancel => {
                    self.dialog_gen += 1;
                    self.dialog = stashed;
                    Outcome::Done
                }
            };
        }
        let Some(Dialog::ConfirmDiscard { pending, symbol }) = self.dialog.clone() else {
            return Outcome::Done;
        };
        self.dialog = None;
        // The symbol draft's question; the pending action then asks about the project as usual.
        if symbol {
            let params = pending.params.clone();
            return match answer {
                ConfirmAnswer::Cancel => Outcome::Done,
                // Quitting drops the draft and then asks about the project; an editor action discards the draft itself.
                ConfirmAnswer::Discard if pending.action == "app.quit" => {
                    self.symbol_editor = None;
                    self.dispatch(pending.action, &params)
                }
                ConfirmAnswer::Discard => {
                    let mut params = params;
                    if let Value::Object(p) = &mut params {
                        p.insert("discard".into(), Value::Bool(true));
                    }
                    self.dispatch(pending.action, &params)
                }
                ConfirmAnswer::Save => match self.symbol_save_checked() {
                    Ok(_) => self.dispatch(pending.action, &params),
                    // The refusal shows on the drawing.
                    Err(message) => {
                        if let Some(editor) = &mut self.symbol_editor {
                            editor.shown = true;
                            editor.error = Some(message.clone());
                        }
                        Outcome::Failed { message }
                    }
                },
            };
        }
        // The import card that the question replaced comes back, for Cancel and for the Apply that follows.
        if let Some(card) = self.recovery_stash.take() {
            self.dialog_gen += 1;
            self.dialog = Some(card);
        }
        let mut params = pending.params.as_object().cloned().unwrap_or_default();
        match answer {
            ConfirmAnswer::Cancel => {
                if let Some(key) = pending.cancelled {
                    self.notify(strings::text(key).to_owned(), false);
                }
                Outcome::Done
            }
            ConfirmAnswer::Discard => {
                params.insert("discard".to_owned(), Value::Bool(true));
                self.dispatch(pending.action, &Value::Object(params))
            }
            ConfirmAnswer::Save => match self.save_project() {
                Outcome::Done => self.dispatch(pending.action, &Value::Object(params)),
                other => other,
            },
        }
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
        self.run_logged(cmd, params)
    }

    /// One command-log line through the session's own replay: reference resolution, preview and commit for bulk
    /// commands, one undo step, origin CmdLog; a committed step joins the record. The
    /// path of `command.run` and of the tool host's headless commits.
    fn run_logged(&mut self, cmd: String, params: Value) -> Outcome {
        let text = format!(
            "{}\n{}\n",
            json!({"$schema": ew_api::CMDLOG_SCHEMA, "label": self.origin_file}),
            json!({"cmd": cmd, "params": params})
        );
        let log = match CmdLog::parse(&text) {
            Ok(log) => log,
            Err(e) => return failed(key!("error-command"), &[&e.to_string()]),
        };
        let file = self.origin_file.clone();
        let project = or_return!(gated_mut(&mut self.project));
        // The `library.embed` that a `plc.set_profile` naming a library's profile runs first, an undo step of its own, joins the record before it, so the recorded script replays without the library.
        let embed = (cmd == "plc.set_profile")
            .then(|| params.get("profile").and_then(Value::as_str))
            .flatten()
            .and_then(|p| project.session.profile_embed(p));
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
        self.tools.commit_notices = match &result {
            Ok(receipts) => receipts
                .last()
                .map(|r| tools::notices_words(&r.outcome.notices))
                .unwrap_or_default(),
            Err(_) => Vec::new(),
        };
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
            Err(CmdLogError::Failed { error, .. } | CmdLogError::Refused { error, .. }) => {
                self.command_refused(&error, tools::command_failed(&error, &params))
            }
            // An unresolved reference by its reason in the window's language.
            Err(CmdLogError::Reference {
                message,
                text: Some(why),
                ..
            }) => failed(
                key!("error-command"),
                &[&tools::rejected_words(&message, Some(&*why))],
            ),
            Err(e) => failed(key!("error-command"), &[&e.to_string()]),
        };
        if committed && outcome == Outcome::Done {
            self.record.undone.clear();
            if let Some(embed) = embed {
                self.record.steps.push(RecordedCommand {
                    cmd: embed.name.to_string(),
                    params: embed.params,
                });
            }
            self.record.steps.push(RecordedCommand { cmd, params });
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
