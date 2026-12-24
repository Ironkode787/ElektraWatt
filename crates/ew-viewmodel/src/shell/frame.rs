// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The frame: the shell's state that every area uses and that knows no area (ADR-0035 amendment 5, decision 8),
//! with the methods that use only it. An area reaches it through `Deref`; it reaches no area, as it has no lens and no
//! face.

use std::cell::Cell;

use ew_api::output::Uuid;
use ew_api::{IdSource, Origin, Session};
use serde_json::{Map, Value};

#[cfg(debug_assertions)]
use super::IdSourceFactory;
use super::{
    Dialog, DispatchEntry, Focus, HistoryMarker, Mode, NavRename, Outcome, PaletteState, Project, Prompt,
    PromptRequest, Record, SessionCalls, ShellConfig, StatusNote, canvas_actions, collab, failed, glossary,
    imports, keymaps, navigation, navigators, palette, parts_map, parts_place_state, revision_state, said,
    string_param, symbol_document, wire_colours, workspaces,
};
use crate::area::CanvasArea;
use crate::key;
use crate::navigator::PageNavigator;
use crate::settings::{Settings, UI_SCALES, scale_index};
use crate::strings;

/// The shell's state that every area uses: every field of the shell but the areas' states.
pub struct Frame {
    pub(in crate::shell) symbol_editor: Option<symbol_document::SymbolEditor>,
    /// Parts, the one place for parts, while it is shown.
    pub(in crate::shell) parts_place: Option<Box<parts_place_state::PartsPlace>>,
    /// The libraries alone, the session of Parts opened with no project (from the start page); the place's only other
    /// session is the project's (parts' `parts_session`).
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
    pub(in crate::shell) import: Box<imports::ImportState>,
    /// The number of the open dialog's opening among all ([`Self::dialogs_opened`]): the window gives a dialog opened
    /// again, even as the same kind, its first focus.
    pub(in crate::shell) dialog_gen: u64,
    /// How many dialogs were opened.
    pub(in crate::shell) dialogs_opened: u64,
    /// The open dialog as it opened, against which a way out sees whether anything was typed or chosen in it; `None` for
    /// one that came back with what was typed in it (doc 16 §4.9.2).
    pub(in crate::shell) dialog_opened: Option<Dialog>,
    /// Whether the open dialog was opened by the action that runs, which may fill it in before it is seen.
    pub(in crate::shell) dialog_opening: bool,
    /// What the open question stands over (doc 16 §4.9.2, W3).
    pub(in crate::shell) under: Option<super::leave::Under>,
    /// Why the last action pressed in the open dialog did nothing, beside its buttons: the dialog's generation and
    /// the sentence. The next action that runs takes it away.
    pub(in crate::shell) dialog_refusal: Option<(u64, strings::Kept)>,
    /// The banner [`ShellModel::run_said`](super::ShellModel::run_said) raised for a failure, and the action that
    /// failed.
    pub(in crate::shell) reported: said::Reported,
    pub(in crate::shell) prompt: Option<PromptRequest>,
    pub(in crate::shell) record: Record,
    pub(in crate::shell) origin_file: String,
    /// The dock layout of the project view and the workspace it belongs to.
    pub(in crate::shell) panes: workspaces::PaneLayoutState,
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
    pub(in crate::shell) parts_map: Option<parts_map::PartsMap>,
    /// The chips of the line "Not on this page" (doc 16a §6.24), and the (selection generation, page) they were made for.
    pub(in crate::shell) chips: Vec<navigators::Chip>,
    pub(in crate::shell) chips_for: Option<(u64, Option<crate::canvas::PageId>)>,
    /// The page the focused tab showed at the end of the last dispatch (a page switch moves the Pages cursor).
    pub(in crate::shell) last_page: Option<crate::canvas::PageId>,
    /// The window's potential and net highlights: view state.
    pub(in crate::shell) highlights: crate::highlight::Highlights,
    /// The wires of the one potential picked, sorted, with the selection and the revision they were read for: the canvas
    /// marks them as it marks a selected wire.
    #[allow(clippy::type_complexity)]
    pub(in crate::shell) picked_wires: Option<((u64, Option<u64>), Vec<ew_api::output::Uuid>)>,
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
    /// The generation of the tool that something was typed or chosen for since it last committed (doc 16 §4.9.2).
    pub(in crate::shell) tool_typed: Option<u64>,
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
    /// Whether the sessions the shell opens or creates hold a page's texts where they stand (doc 06a §5.5): always, but
    /// for the test that makes the sample project (a debug build's).
    pub(in crate::shell) hold_texts: bool,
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
    /// The message panel's view state: the editing page, the scheme of its table, the quick fixes' origin annotations.
    pub(in crate::shell) messages: crate::navigators::messages::MessagesState,
    /// The Preview tab's lists of the open card.
    pub(in crate::shell) preview: crate::preview::PreviewPane,
    /// The history panel and the contexts of the commits.
    pub(in crate::shell) history: crate::undo_history::HistoryPane,
    /// The command bar's tab and the collapse state of the command bar and the rail.
    pub(in crate::shell) chrome: workspaces::ChromeState,
    /// Every `dispatch` since the log was last taken, in call order, while the log is on (a visual run's evidence and a
    /// session record's; off by default, so the window and the headless runner keep nothing).
    pub(in crate::shell) dispatch_log: Option<Vec<DispatchEntry>>,
    /// How many `dispatch` calls are running: above zero, an action's handler is dispatching another.
    pub(in crate::shell) dispatch_depth: usize,
    /// Whether a person drives this shell: the window's own shell ([`ShellModel::new`](super::ShellModel::new) in
    /// [`Mode::Gui`]). A headless shell and a window shell a script drives
    /// ([`ShellModel::new_scripted`](super::ShellModel::new_scripted), the visual driver) are not, and every
    /// `HumanOnly` submission from them is refused. Set at construction only; no action or parameter changes it.
    pub(in crate::shell) person: bool,
    /// The revision dialogs' view state (the gate's lines of the open dialog) and the integrity items of the opened
    /// project they run the gate with.
    pub(in crate::shell) revision: revision_state::RevisionState,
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
    pub(in crate::shell) collab: collab::CollabState,
    /// The texts a person typed and no action took, one a field: those refused, and last the one being typed, if any
    /// (doc 16 §4.9.1).
    pub(in crate::shell) typed: Vec<super::typed::Typed>,
    /// The way out that stopped, and the last thing not saved that it stopped at: chosen again, with nothing done
    /// between, it goes on without that and what comes before it (doc 16 §4.9.2, W4).
    pub(in crate::shell) stopped_at: Option<super::leave::Stop>,
    /// The toast that says that a form, a preview or another thing is not finished, by what it speaks of and its serial.
    pub(in crate::shell) unfinished: Option<(super::leave::Holder, u64)>,
    /// The settings directory of [`ShellModel::for_tests`], removed when the shell goes. The last field: the shell's
    /// files are closed before it.
    #[cfg(test)]
    pub(in crate::shell) test_dir: Option<ew_testdir::Tmp>,
}

impl Frame {
    /// Whether a person drives this shell (see [`ShellModel::new_scripted`](super::ShellModel::new_scripted)).
    pub fn is_person(&self) -> bool {
        self.person
    }

    /// The origin of the shell's model commands, undo and redo: the GUI only in the window a person drives, else the
    /// script's command log (`Origin::CmdLog`: the headless shell and a scripted window);
    /// `Session::undo` and `Session::redo` refuse a `HumanOnly` step from the latter, and every `HumanOnly`
    /// command submitted from it gets the exposure error.
    pub(crate) fn origin(&self) -> Origin {
        Self::origin_of(self.mode, self.person, &self.origin_file)
    }

    /// [`Frame::origin`] from the fields it reads (for a caller that holds the project mutably).
    pub(crate) fn origin_of(mode: Mode, person: bool, origin_file: &str) -> Origin {
        if mode == Mode::Gui && person {
            Origin::Gui
        } else {
            Origin::CmdLog {
                file: origin_file.to_owned(),
            }
        }
    }

    // -----------------------------------------------------------------------------------------------------------
    // The palette (transient widget state)

    /// Sets the text of the go-to-page dialog's field.
    pub fn set_goto_text(&mut self, text: &str) {
        if let Some(Dialog::GotoPage { text: t }) = &mut self.dialog {
            *t = text.to_owned();
        }
    }

    /// Turns the dispatch log on (an empty log) or off (the visual driver, a session record).
    pub fn set_dispatch_log(&mut self, on: bool) {
        self.dispatch_log = on.then(Vec::new);
    }

    /// The dispatches logged since the last call, oldest first; empty while the log is off.
    pub fn take_dispatch_log(&mut self) -> Vec<DispatchEntry> {
        self.dispatch_log.as_mut().map(std::mem::take).unwrap_or_default()
    }

    /// Whether a move connects its autoconnect proposals, for the session (`tool.connect_on_move`).
    pub fn connect_on_move(&self) -> bool {
        self.tools.connect_on_move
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

    /// The text `page.describe` produced in the last step, once.
    pub fn take_page_text(&mut self) -> Option<String> {
        self.page_text.take()
    }

    /// Whether the open dialog is the form of `action`.
    pub(crate) fn in_form_of(&self, action: &str) -> bool {
        matches!(&self.dialog, Some(Dialog::Form(f)) if f.action == action)
    }

    /// A refusal: it stays under the fields when the form of `action` is open.
    pub(crate) fn form_failed(&mut self, action: &str, message: String) -> Outcome {
        if let Some(Dialog::Form(f)) = &mut self.dialog
            && f.action == action
        {
            f.error = Some(strings::Kept::said(message.clone()));
        }
        Outcome::Failed { message }
    }

    /// The end of an action of the form of `action`: a failure stays in its dialog, a success closes it.
    pub(crate) fn form_done(&mut self, action: &str, out: Outcome) -> Outcome {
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
    pub(super) fn need_path(
        &mut self,
        action: &'static str,
        prompt: Prompt,
        param: &'static str,
        p: &Map<String, Value>,
    ) -> Outcome {
        // The one place a file dialog is asked for: its answer goes in a parameter the action types `path`, which a
        // session record writes by its last part (doc 16 §3.11), so a new dialog with a mistyped one fails its tests.
        debug_assert!(
            crate::actions::find(action).is_some_and(|a| a.takes_path(param)),
            "{action}'s `{param}` takes a file dialog's answer: its signature types it `path`"
        );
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
    pub(super) fn need_path_named(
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
    pub(super) fn record_param(&self, p: &Map<String, Value>, name: &str) -> Result<Uuid, Outcome> {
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

    /// The records named by parameter `name`: a list of what [`Self::record_param`] takes, or one text of them joined by
    /// commas (a form's field).
    pub(super) fn records_param(&self, p: &Map<String, Value>, name: &str) -> Result<Vec<Uuid>, Outcome> {
        let bad = || failed(key!("error-bad-param"), &[name]);
        let items: Vec<String> = match p.get(name) {
            None | Some(Value::Null) => return Err(failed(key!("error-missing-param"), &[name])),
            Some(Value::Array(items)) => items
                .iter()
                .map(|v| v.as_str().map(str::to_owned))
                .collect::<Option<_>>()
                .ok_or_else(bad)?,
            Some(Value::String(s)) => s.split(',').map(str::to_owned).collect(),
            Some(_) => return Err(bad()),
        };
        items
            .iter()
            .filter(|t| !t.trim().is_empty())
            .map(|t| {
                self.record_param(
                    &Map::from_iter([(name.to_owned(), Value::String(t.clone()))]),
                    name,
                )
            })
            .collect()
    }

    /// The words of the entries that open the view of `device`: Positions… for a valve terminal, a multipin one too,
    /// else Rack… (doc 10 "the station's view"). The PLC menus and the jobs' offers read it.
    pub(super) fn rack_label(&self, device: Uuid) -> crate::strings::Key<'static> {
        let terminal = self
            .project_session()
            .is_some_and(|s| s.terminal_plug(device).is_some() || s.fluid_menu(device).terminal);
        if terminal {
            key!("action-plc-positions")
        } else {
            key!("action-plc-rack-editor")
        }
    }

    /// Today's date as the window passed it, parsed; `None` headless.
    pub(super) fn today_date(&self) -> Option<ew_api::catalog::Date> {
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

    /// Whether every session the shell opens or creates from now on holds a page's texts where they stand (a debug
    /// build only). The sample project is made without: like any page a program makes, its texts are laid out from its
    /// records and not from the order of its script (doc 06a §5.5 rule 8).
    #[cfg(debug_assertions)]
    pub fn set_hold_texts_for_tests(&mut self, hold: bool) {
        self.hold_texts = hold;
    }

    /// The tape of a session record's new IDs (doc 16 §3.11) for every session the shell opens or creates from now
    /// on: the window's record keeps what they mint, the visual runner gives them the IDs a record holds. `None`: no
    /// tape.
    pub fn set_id_tape(&mut self, tape: Option<ew_api::IdTape>) {
        self.id_tape = tape;
    }

    /// The open project's current snapshot (a debug build only): the flow compares the model's
    /// records before an edit and after its undo.
    #[cfg(debug_assertions)]
    pub fn world_for_tests(&self) -> Option<ew_api::World> {
        self.project.as_ref().map(|p| p.session.world())
    }

    pub(super) fn save_settings(&mut self) {
        if let Some(dir) = &self.config.config_dir
            && self.settings.save(dir).is_err()
        {
            self.show_banner(key!("banner-settings-write"), &[]);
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
}
