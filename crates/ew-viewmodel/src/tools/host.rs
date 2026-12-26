// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The tool host's state: the active tool, the overlay it owns, the kept preview, the
//! selection, the link preview and the live-region announcement. The shell drives it (`ShellModel`'s tool actions);
//! only the shell calls the `Session`.

use std::collections::BTreeMap;
use std::sync::Arc;

use ew_api::output::{LinkTarget, PageTables, PlaceCatalogue, SymbolShape};
use ew_api::{CmdError, DerivedDiff, Preview};
use ew_dl::EntityRef;
use serde_json::Value;

use super::{Chooser, IpMemory, JunctionEditor, Overlay, PartChoice, Picker, SelectTool, Selection, Tool};
use crate::canvas::CanvasModel;

/// The pane of the link hover preview, in logical points.
pub const LINK_PREVIEW_PANE: (f64, f64) = (320.0, 200.0);

/// How long the pointer rests before the semantic ghost's preview runs, in milliseconds (doc 06 §4.1).
pub const PREVIEW_DWELL_MS: u32 = 80;

/// How long the pointer rests on a link before its target is previewed, in milliseconds (doc 06 §6).
pub const LINK_PREVIEW_DWELL_MS: u32 = 300;

/// The symbol shapes of one revision, by copy ID text.
pub type ShapeCache = BTreeMap<String, Arc<SymbolShape>>;

/// The kept preview of a tool's command: the real command run on a fork by `Session::preview_with`.
#[derive(Debug)]
pub struct PreviewState {
    /// The revision the preview ran on.
    pub base_rev: u64,
    /// The command's parameters as JSON (`DynCommand::to_json`).
    pub command: Value,
    /// The command's name.
    pub name: String,
    /// The prepared transaction, or why the command was refused.
    pub result: Result<Preview, PreviewRefusal>,
    /// The semantic ghost: the device tags and cross-reference texts the command changes (`Session::derived_diff`).
    pub derived: DerivedDiff,
}

/// Why a kept preview holds no transaction, as it was made: its words are made where it is shown
/// ([`PreviewState::refusal_words`]), in the language of that moment, so an open refused card follows a language
/// switch. What it holds is the shell's: the window reads its words only, never the session's error.
#[derive(Debug)]
pub struct PreviewRefusal(pub(crate) Refusal);

/// The cases of a [`PreviewRefusal`], worded by its methods in `shell/preview_refusal.rs` on the shell's words of a
/// command error.
#[derive(Debug)]
pub(crate) enum Refusal {
    /// The session refused the command; worded as a command error with the preview's own parameters (the tool
    /// host's, the quick fixes', the macro card's and the table import's words). `rule_first`: a prevent rule's code
    /// leads the words (the macro card's, whose lead line shows the code after its sentence).
    Command { error: CmdError, rule_first: bool },
    /// The session refused the command; the property grid's, the tables' and Find's words: an invalid parameter names
    /// the record it sits on (`on`: the record's own words, or a keyed text where the shell has none), and a record ID
    /// in the sentence reads as that record's words (`records`: `None` for a record the shell cannot name).
    OnRecords {
        error: CmdError,
        on: Option<ew_api::Text>,
        records: Vec<(String, Option<String>)>,
    },
    /// The shell refused before a command ran: a keyed text with its arguments.
    Shell(ew_api::Text),
}

/// How a kept preview stands against the current revision.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PreviewStatus {
    /// Prepared on the current revision.
    Ready,
    /// Prepared on an older revision: drawn with the `stale` badge, recomputed on the next dwell, never committed
    /// as prepared.
    Stale,
    /// The command was refused.
    Failed,
}

impl PreviewStatus {
    /// The transcript's and the describe text's word.
    pub fn word(self) -> &'static str {
        match self {
            PreviewStatus::Ready => "ready",
            PreviewStatus::Stale => "stale",
            PreviewStatus::Failed => "failed",
        }
    }
}

impl PreviewState {
    /// The preview's status at revision `rev`.
    pub fn status(&self, rev: u64) -> PreviewStatus {
        match (&self.result, self.base_rev == rev) {
            (Err(_), _) => PreviewStatus::Failed,
            (Ok(_), true) => PreviewStatus::Ready,
            (Ok(_), false) => PreviewStatus::Stale,
        }
    }

    /// Why the preview was refused, in the window's language, as everything that shows the refusal says it (a card's
    /// status and Apply, the canvas chip, a refused Apply, the transcript); `None` while it stands.
    pub fn refusal_words(&self) -> Option<String> {
        let refusal = self.result.as_ref().err()?;
        Some(refusal.words(&self.command))
    }
}

/// The link hover preview: the hovered link's target and the view of its region, a 320 × 200 point pane
/// around the target at the jump view's zoom for that size.
#[derive(Clone, Debug)]
pub struct LinkPreview {
    /// The link's target.
    pub target: LinkTarget,
    /// The target page's view in the preview's pane (its content read through the page-content cache).
    pub canvas: CanvasModel,
    /// The line under the popup's title that says how to go there, with `nav.follow`'s key.
    pub go: String,
}

/// The tool a host starts with: Select.
impl Default for Box<dyn Tool> {
    fn default() -> Self {
        Box::new(SelectTool::new())
    }
}

/// The state of the tool host. Its default is the start of every member but the two [`ToolHost::new`] sets.
#[derive(Default)]
pub(crate) struct ToolHost {
    /// The active tool.
    pub tool: Box<dyn Tool>,
    /// The overlay the active tool owns (sheet nm of the focused canvas's page).
    pub overlay: Overlay,
    /// The kept preview.
    pub preview: Option<PreviewState>,
    /// The window's selection.
    pub selection: Selection,
    /// The link hover preview, while shown.
    pub link_preview: Option<LinkPreview>,
    /// What the canvas node's polite live region says instead of the cursor until the cursor moves again: a tool's
    /// state change or a selection change.
    pub announcement: Option<String>,
    /// The revision, the language generation and the text of an announcement that holds the selection's words:
    /// another revision or language words it again while the announcement is still that text.
    pub selection_announced: Option<(Option<u64>, u64, String)>,
    /// The (group, tab ID, page) the active tool works on: a change escapes a busy tool and clears its overlay.
    pub context: Option<(usize, u32, crate::canvas::PageId)>,
    /// The connection point the last `cp.*` step put the cursor on: (session, revision, folio, index).
    pub last_cp: Option<(u64, u64, String, usize)>,
    /// The picker popup, while open.
    pub picker: Option<Picker>,
    /// The Join chooser of the Place tool (doc 16a §6.22), while open.
    pub chooser: Option<Chooser>,
    /// The representation a picker in exchange mode changes the symbol of. The picker's, before the Change symbol
    /// tool it arms exists.
    pub exchange_rep: Option<EntityRef>,
    /// The place catalogue of (session, revision, folio), fetched once while the picker needs it.
    pub catalogue: Option<((u64, u64, String), Arc<PlaceCatalogue>)>,
    /// The symbol shapes of (session, revision), by copy ID text, fetched once per copy.
    pub shapes: Option<((u64, u64), ShapeCache)>,
    /// The primary record of the host's or a tool's last commit (its ID text).
    pub last_primary: Option<String>,
    /// The page tables before the last commit, for dropping deleted records from the selection.
    pub before_commit: Option<Arc<PageTables>>,
    /// The size and colour of every wire before a drawing step, for what the step did to the size of the wires it did not
    /// draw; `None` where the step says that itself.
    pub looks_before: Option<Vec<ew_api::output::WireLook>>,
    /// The junction sequence editor popup, while open.
    pub junction_editor: Option<JunctionEditor>,
    /// The text of a canvas key the host or a tool refused (C, connect on move; an inside-out grip): the status bar
    /// shows it in place of the tool's hint until the next canvas input (window check). A tool's
    /// refusal is sticky for the rest of its gesture, so a dwell or the release cannot wipe it before it is read.
    pub notice: Option<crate::strings::Kept>,
    /// Whether `notice` is a tool refusal that survives the gesture's dwell, moves and release: the next primary
    /// press, key press, page change or tool change clears it.
    pub notice_sticky: bool,
    /// The rule of the prevent rule that refused the last commit (`EW-CORE-052`); `None` after any other end. The
    /// refusal's words carry no code (the window reads sentences), so the IP tool reads the rule here.
    pub refused_by: Option<String>,
    /// The sheet point of the press a sticky refusal answered: a pointer move to that same point (the window reports
    /// one after every press) and a dwell keep the notice while a tool is busy; a refused Enter sets
    /// `(i64::MIN, i64::MIN)`, which no pointer move matches.
    pub notice_at: Option<(i64, i64)>,
    /// The project revision and the selection's generation at the end of the last dispatch: a notice clears when
    /// either changes, since the state it refused is gone (a committed command, a Properties edit, undo or
    /// redo, a selection change).
    pub notice_basis: Option<(Option<u64>, u64)>,
    /// The paste tool committed: at the end of the dispatch Select takes over with the pasted representations selected.
    pub pasted: bool,
    /// The paste committed was of another grid than the page's, fitted to it: where its symbols and junctions
    /// would have stood unfitted, page nm; at the end of the dispatch its wires are routed in the same undo step and a
    /// message says so.
    pub paste_fit: Option<PasteFit>,
    /// The grid question's page and count ([`GridFit`]).
    pub grid_fit: Option<GridFit>,
    /// New page's proposed folio and the Pages row its menu was opened on: its kind and place follow while the
    /// folio is the one proposed.
    pub page_proposal: Option<(String, Option<String>)>,
    /// An Undo or a Redo ran: at the end of the dispatch a terminal placement takes its strip's next designation from
    /// the catalogue again.
    pub reread_designation: bool,
    /// The levels of each terminal the armed Place tool lays (Terminal…'s Levels, else the levels of the terminal part
    /// placed): with more than one, the terminals it lays join in blocks of that many, each after the first the block's
    /// next level (doc 08 §6.3). Set each time the Place tool is armed.
    pub row_levels: u8,
    /// The line under Terminal…'s Part after a choice of Kind or Levels replaced a part that was not of them;
    /// cleared by the next choice and when the form opens.
    pub terminal_part_note: Option<ew_api::Text>,
    /// Terminal…'s kind and part before the name PE proposed those of a protective-earth terminal.
    pub terminal_before_earth: Option<(String, String)>,
    /// The devices the last Cut left unplaced (a terminal's strip, not the terminal), with their tags as they read
    /// before it: a paste that brings them back to another page says how their tags followed it (doc 06 §3.6). It
    /// outlives the clipboard's content: an Undo of the Cut and a later copy leave it until the next paste.
    pub cut_tags: Vec<(ew_api::output::Uuid, String)>,
    /// The notices of the last command the shell committed (`Outcome::notices`, in the window's words): what a paste
    /// did besides (the wires it removed), which its toast says.
    pub commit_notices: Vec<String>,
    /// The work the action's commits lost ([`ew_api::lost_work`]), until its end says it in a toast of its own
    /// (`Whole::say_lost`).
    pub commit_lost: Vec<ew_api::Text>,
    /// What the commits of the action left to say of the pages ([`ew_api::output::said_after_any_edit`]) and the pages a move
    /// left worse ([`ew_api::left_worse`]), until the end of the action says it in a toast of its own (`Whole::say_aside`).
    pub commit_aside: Vec<ew_api::Text>,
    /// The last committed interruption point's name and direction, kept across tools.
    pub ip_memory: IpMemory,
    /// `tool.black_box` is choosing: a row that is no black box is refused. The picker's, before the tool exists.
    pub black_box_pick: bool,
    /// The station part the device browser was placing when Put a station on this page asked first: the choice, the
    /// letter given and the part's template entry it placed; "A new station" places it. The open form Put a station on
    /// this page holds it, no tool.
    pub put_station_part: Option<(PartChoice, Option<String>, u16)>,
    /// The last commit drew the bus interfaces of a device the project had already (a station put on a bus page): its
    /// rack does not open as for a station placed new (it opened unasked).
    pub drew_existing: bool,
    /// The active tool has put down what it was armed with (a commit since it was armed): a placement repeated is
    /// no longer in flight, and Undo takes back the step at once.
    pub put_down: bool,
    /// The grips overlay of a selected black box the host set last: cleared while the overlay is it. The host's,
    /// beside whichever tool's overlay.
    pub grips: Option<Overlay>,
    /// The handle of the selected wire that has the keyboard's focus (Tab): the wire and the handle's place in
    /// [`route_edit::handle_parts`](super::route_edit::handle_parts); cleared when the wire is no longer the one
    /// selected with Select at rest. It outlives a Select tool armed again after another tool.
    pub handle: Option<(EntityRef, usize)>,
    /// Whether the active tool got a primary press whose release has not come yet.
    pub press_held: bool,
    /// Whether the next primary release is dropped: the (group, tab, page) the tool works on changed while a press was
    /// held (its group hidden by View ▸ Side by side off or by closing its last tab, a tab switch, a jump), so the
    /// tool was escaped and the release belongs to no gesture. The next primary press clears it.
    pub drop_release: bool,
    /// What the toast says once the page tables of the commit that set it are read, at the end of its dispatch.
    pub result_note: Option<ResultNote>,
    /// The placing options of the tool options card (the sticky mode and the grid step), kept across tools.
    pub layout_options: super::LayoutOptions,
    /// Whether a move connects its autoconnect proposals, kept across tools for the session (on until
    /// `tool.connect_on_move` turns it off).
    pub connect_on_move: bool,
    /// The line kind the Tube tool draws, the one chosen last in this window; `None` before any: working lines. Kept
    /// across the Tube tool's armings.
    pub tube_kind: Option<&'static str>,
    /// The tube the Tube tool draws, the one chosen last in this window (doc 11 §2.4 rule 1); `None` before any: Default
    /// where the project or a medium names a default tube, else no size, its card's list opening by itself (rule 3).
    pub tube: Option<TubeChoice>,
    /// The Tube tool's tube offers of (session, revision): read again only when the revision changes (its card reads
    /// them every frame).
    pub tube_offers: std::cell::RefCell<Option<TubeOffers>>,
    /// Whether a `layout.*` commit of this dispatch announces the selected placement's live text once the page is
    /// read again (at the end of the dispatch).
    pub layout_announce: bool,
    /// The last arrow nudge of a placement: the placement, its direction and the revision it left. The next nudge of
    /// it that way from that revision (a held key) folds into its undo step.
    pub last_nudge: Option<(ew_api::output::Uuid, (i64, i64), Option<u64>)>,
    /// The measure typed for a floating layout ghost (doc 12-3d §12.7): its field (`x`, `y`, `position`) and the text as
    /// typed; `None` while nothing is typed. Why it cannot be is read when the card is drawn (`layout_place_card`), so it
    /// follows a language switch.
    pub layout_measure: Option<(&'static str, String)>,
    /// What Place next floats now (`layout.place_next`): Tab and Shift+Tab float the next and the one before.
    pub layout_waiting: Option<super::layout::Waiting>,
    /// The schematic Place tool committed: at the end of the dispatch the representations it made are the selection.
    pub placed: bool,
    /// The device a layout drop placed: at the end of the dispatch its placement is the selection.
    pub placed_device: Option<ew_api::output::Uuid>,
    /// The pointer point of a layout drop or of a Select drag's drop: the HUD names no pick stack there until the
    /// pointer moves elsewhere.
    pub quiet_stack_at: Option<(i64, i64)>,
    /// The draw tools' part offers of (session, revision, kind): computed when Draw rail or Draw duct is armed, and
    /// again only when its options or the revision change (the options card reads them every frame). Kept by what it
    /// was computed for, not by a tool.
    pub draw_offers: std::cell::RefCell<Option<DrawOffers>>,
    /// The wires the last Route changed, with its toast's serial and the revision it left: drawn as a
    /// selected wire is while that toast is up and the project is at that revision.
    pub last_routed: Option<(u64, Option<u64>, Vec<ew_api::output::Uuid>)>,
    /// The page an open Arrange and route card would leave (docs/design/06a-drafting.md §7.3), read once per plan.
    pub arranged: Option<std::sync::Arc<crate::canvas::CanvasPage>>,
    /// The canvas group whose view was fitted when Arrange and route opened its card: it fits the page again at the
    /// first new size of its pane once the card is gone, whatever zoom the person took while it was open.
    pub refit: Option<usize>,
}

/// The cached part offers of a draw tool: the (session, revision, kind) they were computed for, and the offers.
pub(crate) type DrawOffers = ((u64, u64, &'static str), Vec<super::DrawPart>);

/// The Tube tool's tube offers and the (session, revision) they were read at.
pub type TubeOffers = ((u64, u64), Vec<ew_api::tubes::TubeOffer>);

/// The Tube tool's choice of tube (doc 11 §2.4 rule 1).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TubeChoice {
    /// Default: nothing set on the line, which takes its medium's or the project's default tube.
    Default,
    /// No size: the card's list closed without a pick, or `none` chosen.
    NoSize,
    /// A tube part, by its copy ID: the line's `tube.part`.
    Part(ew_api::output::Uuid),
}

/// Terminals removed from the project, as they were before (doc 08 §6.7): the toast says what went with them.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RemovedTerminals {
    /// How many.
    pub count: usize,
    /// Their names, `-X1021:5, 6`.
    pub words: String,
    /// The number of each part they had.
    pub parts: Vec<String>,
    /// Each bridge that joined one of them: the terminals it joined, by name and by ID and level.
    pub bridges: Vec<(String, Vec<(ew_api::output::Uuid, u8)>)>,
}

/// A commit's result line, said in the toast once the page tables show the result.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ResultNote {
    /// A `device.place` at the insertion point `pos` (page nm), with the wires its autoconnect hints draw (item 3), or
    /// `None` for a placement without wires.
    Placed {
        /// The insertion point.
        pos: (i64, i64),
        /// Whether they are tubes, and each wire's own pin and the pin it goes to, in words.
        wires: Option<(bool, Vec<(String, String)>)>,
        /// Why the placement left the click point, as the Place tool's HUD said it (a terminal moved off a
        /// terminal of its strip); `None` when it stands on the click point.
        moved: Option<String>,
        /// Whether the placement named a valve terminal whose box it lies in (`into`), so that the toast says where
        /// the device sits now.
        into: bool,
        /// The far autoconnect hits it did not join (`Ghost::Place::far`), the first offered by the toast.
        far: Vec<((i64, i64), String, ew_api::output::Uuid, u16)>,
        /// The tags it changed, in words: a device's follows the page its main function is drawn on.
        retagged: Option<String>,
    },
    /// The IP tool's `connection.draw_to_ip` from the pin under the point's CP: its committed name and the pin in
    /// words, which says where it stands.
    IpConnected {
        /// The committed name.
        name: String,
        /// The pin, as the ghost named it.
        pin: String,
        /// Whether the point is external, so the toast names it so.
        external: bool,
        /// The sentence of a proposal whose base is taken, said first.
        taken: Option<String>,
        /// Where its partner is, or that it has none yet ("24V at 102-A1 comes from 101-D4."), said last.
        placed: Option<String>,
    },
    /// A delete of representations (Delete, the command bar's Delete): the names of the interruption points among
    /// them and the connections at their connection points that the selection did not name (said only for those
    /// the delete removed); and the devices that keep no representation but stay in the project,
    /// each with its tag before the delete and whether it has a part (so it stays in the parts list).
    Deleted {
        /// The interruption points' names.
        names: Vec<String>,
        /// The connections at the interruption points.
        wires: Vec<EntityRef>,
        /// The other wires drawn to the deleted symbols' pins, which the delete takes with them.
        others: Vec<EntityRef>,
        /// The devices left without a symbol: (device, tag before the delete, has a part).
        unplaced: Vec<(EntityRef, String, bool)>,
        /// The terminals left drawn nowhere: they stay in the project and its lists, and the toast offers to remove
        /// them.
        undrawn: Vec<EntityRef>,
        /// The cables that connected something before the delete, each with its tag then: the toast names those that
        /// connect nothing now, and offers to remove them as the terminals.
        cables: Vec<(EntityRef, String)>,
        /// The terminals removed from the project by their rows of Terminal strips.
        removed: Option<RemovedTerminals>,
    },
    /// A cut (Ctrl+X): how many symbols it took, whether all are terminals, the wires drawn to their pins that it
    /// removes with them (a paste brings back only the wires between the cut items), the page folio and the page's
    /// wire annotations before the cut (to report wires that leave a staying annotation, doc 06 §3.6).
    Cut {
        /// The symbols cut.
        symbols: usize,
        /// Whether every symbol cut is a terminal.
        terminals: bool,
        /// The wires the cut takes with the symbols.
        wires: Vec<EntityRef>,
        /// The page folio.
        folio: String,
        /// Each person's wire annotation on the page before the cut and its listed wires.
        annotations: Vec<(EntityRef, Vec<EntityRef>)>,
    },
}

impl ToolHost {
    /// A host with Select active and nothing selected.
    pub fn new() -> ToolHost {
        ToolHost {
            // A Terminal… row's terminals have one level until its Levels says two.
            row_levels: 1,
            // A move connects its autoconnect proposals until `tool.connect_on_move` turns it off.
            connect_on_move: true,
            ..ToolHost::default()
        }
    }
}

/// A paste fitted to the page's grid (`ToolHost::paste_fit`): the page's grid words and the points its
/// representations and junctions would have taken unfitted (their fragment positions moved by `at − anchor`).
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct PasteFit {
    /// The page's grid in words ("4 mm").
    pub grid: String,
    /// The representations' positions.
    pub reps: Vec<(i64, i64)>,
    /// The junctions' points.
    pub junctions: Vec<(i64, i64)>,
}

/// The question before a page's Connection grid changes under its items (`ToolHost::grid_fit`): the page asked
/// about and what its foot says.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct GridFit {
    /// The page.
    pub page: ew_api::output::Uuid,
    /// Its folio.
    pub folio: String,
    /// The grid word the count is for (empty: not counted).
    pub word: String,
    /// How many items that grid moves.
    pub moved: usize,
    /// How many items the page holds.
    pub items: usize,
    /// How many wires it holds.
    pub wires: usize,
}
