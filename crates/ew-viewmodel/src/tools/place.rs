// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Place tool (`place`; FR-SYM-015, FR-UI-017, FR-DEV-038): a symbol floating at the snapped
//! insertion point, committed with `device.place`.
//!
//! | State | Event | Next | Output |
//! |---|---|---|---|
//! | floating | `PointerMove` or `CursorMove` to p | floating | `Transient`: the shape's outline (`Paths`) at the grid point nearest to p (or its neighbour across a guide: see below), a `cp` marker per shape CP with its pin number beyond it (none at a terminal), a label with the variant letter, the target and a fresh preview's predicted tag, the guides |
//! | floating | `Key(RotateCw, RotateCcw, MirrorX, MirrorY)` | floating | orientation `orient_then(o, 1, false)`, `(3, false)`, `(0, true)`, `(2, true)`; `Transient` |
//! | floating | `Key(NextVariant)` | floating | orientation A→B→…→H→A; `Transient` |
//! | floating | `Dwell { ms ≥ 80 }` | floating | `Preview(device.place …)` |
//! | floating | `Press` primary or `Activate` | floating | `Commit(device.place …)`; sticky: the tool keeps floating |
//! | floating | `Back` | floating | `None` |
//! | floating | `Escape` | — | `None` (the host returns to Select) |
//!
//! `Key(NextRepType)` is the host's (it needs the catalogue): it replaces the shape through
//! [`PlaceTool::set_symbol`]. **The command** is `device.place {page, symbol, pos, orient, target}` with the armed
//! target, except that a `new_device` target whose insertion point lies inside the outline of a black box on the
//! page (even-odd, the boundary inside; the innermost by area, ties by ID) becomes `join_device {device: the box's
//! device, role: aux}` (doc 06 §2.7), but a valve inside a valve terminal's box stays a new device (the host seats it
//! on the terminal). A `new_terminal` target advances its designation after each commit when it is
//! decimal digits, and lands on the next free point its spacing to the right while a terminal of the same strip
//! sits on its point (the proposals are then not sent). With a row ([`PlaceTool::with_row`]) every terminal of it floats at
//! the point it lands on, each with its own proposals, and the click makes them all. A join target ([`PlaceTarget::Join`]) sends `existing_function` with the device's
//! next unplaced slot of the symbol's FnDef, else `join_device {device, role: aux}`; its label reads `join -K1`.
//!
//! **Autoconnect**: on a page whose type autoconnects, every move of the ghost computes the
//! proposals of its free CPs from the page tables ([`super::autoconnect`]) and draws them as dashed stubs; Tab
//! ([`ToolKey::NextProposal`]) cycles each ray to its next hit. They become the `connect` hints of the committed
//! `device.place` (a split of a routed wire sends none: normaliser 7 splits it); a press with Alt held, or a move with
//! Alt held, sends and shows none (FR-CON-003).
//!
//! **Guides** (docs/design/06a-drafting.md §6, [`super::guides`]): a pin of the floating symbol near the line of a pin it
//! faces shows a guide, and within three quarters of a step of that line the symbol takes it; a move with Alt held
//! shows and takes none.

use std::collections::BTreeSet;
use std::sync::Arc;

use ew_api::AnyCommand;
use ew_api::commands::{Command as _, PlaceSymbol};
use ew_api::geometry::{Dir, orient_dir, orient_point, orient_then, orient_turn, variant_letter};
use ew_api::output::{PageTables, SymbolShape, Uuid};
use ew_dl::EntityRef;
use serde_json::{Value, json};

use super::autoconnect::{
    GhostCp, Proposal, ProposalTarget, Proposals, dedup, is_strip_terminal, on_off_sheet_segment, pins_met,
    proposals,
};
use super::{
    Anchor, Button, CanvasEvent, Ghost, MarkerKind, Overlay, OverlayItem, PartChoice, PreviewInfo, Style,
    Token, Tool, ToolCx, ToolKey, ToolOutput, orient2,
};
use crate::key;
use crate::strings;

/// What a placement creates (the armed target).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum PlaceTarget {
    /// A new device with this letter.
    NewDevice {
        /// The letter code.
        letter: String,
    },
    /// Another representation of an existing function (`place.pick` with `function`).
    Function {
        /// The function.
        function: String,
    },
    /// An existing device: the next unplaced function of the symbol's FnDef on it (`existing_function`,
    /// a part's template slot), else a new auxiliary function (`join_device {device, role: aux}`). Armed by the Join
    /// chooser (J) or `place.pick device=<tag>`; sticky across placements, the host refreshes `slots` and `tag` after
    /// each commit.
    Join {
        /// The device.
        device: String,
        /// The device's tag as printed (`-101K1`; the label's).
        tag: String,
        /// The device's unplaced functions of the symbol's FnDef, the one to fill first at the front.
        slots: Vec<String>,
    },
    /// A device made from a part (part-first placement).
    Part {
        /// The part and its variant.
        choice: PartChoice,
        /// The template entry the representation draws.
        template: u16,
        /// The new device's letter.
        letter: String,
    },
    /// One new terminal of a strip.
    Terminal {
        /// The strip device.
        strip: String,
        /// The strip's tag as the page prints it (the label's, `1X1`; the place catalogue's).
        strip_tag: String,
        /// The terminal's designation.
        designation: String,
        /// The part and its variant of a part-first terminal, which the terminal carries.
        part: Option<PartChoice>,
    },
}

/// The second kind of terminal of a row: the one of its PE.
#[derive(Clone, Debug)]
struct OtherKind {
    shape: Arc<SymbolShape>,
    part: Option<PartChoice>,
    copies: Vec<Value>,
    /// Which name is the PE's.
    earth: fn(&str) -> bool,
    /// Whether the PE's is in use now.
    on: bool,
}

/// The Place tool.
#[derive(Clone, Debug)]
pub struct PlaceTool {
    shape: Arc<SymbolShape>,
    outline: Arc<[Vec<(i64, i64)>]>,
    orient: u8,
    target: PlaceTarget,
    /// The snapped insertion point: (sheet nm, page nm).
    at: Option<((i64, i64), (i64, i64))>,
    /// Where the placement at `at` lands (page nm) and how many grid steps past `at` that is: `at` itself, but for a
    /// terminal moved off a terminal of its strip ([`Self::stacked_pos`]). Set with the overlay.
    landing: Option<((i64, i64), i64)>,
    /// What the ghost says of its pins, a whole row's, that stand on a pin of the page where they land: joined to it by
    /// nothing. Set with the overlay.
    unjoined: Option<String>,
    /// The predicted tag of a fresh preview.
    tag: Option<String>,
    /// The last overlay answered.
    last: Overlay,
    /// The target's word at the current point (`join` inside a black box).
    word: &'static str,
    /// Whether a `new_terminal` target waits for its next designation.
    ask: bool,
    /// The designations given for the terminals after this one, the next last ([`Self::with_names`]).
    names: Vec<String>,
    /// Whether a commit counted the designation on and the host has not read the strip since ([`Self::take_counted`]).
    counted: bool,
    /// The names this tool gave the terminals it laid, in their order ([`Self::take_freed`]).
    laid: Vec<String>,
    /// Whether the page's type autoconnects (doc 06 §2.2).
    autoconnect: bool,
    /// How many times Tab was pressed since the ghost last moved.
    cycle: usize,
    /// The proposals at the current point.
    proposals: Proposals,
    /// Where the other terminals of the row one click lays land (page nm), in the order they are laid, each with its
    /// proposals: what the ghost shows is what the click makes. Empty for a single placement. Set with the overlay.
    row_rest: Vec<((i64, i64), Proposals)>,
    /// Whether Alt was held at the last move (no proposal is shown or sent, no guide is shown or taken).
    suppressed: bool,
    /// The sheet point the last move gave, before the snap.
    pointer: Option<(i64, i64)>,
    /// Whether that move was the keyboard cursor's, which names the insertion point itself.
    by_cursor: bool,
    /// The guides at the current point (docs/design/06a-drafting.md §6), drawn with the overlay.
    guides: Vec<OverlayItem>,
    /// Whether the symbol's FnDef can be an auxiliary function, so that J offers the Join chooser.
    joinable: bool,
    /// The target before the Join chooser set a [`PlaceTarget::Join`]: what its "New device" row restores.
    base: Option<PlaceTarget>,
    /// The library documents the placement embeds: the starter symbol, its FnDef and a part's closure the
    /// project lacked when the tool armed. The host sends only those the project still lacks.
    copies: Vec<Value>,
    /// What the row's terminals named PE are placed with, else what the others are, whichever is not in use now
    /// ([`Self::set_earth`]).
    other_kind: Option<OtherKind>,
    /// How many terminals one click lays in a row (Terminal…'s count); 1 for every other placement.
    row: u32,
    /// How many grid steps right of a terminal of its strip the next terminal lands (Terminal…'s Spacing).
    spacing: u32,
    /// Whether a commit was made and the host has not taken the rest of its row ([`Self::take_row_rest`]).
    row_due: bool,
}

/// Whether `p` lies inside the polygon (even-odd rule, the boundary inside), exactly in `i128`.
pub fn inside_polygon(p: (i64, i64), poly: &[(i64, i64)]) -> bool {
    let n = poly.len();
    if n < 3 {
        return false;
    }
    let (px, py) = (i128::from(p.0), i128::from(p.1));
    let mut inside = false;
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        let (ax, ay, bx, by) = (i128::from(a.0), i128::from(a.1), i128::from(b.0), i128::from(b.1));
        // On the edge: collinear and within the bounding box.
        let cross = (bx - ax) * (py - ay) - (by - ay) * (px - ax);
        if cross == 0 && px >= ax.min(bx) && px <= ax.max(bx) && py >= ay.min(by) && py <= ay.max(by) {
            return true;
        }
        if (ay > py) != (by > py) {
            // x of the edge at py, compared without division: px < ax + (py − ay)(bx − ax)/(by − ay).
            let lhs = (px - ax) * (by - ay);
            let rhs = (py - ay) * (bx - ax);
            let crosses = if by > ay { lhs < rhs } else { lhs > rhs };
            if crosses {
                inside = !inside;
            }
        }
    }
    inside
}

/// Twice the absolute area of a polygon (shoelace), in `i128`.
fn area2(poly: &[(i64, i64)]) -> i128 {
    let n = poly.len();
    let mut s: i128 = 0;
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        s += i128::from(a.0) * i128::from(b.1) - i128::from(b.0) * i128::from(a.1);
    }
    s.abs()
}

/// What orientation `o` does to a symbol or a bevel, in words: "Turned 90°", "Mirrored", "Mirrored, turned 90°"; an
/// upright one is "Turned 0°".
pub(super) fn turn_words(o: u8) -> String {
    let (mirrored, degrees) = orient_turn(o);
    match (mirrored, degrees) {
        (false, d) => strings::format(key!("place-turned"), &[&d.to_string()]),
        (true, 0) => strings::text(key!("place-mirrored")).to_owned(),
        (true, d) => strings::format(key!("place-mirrored-turned"), &[&d.to_string()]),
    }
}

/// The next designation after `d` when it ends in decimal digits (`9` → `10`, `L1` → `L2`), its number as wide as
/// before (`X01` → `X02`), else `None`.
pub fn next_designation(d: &str) -> Option<String> {
    let name = d.trim_end_matches(|c: char| c.is_ascii_digit());
    let number = &d[name.len()..];
    let next = number.parse::<u64>().ok()?.checked_add(1)?;
    Some(format!("{name}{next:0width$}", width = number.len()))
}

impl PlaceTool {
    /// The tool floating `shape` with `target`, at orientation A.
    pub fn new(shape: Arc<SymbolShape>, target: PlaceTarget) -> PlaceTool {
        let outline: Arc<[Vec<(i64, i64)>]> = shape.outline.clone().into();
        PlaceTool {
            shape,
            outline,
            orient: 0,
            target,
            at: None,
            landing: None,
            unjoined: None,
            tag: None,
            last: Overlay::default(),
            word: "",
            ask: false,
            counted: false,
            laid: Vec::new(),
            autoconnect: false,
            cycle: 0,
            proposals: Proposals::default(),
            row_rest: Vec::new(),
            suppressed: false,
            pointer: None,
            by_cursor: false,
            guides: Vec::new(),
            joinable: false,
            base: None,
            copies: Vec::new(),
            other_kind: None,
            row: 1,
            spacing: 2,
            row_due: false,
            names: Vec::new(),
        }
    }

    /// The part and its variant that the next placements take, behind a join too; `None` for a placement without a
    /// part.
    pub fn choice_mut(&mut self) -> Option<&mut PartChoice> {
        let target = match self.target {
            PlaceTarget::Join { .. } => self.base.as_mut()?,
            _ => &mut self.target,
        };
        match target {
            PlaceTarget::Part { choice, .. } => Some(choice),
            PlaceTarget::Terminal { part, .. } => part.as_mut(),
            _ => None,
        }
    }

    /// The tool laying `row` terminals with one click.
    pub fn with_row(mut self, row: u32) -> PlaceTool {
        self.row = row.max(1);
        self
    }

    /// The tool with the designations `names` for the terminals after its first, each taken by one commit in turn.
    pub fn with_names(mut self, names: Vec<String>) -> PlaceTool {
        self.names = names;
        self.names.reverse();
        self
    }

    /// The tool stepping a terminal `spacing` grid steps right of one of its strip (at least 1).
    pub fn with_spacing(mut self, spacing: u32) -> PlaceTool {
        self.spacing = spacing.max(1);
        self
    }

    /// Lays the terminals whose name `earth` takes for a PE with `shape` and the part `part`, embedding `copies`.
    pub fn set_earth(
        &mut self,
        shape: Arc<SymbolShape>,
        part: Option<PartChoice>,
        copies: Vec<Value>,
        earth: fn(&str) -> bool,
    ) {
        self.other_kind = Some(OtherKind {
            shape,
            part,
            copies,
            earth,
            on: false,
        });
        self.take_kind();
    }

    /// The kind of terminal the name of the next one asks for ([`Self::set_earth`]).
    fn take_kind(&mut self) {
        if let (
            Some(k),
            PlaceTarget::Terminal {
                designation, part, ..
            },
        ) = (&mut self.other_kind, &mut self.target)
            && (k.earth)(designation) != k.on
        {
            k.on = !k.on;
            std::mem::swap(&mut self.shape, &mut k.shape);
            std::mem::swap(part, &mut k.part);
            std::mem::swap(&mut self.copies, &mut k.copies);
            self.outline = self.shape.outline.clone().into();
        }
    }

    /// How many more terminals the last commit's row takes (0 for a single placement or when already taken); the
    /// host commits them at the same point.
    pub fn take_row_rest(&mut self) -> u32 {
        if std::mem::take(&mut self.row_due) {
            self.row - 1
        } else {
            0
        }
    }

    /// The tool with the Join chooser offered or not (the symbol's FnDef can be an auxiliary function).
    pub fn with_joinable(mut self, on: bool) -> PlaceTool {
        self.joinable = on;
        self
    }

    /// The tool with the library documents its placements embed (`device.place`'s `copies`).
    pub fn with_copies(mut self, copies: Vec<Value>) -> PlaceTool {
        self.copies = copies;
        self
    }

    /// Whether J offers the Join chooser for this symbol.
    pub fn joinable(&self) -> bool {
        self.joinable
    }

    /// Sets a join target (the Join chooser's row), keeping the target it replaces for "New device";
    /// answers the new overlay.
    pub fn join(&mut self, target: PlaceTarget, cx: &ToolCx<'_>) -> ToolOutput {
        if !matches!(self.target, PlaceTarget::Join { .. }) {
            self.base = Some(self.target.clone());
        }
        self.target = target;
        self.tag = None;
        self.transient(cx)
    }

    /// The target "New device" restores while a join is armed.
    pub fn base(&self) -> Option<&PlaceTarget> {
        self.base.as_ref()
    }

    /// The Join chooser's "New device" row: the target before the first join comes back; answers the new overlay.
    pub fn unjoin(&mut self, cx: &ToolCx<'_>) -> ToolOutput {
        if let Some(base) = self.base.take() {
            self.target = base;
        }
        self.tag = None;
        self.transient(cx)
    }

    /// A join target's slots and tag as the project has them after a commit (the next slot, or none).
    pub fn set_join_state(&mut self, new_slots: Vec<String>, new_tag: Option<String>) {
        if let PlaceTarget::Join { slots, tag, .. } = &mut self.target {
            *slots = new_slots;
            if let Some(t) = new_tag {
                *tag = t;
            }
        }
    }

    /// The tool with autoconnect on or off (the page type's, doc 06 §2.2).
    pub fn with_autoconnect(mut self, on: bool) -> PlaceTool {
        self.autoconnect = on;
        self
    }

    /// The proposals at the current point (empty while suppressed).
    pub fn proposals(&self) -> &Proposals {
        &self.proposals
    }

    /// The ghost's CPs at the insertion point `pos` (page nm) on the page of `tables`, each at its point as the page will
    /// draw it (`ip::pin_point`); `name` is the name of the terminal laid there, whose pins `1` and `2` say no
    /// conductor.
    fn ghost_cps(&self, pos: (i64, i64), tables: &PageTables, name: Option<&str>) -> Vec<GhostCp> {
        // A terminal's CPs never connect to a terminal of its own strip.
        let strip_tag = match &self.target {
            PlaceTarget::Terminal { strip_tag, .. } => Some(strip_tag.clone()),
            _ => None,
        };
        self.shape
            .cps
            .iter()
            .map(|cp| {
                let o = orient_point(self.orient, cp.at);
                GhostCp {
                    symbol_cp: cp.symbol_cp,
                    designation: cp.designation.clone(),
                    own_name: name.map(str::to_owned),
                    carries: cp.carries.clone(),
                    at: super::ip::pin_point(tables, (pos.0 + o.0, pos.1 + o.1)),
                    dir: orient_dir(self.orient, cp.dir),
                    connected: false,
                    strip_tag: strip_tag.clone(),
                    fluid: cp.fluid,
                    valve_port: cp.valve_port,
                    contact: self.shape.contact,
                    fitting: self.shape.fitting,
                }
            })
            .collect()
    }

    /// Where the terminals of the row one click lays stand with its first at `first`, each with its CPs.
    fn row_cps(&self, cx: &ToolCx<'_>, first: (i64, i64)) -> Vec<((i64, i64), Vec<GhostCp>)> {
        let names = self.row_names().map(Some).chain(std::iter::repeat_with(|| None));
        (self.row_from(cx, first).into_iter().zip(names))
            .map(|(pos, name)| (pos, self.ghost_cps(pos, &cx.page.tables, name.as_deref())))
            .collect()
    }

    /// Recomputes the proposals at the current point, and the row's other terminals with theirs; none for a terminal that
    /// moves off the point, nor for a row that starts with one (its commands send none).
    fn propose(&mut self, cx: &ToolCx<'_>) {
        self.proposals = Proposals::default();
        self.row_rest.clear();
        let Some((first, steps)) = self.landing else {
            return;
        };
        let laid = self.row_cps(cx, first);
        let connects = self.autoconnect && !self.suppressed && steps == 0;
        let mut found: Vec<((i64, i64), Proposals)> = Vec::with_capacity(laid.len());
        for (pos, cps) in laid {
            let mut these = if connects {
                proposals(
                    &cps,
                    &cx.page.tables,
                    &[],
                    super::wire::drawing_area(cx),
                    self.cycle,
                )
            } else {
                Proposals::default()
            };
            // A connection point takes the wire of the first terminal that reaches it.
            let taken = |p: &Proposal| {
                matches!(p.target, ProposalTarget::Cp { .. })
                    && found
                        .iter()
                        .flat_map(|(_, f)| f.list.iter().chain(&f.far))
                        .any(|f| f.target == p.target)
            };
            these.list.retain(|p| !taken(p));
            these.far.retain(|p| !taken(p));
            found.push((pos, these));
        }
        self.proposals = found.remove(0).1;
        self.row_rest = found;
    }

    /// The floating symbol's shape.
    pub fn shape(&self) -> &Arc<SymbolShape> {
        &self.shape
    }

    /// The armed target.
    pub fn target(&self) -> &PlaceTarget {
        &self.target
    }

    /// The orientation `0..=7`.
    pub fn orient(&self) -> u8 {
        self.orient
    }

    /// Replaces the shape of the same symbol read at a new revision; the overlay follows on the next move.
    pub fn replace_shape(&mut self, shape: Arc<SymbolShape>) {
        self.outline = shape.outline.clone().into();
        self.shape = self.with_pins(shape);
    }

    /// `shape`, another drawing of the floating function, with what arming told of its pins: the device's names for
    /// them and what they carry, which the symbol alone does not know.
    fn with_pins(&self, mut shape: Arc<SymbolShape>) -> Arc<SymbolShape> {
        for cp in &mut Arc::make_mut(&mut shape).cps {
            if let Some(was) = self.shape.cps.iter().find(|c| c.fn_cp == cp.fn_cp) {
                cp.designation.clone_from(&was.designation);
                cp.carries.clone_from(&was.carries);
            }
        }
        shape
    }

    /// Replaces the floating symbol (the next representation type, Shift+V), keeping the target, the orientation
    /// and the point; answers the new overlay.
    pub fn set_symbol(&mut self, shape: Arc<SymbolShape>, cx: &ToolCx<'_>) -> ToolOutput {
        self.outline = shape.outline.clone().into();
        self.shape = self.with_pins(shape);
        self.tag = None;
        self.hang(cx);
        self.transient(cx)
    }

    /// The target the command sends at the insertion point `pos` (page nm): a `new_device` target inside a black
    /// box joins the box's device.
    fn effective_target(&self, cx: &ToolCx<'_>, pos: (i64, i64)) -> (Value, &'static str, String) {
        match &self.target {
            PlaceTarget::NewDevice { letter } => {
                let mut best: Option<(i128, EntityRef, &ew_api::output::TableRep)> = None;
                for r in &cx.page.tables.reps {
                    let (Some(b), Some(_)) = (&r.black_box, r.device) else {
                        continue;
                    };
                    // A valve inside a valve terminal's box is a valve of its own, which the host seats on the
                    // terminal (`into`), never a function of the terminal's device.
                    if b.valve_terminal && self.shape.valve {
                        continue;
                    }
                    if !inside_polygon(pos, &b.outline) {
                        continue;
                    }
                    let a = area2(&b.outline);
                    if best.is_none_or(|(ba, bid, _)| a < ba || (a == ba && EntityRef(r.id) < bid)) {
                        best = Some((a, EntityRef(r.id), r));
                    }
                }
                match best {
                    Some((_, _, r)) => {
                        let device = r.device.unwrap_or_default();
                        let tag = cx
                            .page
                            .tables
                            .cps
                            .iter()
                            .find(|c| c.rep == r.id)
                            .and_then(|c| c.label.rsplit_once(':').map(|(t, _)| t.to_owned()))
                            .unwrap_or_else(|| strings::text(key!("place-target-box")).to_owned());
                        (
                            json!({"join_device": {"device": device.to_string(), "role": "aux"}}),
                            "join",
                            strings::format(key!("place-target-join"), &[&tag]),
                        )
                    }
                    None => (
                        json!({"new_device": {"letter": letter}}),
                        "new",
                        strings::format(key!("place-target-new"), &[letter]),
                    ),
                }
            }
            PlaceTarget::Function { function } => (
                json!({"existing_function": {"function": function}}),
                "function",
                strings::text(key!("place-target-function")).to_owned(),
            ),
            // A slot is filled before a new auxiliary function is made; a part's entry adds its part to the device
            // (doc 06 §3.3), never a bare function.
            PlaceTarget::Join { device, tag, slots } => {
                let label = strings::format(key!("place-target-join"), &[tag]);
                let (target, label) = match (slots.first(), &self.base) {
                    (Some(function), _) => (json!({"existing_function": {"function": function}}), label),
                    (
                        None,
                        Some(PlaceTarget::Part {
                            choice,
                            template,
                            letter,
                        }),
                    ) => {
                        let members = json!({"template": template, "letter": letter, "device": device});
                        (json!({"from_part": choice.target(members)}), choice.label(label))
                    }
                    (None, _) => (json!({"join_device": {"device": device, "role": "aux"}}), label),
                };
                (target, "join", label)
            }
            PlaceTarget::Part {
                choice,
                template,
                letter,
            } => (
                json!({"from_part": choice.target(json!({"template": template, "letter": letter}))}),
                "part",
                choice.new_device(),
            ),
            PlaceTarget::Terminal {
                strip,
                strip_tag,
                designation,
                part,
            } => {
                let members = json!({"strip": strip, "designation": designation});
                // A strip without a tag yet in words.
                let on = if strip_tag.contains('?') {
                    strings::text(key!("place-target-new-strip"))
                } else {
                    strip_tag
                };
                (
                    json!({"new_terminal": match part {
                        Some(part) => part.target(members),
                        None => members,
                    }}),
                    "terminal",
                    self.terminal_label(on, designation, part.as_ref()),
                )
            }
        }
    }

    /// The label of a terminal `designation` on the strip `on` ("terminal 3 on -X1031 · Blue"): the terminal first,
    /// then the strip it goes on, then the variant of its part.
    fn terminal_label(&self, on: &str, designation: &str, part: Option<&PartChoice>) -> String {
        let label = strings::format(
            key!("place-target-terminal"),
            &[on, &self.designation_label(designation)],
        );
        match part {
            Some(part) => part.label(label),
            None => label,
        }
    }

    /// The insertion point of a placement at `at`: a new terminal on a page point
    /// where a terminal of the same strip already sits moves across the terminal, [`Self::with_spacing`]'s grid steps
    /// at a time (two unless set), until the point is free: to the right of an upright terminal, down from one turned a
    /// quarter (its connection points side by side), so that a turned row stands one under the other as an upright row
    /// stands side by side, never end to end. A terminal of the same strip is
    /// told by [`is_strip_terminal`] (its connection points print `<strip>:…`; autoconnect tells it the same way); every other target, and a terminal of another strip, stays at `at`, but
    /// steps back from a pin it would stand on ([`Self::off_the_pin`]).
    fn stacked_pos(&self, cx: &ToolCx<'_>, at: (i64, i64)) -> (i64, i64) {
        let pos = self.free_pos(cx, at, &[]);
        if pos == at {
            self.off_the_pin(cx, at).unwrap_or(at)
        } else {
            pos
        }
    }

    /// Three grid steps back from `at` along `dir`, the direction of one of the ghost's pins: the shortest wire that
    /// holds its number between the poles of a part (docs/design/06-tools-algorithms.md §5.2, "Pin on pin").
    fn step_back(cx: &ToolCx<'_>, at: (i64, i64), dir: Dir) -> (i64, i64) {
        let grid = super::wire::PageGridMap::new(cx.page.tables.grid);
        let v = dir.vector();
        (
            grid.coord(grid.index(at.0) - 3 * v.0),
            grid.coord(grid.index(at.1) - 3 * v.1),
        )
    }

    /// Where the terminals of the row one click lays stand with its first at `first`: `first` alone for every other
    /// placement.
    fn row_from(&self, cx: &ToolCx<'_>, first: (i64, i64)) -> Vec<(i64, i64)> {
        let mut laid = vec![first];
        while laid.len() < self.row as usize {
            laid.push(self.free_pos(cx, first, &laid));
        }
        laid
    }

    /// The insertion point [`Self::step_back`] of `at` where a pin of the ghost, a whole row's, stands on a pin of the
    /// page, so that the line between the two has a length. The row steps back as one: `None` unless each pin that
    /// stands so gets its line there. So it stays with Alt, on a page without autoconnect, on a pin that is wired
    /// already or never joined, and without room: past the drawing area, onto a body or a wire it does not touch at
    /// `at`, or onto another pin.
    fn off_the_pin(&self, cx: &ToolCx<'_>, at: (i64, i64)) -> Option<(i64, i64)> {
        if !self.autoconnect || self.suppressed {
            return None;
        }
        let tables = &cx.page.tables;
        let here = self.row_cps(cx, at);
        let dir = here
            .iter()
            .find_map(|(_, cps)| Some(pins_met(cps, tables).first()?.0.dir))?;
        let pos = Self::step_back(cx, at, dir);
        let there = self.row_cps(cx, pos);
        let joined = here.iter().zip(&there).all(|((_, was), (_, now))| {
            let found = proposals(now, tables, &[], super::wire::drawing_area(cx), 0);
            pins_met(was, tables).iter().all(|(pin, on)| {
                found.list.iter().any(|p| {
                    p.cp.symbol_cp == pin.symbol_cp
                        && matches!(&p.target, ProposalTarget::Cp { function, idx, .. }
                            if function.0 == on.function && *idx == on.idx)
                })
            })
        });
        let inside = there.iter().all(|(pos, _)| {
            super::area::fit_on_page(cx.page, *pos, &self.outline(cx, false)).is_ok_and(|p| p == *pos)
        });
        let touched = |row: &[((i64, i64), Vec<GhostCp>)]| -> BTreeSet<Uuid> {
            (row.iter())
                .flat_map(|(pos, cps)| self.touched(cps, tables, *pos))
                .collect()
        };
        let free = there.iter().all(|(_, cps)| pins_met(cps, tables).is_empty())
            && touched(&there).is_subset(&touched(&here));
        (joined && inside && free).then_some(pos)
    }

    /// What the ghost says of its pins that stand on a pin of the page where the placement lands, a terminal by its
    /// name; `None` where none does. After [`Self::propose`].
    fn unjoined_words(&self, tables: &PageTables) -> Option<String> {
        let (first, _) = self.landing?;
        let mut names = self.row_names();
        let mut said = Vec::new();
        for pos in std::iter::once(first).chain(self.row_rest.iter().map(|(pos, _)| *pos)) {
            let name = names.next();
            let cps = self.ghost_cps(pos, tables, name.as_deref());
            for (pin, on) in pins_met(&cps, tables) {
                let on = crate::describe::pin_in_sentence(&on.label);
                said.push(match &name {
                    Some(name) => strings::format(key!("place-on-pin-terminal"), &[name, &on]),
                    None => strings::format(key!("place-on-pin"), &[&pin.designation, &on]),
                });
            }
        }
        (!said.is_empty()).then(|| strings::format(key!("place-on-pins"), &[&said.join(", ")]))
    }

    /// The designation of each terminal the click lays, the first first, as the commits give them ([`Self::commit`]);
    /// none for another target.
    fn row_names(&self) -> impl Iterator<Item = String> + '_ {
        let first = match &self.target {
            PlaceTarget::Terminal { designation, .. } => Some(self.designation_label(designation)),
            _ => None,
        };
        let mut given = self.names.iter().rev();
        std::iter::successors(first, move |name| {
            let next = given.next().cloned().or_else(|| next_designation(name));
            Some(next.unwrap_or_else(|| "?".to_owned()))
        })
    }

    /// The representations the ghost's body lies on and the wires its pins `cps` stand on, with the insertion point at
    /// `pos`.
    fn touched(&self, cps: &[GhostCp], tables: &PageTables, pos: (i64, i64)) -> BTreeSet<Uuid> {
        let b = self.shape.body;
        let (p, q) = (
            orient_point(self.orient, (b[0], b[1])),
            orient_point(self.orient, (b[2], b[3])),
        );
        let (x, y) = (
            (pos.0 + p.0.min(q.0), pos.0 + p.0.max(q.0)),
            (pos.1 + p.1.min(q.1), pos.1 + p.1.max(q.1)),
        );
        let bodies = tables
            .reps
            .iter()
            .filter(|r| x.0 < r.body[2] && r.body[0] < x.1 && y.0 < r.body[3] && r.body[1] < y.1)
            .map(|r| r.id);
        let wires = tables
            .connections
            .iter()
            .filter(|c| {
                let on = |p| {
                    dedup(&c.polyline)
                        .windows(2)
                        .any(|w| super::ip::on_segment(w[0], w[1], p))
                };
                cps.iter().any(|cp| on(cp.at))
            })
            .map(|c| c.id);
        bodies.chain(wires).collect()
    }

    /// [`Self::stacked_pos`] with the terminals at `laid` standing on the page too: the next place of a row.
    fn free_pos(&self, cx: &ToolCx<'_>, at: (i64, i64), laid: &[(i64, i64)]) -> (i64, i64) {
        let PlaceTarget::Terminal { strip_tag, .. } = &self.target else {
            return at;
        };
        let tables = &cx.page.tables;
        let taken = |p: (i64, i64)| {
            laid.contains(&p)
                || tables
                    .reps
                    .iter()
                    .any(|r| r.pos == p && is_strip_terminal(tables, r, strip_tag))
        };
        // By grid index, so that the point stays on a grid of a fractional step (QET's 10 px).
        let grid = super::wire::PageGridMap::new(tables.grid);
        let turned = self.lies_across();
        let mut pos = at;
        // Bounded by the page's representations and the row: each step passes at most one of them.
        for _ in 0..=tables.reps.len() + laid.len() {
            if !taken(pos) {
                break;
            }
            if turned {
                pos.1 = grid.coord(grid.index(pos.1) + i64::from(self.spacing));
            } else {
                pos.0 = grid.coord(grid.index(pos.0) + i64::from(self.spacing));
            }
        }
        pos
    }

    /// Whether the symbol lies across as it is turned: its span between its connection points wider than high (a terminal
    /// turned a quarter, whose row then steps down, [`Self::stacked_pos`]).
    fn lies_across(&self) -> bool {
        let pins: Vec<(i64, i64)> = self
            .shape
            .cps
            .iter()
            .map(|cp| orient_point(self.orient, cp.at))
            .collect();
        let span = |f: fn(&(i64, i64)) -> i64| {
            pins.iter().map(f).max().unwrap_or(0) - pins.iter().map(f).min().unwrap_or(0)
        };
        span(|p| p.0) > span(|p| p.1)
    }

    /// The command at the current point, with the proposals as hints unless `alt`; `None` while the tool asks for
    /// a designation.
    fn command(&self, cx: &ToolCx<'_>, alt: bool) -> Option<Box<AnyCommand>> {
        if self.ask {
            return None;
        }
        let (_, at) = self.at?;
        let pos = self.stacked_pos(cx, at);
        let (target, _, _) = self.effective_target(cx, pos);
        let mut params = json!({
            "page": cx.page.tables.page.to_string(),
            "symbol": self.shape.copy.to_string(),
            "pos": [pos.0, pos.1],
            "orient": orient2(self.orient),
            "target": target,
        });
        // The proposals belong to the ghost's points: a terminal moved along its strip connects nothing by them, one of a
        // row what its own ghost showed.
        let hints = match self.landing {
            Some((landing, _)) if !alt && pos == landing => self.proposals.hints(),
            _ => Vec::new(),
        };
        if !hints.is_empty() {
            params["connect"] = Value::Array(hints);
        }
        if !self.copies.is_empty() {
            params["copies"] = Value::Array(self.copies.clone());
        }
        Some(Box::new(AnyCommand::named::<PlaceSymbol>(params)))
    }

    /// The label text: the variant letter, the target and the predicted tag.
    fn label(&self, cx: &ToolCx<'_>, pos: (i64, i64)) -> String {
        if let Some(text) = self.tag.as_deref().and_then(|tag| self.new_strip_label(tag)) {
            return text;
        }
        let (_, _, mut target) = self.effective_target(cx, pos);
        // A terminal's target already names its strip and designation, so its predicted tag is not added.
        if let Some(tag) = self.tag.as_ref().filter(|_| !self.is_terminal()) {
            target.push(' ');
            target.push_str(tag);
        }
        self.with_turn(&target)
    }

    /// Whether the target is a terminal on a strip.
    fn is_terminal(&self) -> bool {
        matches!(self.target, PlaceTarget::Terminal { .. })
    }

    /// The overlay at the current point again, in the language now set (View ▸ Language) or with the variant now
    /// chosen, the predicted tag kept; `None` before the first point.
    pub(crate) fn relabel(&mut self, cx: &ToolCx<'_>) -> Option<ToolOutput> {
        self.at?;
        Some(self.transient(cx))
    }

    /// `target` after the turn R and M gave the ghost, which stands apart from the sentence ("Turned 90° · …"); an
    /// upright ghost's target alone. V gives the next turn or mirroring too; "Variant" names the part's variant only.
    fn with_turn(&self, target: &str) -> String {
        match self.orient {
            0 => target.to_owned(),
            o => format!("{} \u{b7} {target}", turn_words(o)),
        }
    }

    /// The whole label of a terminal for a strip without a tag yet once the preview predicts the terminal's tag `tag`:
    /// the strip by its predicted tag, "terminal 1 on -101X1 (new)", not by the words for a strip without
    /// one, and the terminal's tag not repeated; `None` for any other target.
    fn new_strip_label(&self, tag: &str) -> Option<String> {
        let PlaceTarget::Terminal {
            strip_tag,
            designation,
            part,
            ..
        } = &self.target
        else {
            return None;
        };
        if !strip_tag.contains('?') {
            return None;
        }
        let strip = tag.rsplit_once(':').map_or(tag, |(s, _)| s);
        Some(self.with_turn(&self.terminal_label(
            &strings::format(key!("place-target-strip-new"), &[strip]),
            designation,
            part.as_ref(),
        )))
    }

    /// The overlay at the current point.
    fn overlay(&self, cx: &ToolCx<'_>) -> Overlay {
        let Some((sheet, pos)) = self.at else {
            return Overlay::default();
        };
        // The ghost stands where the placement lands, a terminal moved off a terminal of its strip included.
        let (sheet, pos) = match self.landing {
            Some((landing, _)) if landing != pos => (cx.snapper.page_to_sheet(landing), landing),
            _ => (sheet, pos),
        };
        // Every terminal of the row stands there, so that the click makes what is shown.
        let row: Vec<((i64, i64), &Proposals)> = std::iter::once((pos, &self.proposals))
            .chain(self.row_rest.iter().map(|(p, found)| (*p, found)))
            .collect();
        let mut items = Vec::new();
        for (pos, _) in &row {
            items.push(OverlayItem::Paths {
                paths: Arc::clone(&self.outline),
                transform: (self.orient, *pos),
            });
            for cp in &self.shape.cps {
                let o = orient_point(self.orient, cp.at);
                items.push(OverlayItem::Marker {
                    at: cx.snapper.page_to_sheet((pos.0 + o.0, pos.1 + o.1)),
                    kind: MarkerKind::Cp,
                });
            }
        }
        items.push(OverlayItem::Label {
            at: sheet,
            text: match &self.unjoined {
                Some(pins) => format!("{} \u{b7} {pins}", self.label(cx, pos)),
                None => self.label(cx, pos),
            },
            anchor: Anchor::Beside,
        });
        items.extend(self.pin_numbers(cx, pos));
        items.extend(self.guides.iter().cloned());
        // The proposals: a dashed stub from the ghost CP to its target; a split's two stubs one grid step long.
        let step = super::wire::PageGridMap::new(cx.page.tables.grid).step();
        let stub = |at: (i64, i64), dir: ew_api::geometry::Dir| {
            let v = dir.vector();
            OverlayItem::Line {
                a: cx.snapper.page_to_sheet(at),
                b: cx.snapper.page_to_sheet((at.0 + v.0 * step, at.1 + v.1 * step)),
                style: Style::dashed(Token::Ghost),
            }
        };
        for (pos, p) in (row.iter()).flat_map(|(pos, found)| found.list.iter().map(move |p| (*pos, p))) {
            match &p.target {
                // A pole partner's stub follows its route.
                ProposalTarget::Cp { .. } if !p.route.is_empty() => items.push(OverlayItem::Polyline {
                    points: p.route.iter().map(|q| cx.snapper.page_to_sheet(*q)).collect(),
                    style: Style::dashed(Token::Ghost),
                }),
                ProposalTarget::Cp { at, .. } => items.push(OverlayItem::Line {
                    a: cx.snapper.page_to_sheet(p.cp.at),
                    b: cx.snapper.page_to_sheet(*at),
                    style: Style::dashed(Token::Ghost),
                }),
                ProposalTarget::Split { other, .. } => {
                    items.push(stub(p.cp.at, p.cp.dir));
                    if let Some(o) = self
                        .ghost_cps(pos, &cx.page.tables, None)
                        .iter()
                        .find(|c| c.symbol_cp == other.0)
                    {
                        items.push(stub(o.at, o.dir));
                    }
                }
            }
            // At a wired terminal's clamp the stub lands on, its letter and side (doc 08 §6.3); an unwired terminal
            // turns to the wire, which its toast says.
            if let ProposalTarget::Cp {
                function, idx, at, ..
            } = &p.target
                && let Some(chip) = clamp_chip(&cx.page.tables, function.0, *idx)
            {
                items.push(OverlayItem::Label {
                    at: cx.snapper.page_to_sheet(*at),
                    text: chip,
                    anchor: Anchor::Beside,
                });
            }
        }
        Overlay::new(items)
    }

    fn transient(&mut self, cx: &ToolCx<'_>) -> ToolOutput {
        let grid = super::wire::PageGridMap::new(cx.page.tables.grid);
        self.landing = self.at.map(|(_, at)| {
            // To the right of an upright terminal, down from one that lies across.
            let free = self.free_pos(cx, at, &[]);
            let steps = grid.index(free.0) - grid.index(at.0) + grid.index(free.1) - grid.index(at.1);
            (self.stacked_pos(cx, at), steps)
        });
        self.propose(cx);
        self.unjoined = self.unjoined_words(&cx.page.tables);
        let o = self.overlay(cx);
        if let Some((_, pos)) = self.at {
            self.word = self.effective_target(cx, pos).1;
        }
        self.last = o.clone();
        ToolOutput::Transient(o)
    }

    fn moved(&mut self, at: (i64, i64), alt: bool, cx: &ToolCx<'_>) -> ToolOutput {
        let before = self.at;
        self.pointer = Some(at);
        self.suppressed = alt;
        self.hang(cx);
        if self.at != before {
            self.tag = None;
            self.cycle = 0;
        }
        self.transient(cx)
    }

    /// The number of each pin beyond its end with the insertion point at `pos`, so that a turned symbol shows which pin
    /// lands where. None at a terminal: its first wire says which way it stands (doc 08 §6.3).
    fn pin_numbers<'a>(
        &'a self,
        cx: &'a ToolCx<'_>,
        pos: (i64, i64),
    ) -> impl Iterator<Item = OverlayItem> + 'a {
        const TOWARDS: i64 = 1_000_000;
        let pins = if self.is_terminal() {
            &[][..]
        } else {
            &self.shape.cps[..]
        };
        pins.iter()
            .filter(|cp| !cp.designation.is_empty())
            .map(move |cp| {
                let o = orient_point(self.orient, cp.at);
                let at = (pos.0 + o.0, pos.1 + o.1);
                let (dx, dy) = orient_dir(self.orient, cp.dir).vector();
                OverlayItem::Label {
                    at: cx.snapper.page_to_sheet(at),
                    text: cp.designation.clone(),
                    anchor: Anchor::Beyond {
                        towards: cx
                            .snapper
                            .page_to_sheet((at.0 + dx * TOWARDS, at.1 + dy * TOWARDS)),
                    },
                }
            })
    }

    /// How far (whole grid steps) the insertion point stands from the pointer. The pointer holds a symbol at its insertion
    /// point where the line of one of its connection points runs through it (a coil, a terminal), so that the point lands
    /// on the wire it is clicked on; else by its middle, as it is turned (a regulator, whose insertion point is a corner of
    /// the square it is drawn in). Zero at the keyboard cursor, which names the insertion point itself, and over a valve
    /// terminal's box, where the insertion point decides the cell a valve takes (doc 11 §3.2).
    fn held_off(&self, cx: &ToolCx<'_>) -> (i64, i64) {
        let on_a_line = (self.shape.cps.iter()).any(|cp| match cp.dir {
            Dir::Up | Dir::Down => cp.at.0 == 0,
            Dir::Left | Dir::Right => cp.at.1 == 0,
        });
        let in_terminal = self.pointer.is_some_and(|p| {
            let p = cx.snapper.sheet_to_page(p);
            (cx.page.tables.reps.iter())
                .filter_map(|r| r.black_box.as_ref())
                .any(|b| b.valve_terminal && inside_polygon(p, &b.outline))
        });
        if self.by_cursor || on_a_line || in_terminal {
            return (0, 0);
        }
        let b = self.shape.body;
        let (mut lo, mut hi) = ((b[0].min(b[2]), b[1].min(b[3])), (b[0].max(b[2]), b[1].max(b[3])));
        for cp in &self.shape.cps {
            lo = (lo.0.min(cp.at.0), lo.1.min(cp.at.1));
            hi = (hi.0.max(cp.at.0), hi.1.max(cp.at.1));
        }
        let grid = super::wire::PageGridMap::new(cx.page.tables.grid);
        let middle = (grid.index(lo.0.midpoint(hi.0)), grid.index(lo.1.midpoint(hi.1)));
        let turned = orient_point(self.orient, middle);
        (-turned.0, -turned.1)
    }

    /// Sets the insertion point from the last move: the grid point nearest to the pointer, moved by
    /// [`Self::held_off`], or with a guide its neighbour (docs/design/06a-drafting.md §6), and the guides there; without
    /// guides while Alt is held.
    fn hang(&mut self, cx: &ToolCx<'_>) {
        let Some(at) = self.pointer else { return };
        let mut s = cx.snapper.snap_grid(at);
        let off = self.held_off(cx);
        s.grid_index = (s.grid_index.0 + off.0, s.grid_index.1 + off.1);
        let part = (!self.suppressed).then(|| {
            let b = self.shape.body;
            let (p, q) = (
                orient_point(self.orient, (b[0], b[1])),
                orient_point(self.orient, (b[2], b[3])),
            );
            let body = [p.0.min(q.0), p.1.min(q.1), p.0.max(q.0), p.1.max(q.1)];
            let pins = self
                .shape
                .cps
                .iter()
                .map(|cp| (orient_point(self.orient, cp.at), orient_dir(self.orient, cp.dir)));
            super::guides::hanging(cx, s.grid_index, body, pins)
        });
        let (nudge, guides) = match part {
            Some(part) => {
                let (at, off) = (
                    cx.snapper.sheet_to_page(at),
                    (cx.snapper.page_of_index(off.0), cx.snapper.page_of_index(off.1)),
                );
                super::guides::guide(
                    cx,
                    &part,
                    (at.0.saturating_add(off.0), at.1.saturating_add(off.1)),
                )
            }
            None => ((0, 0), Vec::new()),
        };
        let k = (s.grid_index.0 + nudge.0, s.grid_index.1 + nudge.1);
        let sn = cx.snapper;
        // Inside the page's drawing area by whole grid steps, as a box placed by one click ([`super::area::fit_on_page`]),
        // with the whole row one click lays; a row larger than the area with its first terminal, and the click refuses it.
        let grid = super::wire::PageGridMap::new(cx.page.tables.grid);
        let pos = (sn.page_of_index(k.0), sn.page_of_index(k.1));
        let fitted = super::area::fit_on_page(cx.page, pos, &self.outline(cx, true))
            .or_else(|_| super::area::fit_on_page(cx.page, pos, &self.outline(cx, false)));
        let k = match fitted {
            Ok(inside) => (
                k.0 + grid.index(inside.0) - grid.index(pos.0),
                k.1 + grid.index(inside.1) - grid.index(pos.1),
            ),
            Err(_) => k,
        };
        self.at = Some((
            (sn.sheet_of_index(k.0, 0), sn.sheet_of_index(k.1, 1)),
            (sn.page_of_index(k.0), sn.page_of_index(k.1)),
        ));
        self.guides = guides;
    }

    /// The floating symbol as it is turned, relative to its insertion point (page nm): its body's corners and its
    /// connection points, what stands inside the page's drawing area; with `row`, at every place the row one click lays
    /// steps to as well ([`Self::with_row`], [`Self::stacked_pos`]), so that the whole row stands inside.
    fn outline(&self, cx: &ToolCx<'_>, row: bool) -> Vec<(i64, i64)> {
        let b = self.shape.body;
        let one: Vec<(i64, i64)> = [(b[0], b[1]), (b[2], b[1]), (b[2], b[3]), (b[0], b[3])]
            .into_iter()
            .chain(self.shape.cps.iter().map(|cp| cp.at))
            .map(|p| orient_point(self.orient, p))
            .collect();
        let count = if row { i64::from(self.row) } else { 1 };
        let step = super::wire::PageGridMap::new(cx.page.tables.grid).step() * i64::from(self.spacing);
        let across = self.lies_across();
        (0..count)
            .flat_map(|i| {
                one.iter().map(move |&(x, y)| {
                    if across {
                        (x, y + i * step)
                    } else {
                        (x + i * step, y)
                    }
                })
            })
            .collect()
    }

    fn turn(&mut self, rotate: u8, mirror: bool, cx: &ToolCx<'_>) -> ToolOutput {
        self.orient = orient_then(self.orient, rotate, mirror);
        self.tag = None;
        self.cycle = 0;
        self.hang(cx);
        self.transient(cx)
    }

    /// Whether a placement at `pos` lands exactly on an identical representation of the page: the same symbol copy,
    /// insertion point and orientation (a quick double click with Place). One grid step away is not.
    fn lands_on_twin(&self, cx: &ToolCx<'_>, pos: (i64, i64)) -> bool {
        let orient = self.orient % 8;
        cx.page
            .tables
            .reps
            .iter()
            .any(|r| r.symbol == self.shape.copy && r.pos == pos && r.orient == orient)
    }

    /// Whether the placement at the current point would land on an identical twin, one that stepped back from the pin
    /// this one points at, and so got its line there, included ([`Self::off_the_pin`]: a quick double click). A terminal never does:
    /// one of the same strip moves along it ([`Self::stacked_pos`]), and one of another strip may share the point.
    fn on_twin(&self, cx: &ToolCx<'_>) -> bool {
        !self.ask
            && !matches!(self.target, PlaceTarget::Terminal { .. })
            && self.at.is_some_and(|(_, at)| {
                let tables = &cx.page.tables;
                self.lands_on_twin(cx, self.stacked_pos(cx, at))
                    || self.ghost_cps(at, tables, None).iter().any(|c| {
                        tables.cps.iter().any(|q| q.at == c.at && q.taken)
                            && self.lands_on_twin(cx, Self::step_back(cx, at, c.dir))
                    })
            })
    }

    /// Whether a CP of the placement at the current point lies strictly inside a wire segment the scene's clamp drew
    /// along the sheet's edge.
    fn on_off_sheet(&self, cx: &ToolCx<'_>) -> bool {
        self.at.is_some_and(|(_, at)| {
            on_off_sheet_segment(
                &self.ghost_cps(self.stacked_pos(cx, at), &cx.page.tables, None),
                &cx.page.tables,
            )
        })
    }

    fn commit(&mut self, cx: &ToolCx<'_>, alt: bool) -> ToolOutput {
        // Refused in words (doc 16a, a refusal leaves the model unchanged), never a stacked twin.
        if self.on_twin(cx) {
            return ToolOutput::Refused(key!("reason-place-stacked"));
        }
        // Never with a CP strictly inside a stretch the scene drew along the sheet's edge, where
        // the wire does not run (normaliser 7 would not split it there).
        if self.on_off_sheet(cx) {
            return ToolOutput::Refused(key!("reason-place-wire-off-sheet"));
        }
        // The insertion point stands inside the drawing area ([`Self::hang`]); a row larger than the area (every terminal
        // the click lays from there counted), a terminal stepped along its strip past the area's edge and a symbol larger
        // than the area are refused in words.
        if let Some((_, at)) = self.at {
            if let Err(refused) = super::area::fit_on_page(cx.page, at, &self.outline(cx, true)) {
                return refused;
            }
            let pos = self.stacked_pos(cx, at);
            match super::area::fit_on_page(cx.page, pos, &self.outline(cx, false)) {
                Err(refused) => return refused,
                Ok(inside) if inside != pos => return super::area::outside_area(),
                Ok(_) => {}
            }
        }
        // The next terminal of a row: its own point and its own proposals are the ghost's now, for its command and for
        // what the placement's toast says.
        if let Some((_, at)) = self.at {
            let pos = self.stacked_pos(cx, at);
            if let Some(i) = self.row_rest.iter().position(|(p, _)| *p == pos) {
                let (landing, found) = self.row_rest.swap_remove(i);
                self.proposals = found;
                self.landing = Some((landing, self.landing.map_or(0, |(_, steps)| steps)));
            }
        }
        let Some(cmd) = self.command(cx, alt || self.suppressed) else {
            return ToolOutput::None;
        };
        // A row that stepped back from a pin goes on from there: its first terminal's pin is wired once it stands.
        if self.row > 1
            && let (Some((_, at)), Some((landing, 0))) = (self.at, self.landing)
            && landing != at
        {
            self.at = Some((cx.snapper.page_to_sheet(landing), landing));
        }
        self.tag = None;
        ToolOutput::Commit(cmd)
    }

    /// The label of the designation (`?` while the tool asks for the next one).
    fn designation_label(&self, d: &str) -> String {
        if self.ask { "?".to_owned() } else { d.to_owned() }
    }

    /// The tag of the strip of a `new_terminal` target, as the page prints it now.
    pub fn set_strip_tag(&mut self, tag: String) {
        if let PlaceTarget::Terminal { strip_tag, .. } = &mut self.target {
            *strip_tag = tag;
        }
    }

    /// Whether a commit counted the designation on since the last call: the host then reads once whether the strip
    /// holds that number, never over a designation the user gave.
    pub fn take_counted(&mut self) -> bool {
        std::mem::take(&mut self.counted)
    }

    /// The first name this tool laid that the strip, whose names are `held`, has no longer: the one an Undo freed, which
    /// a person may have typed (3 on a strip 1, 2, 20).
    pub fn take_freed(&mut self, held: &BTreeSet<String>) -> Option<String> {
        let i = self.laid.iter().position(|n| !held.contains(n))?;
        self.laid.drain(i..).next()
    }

    /// The designation of a `new_terminal` target, as the catalogue proposes it after an Undo or a Redo: the tool stops asking for one.
    pub fn set_designation(&mut self, next: String) {
        if let PlaceTarget::Terminal { designation, .. } = &mut self.target {
            *designation = next;
            self.ask = false;
            self.tag = None;
        }
    }

    /// Whether a `new_terminal` target waits for the next designation (after a commit with a designation that
    /// does not end in decimal digits the next commit asks again; Terminal…'s form, `text.input` or a new `place.pick`
    /// gives it).
    pub fn needs_designation(&self) -> bool {
        self.ask
    }
}

impl Tool for PlaceTool {
    fn name(&self) -> &'static str {
        "place"
    }

    fn state(&self) -> &'static str {
        "floating"
    }

    fn takes_next_proposal(&self) -> bool {
        !self.proposals.list.is_empty() || !self.proposals.far.is_empty()
    }

    fn on_event(&mut self, ev: &CanvasEvent, cx: &ToolCx<'_>) -> ToolOutput {
        match ev {
            CanvasEvent::PointerMove { at, mods } => {
                self.by_cursor = false;
                self.moved(*at, mods.alt, cx)
            }
            CanvasEvent::CursorMove { at } => {
                self.by_cursor = true;
                self.moved(*at, false, cx)
            }
            CanvasEvent::Key(ToolKey::RotateCw) => self.turn(1, false, cx),
            CanvasEvent::Key(ToolKey::RotateCcw) => self.turn(3, false, cx),
            CanvasEvent::Key(ToolKey::MirrorX) => self.turn(0, true, cx),
            CanvasEvent::Key(ToolKey::MirrorY) => self.turn(2, true, cx),
            CanvasEvent::Key(ToolKey::NextVariant) => {
                self.orient = (self.orient + 1) % 8;
                self.tag = None;
                self.cycle = 0;
                self.hang(cx);
                self.transient(cx)
            }
            CanvasEvent::Key(ToolKey::NextProposal) => {
                self.cycle = self.cycle.wrapping_add(1);
                self.tag = None;
                self.transient(cx)
            }
            // No preview of a stacked twin or of a drop on an off-sheet stretch, which a commit
            // refuses.
            CanvasEvent::Dwell { ms } if *ms >= super::PREVIEW_DWELL_MS => match self.command(cx, false) {
                Some(_) if self.on_twin(cx) || self.on_off_sheet(cx) => ToolOutput::None,
                Some(cmd) => ToolOutput::Preview(cmd),
                None => ToolOutput::None,
            },
            CanvasEvent::Press {
                at,
                button: Button::Primary,
                mods,
            } => {
                let _ = self.moved(*at, mods.alt, cx);
                self.commit(cx, mods.alt)
            }
            CanvasEvent::Activate => self.commit(cx, false),
            CanvasEvent::Text(text) => match &mut self.target {
                PlaceTarget::Terminal { designation, .. } if !text.trim().is_empty() => {
                    *designation = text.trim().to_owned();
                    self.ask = false;
                    self.transient(cx)
                }
                _ => ToolOutput::None,
            },
            _ => ToolOutput::None,
        }
    }

    fn follows(&self, cmd: &dyn super::DynCommand) -> super::Follows {
        super::Follows {
            // A terminal moved off a terminal of its strip, said again by the placement's toast.
            placed: (cmd.name() == PlaceSymbol::NAME).then(|| super::Placement {
                moved: self.proposal_note(),
                autoconnect: true,
            }),
            // The coil of a contact drawn already gives its device the tag of its own page.
            retag: true,
            // What a placement made is the selection, replacing it; the tool stays armed.
            select_placed: true,
            ..super::Follows::default()
        }
    }

    fn on_commit(&mut self, done: bool) {
        // The designation advances only after the host committed: a refused commit keeps it.
        if !done {
            return;
        }
        if let PlaceTarget::Terminal { designation, .. } = &mut self.target {
            self.row_due = true;
            self.laid.push(designation.clone());
            if let Some(name) = self.names.pop() {
                *designation = name;
                self.take_kind();
                return;
            }
            match next_designation(designation) {
                Some(next) => {
                    *designation = next;
                    self.counted = true;
                }
                None => self.ask = true,
            }
        }
    }

    fn status_hint(&self) -> super::Hint {
        if self.proposals.list.is_empty() {
            super::Hint::new(
                key!("hint-place"),
                &[
                    super::ENTER,
                    "tool.rotate_cw",
                    "tool.mirror_x",
                    "tool.mirror_y",
                    "tool.next_variant",
                    super::ESCAPE,
                ],
            )
        } else {
            // The proposals connect on commit unless Alt is held.
            super::Hint::new(
                key!("hint-place-proposals"),
                &[
                    super::ENTER,
                    "canvas.activate_alt",
                    "tool.next_proposal",
                    super::ESCAPE,
                ],
            )
        }
    }

    /// A terminal that moves off a terminal of its strip standing on the click point says
    /// so, for the placement's toast.
    fn proposal_note(&self) -> Option<String> {
        let (PlaceTarget::Terminal { strip_tag, .. }, Some((_, steps @ 1..))) = (&self.target, self.landing)
        else {
            return None;
        };
        let words = if self.lies_across() {
            key!("toast-placed-moved-down")
        } else {
            key!("toast-placed-moved")
        };
        Some(strings::format(words, &[strip_tag, &steps.to_string()]))
    }

    fn ghost(&self) -> Option<Ghost> {
        let strip = match &self.target {
            PlaceTarget::Terminal {
                strip_tag,
                designation,
                ..
            } => Some(format!("{strip_tag}:{}", self.designation_label(designation))),
            _ => None,
        };
        let (target, letter) = match &self.target {
            PlaceTarget::NewDevice { letter } => {
                let word = if self.word == "join" { "join" } else { "new" };
                (word, Some(letter.clone()))
            }
            PlaceTarget::Function { .. } => ("function", None),
            PlaceTarget::Join { .. } => ("join", None),
            PlaceTarget::Part { letter, .. } => ("part", Some(letter.clone())),
            PlaceTarget::Terminal { .. } => ("terminal", None),
        };
        Some(Ghost::Place {
            symbol: self.shape.key.clone(),
            variant: variant_letter(self.orient),
            rep_type: self.shape.rep_type.clone(),
            at_nm: self.landing.map(|(p, _)| p).or(self.at.map(|(_, p)| p)),
            target,
            letter,
            strip,
            // A join names the device it joins until a preview predicts a tag.
            tag: self.tag.clone().or_else(|| match &self.target {
                PlaceTarget::Join { tag, .. } => Some(tag.clone()),
                _ => None,
            }),
            hints: self.proposals.list.len(),
            proposals: self.proposals.lines(),
            far: self
                .proposals
                .far
                .iter()
                .filter_map(|p| match &p.target {
                    super::autoconnect::ProposalTarget::Cp {
                        function, idx, label, ..
                    } => Some((p.cp.at, label.clone(), function.0, *idx)),
                    super::autoconnect::ProposalTarget::Split { .. } => None,
                })
                .collect(),
            joinable: self.joinable,
        })
    }

    fn on_preview(&mut self, info: &PreviewInfo) -> Option<Overlay> {
        if !info.ok {
            return None;
        }
        let tag = info
            .tags
            .iter()
            .find(|(before, _)| before.is_empty())
            .or_else(|| info.tags.first())
            .map(|(_, after)| after.clone())?;
        // The label of the last overlay gains the tag (the overlay is otherwise what the last move drew). A label that
        // already ends with the tag of an earlier preview at this point, or with this one, gets it once (one
        // label per tag).
        let mut o = self.last.clone();
        let whole = self.new_strip_label(&tag);
        // The ghost's own label is the first; the others name the clamps a stub of a terminal lands on.
        let own = (o.items.iter_mut()).find(|i| matches!(i, OverlayItem::Label { .. }));
        if let Some(OverlayItem::Label { text, .. }) = own {
            if let Some(whole) = &whole {
                text.clone_from(whole);
            } else if !self.is_terminal() && !matches!(self.target, PlaceTarget::Join { .. }) {
                // A terminal's label names its tag already.
                for known in self.tag.iter().chain(std::iter::once(&tag)) {
                    while let Some(n) = text
                        .strip_suffix(known.as_str())
                        .and_then(|t| t.strip_suffix(' '))
                        .map(str::len)
                    {
                        text.truncate(n);
                    }
                }
                text.push(' ');
                text.push_str(&tag);
            }
        }
        self.tag = Some(tag);
        self.last = o.clone();
        Some(o)
    }

    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
}

/// The chip at a terminal's clamp a proposal or the Wire tool's end under the pointer lands on (doc 08 §6.3): "b · field
/// side", its letter and its side; `None` for a CP without a side or a letter, and for a terminal with no wire yet on
/// any of its levels (it turns to its first wire).
pub(super) fn clamp_chip(tables: &PageTables, function: ew_api::output::Uuid, idx: u16) -> Option<String> {
    let cp = tables
        .cps
        .iter()
        .find(|c| c.function == function && c.idx == idx)?;
    let side = cp.side?;
    if !cp.wired {
        return None;
    }
    let (_, letter) = cp.label.rsplit_once('/')?;
    Some(strings::format(key!("chip-clamp-side"), &[letter, side]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_point_in_polygon_test_is_even_odd_with_the_boundary_inside() {
        let square = [(0, 0), (10, 0), (10, 10), (0, 10)];
        assert!(inside_polygon((5, 5), &square));
        assert!(inside_polygon((0, 5), &square), "on an edge");
        assert!(inside_polygon((10, 10), &square), "a vertex");
        assert!(!inside_polygon((11, 5), &square));
        assert!(!inside_polygon((5, -1), &square));
        // A concave L.
        let l = [(0, 0), (10, 0), (10, 4), (4, 4), (4, 10), (0, 10)];
        assert!(inside_polygon((2, 8), &l));
        assert!(!inside_polygon((8, 8), &l));
        assert_eq!(area2(&square), 200);
    }

    #[test]
    fn decimal_designations_advance() {
        assert_eq!(next_designation("9").as_deref(), Some("10"));
        assert_eq!(next_designation("L1").as_deref(), Some("L2"));
        assert_eq!(next_designation("1.9").as_deref(), Some("1.10"));
        assert_eq!(next_designation("X01").as_deref(), Some("X02"));
        assert_eq!(next_designation("X09").as_deref(), Some("X10"));
        assert_eq!(next_designation("PE"), None);
        assert_eq!(next_designation(""), None);
    }
}
