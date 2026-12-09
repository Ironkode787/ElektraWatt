// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The frame: the shell's state that every area uses and that knows no area (ADR-0035 amendment 5, decision 8),
//! with the methods that use only it. An area reaches it through `Deref`; it reaches no area, as it has no lens and no
//! face.

use std::cell::Cell;
use std::path::PathBuf;

use ew_api::{IdSource, Session};

use super::{
    Dialog, DispatchEntry, DocRequest, Focus, HistoryMarker, Mode, NavRename, PaletteState, Project,
    PromptRequest, Record, SessionCalls, ShellConfig, StatusNote, canvas_actions, glossary, keymaps,
    navigation, navigators, pages, palette, parts, said, start, wire_colours, workspaces,
};
use crate::area::CanvasArea;
use crate::navigator::PageNavigator;
use crate::settings::Settings;

/// The shell's state that every area uses: every field of the shell but the areas' states.
pub struct Frame {
    pub(in crate::shell) symbol_editor: Option<parts::symbol_editor::SymbolEditor>,
    /// Parts, the one place for parts, while it is shown.
    pub(in crate::shell) parts_place: Option<Box<parts::parts_place::PartsPlace>>,
    /// The libraries alone, the session of Parts opened with no project (from the start page); the place's only other
    /// session is the project's ([`ShellModel::parts_session`]).
    pub(in crate::shell) parts_alone: Option<Box<Session>>,
    pub(in crate::shell) mode: Mode,
    pub(in crate::shell) config: ShellConfig,
    pub(in crate::shell) settings: Settings,
    pub(in crate::shell) project: Option<Project>,
    pub(in crate::shell) banner: Option<said::Banner>,
    pub(in crate::shell) palette: Option<PaletteState>,
    /// The palette's recents: the last 50 palette or shortcut invocations of this run.
    pub(in crate::shell) recents: crate::palette::Recents,
    /// The user's keymap, its version and the keymap editor.
    pub(in crate::shell) keymap: keymaps::KeymapState,
    pub(in crate::shell) dialog: Option<Dialog>,
    /// The record an open settings form of a row (Symbol policy…, Safety data…, Mode and safety…) is for.
    pub(in crate::shell) form_target: Option<ew_api::output::Uuid>,
    /// The import and re-import cards and their jobs; on the heap, as the first-run flow's state, so that a shell
    /// moved by value (a test holds many) stays small.
    pub(in crate::shell) import: Box<start::projects::ImportState>,
    /// Bumped on every opening of a dialog: the window gives a dialog opened again, even as the same kind, its first
    /// focus.
    pub(in crate::shell) dialog_gen: u64,
    /// Why the last action pressed in the open dialog did nothing, beside its buttons: the dialog's generation and
    /// the sentence. The next action that runs takes it away.
    pub(in crate::shell) dialog_refusal: Option<(u64, String)>,
    /// The banner [`ShellModel::run_said`] raised for a failure, and the action that failed.
    pub(in crate::shell) reported: said::Reported,
    pub(in crate::shell) prompt: Option<PromptRequest>,
    pub(in crate::shell) record: Record,
    pub(in crate::shell) quit: bool,
    pub(in crate::shell) origin_file: String,
    /// The first-run flow, the start-up offer and the company-standard wizard, on the heap.
    pub(in crate::shell) onboarding: Box<start::onboarding::OnboardingState>,
    /// The dock layout of the project view and the workspace it belongs to.
    pub(in crate::shell) panes: workspaces::PaneLayoutState,
    /// The documentation page F1 asked for and the window has not opened yet.
    pub(in crate::shell) doc_request: Option<DocRequest>,
    /// A project the window opens in a second window of the program (a tutorial's practice project), taken once.
    pub(in crate::shell) window_request: Option<PathBuf>,
    /// The target of the last documentation request, kept for `ui.describe`.
    pub(in crate::shell) last_help: Option<String>,
    /// What the window names under the pointer in its last frame (`crate::help::pointer_topic`).
    pub(in crate::shell) help_under: Option<crate::help::HelpUnder>,
    /// A note the status bar's state field shows instead of "Ready" while the project it was made for is open at the
    /// revision it was made at: its text, the project's epoch and revision, and the page it speaks of, which shows it
    /// only while that page is on show (`None`: on every page).
    pub(in crate::shell) status_note: Option<StatusNote>,
    /// The open pages as tabs in one or two groups: each tab's canvas, view memory and history.
    pub(in crate::shell) area: Option<CanvasArea>,
    /// The page navigator.
    pub(in crate::shell) navigator: PageNavigator,
    /// The open navigators other than Pages, by kind.
    pub(in crate::shell) navs:
        std::collections::BTreeMap<crate::navigators::NavKind, crate::navigators::Navigator>,
    /// Whether the Structure navigator currently shows secondary (empty) aspects as well as Function & Location.
    pub(in crate::shell) structure_show_all_aspects: bool,
    /// The Pages navigator in table mode, a generic navigator over `navigator_table(Pages)`.
    pub(in crate::shell) pages_table: Option<crate::navigators::Navigator>,
    /// The tree row whose label is being renamed.
    pub(in crate::shell) rename: Option<NavRename>,
    /// The column mapping step of the parts import.
    pub(in crate::shell) parts_map: Option<parts::PartsMap>,
    /// The chips of the line "Not on this page" (doc 16a §6.24), and the (selection generation, page) they were made for.
    pub(in crate::shell) chips: Vec<navigators::Chip>,
    pub(in crate::shell) chips_for: Option<(u64, Option<crate::canvas::PageId>)>,
    /// The page the focused tab showed at the end of the last dispatch (a page switch moves the Pages cursor).
    pub(in crate::shell) last_page: Option<crate::canvas::PageId>,
    /// The window's potential and net highlights: view state.
    pub(in crate::shell) highlights: crate::highlight::Highlights,
    /// Where the keyboard focus is.
    pub(in crate::shell) focus: Option<Focus>,
    /// The page content of the current revision by folio.
    pub(in crate::shell) cache: navigation::PageCache,
    /// The viewer's `Session` reads, counted.
    pub(in crate::shell) calls: Cell<SessionCalls>,
    /// The canvas pane, grid, statistics overlay, backend and build error.
    pub(in crate::shell) view: canvas_actions::CanvasViewState,
    /// How many sheet display lists the shell has built (engine-statistics tests).
    pub(in crate::shell) page_content_calls: Cell<u64>,
    /// The text of the last `page.describe` step, taken by the script runner for the transcript line.
    pub(in crate::shell) page_text: Option<String>,
    /// The project sessions opened so far (the source of [`Project`]'s epoch).
    pub(in crate::shell) epochs: u64,
    /// The canvas tool host: the active tool, its overlay, the preview, the selection.
    pub(in crate::shell) tools: crate::tools::ToolHost,
    /// Active-tool replacement generation, independent of the replaceable host.
    pub(in crate::shell) tool_epoch: u64,
    /// The property grid: the sheet, the row cursor, the edit, the card and the toast.
    pub(in crate::shell) property_grid: crate::properties::PropertiesState,
    /// The find pane: the query, the results, the cursor and the note.
    pub(in crate::shell) find: crate::find::FindState,
    /// The clipboard: the headless clipboard, and what a copy hands the window.
    pub(in crate::shell) clip: crate::clipboard::ClipboardState,
    /// The ID aliases `@n` of this session's machine text; never stored.
    pub(in crate::shell) aliases: std::cell::RefCell<crate::alias::AliasTable>,
    /// The source of new record IDs for the sessions the shell opens or creates: `None` (the system clock and OS
    /// entropy) except in a test that replays one script under different IDs (a debug build's).
    pub(in crate::shell) id_source: Option<fn() -> Box<dyn IdSource + Send>>,
    /// The tape of a session record's new IDs (doc 16 §3.11): the window's while it records, the visual runner's.
    pub(in crate::shell) id_tape: Option<ew_api::IdTape>,
    /// Today's date (`YYYY-MM-DD`) as the window last read it before an action; `None` headless. The shell never reads
    /// a clock: a form that offers a date (the PLC export's) starts with this one.
    pub(in crate::shell) today: Option<String>,
    /// The jobs (the PDF export) and the Jobs pane's entries.
    pub(in crate::shell) jobs: crate::jobs::JobsState,
    /// The visible toasts and the notifications log.
    pub(in crate::shell) notes: crate::notifications::NotificationLog,
    /// The history's marker lines of the open project session (exports, recoveries), by revision.
    pub(in crate::shell) markers: Vec<HistoryMarker>,
    /// The recovery dialog that Discard… replaced with its confirmation, the import card that the unsaved-changes
    /// question of its Apply replaced, or Parts that Remove from my parts library… replaced: Cancel returns
    /// to it.
    pub(in crate::shell) recovery_stash: Option<Dialog>,
    /// The message panel's view state: the editing page, the scheme of its table, the quick fixes' origin annotations.
    pub(in crate::shell) messages: crate::navigators::messages::MessagesState,
    /// The Preview tab's lists of the open card.
    pub(in crate::shell) preview: crate::preview::PreviewPane,
    /// The history panel and the contexts of the commits.
    pub(in crate::shell) history: crate::undo_history::HistoryPane,
    /// The command bar's tab and the collapse state of the command bar and the rail.
    pub(in crate::shell) chrome: start::onboarding::ChromeState,
    /// Every `dispatch` since the log was last taken, in call order, while the log is on (a visual run's evidence and a
    /// session record's; off by default, so the window and the headless runner keep nothing).
    pub(in crate::shell) dispatch_log: Option<Vec<DispatchEntry>>,
    /// How many `dispatch` calls are running: above zero, an action's handler is dispatching another.
    pub(in crate::shell) dispatch_depth: usize,
    /// Whether a person drives this shell: the window's own shell ([`ShellModel::new`] in [`Mode::Gui`]). A headless
    /// shell and a window shell a script drives ([`ShellModel::new_scripted`], the visual driver) are not, and every
    /// `HumanOnly` submission from them is refused. Set at construction only; no action or parameter changes it.
    pub(in crate::shell) person: bool,
    /// The revision dialogs' view state (the gate's lines of the open dialog) and the integrity items of the opened
    /// project they run the gate with.
    pub(in crate::shell) revision: pages::revision::RevisionState,
    /// The glossary pane's search text and row cursor.
    pub(in crate::shell) glossary: glossary::GlossaryState,
    /// The project's settings rows the command search finds by their words, kept for the project session and the
    /// revision they were read for ([`palette::SettingRow`]): read once per change, not once per frame.
    #[allow(clippy::type_complexity)]
    pub(in crate::shell) settings_cache:
        std::cell::RefCell<Option<((u64, u64), std::sync::Arc<Vec<palette::SettingRow>>)>>,
    /// Cached demo/project previews of report kinds for the New report block & Wire colour/size table dialogs.
    #[allow(clippy::type_complexity)]
    pub(in crate::shell) report_previews: std::cell::RefCell<(
        u64,
        std::collections::BTreeMap<
            (Option<(u64, u64)>, String, bool),
            (
                u64,
                String,
                std::sync::Arc<Result<ew_api::output::ExportPages, String>>,
            ),
        >,
    )>,
    /// The station a module was last given to (a rack opened, a module attached): the default of the station chooser.
    pub(in crate::shell) last_station: Option<ew_api::output::Uuid>,
    /// The wire-colour view's switch and its fetched Connections table.
    pub(in crate::shell) wire_colours: wire_colours::WireColourState,
    /// The cloud environment, the `ew` executable, the merge driver's status, a held change's banner.
    pub(in crate::shell) collab: start::external::CollabState,
    /// The settings directory of [`ShellModel::for_tests`], removed when the shell goes. The last field: the shell's
    /// files are closed before it.
    #[cfg(test)]
    pub(in crate::shell) test_dir: Option<ew_testdir::Tmp>,
}
