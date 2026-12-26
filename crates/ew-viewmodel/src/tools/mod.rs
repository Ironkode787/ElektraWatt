// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The canvas tool framework: the tool contract, the overlay, the
//! snapper, the selection and the two shipped tools, Select and Measure, which change nothing.
//!
//! **The contract** (doc 06 §4.1). A [`Tool`] is a state machine over typed input events ([`CanvasEvent`], in sheet nm):
//! one [`ToolOutput`] per event, a transient [`Overlay`], a preview command, a committed command, a cancel, a
//! selection change or a link to follow. A tool gets no `World` and never calls the `Session`: its context
//! ([`ToolCx`]) is the prepared page content of the focused canvas (display list, entity rectangles, links, cells,
//! grid and connection points, fetched once per (revision, folio)), the zoom, the pane, the page's [`Snapper`] and
//! the [`Selection`]. Time is an input: pointer rest arrives as [`CanvasEvent::Dwell`] (the action `canvas.dwell`),
//! never from a clock.
//!
//! **The host** lives in the shell (`ShellModel`): one active tool per window acting on the focused group's canvas,
//! the overlay it owns, the preview protocol over `Session::preview_with` (a dry run on a fork; headless commits go
//! through `Session::run_script`), the Escape chain and the keyboard tool input (the grid cursor as the tool's
//! keyboard pointer, the connection-point jumps, Enter as a click, Backspace as the tool's step back). Every input
//! is a registry action on `ShellModel::dispatch`.
//!
//! It also holds the tool keys and typed text ([`CanvasEvent::Key`], [`CanvasEvent::Text`]), the page
//! tables in the page content ([`CanvasPage::tables`]), the floating outline ([`OverlayItem::Paths`]), the fine
//! snap ([`Snapper::snap_fine`]), the typed selection and the connection pick ([`selection_kinds`],
//! [`ToolCx::pick`]), what a tool floats or drags ([`Ghost`], the transcript's `ghost`) and the host's preview
//! hand-back ([`Tool::on_preview`]); and the tools of place and arrange: the picker ([`Picker`]), the Place tool
//! ([`PlaceTool`]), Select's drag rows and keyboard move ([`move_keys`]), transforms and delete on a selection
//! ([`transform`]) and change symbol ([`ExchangeTool`]).
//!
//! It also holds wiring: the Wire tool ([`WireTool`]) with the router of `ew_api::routing`, the
//! autoconnect proposals of a floating or dragged symbol ([`autoconnect`]), route edit (Select's segment and bend
//! drag, [`route_edit`]) and the junction sequence editor ([`JunctionEditor`]); a tool's route reaches the transcript
//! through [`Tool::route_info`].
//!
//! It also holds interruption points and black boxes: the IP tool ([`IpTool`]) with its naming and
//! direction rules ([`ip`]), the Wire tool's end in an interruption point ([`WireTool::end_in_ip`]), the black box tool
//! ([`BlackBoxTool`]) and the grips of a selected black box ([`black_box`]), which Select drags.
//!
//! It also holds page items and drawings: the Text tool ([`TextTool`]) with its six bindable names
//! ([`BINDABLE`]), text edit ([`TextEditTool`]), the Graphic tool ([`GraphicTool`], [`GraphicShape`]), the Wire
//! marker tool ([`MarkerTool`], [`crossed_connections`]) and the Structure box tool ([`StructureBoxTool`]).
//!
//! It also holds the Image tool ([`ImageTool`], [`ImageAsset`], [`fit_rect`]).
//!
//! It also holds placing on a panel page: the layout place tool ([`LayoutPlaceTool`]) and Select's drag
//! of a placement, both over [`layout`]'s gesture, which resolves a drop with the commands' own resolver, and the
//! panel kinds of the selection ([`EntityKind::Placement`], [`EntityKind::Carrier`], [`page_entity_kind`]).
//!
//! It also holds the set-up tools of a panel page: Draw rail ([`RailDrawTool`]) and Draw duct
//! ([`DuctDrawTool`]) with their snapping ([`rail_draw`]) and the line ghost ([`Ghost::Line`]), and Select's drag of a
//! carrier (`layout.carrier.edit`).

pub mod area;
pub mod autoconnect;
pub mod black_box;
pub mod box_pin;
// The chooser list of doc 16a §6.22 (the Join chooser).
mod chooser;
// Draw rail and Draw duct.
pub mod duct_draw;
mod exchange;
pub mod frame;
pub mod gland_place;
pub mod graphic;
// The guides of a symbol placed by hand (docs/design/06a-drafting.md §6).
mod guides;
mod host;
pub mod image;
pub mod ip;
mod junction_editor;
pub mod layout;
pub mod macro_place;
pub mod marker;
mod measure;
pub mod move_keys;
mod overlay;
mod paste;
mod picker;
mod place;
pub mod rail_draw;
pub mod route_edit;
mod select;
mod snap;
pub mod structure_box;
pub mod supply_place;
pub mod text;
pub mod transform;
pub mod wire;

pub use black_box::{BlackBoxTool, BoxTarget, PortsOf, PositionsCard};
pub use chooser::{Chooser, ChooserRow, ChooserValue};
pub use duct_draw::DuctDrawTool;
pub use exchange::ExchangeTool;
pub use gland_place::GlandPlaceTool;
pub use graphic::{GraphicShape, GraphicTool};
pub use image::{ImageAsset, ImageTool, fit_rect};
pub use ip::{IpDir, IpExternal, IpMemory, IpTool, ProjectIps};
pub use junction_editor::{JunctionEditor, JunctionMember, junction_name};
pub use layout::{LayoutOptions, LayoutPlaceTool};
pub use macro_place::MacroTool;
pub use marker::{MarkerTool, crossed_connections};
pub use paste::PasteTool;
pub(crate) use paste::counts_words;
pub(crate) use picker::part_texts;
pub use picker::{
    CellFill, FreeFunction, FreeFunctions, Node, PartChoice, PendingTerminal, Picker, PickerMode, PickerRow,
    Trade, category_words, function_categories, symbol_name, trade_of,
};
pub use place::{PlaceTarget, PlaceTool, inside_polygon, next_designation};
pub use rail_draw::{DrawCard, DrawDir, DrawPart, RailDrawTool};
pub use structure_box::StructureBoxTool;
pub use text::{BINDABLE, TextEditTool, TextTool};
pub use wire::{WireKind, WireTarget, WireTool};

use std::collections::{BTreeMap, BTreeSet};

use crate::strings::Key;
pub use ew_api::DynCommand;
use ew_api::commands::{KindName, TargetRef};
use ew_api::output::{Id, PageTables, Uuid};
use ew_dl::{Destination, EntityRef};
use ew_units::{Nm, Rect};

pub(crate) use host::{GridFit, PasteFit, Refusal, ResultNote, ToolHost};
pub use host::{
    LINK_PREVIEW_DWELL_MS, LINK_PREVIEW_PANE, LinkPreview, PREVIEW_DWELL_MS, PreviewRefusal, PreviewState,
    PreviewStatus, RemovedTerminals, TubeChoice,
};
pub use measure::{MeasureTool, distance_nm, measure_label};
pub use overlay::{Anchor, Dash, MarkerKind, Overlay, OverlayItem, Style, Token, paths_on_sheet};
pub(crate) use select::selected_terminal_reps;
pub use select::{SelectTool, band_selection, block_grips, grabbed_label, label_grip, terminal_clamps};
pub use snap::{FineKind, Snap, SnapKind, Snapper};

use crate::canvas::{CanvasPage, PageLink};
use crate::pointer::HOVER_SLOP_PT;
use crate::strings;

/// The modifier keys held with an event.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Mods {
    /// Shift.
    pub shift: bool,
    /// Ctrl (Cmd on macOS).
    pub ctrl: bool,
    /// Alt (Option on macOS).
    pub alt: bool,
}

/// A pointer button. Only [`Button::Primary`] reaches a tool; the middle button pans.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Button {
    /// The primary button.
    Primary,
    /// The middle button.
    Middle,
}

/// An input event of a tool, in sheet nm.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum CanvasEvent {
    /// The pointer moved to `at`.
    PointerMove {
        /// The sheet point.
        at: (i64, i64),
        /// The modifiers held.
        mods: Mods,
    },
    /// A button went down at `at` (only the primary button reaches tools).
    Press {
        /// The sheet point.
        at: (i64, i64),
        /// The button.
        button: Button,
        /// The modifiers held.
        mods: Mods,
    },
    /// A button went up at `at`.
    Release {
        /// The sheet point.
        at: (i64, i64),
        /// The button.
        button: Button,
        /// The modifiers held.
        mods: Mods,
    },
    /// The pointer or the grid cursor has rested for `ms` milliseconds (the action `canvas.dwell`).
    Dwell {
        /// How long, in milliseconds.
        ms: u32,
    },
    /// The keyboard grid cursor moved to `at`.
    CursorMove {
        /// The sheet point.
        at: (i64, i64),
    },
    /// Enter: a click at the grid cursor.
    Activate,
    /// Backspace: the tool's own step back.
    Back,
    /// Escape.
    Escape,
    /// A tool key: a registry action of the key sends it to the active tool.
    Key(ToolKey),
    /// Text typed into the tool (`text.input`).
    Text(String),
}

/// The tool keys: each is a registry action whose handler sends [`CanvasEvent::Key`] to the active
/// tool.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ToolKey {
    /// R: a quarter turn clockwise.
    RotateCw,
    /// Shift+R: a quarter turn counter-clockwise.
    RotateCcw,
    /// X: mirror about the vertical axis.
    MirrorX,
    /// Y: mirror about the horizontal axis.
    MirrorY,
    /// V: the next orientation variant (A to H).
    NextVariant,
    /// Shift+V: the next representation type drawing the same function definition.
    NextRepType,
    /// Tab: the next autoconnect proposal (part 2).
    NextProposal,
    /// C: commit the proposals while moving (part 2).
    ConnectOnMove,
    /// D: the interruption point's direction (part 3).
    ToggleDirection,
    /// The interruption point's star toggle (part 3).
    ToggleStar,
    /// S while a block is pasted: its terminals go on with their strip, or take a new one.
    OtherStrip,
    /// `.` while a wire is drawn: the joint it makes on a wire is a dot instead of the bevel.
    Dot,
    /// Shift+Enter or a double click: finish the gesture.
    Finish,
}

/// The route a tool is drawing: the transcript's `route` member and the describe text's `canvas
/// route` line.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RouteInfo {
    /// The start's label (`-102F1:2`, `@C11` for a junction or a point on a wire).
    pub from: String,
    /// The bends fixed by a click on the grid.
    pub bends: usize,
    /// The vertices of the routed ghost.
    pub points: usize,
    /// The label of the target under the point, `None` on the grid.
    pub end: Option<String>,
}

/// What the host learned from a tool's preview, handed to [`Tool::on_preview`].
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct PreviewInfo {
    /// Whether the command was accepted.
    pub ok: bool,
    /// The derived tags it changes, `(before, after)`.
    pub tags: Vec<(String, String)>,
    /// The command's notices.
    pub notices: Vec<String>,
    /// The refusal's message.
    pub message: Option<String>,
    /// What a paste puts on the page (`ew_api::window::paste_counts`): its symbols, wires and other items; `None` for
    /// another command.
    pub put_down: Option<(usize, usize, usize)>,
}

/// What a tool floats or drags: the transcript's `ghost`, the describe text's `canvas ghost` line.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Ghost {
    /// The place tool's floating symbol.
    Place {
        /// The symbol's key.
        symbol: String,
        /// The variant letter `A` to `H`.
        variant: char,
        /// The representation type (`multi_line`).
        rep_type: String,
        /// The insertion point on the page, nm; `None` before the first pointer or cursor move.
        at_nm: Option<(i64, i64)>,
        /// The target's word: `new`, `join`, `function`, `part`, `terminal`.
        target: &'static str,
        /// The letter of a new device.
        letter: Option<String>,
        /// The strip and designation of a new terminal (`1X1:3`).
        strip: Option<String>,
        /// The predicted tag of a fresh preview.
        tag: Option<String>,
        /// The autoconnect proposals (part 2; a split counts once); none while Alt suppresses them.
        hints: usize,
        /// The proposals as the describe text names them: the ghost CP's designation in quotes (two for a split) and
        /// the target CP's label (`None` for a split).
        proposals: Vec<(String, Option<String>)>,
        /// The far hits the placement does not join (`autoconnect::SHORT_RUN`), offered after it: the ghost CP's point,
        /// the target CP's label, its function and index.
        far: Vec<((i64, i64), String, ew_api::output::Uuid, u16)>,
        /// Whether J offers the Join chooser: the symbol's FnDef can be an auxiliary function.
        joinable: bool,
    },
    /// A move of the selection in grid steps.
    Move {
        /// How many entities move (representations, page items and structure boxes).
        count: usize,
        /// The grid steps.
        steps: (i64, i64),
        /// The readout (`dx 7.938 dy 0.000 mm`).
        readout: String,
        /// The autoconnect proposals of the moved CPs.
        proposals: Vec<(String, Option<String>)>,
        /// Whether the move commits them (connect on move).
        connect: bool,
    },
    /// The paste tool's floating fragment.
    Paste {
        /// The fragment's records.
        records: usize,
        /// The anchor's page point, nm; `None` before the first pointer or cursor move.
        at_nm: Option<(i64, i64)>,
        /// The connections the copy dropped.
        dropped: usize,
        /// What the block holds and leaves out, in words ("Paste 3 symbols and 4 wires; …"); `None` for a cut's move,
        /// whose label at the pointer says what moves.
        words: Option<String>,
    },
    /// A symbol exchange.
    Exchange {
        /// The new symbol's key.
        symbol: String,
        /// The designations of the function CPs left unmapped.
        unmapped: Vec<String>,
    },
    /// The IP tool's floating interruption point.
    Ip {
        /// The proposed name.
        name: String,
        /// `source`, `target` or `undirected`: the direction the next click places, wherever it lands.
        direction: &'static str,
        /// Whether it is the star source of its name.
        star: bool,
        /// The insertion point on the page, nm; `None` before the first pointer or cursor move.
        at_nm: Option<(i64, i64)>,
        /// The printed text of the external reference of an external connection point.
        external: Option<String>,
        /// The pin a click connects the point to, in words (`-102F2:14`); `None` where it places it free.
        connects: Option<String>,
    },
    /// The Supply tool's floating marks.
    Supply {
        /// The first mark's insertion point on the page, nm; `None` before the first pointer or cursor move.
        at_nm: Option<(i64, i64)>,
        /// The pin a click joins each mark to, by the mark's name, in words (`L`, `-Q1:1`); a mark placed free is not
        /// listed.
        joins: Vec<(String, String)>,
    },
    /// The black box tool's rectangle.
    Box {
        /// The outline's vertices (0 before the first corner).
        outline: usize,
        /// The connection points it lays out.
        cps: usize,
        /// What a click does with a card wider than the page, in words: its first share here, the rest on new pages
        /// after this one (doc 10 §3.6); `None` for any other box.
        plan: Option<String>,
        /// For such a card, what it is called and how many new pages a click makes: where the page's section has no
        /// room for them, the hint says so instead of `plan` (`Whole::card_hint`).
        pages_after: Option<(String, usize)>,
    },
    /// The Text tool's or Text edit's free text.
    Text {
        /// The anchor point on the page, nm; `None` before the first pointer or cursor move.
        at_nm: Option<(i64, i64)>,
        /// The text typed so far (`""` in the armed state).
        text: String,
        /// The binding name (`project.description`, …) of a bound text.
        bind: Option<String>,
    },
    /// The Graphic tool's shape.
    Graphic {
        /// The shape's word (`line`, `polyline`, `rect`, `circle`, `arc`, `polygon`).
        shape: &'static str,
        /// How many fixed points the shape has (0 in the armed state).
        points: usize,
        /// Whether an arc is drawn anticlockwise.
        anticlockwise: bool,
    },
    /// The Wire marker tool's group.
    Marker {
        /// The crossed connections (0 in the armed state).
        connections: usize,
        /// The fields' text (`2.5 BK BU`); `None` when both fields are empty.
        text: Option<String>,
    },
    /// The Structure box tool's outline.
    StructureBox {
        /// The outline's vertices: 0 in the armed state, the fixed points while drawing, all of them while typing.
        outline: usize,
    },
    /// The Image tool's asset.
    Image {
        /// The asset's hash (`sha256:<64 hex>`); `None` before `image.pick`.
        asset: Option<String>,
    },
    /// The layout place tool's or Select's dragged placement on a panel page (doc 16a §7.3).
    Layout {
        /// The device's tag (`F55`).
        device: String,
        /// The target: the rail's label (`Rail 1`), or `plate`.
        carrier: String,
        /// The mode word: `free`, `push` or `swap`.
        mode: &'static str,
        /// On a rail the footprint's left edge `s`; on the plate the pose's `(u, v)`; surface nm.
        at: (i128, Option<i128>),
        /// The neighbours the mode moves.
        moved: usize,
        /// The refusal's text, when the drop is refused.
        refused: Option<String>,
    },
    /// The Draw rail or Draw duct tool's line on a panel page: from the first point (a duct's last vertex) to the
    /// pointer, surface nm; before the first click only the pointer's point.
    Line {
        /// `rail` or `duct`.
        kind: &'static str,
        /// The first point (a duct's last vertex), else the pointer's.
        from: (i128, i128),
        /// The pointer's point after the first click.
        to: Option<(i128, i128)>,
    },
}

impl Ghost {
    /// Whether J offers the Join chooser (a Place ghost whose symbol can be an auxiliary function).
    pub fn joinable(&self) -> bool {
        matches!(self, Ghost::Place { joinable: true, .. })
    }
}

/// A change of the selection (the Select tool's result; no command).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum SelectionChange {
    /// The selection becomes these entities.
    Replace(Vec<EntityRef>),
    /// These entities join the selection.
    Add(Vec<EntityRef>),
    /// The entity leaves the selection when it is in it, else joins it.
    Toggle(EntityRef),
}

/// What a tool answers to one event.
pub enum ToolOutput {
    /// Nothing.
    None,
    /// The overlay becomes this one.
    Transient(Overlay),
    /// Preview this command on a fork; the overlay is kept.
    Preview(Box<dyn DynCommand>),
    /// Commit this command; then the overlay and the preview are cleared.
    Commit(Box<dyn DynCommand>),
    /// Drop the overlay and the preview; the revision is unchanged.
    Cancel,
    /// The tool refused the event: the key names why (see [`crate::strings`]); the host shows it as every other
    /// refusal and leaves the model unchanged.
    Refused(Key<'static>),
    /// The tool refused the event with its own words (a refused layout drop says why): as `Refused`, the text
    /// shown instead of the key's.
    RefusedWith(Key<'static>, String),
    /// Change the selection; the overlay is cleared.
    Select(SelectionChange),
    /// Follow the page's link to this destination; the overlay is cleared.
    Follow(Destination),
    /// A step only the host can take, because it reads what a tool may not (the libraries): no command.
    Host(HostStep),
    /// The command could not be written (a value past what a command's JSON holds): the host words the error as every
    /// refused command is worded, clears the overlay and the preview, and commits nothing.
    CommandFailed(ew_api::CmdError),
}

/// A step a tool asks of the host ([`ToolOutput::Host`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum HostStep {
    /// The macro tool's click: compose `macro.insert` of the Macros navigator's row `key` at `at`
    /// (page nm) and open its card.
    MacroPlace {
        /// The Macros navigator's row key.
        key: String,
        /// The snapped point, page nm.
        at: (i64, i64),
    },
    /// The Supply tool's click: place its marks with the first at `at` (page nm) and mark them as where the supply
    /// comes in.
    SupplyPlace {
        /// The snapped point of the first mark, page nm.
        at: (i64, i64),
    },
    /// The glands' drop on a panel page: `layout.glands_place` of `cables` at `at`, as the action places them; at
    /// `measured` where the place was typed on the tool options card.
    GlandsPlace {
        /// The cables, as the dragged row names them.
        cables: String,
        /// The drop point, sheet nm.
        at: (i64, i64),
        /// The first gland's centre typed on the card, nm from the face's datum: placed there, not snapped.
        measured: Option<(i128, i128)>,
    },
    /// The Wire tool's click on the edge of a box whose pins are its own where no pin is: the host asks for the
    /// new pin's name, the Wire tool waiting, and ends the wire at the named pin.
    PinForWire {
        /// The box's representation.
        rep: ew_api::output::Uuid,
        /// The new pin: function CP index, page point and direction.
        pin: black_box::BoxCpAt,
    },
    /// The paste tool's click where its cut was cut from: nothing moves, the cut ends and what was cut is selected.
    CutPutBack,
    /// The Edit frame tool's click: `choice` is chosen on the frame (Properties shows it).
    FrameChoose {
        /// What is chosen.
        choice: frame::FrameChoice,
    },
    /// The Edit frame tool's released drag: the title block's line `line` moves to `to` (sheet nm, its x for a
    /// vertical line, its y for a horizontal one).
    FrameLine {
        /// The line, by its index in the title block's lines.
        line: usize,
        /// Its new place on the sheet.
        to: i64,
    },
    /// The Edit frame tool's double click (or Enter) on one chosen cell: the cell editor opens on its Field and Caption.
    FrameType,
    /// The cell editor's Apply: the chosen cell's caption becomes `text` and, with `shows`, its Field that choice of
    /// the Shows list, both in one `form.edit`.
    FrameText {
        /// The caption typed.
        text: String,
        /// The Field chosen (a value of the Shows list), if the editor holds one.
        shows: Option<String>,
    },
}

/// What follows the commit of a tool's command ([`Tool::follows`]): what the toast says, what is selected after it
/// and whether the tool gives way to Select. The host gathers and applies each part that is set, for any tool.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Follows {
    /// A placement that answers with its result line (the tag and the cell, the wires it drew), said at the end of
    /// the dispatch once the page tables show it.
    pub placed: Option<Placement>,
    /// The IP tool's point: what its toast says, and its memory and next name after the commit.
    pub ip: Option<IpCommit>,
    /// A paste: what it did besides said, the tags it changed offered to keep, and the pasted representations selected
    /// after it.
    pub paste: bool,
    /// A cut's paste, which moves it: what moved is said, with the tags it changed and Keep.
    pub cut_move: bool,
    /// The tags of the devices the command draws again are compared after it, and a changed tag is said.
    pub retag: bool,
    /// A drawn wire: an error finding it brings is said at once.
    pub wire_errors: bool,
    /// A wire drawn without a route (the tool found no clear way): a toast says so and what to do.
    pub unrouted: bool,
    /// The Graphic tool's shape: tip 1 when it is a line ending on a connection point.
    pub line_tip: bool,
    /// A box placement on a bus page that draws a device which exists already.
    pub drew_existing: bool,
    /// The Place tool's: what the placement made becomes the selection at the end of the dispatch.
    pub select_placed: bool,
    /// A command of the layout.
    pub layout: LayoutCommit,
    /// Select's move or turn of representations: they are the selection after it.
    pub moved: Option<MovedReps>,
    /// Whether the tool gives way to Select after its commit.
    pub gives_way: bool,
    /// The shares after the first of a card the command draws, each on a page of its own that the host makes after the
    /// page drawn on and draws in the same step (doc 10 §3.6): every channel of a card wider than the page is placed.
    pub card_pages: Vec<black_box::SharePage>,
    /// The positions the parts after the first begin at of a valve terminal the command places in parts, each part on
    /// a new page that the host makes after the page drawn on and draws in the same step (doc 11 §3.2, *A terminal
    /// over several pages*, rule 10).
    pub terminal_parts: Vec<u32>,
}

/// A placement's part of [`Follows`].
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Placement {
    /// The sentence the toast ends with (the Place tool's terminal moved off its click point).
    pub moved: Option<String>,
    /// Whether the wires its autoconnect hints draw are said and its far hits offered (the Place tool's ghost).
    pub autoconnect: bool,
}

/// The IP tool's part of [`Follows`].
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct IpCommit {
    /// The pin the point connects to, as its ghost named it (a point dropped on a pin).
    pub pin: Option<String>,
    /// Why the point was renamed ("0V is already in use. This point is named 0V-1.").
    pub taken: Option<String>,
    /// A point placed beside a pin without joining it says so.
    pub beside: Option<String>,
    /// A point on no pin (`ip.place`, or a wire's end made with P): its toast says what it became and where its
    /// partner is.
    pub free: bool,
}

/// A layout command's part of [`Follows`].
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct LayoutCommit {
    /// A device placed on the layout: what it placed (the device, when the command names one) is selected.
    pub place: bool,
    /// The device a placement placed.
    pub device: Option<ew_api::output::Uuid>,
    /// The HUD keeps quiet about the pick stack under the drop point until the pointer moves on.
    pub quiet_stack: bool,
    /// The layout tools' announcement is made at the end of the dispatch.
    pub announce: bool,
    /// The placement a move moved, selected after it.
    pub select: Option<ew_api::output::Uuid>,
}

/// Select's part of [`Follows`] for a move or a turn of representations.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct MovedReps {
    /// The representations it moved, then the texts, graphics and boxes, by their ID texts.
    pub reps: Vec<String>,
    /// A move: where the first one's device sits now is said when it was dropped into a box.
    pub seat: bool,
    /// A turn, a mirror or a variant: the wires at the turned representations' pins are routed again in its undo step.
    pub turn: bool,
}

impl std::fmt::Debug for ToolOutput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ToolOutput::None => f.write_str("None"),
            ToolOutput::Transient(o) => f.debug_tuple("Transient").field(o).finish(),
            ToolOutput::Preview(c) => f.debug_tuple("Preview").field(&c.name()).finish(),
            ToolOutput::Commit(c) => f.debug_tuple("Commit").field(&c.name()).finish(),
            ToolOutput::Cancel => f.write_str("Cancel"),
            ToolOutput::CommandFailed(e) => f.debug_tuple("CommandFailed").field(e).finish(),
            ToolOutput::Refused(key) => f.debug_tuple("Refused").field(key).finish(),
            ToolOutput::RefusedWith(key, text) => {
                f.debug_tuple("RefusedWith").field(key).field(text).finish()
            }
            ToolOutput::Select(c) => f.debug_tuple("Select").field(c).finish(),
            ToolOutput::Follow(d) => f.debug_tuple("Follow").field(d).finish(),
            ToolOutput::Host(h) => f.debug_tuple("Host").field(h).finish(),
        }
    }
}

/// A tool's status hint: the key of its text and the actions whose first keys, from the keymap, fill
/// its `{0}`, `{1}`, … ([`crate::shell::Whole::tool_hint`]), so a rebound key shows. A key no action binds (a
/// mouse chord, a modifier held during a drag, a key inside a text field) stays in the text.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Hint {
    /// The text's key.
    pub key: Key<'static>,
    /// The action IDs whose keys fill `{0}`, `{1}`, …, in order.
    pub keys: &'static [&'static str],
}

impl Hint {
    /// The hint of text `key` filled with the keys of `keys`.
    pub const fn new(key: Key<'static>, keys: &'static [&'static str]) -> Self {
        Self { key, keys }
    }

    /// A hint that names no key.
    pub const fn plain(key: Key<'static>) -> Self {
        Self { key, keys: &[] }
    }
}

/// The action of Enter on the canvas (a click at the grid cursor).
pub(crate) const ENTER: &str = "canvas.activate";
/// The action of Escape (the tool's cancel, then its end).
pub(crate) const ESCAPE: &str = "ui.dismiss";
/// The action of Backspace (the tool's step back).
pub(crate) const BACK: &str = "tool.back";
/// The action of Shift+Enter (the tool's finish).
pub(crate) const FINISH: &str = "tool.finish";

/// A canvas tool: a state machine over [`CanvasEvent`]s.
pub trait Tool {
    /// The tool's name (`select`, `measure`): the transcript's word and the key of its label (`tool-<name>`).
    fn name(&self) -> &'static str;

    /// The tool's state (`idle`, `pressed`, `rubber-band`, `armed`, `measuring`).
    fn state(&self) -> &'static str;

    /// Handles one event: one output.
    fn on_event(&mut self, ev: &CanvasEvent, cx: &ToolCx<'_>) -> ToolOutput;

    /// The status hint: its text's key in [`crate::strings`] and the actions whose keys fill it.
    fn status_hint(&self) -> Hint;

    /// Whether the tool reads the selection as its input (Select, a text edited in place, a symbol exchanged, a pin added
    /// to or renamed on the selected black box): arming any other tool drops the selection, so that no key of its card
    /// acts on what the person is not looking at (Delete deleted a selection carried into Draw rail).
    fn reads_selection(&self) -> bool {
        false
    }

    /// Whether the hover, the link hover and the link preview are shown while the tool is active.
    fn wants_hover(&self) -> bool {
        false
    }

    /// A sentence about what the tool proposes, said in the HUD and in the toast of the commit it makes (the
    /// IP tool's "0V is already in use. This point is named 0V-1."; the Place tool's terminal moved off its click point, at
    /// the end of its toast only); `None` for most tools.
    fn proposal_note(&self) -> Option<String> {
        None
    }

    /// A sentence the toast of the commit the tool makes adds (the IP tool's point placed beside a pin without
    /// joining it); `None` for most tools.
    fn commit_note(&self) -> Option<String> {
        None
    }

    /// What the next click places and why, said in the HUD in the role's place (the IP tool's "next: a target, where
    /// 24V goes on"); `None` for most tools.
    fn role_note(&self) -> Option<String> {
        None
    }

    /// Whether the tool has a proposal for Tab (`tool.next_proposal`) to step now (the Place tool's autoconnect
    /// proposals); a tool that answers `false` leaves Tab to the window, which moves the keyboard focus on.
    fn takes_next_proposal(&self) -> bool {
        false
    }

    /// Whether the window sends a double click's second press as `tool.finish`. Only a tool whose
    /// keymap (doc 16) or status hint names the double click answers `true`; every other tool sees two plain presses,
    /// so two quick clicks of the Place tool place twice.
    fn finishes_on_double_click(&self) -> bool {
        false
    }

    /// Why the text typed into the tool's field cannot be taken, said in a line under the field, which stays open
    /// (a pin's name); `None` for most tools.
    fn field_error(&self) -> Option<String> {
        None
    }

    /// What the tool floats or drags; `None` while it holds nothing.
    fn ghost(&self) -> Option<Ghost> {
        None
    }

    /// The host ran the tool's preview: the tool may answer a new overlay (the predicted tag, the CPs a
    /// symbol exchange leaves unmapped).
    fn on_preview(&mut self, info: &PreviewInfo) -> Option<Overlay> {
        let _ = info;
        None
    }

    /// What follows the commit of `cmd`, the command this tool answered (architecture §9.2): stated from the tool's
    /// own state before the host commits it; the host gathers what it names, commits, and applies it. Most tools:
    /// nothing.
    fn follows(&self, cmd: &dyn DynCommand) -> Follows {
        let _ = cmd;
        Follows::default()
    }

    /// Whether the tool gives way to Select once the host has run its host step ([`ToolOutput::Host`]), as
    /// [`Follows::gives_way`] says it after a commit (doc 04 §9.2): a step that ends what the tool was armed for.
    fn gives_way_after_step(&self) -> bool {
        false
    }

    /// The host committed the tool's command (`done`) or the commit failed.
    fn on_commit(&mut self, done: bool) {
        let _ = done;
    }

    /// The route the tool is drawing; `None` while it draws none.
    fn route_info(&self) -> Option<RouteInfo> {
        None
    }

    /// The tool as `Any`, for host duties that need its concrete type (the place tool's next representation type);
    /// `None` for a tool without such duties.
    /// Downcast to a concrete tool type, when supported.
    fn as_any(&self) -> Option<&dyn std::any::Any> {
        None
    }

    /// Mutable downcast to a concrete tool type, when supported.
    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        None
    }

    /// The outline of a refused drop and its diagonal cross, in sheet nm (doc 16a §7.3: shape and text, never colour
    /// alone): the host draws them in `canvas.conflict` with the conflict overlay. Empty for a tool without one.
    fn conflict_lines(&self) -> Vec<Vec<(i64, i64)>> {
        Vec::new()
    }

    /// The layout gesture in progress (the layout place tool, a placement dragged by Select); `None` otherwise.
    fn layout_gesture(&self) -> Option<&layout::LayoutGesture> {
        None
    }

    /// What floats on a panel page and where it stands, as the tool options card shows them and a measure typed there
    /// moves it (doc 12-3d §12.7 items 4 and 5): the layout gesture's thing, or the glands the gland tool floats;
    /// `None` while nothing floats.
    fn place_card(&self) -> Option<(&str, &layout::Place)> {
        let g = self.layout_gesture()?;
        Some((g.label(), g.place()?))
    }

    /// What is chosen on the page's frame while the frame is changed on the page (the Edit frame tool, doc 09 §3.9);
    /// `None` for every other tool, so the window asks the tool instead of naming it.
    fn frame_choice(&self) -> Option<&frame::FrameChoice> {
        None
    }
}

/// What a tool sees of the canvas: the prepared page, never a `World`.
pub struct ToolCx<'a> {
    /// The page content of the focused canvas: display list, entity rectangles, links, cells, grid, connection
    /// points.
    pub page: &'a CanvasPage,
    /// Logical points per nanometre at the current zoom.
    pub points_per_nm: f64,
    /// The pane in logical points.
    pub pane: (f64, f64),
    /// The page's snapper.
    pub snapper: &'a Snapper,
    /// The window's selection.
    pub selection: &'a Selection,
    /// The placing options of the tool options card: the sticky mode and the grid step.
    pub layout: LayoutOptions,
    /// Whether a move connects its autoconnect proposals (on by default; `tool.connect_on_move` toggles
    /// it for the session).
    pub connect_on_move: bool,
}

impl ToolCx<'_> {
    /// `pt` screen points in sheet nm at the current zoom (0 for a zoom that is not finite).
    pub fn nm_of_points(&self, pt: f64) -> f64 {
        let v = pt / self.points_per_nm;
        if v.is_finite() { v.max(0.0) } else { 0.0 }
    }

    /// `pt` screen points as a reach in whole nanometres on the page ([`crate::pointer::reach_nm`]).
    pub fn reach_nm(&self, pt: f64) -> i128 {
        crate::pointer::reach_nm(self.nm_of_points(pt))
    }

    /// The entity under `at`: the smallest entity rectangle containing it inflated by 4 points, ties to the later
    /// in paint order (the hover pick).
    pub fn entity_at(&self, at: (i64, i64)) -> Option<EntityRef> {
        crate::canvas::pick(&self.page.entities, Some(at), self.nm_of_points(HOVER_SLOP_PT)).map(|(e, _)| e)
    }

    /// The entity under `at` by the pick rule where routes overlap: the first of [`ToolCx::pick_stack`]. A press inside
    /// a structure box away from its outline picks nothing. Without page tables, the rectangle pick of
    /// [`ToolCx::entity_at`].
    pub fn pick(&self, at: (i64, i64)) -> Option<EntityRef> {
        self.pick_stack(at).first().copied()
    }

    /// Every entity a press at `at` can pick, in pick order ([`pick_stack`] with the reach of 4 points at the current
    /// zoom): the first is the pick, and a repeated click at the same place walks the rest.
    pub fn pick_stack(&self, at: (i64, i64)) -> Vec<EntityRef> {
        pick_stack(self.page, self.snapper, at, self.nm_of_points(HOVER_SLOP_PT))
    }

    /// The page's link under `at` ([`link_at`]).
    pub fn link_at(&self, at: (i64, i64)) -> Option<&PageLink> {
        link_at(&self.page.links, at, self.points_per_nm).and_then(|i| self.page.links.get(i))
    }

    /// Whether `a` and `b` are within `pt` screen points of each other.
    pub fn within(&self, a: (i64, i64), b: (i64, i64), pt: f64) -> bool {
        let (dx, dy) = ((a.0 - b.0) as f64, (a.1 - b.1) as f64);
        let r = self.nm_of_points(pt);
        dx * dx + dy * dy <= r * r
    }
}

/// The pick stack of a press at the sheet point `at` with the reach `reach` nm (4 points at the zoom; the pick rule
/// where routes overlap): every entity a press there can pick, each once, in pick order.
///
/// Three groups are formed: **R**, the entities that are neither connections nor structure boxes whose rectangle
/// inflated by `reach` contains `at` ([`crate::canvas::rect_hits`]: the smallest area first, ties to the later in
/// paint order); **C**, the connections whose drawn polyline (the page tables', mapped to the sheet by `snapper`)
/// passes within `reach` of `at` by exact integer distance (the nearer first, then by ID); **B**, the structure boxes
/// whose closed outline passes within `reach` (the nearer first, then by ID). The stack is `C, R, B` when R is empty,
/// or when R's first is a representation and the nearest connection's line is strictly nearer to `at` than the
/// nearest centre of that representation's rectangles that contain `at`, unless `at` lies on the representation's body
/// (the middle half of one of its rectangles each way: a lamp's centre picks the lamp, and a repeated click
/// the wire through it); else `R, C, B`. A representation's rectangle
/// is the bounding box of its drawing, so a press on a wire's drawn line inside it picks the wire, while a press at
/// the representation's centre still picks the representation (a provisional route that runs through a
/// symbol's body, or along a symbol's edge, could not be picked at all); a junction, a page item or another rectangle
/// keeps its place before the wires. Without page tables (no connections and no structure boxes), R alone over every
/// entity.
pub fn pick_stack(page: &CanvasPage, snapper: &Snapper, at: (i64, i64), reach: f64) -> Vec<EntityRef> {
    let tables = &page.tables;
    if tables.connections.is_empty() && tables.structure_boxes.is_empty() {
        return crate::canvas::rect_hits(&page.entities, at, reach);
    }
    let wires: std::collections::BTreeSet<_> = tables.connections.iter().map(|c| c.id).collect();
    let boxes: std::collections::BTreeSet<_> = tables.structure_boxes.iter().map(|b| b.id).collect();
    let others: Vec<(EntityRef, Rect)> = page
        .entities
        .iter()
        .filter(|(e, _)| !wires.contains(&e.0) && !boxes.contains(&e.0))
        .copied()
        .collect();
    let rects = crate::canvas::rect_hits(&others, at, reach);
    let r = crate::pointer::reach_nm(reach);
    let within = |pts: Vec<(i64, i64)>, closed: bool| -> Option<i128> {
        let d = match pts.as_slice() {
            [] => return None,
            [p] => dist2(*p, at),
            _ => {
                let open = pts.windows(2).map(|w| segment_dist2(at, w[0], w[1]));
                let last = closed.then(|| segment_dist2(at, pts[pts.len() - 1], pts[0]));
                open.chain(last).min().unwrap_or(i128::MAX)
            }
        };
        (d <= r * r).then_some(d)
    };
    let mut conns: Vec<(i128, EntityRef)> = tables
        .connections
        .iter()
        .filter_map(|c| {
            let pts = c.polyline.iter().map(|p| snapper.page_to_sheet(*p)).collect();
            within(pts, false).map(|d| (d, EntityRef(c.id)))
        })
        .collect();
    conns.sort();
    let mut outlines: Vec<(i128, EntityRef)> = tables
        .structure_boxes
        .iter()
        .filter_map(|b| {
            let pts = b.outline.iter().map(|p| snapper.page_to_sheet(*p)).collect();
            within(pts, true).map(|d| (d, EntityRef(b.id)))
        })
        .collect();
    outlines.sort();
    // The nearest centre of the first representation's rectangles that contain `at` (inflated), squared.
    let centre = |e: EntityRef| -> i128 {
        others
            .iter()
            .filter(|(x, r)| *x == e && !crate::canvas::rect_hits(&[(e, *r)], at, reach).is_empty())
            .map(|(_, r)| dist2(crate::canvas::rect_centre(*r), at))
            .min()
            .unwrap_or(i128::MAX)
    };
    // A press on a symbol's body, the middle half of one of its rectangles each way, picks the
    // symbol before a wire under it (a lamp's centre); nearer its outline, where the wires meet its pins, the nearer
    // of the wire and the rectangle's centre goes first, as before.
    let on_body = |e: EntityRef| -> bool {
        others.iter().any(|(x, rect)| {
            let (a, b) = (rect.min(), rect.max());
            let (qx, qy) = ((b.x.0 - a.x.0) / 4, (b.y.0 - a.y.0) / 4);
            *x == e && at.0 > a.x.0 + qx && at.0 < b.x.0 - qx && at.1 > a.y.0 + qy && at.1 < b.y.0 - qy
        })
    };
    let wires_first = match (rects.first(), conns.first()) {
        (None, _) => true,
        (Some(&e), Some(&(d, _))) => {
            entity_kind(tables, e) == Some(EntityKind::Rep) && d < centre(e) && !on_body(e)
        }
        (Some(_), None) => false,
    };
    let conns = conns.into_iter().map(|(_, e)| e);
    let mut out: Vec<EntityRef> = if wires_first {
        conns.chain(rects).collect()
    } else {
        rects.into_iter().chain(conns).collect()
    };
    out.extend(outlines.into_iter().map(|(_, e)| e));
    out
}

/// The link of `links` whose rectangle, inflated by [`HOVER_SLOP_PT`] at `points_per_nm`, contains `p`: the
/// smallest area wins, ties to the later in paint order. An index into `links`.
pub fn link_at(links: &[PageLink], p: (i64, i64), points_per_nm: f64) -> Option<usize> {
    let slop = HOVER_SLOP_PT / points_per_nm;
    let slop = if slop.is_finite() { slop.max(0.0) } else { 0.0 };
    let mut best: Option<(i128, usize, usize)> = None;
    for (i, l) in links.iter().enumerate() {
        let (a, b) = (l.rect.min(), l.rect.max());
        let inside =
            |v: i64, lo: Nm, hi: Nm| v as f64 >= lo.0 as f64 - slop && v as f64 <= hi.0 as f64 + slop;
        if !(inside(p.0, a.x, b.x) && inside(p.1, a.y, b.y)) {
            continue;
        }
        let area = i128::from(b.x.0 - a.x.0) * i128::from(b.y.0 - a.y.0);
        let better = match best {
            None => true,
            Some((ba, bp, _)) => area < ba || (area == ba && l.paint > bp),
        };
        if better {
            best = Some((area, l.paint, i));
        }
    }
    best.map(|(_, _, i)| i)
}

/// The window's selection: entities in selection order without duplicates, the primary one, any explicit terminal
/// levels named by marked rows of the Terminal strips table (doc 08 §6.3), and a generation counted up by every change.
/// It survives page and tab changes.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Selection {
    /// The selected entities, in selection order.
    pub items: Vec<EntityRef>,
    /// The primary entity (the last one a click added).
    pub primary: Option<EntityRef>,
    /// Explicit terminal levels named by rows of the Terminal strips table (device -> levels); cleared whenever the
    /// selection changes without row levels.
    pub decks: BTreeMap<Uuid, BTreeSet<u8>>,
    /// Counted up by every change.
    pub generation: u64,
}

impl Selection {
    /// Whether `e` is selected.
    pub fn contains(&self, e: EntityRef) -> bool {
        self.items.contains(&e)
    }

    /// Whether nothing is selected.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Applies `change`, clearing any explicit terminal row levels; `true` when the selection changed (the generation
    /// is then counted up).
    pub fn apply(&mut self, change: &SelectionChange) -> bool {
        self.apply_with_decks(change, BTreeMap::new())
    }

    /// Applies `change` with explicit terminal row levels `decks` (from rows of the Terminal strips table); `true` when
    /// the selection or its levels changed (the generation is then counted up).
    pub fn apply_with_decks(
        &mut self,
        change: &SelectionChange,
        decks: BTreeMap<Uuid, BTreeSet<u8>>,
    ) -> bool {
        let before = (self.items.clone(), self.primary, self.decks.clone());
        match change {
            SelectionChange::Replace(v) => {
                self.items.clear();
                for e in v {
                    if !self.items.contains(e) {
                        self.items.push(*e);
                    }
                }
                self.primary = self.items.first().copied();
            }
            SelectionChange::Add(v) => {
                for e in v {
                    if !self.items.contains(e) {
                        self.items.push(*e);
                        self.primary = Some(*e);
                    }
                }
            }
            SelectionChange::Toggle(e) => {
                if let Some(i) = self.items.iter().position(|x| x == e) {
                    self.items.remove(i);
                    if self.primary == Some(*e) {
                        self.primary = self.items.last().copied();
                    }
                } else {
                    self.items.push(*e);
                    self.primary = Some(*e);
                }
            }
        }
        self.decks = decks;
        let changed = (self.items.clone(), self.primary, self.decks.clone()) != before;
        if changed {
            self.generation += 1;
        }
        changed
    }

    /// Clears the selection; `true` when it was not empty.
    pub fn clear(&mut self) -> bool {
        self.apply(&SelectionChange::Replace(Vec::new()))
    }
}

/// The label of the tool named `name` (`Select`), the name itself for a tool without one (a test tool).
pub fn tool_label(name: &str) -> String {
    strings::lookup(&format!("tool-{name}")).map_or_else(|| name.to_owned(), str::to_owned)
}

/// The tool named `name` (`select` or `measure`), in its first state.
pub fn tool_named(name: &str) -> Option<Box<dyn Tool>> {
    match name {
        "select" => Some(Box::new(SelectTool::new())),
        "measure" => Some(Box::new(MeasureTool::new())),
        _ => None,
    }
}

/// An `i128` as an `i64`, saturating.
pub(crate) fn clamp64(v: i128) -> i64 {
    i64::try_from(v).unwrap_or(if v < 0 { i64::MIN } else { i64::MAX })
}

/// The number of distinct points.
pub(crate) fn distinct(points: &[(i64, i64)]) -> usize {
    points.iter().collect::<std::collections::BTreeSet<_>>().len()
}

/// The orientation of index `index` (`0..=7`, A to H; any other index is taken modulo 8).
pub(crate) fn orient2(index: u8) -> ew_units::Orient2 {
    ew_units::Orient2::ALL[usize::from(index % 8)]
}

/// The point `p` of a sheet or a page, as a command takes it.
pub(crate) fn pt2(p: (i64, i64)) -> ew_units::Pt2 {
    ew_units::Pt2::new(Nm(p.0), Nm(p.1))
}

/// The rectangle with corners `a` and `b` (any order).
pub fn rect_of(a: (i64, i64), b: (i64, i64)) -> Rect {
    Rect::from_points(pt2(a), pt2(b))
}

/// The squared distance from `p` to the segment `a`–`b`, rounded up to a whole nm² (exact comparison: the
/// perpendicular case divides the squared cross product by the squared length, rounding up, so that a point is
/// within `r` exactly when the result is at most `r²`).
pub fn segment_dist2(p: (i64, i64), a: (i64, i64), b: (i64, i64)) -> i128 {
    let (px, py) = (i128::from(p.0), i128::from(p.1));
    let (ax, ay) = (i128::from(a.0), i128::from(a.1));
    let (bx, by) = (i128::from(b.0), i128::from(b.1));
    let (dx, dy) = (bx - ax, by - ay);
    let len2 = dx * dx + dy * dy;
    if len2 == 0 {
        return dist2(p, a);
    }
    let t = (px - ax) * dx + (py - ay) * dy;
    if t <= 0 {
        return dist2(p, a);
    }
    if t >= len2 {
        return dist2(p, b);
    }
    let cross = (px - ax) * dy - (py - ay) * dx;
    let c2 = cross * cross;
    c2 / len2 + i128::from(c2 % len2 != 0)
}

/// The kind of a selected entity, resolved by the page tables.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EntityKind {
    /// A representation (movable).
    Rep,
    /// A connection.
    Connection,
    /// A junction.
    Junction,
    /// A page item (movable).
    Item,
    /// A structure box (movable).
    StructureBox,
    /// A placement on a panel page (from the page's panel tables).
    Placement,
    /// A carrier on a panel page (from the page's panel tables).
    Carrier,
    /// A report block embedded on a panel page, its legend (from the page's panel tables).
    Block,
    /// A hole by hand on a panel page (from the page's panel tables).
    Feature,
}

impl EntityKind {
    /// The record kind as `edit.delete` takes it.
    pub fn kind_name(self) -> KindName {
        match self {
            EntityKind::Rep => KindName::Representation,
            EntityKind::Connection => KindName::Connection,
            EntityKind::Junction => KindName::Junction,
            EntityKind::Item => KindName::PageItem,
            EntityKind::StructureBox => KindName::StructureBox,
            EntityKind::Placement => KindName::Placement,
            EntityKind::Carrier => KindName::Carrier,
            EntityKind::Block => KindName::ReportBlock,
            EntityKind::Feature => KindName::SurfaceFeature,
        }
    }

    /// The entity `e` of this kind as `edit.delete` names its record.
    pub fn target(self, e: EntityRef) -> TargetRef {
        TargetRef {
            kind: self.kind_name(),
            id: Id::from_uuid(e.0),
        }
    }
}

/// The kind of `e` on the page of `tables`; `None` for an entity the tables do not hold (the frame, the texts of a
/// generated page).
pub fn entity_kind(tables: &PageTables, e: EntityRef) -> Option<EntityKind> {
    if tables.reps.iter().any(|r| r.id == e.0) {
        Some(EntityKind::Rep)
    } else if tables.connections.iter().any(|c| c.id == e.0) {
        Some(EntityKind::Connection)
    } else if tables.junctions.iter().any(|j| j.id == e.0) {
        Some(EntityKind::Junction)
    } else if tables.items.iter().any(|i| i.id == e.0) {
        Some(EntityKind::Item)
    } else if tables.structure_boxes.iter().any(|b| b.id == e.0) {
        Some(EntityKind::StructureBox)
    } else {
        None
    }
}

/// The kind of `e` on `page`: [`entity_kind`] over its page tables, else a placement or a carrier of its panel tables
/// (a panel page); `None` for an entity neither holds.
pub fn page_entity_kind(page: &CanvasPage, e: EntityRef) -> Option<EntityKind> {
    entity_kind(&page.tables, e).or_else(|| {
        let panel = page.panel.as_ref()?;
        if panel.placement(e.0).is_some() {
            Some(EntityKind::Placement)
        } else if panel.carrier(e.0).is_some() {
            Some(EntityKind::Carrier)
        } else if panel.block(e.0).is_some() {
            Some(EntityKind::Block)
        } else if panel.feature(e.0).is_some() {
            Some(EntityKind::Feature)
        } else {
            None
        }
    })
}

/// The selection resolved on `page` by [`page_entity_kind`], in selection order.
pub fn page_selection_kinds(selection: &Selection, page: &CanvasPage) -> Vec<(EntityRef, EntityKind)> {
    selection
        .items
        .iter()
        .filter_map(|e| page_entity_kind(page, *e).map(|k| (*e, k)))
        .collect()
}

/// The selection resolved by the page tables: each entity the tables hold with its kind, in selection order.
pub fn selection_kinds(selection: &Selection, tables: &PageTables) -> Vec<(EntityRef, EntityKind)> {
    selection
        .items
        .iter()
        .filter_map(|e| entity_kind(tables, *e).map(|k| (*e, k)))
        .collect()
}

/// The squared distance of two sheet points in `i128`.
pub fn dist2(a: (i64, i64), b: (i64, i64)) -> i128 {
    let (dx, dy) = (
        i128::from(a.0) - i128::from(b.0),
        i128::from(a.1) - i128::from(b.1),
    );
    dx * dx + dy * dy
}
