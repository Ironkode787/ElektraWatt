// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Select tool (`select`; doc 06 §4.3).
//!
//! A press is classified by the pick in this order: a link; a segment of a **selected** connection
//! that is neither its first nor its last segment; a **movable** entity (a representation, a page
//! item or a structure box); any other entity (a connection, a junction); empty canvas.
//!
//! | State | Event (condition) | Next | Output |
//! |---|---|---|---|
//! | idle | press on a link | idle | `Follow` on release within 3 points; a cross-reference beside a symbol drags as its other texts do (`text_under`) |
//! | idle | press on a segment of a selected connection (not its first or last) | dragging (segment) | `None` |
//! | dragging (segment) | move | dragging (segment) | `Transient`: the route with the segment moved perpendicular to itself in grid steps, its neighbours stretched, the readout |
//! | dragging (segment) | `Dwell { ms ≥ 80 }` | dragging (segment) | `Preview(connection.route)` when moved |
//! | dragging (segment) | release | idle | `Commit(connection.route {connection, route})` when moved, else `Select` (as a click on the connection) |
//! | idle | press on a movable entity | pressed (movable) | `None` |
//! | idle | press on another entity | pressed (other) | `None` |
//! | idle | press on empty canvas | rubber-band | `Transient` (the band) |
//! | pressed (either) | release within 3 points | idle | `Select`: replace with the entity; Shift adds; Ctrl toggles |
//! | pressed (movable) | move beyond 3 points | dragging | `Transient`: the ghost of the moved entities' rectangles offset by the step displacement, rubber bands and the readout; the moved set is the selection's movable entities when the pressed entity is selected, else the pressed entity alone, each with the other boxes of its device's interfaces on a bus page |
//! | pressed (other) | move beyond 3 points | rubber-band | `Transient` |
//! | rubber-band | move | rubber-band | `Transient`: solid while the drag goes right (encloses), dashed left (touches) |
//! | rubber-band | release | idle | `Select`: left to right the entities whose drawing lies inside the band (their texts left out), right to left those that touch it; Shift adds |
//! | dragging | move | dragging | `Transient`; steps `k = round(page displacement × den / num)` per axis; one symbol moved shows its guides and takes a guide's line within three quarters of a step of it, unless Alt is held (docs/design/06a-drafting.md §6) |
//! | dragging | `Dwell { ms ≥ 80 }` | dragging | `Preview(rep.move {reps, items, steps})` when the steps are not zero |
//! | dragging | release | idle | `Commit(rep.move {reps, items, steps})` when the steps are not zero, else `Select` (as a click) |
//! | dragging or moving | `Escape` | idle | `Cancel` |
//! | idle with movable entities selected | [`SelectTool::start_move`] (M) | moving | `Transient`; the host puts the grid cursor on the primary entity's anchor first |
//! | moving | `CursorMove` | moving | steps = the cursor's grid displacement since M; `Transient` |
//! | moving | `Dwell`, `Activate` | moving, idle | as dragging: `Preview`, `Commit` (zero steps: `Cancel`) |
//! | idle with representations selected | `Key(RotateCw, RotateCcw, MirrorX, MirrorY, NextVariant)` | idle | `Commit(rep.transform …)` (V on exactly one) |
//! | any | `Activate` | idle | as a press and release at the grid cursor |
//! | any | `Escape` | idle | `Cancel`, or `None` from idle |
//!
//! With exactly one black box selected, a press within 4 points of one of its grips (a
//! vertex first, then a box CP, then an edge's midpoint) drags it (`dragging`): a move shows the reshaped outline, a
//! dwell previews and a release after a move commits `box.reshape` (a grip without `cps`, so the CPs re-project; a
//! CP with `cps`, the CP at the grid point of the outline nearest to the pointer); a release without a move is a
//! click on the box; Escape cancels.
//!
//! Connections and junctions in a selection are never moved by themselves (a junction goes with a circuit moved whole:
//! `moved_junctions` of [`super::move_keys`]); the movable entities are representations, page items and
//! structure boxes. Picking uses the entity rectangles (an entity may have several: it lies inside a band
//! when all do, and touches it when one does) plus the exact segment distance of connections and structure-box
//! outlines. A release on empty canvas within 3 points clears the selection (Shift keeps it).
//!
//! The pick is the first of the pick stack ([`super::pick_stack`]): a
//! wire's drawn line goes before the representation rectangle the press is in when it is strictly nearer than that
//! rectangle's centre. A press there that becomes a drag still moves the representation. A plain click repeated within
//! 3 points of the last plain click's press, on the same page and revision, while the selection is still exactly what
//! that click selected, selects the next entity of the pick stack, the last wrapping to the first; this also holds for
//! the click that a press on a selected connection's segment becomes, and for `Activate`. Shift and Ctrl clicks never
//! walk, and any other release ends the walk.
//!
//! *As built (2026-11-07).* The rule has one
//! exception: a press on a symbol's **body**, the middle half of one of its representation's rectangles each way,
//! picks the symbol before a wire under it even when the wire's line is nearer than the rectangle's centre; a repeated
//! click walks on to the wire. Nearer the rectangle's outline, where wires meet the pins, the nearer of the wire and
//! the centre goes first as before ([`super::pick_stack`]).

use crate::key;
use crate::pointer::{CLICK_SLOP_PT, GRIP_PT};
use crate::strings::Key;
use ew_api::AnyCommand;
use ew_api::commands::{Command as _, KindName, MoveReps, TransformReps};
use ew_api::output::Id;
use ew_dl::{Destination, EntityRef};
use ew_units::{Angle2, Nm, Pt2, Rect};

use super::black_box;
use super::move_keys::{move_command, move_overlay, moved_set, readout, release_command, steps_between};
use super::route_edit::{RoutePart, moved_part, part_at, part_overlay, part_steps, route_command};
use super::transform::{selected_movable, selected_reps, transform_command};
use super::wire::PageGridMap;
use super::{
    Button, CanvasEvent, DynCommand, EntityKind, Ghost, Mods, Overlay, OverlayItem, SelectionChange, Style,
    Token, Tool, ToolCx, ToolKey, ToolOutput, entity_kind, rect_of,
};
use ew_api::commands::EditCarrier;
use ew_api::commands::EditFeature;
use ew_api::commands::MoveLayoutLabel;
use ew_api::commands::SetFields;
use ew_api::commands::SetRepText;
use ew_api::commands::ShiftThings;

/// The Select tool's state.
#[derive(Clone, PartialEq, Eq, Debug)]
enum State {
    Idle,
    /// A press on a link, followed on a release within 3 points.
    Link {
        dest: Destination,
        at: (i64, i64),
    },
    /// A press on an entity.
    Pressed {
        entity: EntityRef,
        at: (i64, i64),
        mods: Mods,
        /// The entity a drag from here moves: the pressed entity when it is movable, the representation whose
        /// rectangle the press is in when a wire's line took the press, else none (a drag is a band).
        drag: Option<EntityRef>,
    },
    /// A rubber band from `from` to `to`.
    Band {
        from: (i64, i64),
        to: (i64, i64),
        mods: Mods,
    },
    /// A drag of movable entities by grid steps.
    Dragging {
        pressed: EntityRef,
        mods: Mods,
        moved: Vec<EntityRef>,
        from: (i64, i64),
        steps: (i64, i64),
        readout: String,
    },
    /// A drag of a segment or a bend of a selected connection.
    Segment {
        connection: EntityRef,
        mods: Mods,
        /// The connection's deduplicated polyline and the dragged part of it.
        line: Vec<(i64, i64)>,
        part: RoutePart,
        from: (i64, i64),
        steps: (i64, i64),
    },
    /// A drag of a grip of the selected black box: `to` the grid point it is at; `held` while it stands where the box's
    /// pins stop it, short of the pointer.
    Grip {
        rep: EntityRef,
        grip: usize,
        to: Option<(i64, i64)>,
        held: bool,
    },
    /// A drag of a CP of the selected black box along its outline.
    BoxCp {
        rep: EntityRef,
        idx: u16,
        to: Option<((i64, i64), ew_api::geometry::Dir)>,
    },
    /// The keyboard move (M): the grid cursor's displacement since entry.
    Moving {
        moved: Vec<EntityRef>,
        from: (i64, i64),
        steps: (i64, i64),
        readout: String,
    },
}

/// The Select tool.
#[derive(Clone, Debug)]
pub struct SelectTool {
    state: State,
    /// The grid cursor as the last `CursorMove` placed it.
    cursor: Option<(i64, i64)>,
    /// The selection's generation and the page's revision when a drag or the keyboard move began: a change of
    /// either makes the pending move stale.
    origin: (u64, u64),
    /// The autoconnect proposals of the moved CPs at the current steps, as the describe text names them.
    proposals: Vec<(String, Option<String>)>,
    /// Whether the move connects them on release (the session's connect on move, as the drag saw it).
    connect: bool,
    /// The last plain click and what it selected, for the repeated click that walks the pick stack.
    last: Option<LastClick>,
    /// A press on a placement or a carrier of a panel page, and the placement's drag once it moves.
    panel: Option<PanelPress>,
    /// A press on a text of the one selected symbol, and its drag once it moves.
    text: Option<TextPress>,
    /// The connection point under the pointer while idle, sheet point: its ring is on show.
    cp_hover: Option<(i64, i64)>,
}

/// The connection point within [`crate::pointer::CP_SNAP_PT`] screen points of the sheet point `at` (the Wire tool's reach,
/// at every zoom), the nearest first, as a sheet point; none on a panel page.
fn cp_near(cx: &ToolCx<'_>, at: (i64, i64)) -> Option<(i64, i64)> {
    if cx.page.panel.is_some() {
        return None;
    }
    let reach = cx.reach_nm(crate::pointer::CP_SNAP_PT);
    cx.page
        .tables
        .cps
        .iter()
        .map(|cp| cx.snapper.page_to_sheet(cp.at))
        .map(|p| (super::dist2(p, at), p))
        .filter(|(d, _)| *d <= reach * reach)
        .min_by_key(|(d, p)| (*d, *p))
        .map(|(_, p)| p)
}

/// The grid steps of a drag of `moved` from the sheet point `from` to `at`: the pointer's displacement in whole steps,
/// and with one symbol moved and Alt not held its guides (docs/design/06a-drafting.md §6), which may nudge it one
/// step more onto a guide's line; with their overlay.
fn drag_steps(
    cx: &ToolCx<'_>,
    moved: &[EntityRef],
    from: (i64, i64),
    at: (i64, i64),
    alt: bool,
) -> ((i64, i64), Vec<OverlayItem>) {
    let steps = steps_between(cx, from, at);
    let mut reps = cx
        .page
        .tables
        .reps
        .iter()
        .filter(|r| moved.contains(&EntityRef(r.id)));
    let (Some(rep), None, false) = (reps.next(), reps.next(), alt) else {
        return (steps, Vec::new());
    };
    let Some(mut part) = cx.page.draft.parts.iter().find(|p| p.id.0 == rep.id).cloned() else {
        return (steps, Vec::new());
    };
    part.at = part.at.plus(super::guides::steps(steps));
    let (a, b) = (cx.snapper.sheet_to_page(from), cx.snapper.sheet_to_page(at));
    let pointer = (
        rep.pos.0.saturating_add(b.0.saturating_sub(a.0)),
        rep.pos.1.saturating_add(b.1.saturating_sub(a.1)),
    );
    let (nudge, items) = super::guides::guide(cx, &part, pointer);
    ((steps.0 + nudge.0, steps.1 + nudge.1), items)
}

/// A press on a text of the one selected symbol (doc 06 §2.5): a drag moves the text alone, snapped to the fine grid
/// (Alt: free), the Rotate key turns it a quarter counter-clockwise while it is dragged, and the release commits
/// `rep.text_set` with its anchor in the symbol's coordinates; a release without a drag is a click on the symbol.
#[derive(Clone, PartialEq, Debug)]
struct TextPress {
    /// The text where the page prints it.
    text: ew_api::output::SlotTextBox,
    /// Where the press was, sheet point.
    from: (i64, i64),
    /// The modifiers of the press.
    mods: Mods,
    /// The anchor's page point once dragged.
    to: Option<(i64, i64)>,
    /// The last pointer point, sheet, and whether Alt was down (the fine grid off).
    pointer: ((i64, i64), bool),
    /// The quarter turns the Rotate key added.
    turns: u8,
}

/// The text of the one selected representation under the sheet point `at`, the last printed first; with no
/// representation selected, the tag of the one selected page item (a cable mark's). Else the tag or a pin's label
/// under the point of a symbol or an item that is not one of several selected (a drag at a tag moved its symbol, or
/// the symbol under it, so the tag under the pointer wins over a symbol's body; a pin's label by its body too), and so
/// every text that stands outside its symbol's body (a rating, a function text, a box's part number: dragged, it moved
/// the whole symbol while the tag beside it moved alone; a cross-reference is one of them, and a click on it still
/// follows it); several selected move together.
pub(crate) fn text_under(cx: &ToolCx<'_>, at: (i64, i64)) -> Option<ew_api::output::SlotTextBox> {
    let reps = selected_reps(cx.selection, cx.page);
    let items: Vec<EntityRef> = super::selection_kinds(cx.selection, &cx.page.tables)
        .into_iter()
        .filter(|(_, k)| *k == super::EntityKind::Item)
        .map(|(e, _)| e)
        .collect();
    let p = cx.snapper.sheet_to_page(at);
    let under = |t: &ew_api::output::SlotTextBox| {
        (t.rect.min().x.0..=t.rect.max().x.0).contains(&p.0)
            && (t.rect.min().y.0..=t.rect.max().y.0).contains(&p.1)
    };
    if let ([one], _) | ([], [one]) = (reps.as_slice(), items.as_slice())
        && let Some(t) = cx.page.texts.iter().rev().find(|t| t.rep == one.0 && under(t))
    {
        return Some(*t);
    }
    // A symbol's tag (the text at its tag's anchor) and its pins' labels (`pin`); its other texts inside its body leave
    // a drag to the symbol.
    let tag = |t: &ew_api::output::SlotTextBox| {
        cx.page
            .tables
            .reps
            .iter()
            .any(|r| r.id == t.rep && r.tag_at.is_some_and(|a| a.0 == t.at.x.0))
            || cx.page.tables.items.iter().any(|i| i.id == t.rep)
    };
    let outside = |t: &ew_api::output::SlotTextBox| {
        cx.page.tables.reps.iter().any(|r| {
            let [x0, y0, x1, y1] = r.body;
            r.id == t.rep && !((x0..=x1).contains(&p.0) && (y0..=y1).contains(&p.1))
        })
    };
    cx.page.texts.iter().rev().copied().find(|t| {
        under(t) && (tag(t) || t.pin || outside(t)) && !cx.selection.items.contains(&EntityRef(t.rep))
    })
}

impl TextPress {
    /// The anchor a drop stores and the box the text prints there, at the current turn (`SlotTextBox::turned`): a text
    /// the Rotate key turned takes its new angle's alignment and anchor.
    fn turned(&self) -> (Pt2, Rect) {
        match usize::from(self.turns % 4) {
            0 => (self.text.drop_at, self.text.rect),
            turns => self.text.turned[turns - 1],
        }
    }

    /// The anchor's page point for the pointer at its last point: the current turn's anchor moved with the pointer,
    /// on the fine grid (Alt: free).
    fn aim(&mut self, cx: &ToolCx<'_>) {
        let ((at, alt), (anchor, _)) = (self.pointer, self.turned());
        let (a, b) = (cx.snapper.sheet_to_page(self.from), cx.snapper.sheet_to_page(at));
        let moved = (
            anchor.x.0.saturating_add(b.0 - a.0),
            anchor.y.0.saturating_add(b.1 - a.1),
        );
        let sheet = cx.snapper.page_to_sheet(moved);
        self.to = Some(cx.snapper.snap_fine(sheet, super::snap::FineKind::Text, alt).1);
    }

    /// The ghost of the text at its current point and turn: the box it prints there, on the sheet.
    fn ghost(&self, cx: &ToolCx<'_>) -> ToolOutput {
        let (anchor, r) = self.turned();
        let a = (anchor.x.0, anchor.y.0);
        let to = self.to.unwrap_or(a);
        let d = (to.0 - a.0, to.1 - a.1);
        let s = |x: i64, y: i64| {
            let (x, y) = cx.snapper.page_to_sheet((x + d.0, y + d.1));
            Pt2::new(Nm(x), Nm(y))
        };
        let rect = Rect::from_points(s(r.min().x.0, r.min().y.0), s(r.max().x.0, r.max().y.0));
        ToolOutput::Transient(Overlay::new(vec![OverlayItem::Ghost {
            rects: vec![rect],
            offset: (0, 0),
        }]))
    }

    /// The `rep.text_set` of the drop: the anchor in the symbol's coordinates and, when turned, the angle; for a cable
    /// mark's tag (`item`) the `fields.set` of its `tag_at`, upright.
    fn command(&self, item: bool) -> Option<Box<dyn DynCommand>> {
        let t = &self.text;
        let to = self.to?;
        let local = t.frame.orient.inverse().checked_apply(Pt2::new(
            Nm(to.0 - t.frame.origin.x.0),
            Nm(to.1 - t.frame.origin.y.0),
        ))?;
        if item {
            return Some(Box::new(SetFields {
                kind: KindName::PageItem,
                targets: vec![Id::from_uuid(t.rep)],
                path: "kind.wire_marker.tag_at".to_owned(),
                value: serde_json::json!([local.x.0, local.y.0]),
                copies: Vec::new(),
            }));
        }
        let angle = (self.turns != 0).then(|| {
            Angle2((t.angle.normalized().0 + i32::from(self.turns % 4) * 90_000).rem_euclid(360_000))
        });
        Some(Box::new(SetRepText {
            rep: Id::from_uuid(t.rep),
            slot: t.slot,
            pos: Some(local),
            angle,
            visible: None,
        }))
    }
}

/// A press on a panel page: a click selects the placement or carrier (a label press selects its
/// placement, W3-2); a drag of a placement moves it as the layout place tool places; a drag of a carrier translates
/// its path on the grid (`layout.carrier.edit`; its placements go with it, their poses being along it).
#[derive(Clone, PartialEq, Debug)]
struct PanelPress {
    entity: EntityRef,
    at: (i64, i64),
    mods: Mods,
    /// Whether the entity is a placement (else a carrier).
    placement: bool,
    /// The drag, once the pointer left the click slop.
    gesture: Option<super::layout::LayoutGesture>,
    /// The last pointer point and modifiers.
    last: ((i64, i64), Mods),
    /// A carrier's drag once the pointer left the click slop: its displacement on the grid, surface nm.
    moved: Option<(i128, i128)>,
    /// A press on a placement's label (or balloon) that stands off its footprint: the label's box on the page; a drag
    /// moves the label alone (`layout.label_move`).
    label: Option<Rect>,
    /// Whether the label's drag left the click slop.
    label_dragged: bool,
    /// A press on a legend (an embedded report block): a drag moves or resizes it.
    block: Option<BlockPress>,
    /// A press on a hole by hand: its centre in the surface's frame; a drag moves it on the grid, as a carrier's does,
    /// and its drop is `layout.feature.edit` of that centre, as typing X and Y is.
    hole: Option<(i64, i64)>,
    /// A press on one of several things of the face selected (doc 12-3d §12.6): they all drag, on the grid as a
    /// carrier's drag, and the drop is one `layout.shift` of them all; empty for a press on one thing.
    group: Vec<EntityRef>,
}

/// A press on a panel page's legend: a drag moves it; a drag of one of its corners, with the legend selected,
/// resizes it.
#[derive(Clone, Copy, PartialEq, Debug)]
struct BlockPress {
    /// The block's stored rectangle (the room it may take), page nm.
    rect: Rect,
    /// The box it draws, page nm.
    drawn: Rect,
    /// The corner grabbed (0 top left, 1 top right, 2 bottom right, 3 bottom left); `None` moves the block.
    corner: Option<usize>,
    /// Whether the drag left the click slop.
    dragged: bool,
}

/// The smallest legend a resize leaves, page nm: 30 × 20 mm.
const BLOCK_MIN: (i64, i64) = (30_000_000, 20_000_000);

/// The corners of `r` (top left, top right, bottom right, bottom left), page nm.
fn corners(r: Rect) -> [(i64, i64); 4] {
    let (a, z) = (r.min(), r.max());
    [(a.x.0, a.y.0), (z.x.0, a.y.0), (z.x.0, z.y.0), (a.x.0, z.y.0)]
}

/// The rectangle a legend takes after a drag from `from` to `to` (sheet points), moved on whole millimetres: the
/// whole block, or the corner grabbed (a bottom corner sets where its room ends, from the box it draws); a resize
/// keeps [`BLOCK_MIN`].
fn block_rect(cx: &ToolCx<'_>, b: &BlockPress, from: (i64, i64), to: (i64, i64)) -> Rect {
    let (a, z) = (cx.snapper.sheet_to_page(from), cx.snapper.sheet_to_page(to));
    let mm = |v: i64| {
        v.saturating_add(500_000)
            .div_euclid(1_000_000)
            .saturating_mul(1_000_000)
    };
    let (dx, dy) = (mm(z.0.saturating_sub(a.0)), mm(z.1.saturating_sub(a.1)));
    let [(x0, y0), _, (x1, y1), _] = corners(b.rect);
    let bottom = b.drawn.max().y.0.saturating_add(dy);
    let (left, top) = (
        x0.saturating_add(dx).min(x1 - BLOCK_MIN.0),
        y0.saturating_add(dy).min(y1 - BLOCK_MIN.1),
    );
    let right = x1.saturating_add(dx).max(x0 + BLOCK_MIN.0);
    let (x0, y0, x1, y1) = match b.corner {
        None => (
            x0.saturating_add(dx),
            y0.saturating_add(dy),
            x1.saturating_add(dx),
            y1.saturating_add(dy),
        ),
        Some(0) => (left, top, x1, y1),
        Some(1) => (x0, top, right, y1),
        Some(2) => (x0, y0, right, bottom.max(y0 + BLOCK_MIN.1)),
        Some(_) => (left, y0, x1, bottom.max(y0 + BLOCK_MIN.1)),
    };
    Rect::from_points(Pt2::new(Nm(x0), Nm(y0)), Pt2::new(Nm(x1), Nm(y1)))
}

/// The grips of the one selected legend on a panel page: a solid square at each corner of its box, 3 points across
/// each half, where a drag resizes it; `None` unless exactly one legend is selected.
pub fn block_grips(cx: &ToolCx<'_>) -> Option<super::Overlay> {
    let panel = cx.page.panel.as_deref()?;
    let [e] = cx.selection.items.as_slice() else {
        return None;
    };
    let b = panel.block(e.0)?;
    let r = cx.nm_of_points(3.0).round() as i64;
    let items = corners(b.drawn)
        .iter()
        .map(|c| {
            let s = cx.snapper.page_to_sheet(*c);
            super::OverlayItem::Rect {
                r: super::rect_of((s.0 - r, s.1 - r), (s.0 + r, s.1 + r)),
                style: super::Style::solid(Token::Ghost),
            }
        })
        .collect();
    Some(super::Overlay::new(items))
}

/// What Select grabs at the sheet point `at` of a panel page: the label (or balloon) under it that drags alone, with
/// its placement and its box on the page. A label off its footprint drags alone; one inside its footprint drags alone
/// once its placement is selected, else it goes with its device's drag.
pub fn grabbed_label(cx: &ToolCx<'_>, at: (i64, i64)) -> Option<(ew_api::output::Uuid, Rect)> {
    let panel = cx.page.panel.as_deref()?;
    let page_at = cx.snapper.sheet_to_page(at);
    panel.placements.iter().find_map(|p| {
        let bx = p.label_box?;
        let hit = (bx.min().x.0..=bx.max().x.0).contains(&page_at.0)
            && (bx.min().y.0..=bx.max().y.0).contains(&page_at.1);
        let fp = super::layout::surface_box(p.footprint);
        let (a, b) = (panel.to_page((fp.0, fp.1)), panel.to_page((fp.2, fp.3)));
        let off = bx.max().x.0 <= a.0.min(b.0)
            || bx.min().x.0 >= a.0.max(b.0)
            || bx.max().y.0 <= a.1.min(b.1)
            || bx.min().y.0 >= a.1.max(b.1);
        let selected = cx.selection.items.contains(&EntityRef(p.id));
        let on_handle = cx.selection.items.as_slice() == [EntityRef(p.id)] && {
            let h = label_frame(cx, bx).1;
            (h.min().x.0..=h.max().x.0).contains(&at.0) && (h.min().y.0..=h.max().y.0).contains(&at.1)
        };
        (on_handle || hit && (off || selected)).then_some((p.id, bx))
    })
}

/// The frame of a selected placement's label whose box on the page is `bx`, and its handle, on the sheet: the frame 2
/// points off the text, the handle a square of 6 points outside the frame's top right corner, so that neither covers
/// the tag.
fn label_frame(cx: &ToolCx<'_>, bx: Rect) -> (Rect, Rect) {
    let r = sheet_rect_of(cx, bx);
    let gap = cx.nm_of_points(2.0).round() as i64;
    let side = cx.nm_of_points(6.0).round() as i64;
    let (left, top) = (r.min().x.0 - gap, r.min().y.0 - gap);
    let (right, bottom) = (r.max().x.0 + gap, r.max().y.0 + gap);
    (
        super::rect_of((left, top), (right, bottom)),
        super::rect_of((right, top - side), (right + side, top)),
    )
}

/// The handle of the one selected placement's label on a panel page: a dashed frame round the label and a square
/// outside its top right corner ([`label_frame`]), saying the label can be dragged on its own; `None` unless exactly
/// one placement with a label is selected.
pub fn label_grip(cx: &ToolCx<'_>) -> Option<super::Overlay> {
    let panel = cx.page.panel.as_deref()?;
    let [e] = cx.selection.items.as_slice() else {
        return None;
    };
    let bx = panel.placement(e.0)?.label_box?;
    let (frame, handle) = label_frame(cx, bx);
    Some(super::Overlay::new(vec![
        super::OverlayItem::Rect {
            r: frame,
            style: super::Style::dashed(Token::Ghost),
        },
        super::OverlayItem::Rect {
            r: handle,
            style: super::Style::solid(Token::Ghost),
        },
    ]))
}

/// The most selected terminals whose clamp letters show.
pub const CLAMP_LETTERS_MOST: usize = 4;

/// The selected terminals drawn on the page `tables` holds, as their symbols: selected as the symbol (a click) or as
/// the device (`select.set` by tag), in the page tables' order.
pub(crate) fn selected_terminal_reps<'t>(
    selection: &super::Selection,
    tables: &'t ew_api::output::PageTables,
) -> Vec<&'t ew_api::output::TableRep> {
    let selected = |id| selection.items.contains(&EntityRef(id));
    tables
        .reps
        .iter()
        .filter(|r| r.terminal && (selected(r.id) || r.device.is_some_and(selected)))
        .collect()
}

/// The clamps of the selected terminals drawn alone (doc 08 §6.3): beyond each end the clamp it is, `a` or `b`, as the
/// terminal diagram's Side 1 (clamp a) and Side 2 (clamp b) name them. A terminal's symbol looks the same turned half
/// round, so without them a person could not tell its ends apart, nor see what R did; `None` without a selected
/// terminal, and with more than [`CLAMP_LETTERS_MOST`] selected, whose letters would hide the symbols.
pub fn terminal_clamps(cx: &ToolCx<'_>) -> Option<super::Overlay> {
    let t = &cx.page.tables;
    let selected = selected_terminal_reps(cx.selection, t);
    if selected.len() > CLAMP_LETTERS_MOST {
        return None;
    }
    let items: Vec<OverlayItem> = selected
        .into_iter()
        .flat_map(|r| t.cps.iter().filter(move |c| c.rep == r.id))
        .filter_map(|c| {
            // The clamp of `-X1:1/a` (`a#2` where a function repeats a letter), beyond the end on its line, where a
            // wire leaves it: the window keeps its near edge a gap from the end at every zoom, so it covers neither the
            // terminal nor its number beside the lead (centred 2 mm beyond the end, it covered both at the fit zoom).
            const TOWARDS: i64 = 1_000_000;
            let (_, clamp) = c.label.rsplit_once('/')?;
            let (dx, dy) = c.dir?.vector();
            Some(OverlayItem::Label {
                at: cx.snapper.page_to_sheet(c.at),
                text: clamp.to_owned(),
                anchor: super::Anchor::Beyond {
                    towards: cx
                        .snapper
                        .page_to_sheet((c.at.0 + dx * TOWARDS, c.at.1 + dy * TOWARDS)),
                },
            })
        })
        .collect();
    (!items.is_empty()).then(|| Overlay::new(items))
}

/// The sheet rectangle of the page rectangle `r`.
fn sheet_rect_of(cx: &ToolCx<'_>, r: Rect) -> Rect {
    let a = cx.snapper.page_to_sheet((r.min().x.0, r.min().y.0));
    let z = cx.snapper.page_to_sheet((r.max().x.0, r.max().y.0));
    super::rect_of(a, z)
}

/// The `layout.label_move` of a label whose page box `bx` is dragged from `from` to `to` (sheet points): its new
/// centre as an offset from the footprint's centre, in the surface's frame.
fn label_move(
    cx: &ToolCx<'_>,
    panel: &ew_api::output::PanelTables,
    placement: &ew_api::output::PanelPlacement,
    bx: Rect,
    from: (i64, i64),
    to: (i64, i64),
) -> ToolOutput {
    let (a, b) = (cx.snapper.sheet_to_page(from), cx.snapper.sheet_to_page(to));
    let mid = |p: i64, q: i64| p + (q - p).div_euclid(2);
    let centre = (
        mid(bx.min().x.0, bx.max().x.0).saturating_add(b.0 - a.0),
        mid(bx.min().y.0, bx.max().y.0).saturating_add(b.1 - a.1),
    );
    let (u, v) = panel.to_surface(centre);
    let fp = placement.footprint;
    let (cu, cv) = (
        i128::from(mid(fp.min().x.0, fp.max().x.0)),
        i128::from(mid(fp.min().y.0, fp.max().y.0)),
    );
    let (Ok(du), Ok(dv)) = (i64::try_from(u - cu), i64::try_from(v - cv)) else {
        return ToolOutput::Cancel;
    };
    ToolOutput::Commit(Box::new(MoveLayoutLabel {
        placement: Id::from_uuid(placement.id),
        at: Some(Pt2::new(Nm(du), Nm(dv))),
    }))
}

/// The ghost of a label whose page box `bx` is dragged from `from` to `to` (sheet points).
fn label_ghost(cx: &ToolCx<'_>, bx: Rect, from: (i64, i64), to: (i64, i64)) -> ToolOutput {
    let a = cx.snapper.page_to_sheet((bx.min().x.0, bx.min().y.0));
    let b = cx.snapper.page_to_sheet((bx.max().x.0, bx.max().y.0));
    let r = Rect::from_points(Pt2::new(Nm(a.0), Nm(a.1)), Pt2::new(Nm(b.0), Nm(b.1)));
    ToolOutput::Transient(super::Overlay::new(vec![super::OverlayItem::Ghost {
        rects: vec![r],
        offset: (to.0 - from.0, to.1 - from.1),
    }]))
}

/// A carrier's displacement for a drag from `from` to `to` (sheet points): whole grid steps on each axis, free with
/// Shift (doc 12 §12.1).
fn carrier_offset(
    cx: &ToolCx<'_>,
    panel: &ew_api::output::PanelTables,
    from: (i64, i64),
    to: (i64, i64),
    free: bool,
) -> (i128, i128) {
    let a = super::layout::surface_of_sheet(cx, panel, from);
    let b = super::layout::surface_of_sheet(cx, panel, to);
    let (du, dv) = (b.0 - a.0, b.1 - a.1);
    let grid = cx.layout.grid();
    if free || grid <= 0 {
        return (du, dv);
    }
    let snap = |v: i128| (v + grid / 2).div_euclid(grid) * grid;
    (snap(du), snap(dv))
}

/// The ghost of a carrier dragged by `d` (surface nm): its outline rectangles moved, on the sheet.
fn carrier_ghost(
    cx: &ToolCx<'_>,
    panel: &ew_api::output::PanelTables,
    carrier: &ew_api::output::PanelCarrier,
    d: (i128, i128),
) -> ToolOutput {
    let rects = carrier
        .outline
        .iter()
        .map(|r| {
            let (u0, v0, u1, v1) = super::layout::surface_box(*r);
            super::layout::sheet_rect(cx, panel, (u0 + d.0, v0 + d.1, u1 + d.0, v1 + d.1))
        })
        .collect();
    ToolOutput::Transient(super::Overlay::new(vec![super::OverlayItem::Ghost {
        rects,
        offset: (0, 0),
    }]))
}

/// The ghost of the hole `feature` (centred at `centre`, surface nm) dragged by `d` (surface nm): its drawn outline
/// moved, on the sheet.
fn hole_ghost(
    cx: &ToolCx<'_>,
    panel: &ew_api::output::PanelTables,
    feature: EntityRef,
    centre: (i64, i64),
    d: (i128, i128),
) -> ToolOutput {
    let from = (i128::from(centre.0), i128::from(centre.1));
    let a = super::layout::sheet_of_surface(cx, panel, from);
    let b = super::layout::sheet_of_surface(cx, panel, (from.0 + d.0, from.1 + d.1));
    let rects = cx
        .page
        .entities
        .iter()
        .filter(|(e, _)| *e == feature)
        .map(|(_, r)| *r)
        .collect();
    ToolOutput::Transient(super::Overlay::new(vec![super::OverlayItem::Ghost {
        rects,
        offset: (b.0 - a.0, b.1 - a.1),
    }]))
}

/// The things of the face selected when `pressed` is one of two or more of them (doc 12-3d §12.6), in reading order;
/// empty otherwise.
fn selected_things(
    cx: &ToolCx<'_>,
    panel: &ew_api::output::PanelTables,
    pressed: EntityRef,
) -> Vec<EntityRef> {
    let things: Vec<EntityRef> = panel
        .things
        .iter()
        .map(|t| EntityRef(ew_api::output::thing_uuid(t.record)))
        .filter(|e| cx.selection.items.contains(e))
        .collect();
    if things.len() > 1 && things.contains(&pressed) {
        things
    } else {
        Vec::new()
    }
}

/// The ghost of several things dragged by `d` (surface nm): their drawn outlines moved, and the amount beside the
/// pointer `at` ("dx 10 · dy −5 mm").
fn group_ghost(
    cx: &ToolCx<'_>,
    panel: &ew_api::output::PanelTables,
    group: &[EntityRef],
    d: (i128, i128),
    at: (i64, i64),
) -> ToolOutput {
    let a = super::layout::sheet_of_surface(cx, panel, (0, 0));
    let b = super::layout::sheet_of_surface(cx, panel, d);
    let rects = cx
        .page
        .entities
        .iter()
        .filter(|(e, _)| group.contains(e))
        .map(|(_, r)| *r)
        .collect();
    let mm = |n: i128| crate::strings::mm(n, crate::strings::LengthOf::Project(panel.decimal_comma));
    ToolOutput::Transient(super::Overlay::new(vec![
        super::OverlayItem::Ghost {
            rects,
            offset: (b.0 - a.0, b.1 - a.1),
        },
        super::OverlayItem::Label {
            at,
            text: crate::strings::format(crate::key!("layout-drag-readout"), &[&mm(d.0), &mm(d.1)]),
            anchor: super::Anchor::Beside,
        },
    ]))
}

/// A plain click (no Shift, no Ctrl) of the Select tool: where it pressed, on which page and revision, and the entity
/// it selected.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct LastClick {
    at: (i64, i64),
    page: ew_api::output::Uuid,
    rev: u64,
    picked: EntityRef,
}

impl Default for SelectTool {
    fn default() -> SelectTool {
        SelectTool::new()
    }
}

/// Whether `inner` lies inside `outer`, edges included.
fn inside(inner: Rect, outer: Rect) -> bool {
    let (a, b) = (inner.min(), inner.max());
    let (c, d) = (outer.min(), outer.max());
    a.x >= c.x && a.y >= c.y && b.x <= d.x && b.y <= d.y
}

/// Whether two rectangles share a point, edges included.
fn touches(a: Rect, b: Rect) -> bool {
    a.min().x <= b.max().x && b.min().x <= a.max().x && a.min().y <= b.max().y && b.min().y <= a.max().y
}

/// The entities a band selects: left to right (`encloses`) those whose rectangles all lie inside it, right to left
/// those with a rectangle that touches it; in reading order of the centre of each entity's rectangles together (y,
/// then x), ties by ID. Not in paint order: the scene paints records in ID order, and
/// the IDs one transaction mints are not in creation order, so the selection (and the aliases it prints) could list
/// two new records the other way round in a replay.
pub fn band_selection(entities: &[(EntityRef, Rect)], band: Rect, encloses: bool) -> Vec<EntityRef> {
    let mut order: Vec<(EntityRef, Rect)> = Vec::new();
    for (e, r) in entities {
        match order.iter_mut().find(|(x, _)| x == e) {
            Some((_, union)) => *union = union.union(*r),
            None => order.push((*e, *r)),
        }
    }
    let mut picked: Vec<((i64, i64), EntityRef)> = order
        .into_iter()
        .filter(|(e, _)| {
            let mut rects = entities.iter().filter(|(x, _)| x == e).map(|(_, r)| *r);
            if encloses {
                rects.all(|r| inside(r, band))
            } else {
                rects.any(|r| touches(r, band))
            }
        })
        .map(|(e, r)| {
            let (x, y) = crate::canvas::rect_centre(r);
            ((y, x), e)
        })
        .collect();
    picked.sort();
    picked.into_iter().map(|(_, e)| e).collect()
}

impl SelectTool {
    /// The tool in its first state.
    pub fn new() -> SelectTool {
        SelectTool {
            state: State::Idle,
            cursor: None,
            origin: (0, 0),
            proposals: Vec::new(),
            connect: false,
            last: None,
            panel: None,
            text: None,
            cp_hover: None,
        }
    }

    /// Select on a drawn page: the events of a press on a text of the one selected symbol; `None` hands the event to
    /// the page's other rules.
    fn text_event(&mut self, ev: &CanvasEvent, cx: &ToolCx<'_>) -> Option<ToolOutput> {
        match ev {
            CanvasEvent::Press {
                at,
                button: Button::Primary,
                mods,
            } => {
                self.text = None;
                if !matches!(
                    self.state,
                    State::Idle | State::Link { .. } | State::Pressed { .. }
                ) {
                    return None;
                }
                let text = text_under(cx, *at)?;
                self.state = State::Idle;
                self.text = Some(TextPress {
                    text,
                    from: *at,
                    mods: *mods,
                    to: None,
                    pointer: (*at, mods.alt),
                    turns: 0,
                });
                Some(ToolOutput::None)
            }
            CanvasEvent::PointerMove { at, mods } => {
                let press = self.text.as_mut()?;
                if press.to.is_none() && cx.within(press.from, *at, CLICK_SLOP_PT) {
                    return Some(ToolOutput::None);
                }
                press.pointer = (*at, mods.alt);
                press.aim(cx);
                Some(press.ghost(cx))
            }
            CanvasEvent::Key(ToolKey::RotateCw) => {
                let press = self.text.as_mut()?;
                press.to?;
                // A cable mark's tag stays upright.
                if cx.page.tables.items.iter().any(|i| i.id == press.text.rep) {
                    return Some(ToolOutput::None);
                }
                press.turns = (press.turns + 1) % 4;
                press.aim(cx);
                Some(press.ghost(cx))
            }
            CanvasEvent::Release {
                button: Button::Primary,
                ..
            } => {
                let press = self.text.take()?;
                // A tap on the selected mark's own cross-reference follows it, as with nothing selected; a drag
                // still moves the text.
                if let (None, Some(link)) = (press.to, cx.link_at(press.from)) {
                    self.last = None;
                    return Some(ToolOutput::Follow(link.dest));
                }
                if press.to.is_none() {
                    let last = self.last;
                    return Some(self.click(last, EntityRef(press.text.rep), press.from, press.mods, cx));
                }
                let item = cx.page.tables.items.iter().any(|i| i.id == press.text.rep);
                Some(match press.command(item) {
                    Some(cmd) => ToolOutput::Commit(cmd),
                    None => ToolOutput::Cancel,
                })
            }
            CanvasEvent::Escape => {
                let press = self.text.take()?;
                Some(if press.to.is_some() {
                    ToolOutput::Cancel
                } else {
                    ToolOutput::None
                })
            }
            _ if self.text.is_some() => Some(ToolOutput::None),
            _ => None,
        }
    }

    /// Select on a panel page: the events of a press on a placement or a carrier; `None` hands the event to the
    /// drawing page's rules (a band, a link).
    fn panel_event(&mut self, ev: &CanvasEvent, cx: &ToolCx<'_>) -> Option<ToolOutput> {
        use super::layout::{LayoutGesture, Source, track_output};
        let panel = cx.page.panel.as_deref()?;
        match ev {
            CanvasEvent::Press {
                at,
                button: Button::Primary,
                mods,
            } => {
                self.panel = None;
                if matches!(self.state, State::Moving { .. }) {
                    return None;
                }
                // A corner of the selected legend resizes it.
                let grip = panel.blocks.iter().find_map(|b| {
                    if !cx.selection.items.contains(&EntityRef(b.id)) {
                        return None;
                    }
                    let k = corners(b.drawn)
                        .iter()
                        .position(|c| cx.within(cx.snapper.page_to_sheet(*c), *at, GRIP_PT))?;
                    Some((b, k))
                });
                if let Some((b, k)) = grip {
                    self.state = State::Idle;
                    self.panel = Some(PanelPress {
                        entity: EntityRef(b.id),
                        at: *at,
                        mods: *mods,
                        placement: false,
                        gesture: None,
                        last: (*at, *mods),
                        moved: None,
                        label: None,
                        label_dragged: false,
                        block: Some(BlockPress {
                            rect: b.rect,
                            drawn: b.drawn,
                            corner: Some(k),
                            dragged: false,
                        }),
                        hole: None,
                        group: Vec::new(),
                    });
                    return Some(ToolOutput::None);
                }
                if let Some((id, bx)) = grabbed_label(cx, *at) {
                    self.state = State::Idle;
                    self.panel = Some(PanelPress {
                        entity: EntityRef(id),
                        at: *at,
                        mods: *mods,
                        placement: true,
                        gesture: None,
                        last: (*at, *mods),
                        moved: None,
                        label: Some(bx),
                        label_dragged: false,
                        block: None,
                        hole: None,
                        group: Vec::new(),
                    });
                    return Some(ToolOutput::None);
                }
                let entity = cx.pick(*at)?;
                let kind = super::page_entity_kind(cx.page, entity)?;
                if !matches!(
                    kind,
                    EntityKind::Placement | EntityKind::Carrier | EntityKind::Block | EntityKind::Feature
                ) {
                    return None;
                }
                let block = panel.block(entity.0).map(|b| BlockPress {
                    rect: b.rect,
                    drawn: b.drawn,
                    corner: None,
                    dragged: false,
                });
                self.state = State::Idle;
                self.panel = Some(PanelPress {
                    entity,
                    at: *at,
                    mods: *mods,
                    placement: kind == EntityKind::Placement,
                    gesture: None,
                    last: (*at, *mods),
                    moved: None,
                    label: None,
                    label_dragged: false,
                    block,
                    hole: panel.feature(entity.0).map(|f| f.at),
                    group: selected_things(cx, panel, entity),
                });
                Some(ToolOutput::None)
            }
            CanvasEvent::PointerMove { at, mods } => {
                let press = self.panel.as_mut()?;
                press.last = (*at, *mods);
                if let Some(b) = press.block.as_mut() {
                    if !b.dragged && cx.within(press.at, *at, CLICK_SLOP_PT) {
                        return Some(ToolOutput::None);
                    }
                    b.dragged = true;
                    let r = sheet_rect_of(cx, block_rect(cx, b, press.at, *at));
                    return Some(ToolOutput::Transient(super::Overlay::new(vec![
                        super::OverlayItem::Ghost {
                            rects: vec![r],
                            offset: (0, 0),
                        },
                    ])));
                }
                if let Some(bx) = press.label {
                    if !press.label_dragged && cx.within(press.at, *at, CLICK_SLOP_PT) {
                        return Some(ToolOutput::None);
                    }
                    press.label_dragged = true;
                    return Some(label_ghost(cx, bx, press.at, *at));
                }
                if !press.group.is_empty() {
                    // Several things' drag: all their outlines moved on the grid, with the amount beside the pointer.
                    if press.moved.is_none() && cx.within(press.at, *at, CLICK_SLOP_PT) {
                        return Some(ToolOutput::None);
                    }
                    let d = carrier_offset(cx, panel, press.at, *at, mods.shift);
                    press.moved = Some(d);
                    return Some(group_ghost(cx, panel, &press.group, d, *at));
                }
                if let Some(centre) = press.hole {
                    // A hole's drag: its outline moved on the grid.
                    if press.moved.is_none() && cx.within(press.at, *at, CLICK_SLOP_PT) {
                        return Some(ToolOutput::None);
                    }
                    let d = carrier_offset(cx, panel, press.at, *at, mods.shift);
                    press.moved = Some(d);
                    return Some(hole_ghost(cx, panel, press.entity, centre, d));
                }
                if !press.placement {
                    // A carrier's drag.
                    if press.moved.is_none() && cx.within(press.at, *at, CLICK_SLOP_PT) {
                        return Some(ToolOutput::None);
                    }
                    let carrier = panel.carrier(press.entity.0)?;
                    let d = carrier_offset(cx, panel, press.at, *at, mods.shift);
                    press.moved = Some(d);
                    return Some(carrier_ghost(cx, panel, carrier, d));
                }
                if press.gesture.is_none() && cx.within(press.at, *at, CLICK_SLOP_PT) {
                    return Some(ToolOutput::None);
                }
                let g = press.gesture.get_or_insert_with(|| {
                    let mut g = LayoutGesture::new(Source::Placement(press.entity.0), panel);
                    g.grab_at(press.at, cx);
                    g
                });
                g.update(*at, *mods, cx);
                Some(track_output(g))
            }
            CanvasEvent::Release {
                at,
                button: Button::Primary,
                mods,
            } => {
                let mut press = self.panel.take()?;
                // A legend's drop moves or resizes it (`fields.set` of its rectangle); a click selects it.
                if let Some(b) = press.block {
                    if !b.dragged {
                        let last = self.last;
                        return Some(self.click(last, press.entity, press.at, press.mods, cx));
                    }
                    let r = block_rect(cx, &b, press.at, *at);
                    if r == b.rect {
                        return Some(ToolOutput::Cancel);
                    }
                    return Some(ToolOutput::Commit(Box::new(SetFields {
                        kind: KindName::ReportBlock,
                        targets: vec![Id::from_uuid(press.entity.0)],
                        path: "embedded.rect".to_owned(),
                        value: serde_json::json!([[r.min().x.0, r.min().y.0], [r.max().x.0, r.max().y.0]]),
                        copies: Vec::new(),
                    })));
                }
                // A label's drop moves it alone; a click on it selects its placement as before.
                if let Some(bx) = press.label {
                    if !press.label_dragged {
                        let last = self.last;
                        return Some(self.click(last, press.entity, press.at, press.mods, cx));
                    }
                    let Some(placement) = panel.placement(press.entity.0) else {
                        return Some(ToolOutput::Cancel);
                    };
                    return Some(label_move(cx, panel, placement, bx, press.at, *at));
                }
                // Several things' drop moves them all by one amount (`layout.shift`), all or none; a click selects.
                if !press.group.is_empty() {
                    if press.moved.is_none() {
                        let last = self.last;
                        return Some(self.click(last, press.entity, press.at, press.mods, cx));
                    }
                    let d = carrier_offset(cx, panel, press.at, *at, mods.shift);
                    if d == (0, 0) {
                        return Some(ToolOutput::Cancel);
                    }
                    let (Some(x), Some(y)) = (Nm::within_file(d.0), Nm::within_file(d.1)) else {
                        return Some(ToolOutput::Refused(key!("reason-point-outside-drawing")));
                    };
                    return Some(ToolOutput::Commit(Box::new(ShiftThings {
                        things: press.group.iter().map(|e| Id::from_uuid(e.0)).collect(),
                        by: Pt2::new(x, y),
                    })));
                }
                // A hole's drop moves it there (`layout.feature.edit`), one undo step whose rules run as typing X and Y
                // does; a click selects it.
                if let Some((u, v)) = press.hole {
                    if press.moved.is_none() {
                        let last = self.last;
                        return Some(self.click(last, press.entity, press.at, press.mods, cx));
                    }
                    let d = carrier_offset(cx, panel, press.at, *at, mods.shift);
                    if d == (0, 0) {
                        return Some(ToolOutput::Cancel);
                    }
                    let (Some(x), Some(y)) = (
                        Nm::within_file(i128::from(u) + d.0),
                        Nm::within_file(i128::from(v) + d.1),
                    ) else {
                        return Some(ToolOutput::Refused(key!("reason-point-outside-drawing")));
                    };
                    let at = Pt2::new(x, y);
                    return Some(ToolOutput::Commit(Box::new(EditFeature {
                        feature: Id::from_uuid(press.entity.0),
                        at: Some(at),
                        kind: None,
                        size: None,
                        purpose: None,
                        for_cable: None,
                    })));
                }
                // A carrier's drop translates its path (`layout.carrier.edit`).
                if press.moved.is_some() {
                    let d = carrier_offset(cx, panel, press.at, *at, mods.shift);
                    let Some(carrier) = panel.carrier(press.entity.0) else {
                        return Some(ToolOutput::Cancel);
                    };
                    if d == (0, 0) {
                        return Some(ToolOutput::Cancel);
                    }
                    let path: Option<Vec<Pt2>> = carrier
                        .path
                        .iter()
                        .map(|p| {
                            Some(Pt2::new(
                                Nm::within_file(i128::from(p.0) + d.0)?,
                                Nm::within_file(i128::from(p.1) + d.1)?,
                            ))
                        })
                        .collect();
                    let Some(path) = path else {
                        return Some(ToolOutput::Refused(key!("reason-point-outside-drawing")));
                    };
                    return Some(ToolOutput::Commit(Box::new(EditCarrier {
                        carrier: Id::from_uuid(carrier.id),
                        surface: None,
                        part: None,
                        path: Some(path),
                        params: None,
                        pe_bond: None,
                    })));
                }
                match press.gesture.as_mut() {
                    Some(g) => {
                        g.update(*at, *mods, cx);
                        Some(match g.commit() {
                            Some(cmd) => ToolOutput::Commit(cmd),
                            None => g.refused_output(),
                        })
                    }
                    None => {
                        let last = self.last;
                        Some(self.click(last, press.entity, press.at, press.mods, cx))
                    }
                }
            }
            CanvasEvent::Key(key @ (ToolKey::RotateCw | ToolKey::MirrorX)) => {
                let press = self.panel.as_mut()?;
                let ((at, mods), g) = (press.last, press.gesture.as_mut()?);
                if !g.turn_key(*key) {
                    return Some(ToolOutput::Refused(key!("reason-layout-turn")));
                }
                g.update(at, mods, cx);
                Some(track_output(g))
            }
            CanvasEvent::Escape => {
                let press = self.panel.take()?;
                Some(
                    if press.gesture.is_some()
                        || press.moved.is_some()
                        || press.label_dragged
                        || press.block.is_some_and(|b| b.dragged)
                    {
                        ToolOutput::Cancel
                    } else {
                        ToolOutput::None
                    },
                )
            }
            _ if self.panel.is_some() => Some(ToolOutput::None),
            _ => None,
        }
    }

    /// A click pressed at `at` on `entity` (the pick, or the selected connection whose segment was pressed). A plain
    /// click repeated where the last plain click pressed (within [`CLICK_SLOP_PT`]), on the same page and revision,
    /// while the selection is still exactly what that click selected, selects the entity after that one in the pick
    /// stack at `at`, the last wrapping to the first; otherwise `entity`. Shift and Ctrl clicks never walk.
    fn click(
        &mut self,
        last: Option<LastClick>,
        entity: EntityRef,
        at: (i64, i64),
        mods: Mods,
        cx: &ToolCx<'_>,
    ) -> ToolOutput {
        if mods.shift || mods.ctrl {
            return SelectTool::click_entity(entity, mods);
        }
        let page = cx.page.tables.page;
        let repeat = last.filter(|l| {
            l.page == page
                && l.rev == cx.page.rev
                && cx.within(l.at, at, CLICK_SLOP_PT)
                && cx.selection.items.as_slice() == [l.picked]
        });
        let picked = match repeat {
            Some(l) => {
                let stack = cx.pick_stack(at);
                match stack.iter().position(|e| *e == l.picked) {
                    Some(i) => stack[(i + 1) % stack.len()],
                    None => entity,
                }
            }
            None => entity,
        };
        self.last = Some(LastClick {
            // A walk keeps the place of its first click, so that small pointer drift never moves it away.
            at: repeat.map_or(at, |l| l.at),
            page,
            rev: cx.page.rev,
            picked,
        });
        SelectTool::click_entity(picked, mods)
    }

    /// The overlay of a move of `moved` by `steps`; the proposals of the moved CPs are kept for the ghost, with whether
    /// the move connects them.
    fn move_out(
        &mut self,
        cx: &ToolCx<'_>,
        moved: &[EntityRef],
        steps: (i64, i64),
        guides: Vec<OverlayItem>,
    ) -> ToolOutput {
        self.proposals = super::move_keys::move_proposals(cx, moved, steps).lines();
        self.connect = cx.connect_on_move;
        let mut overlay = move_overlay(cx, moved, steps);
        overlay.items.extend(guides);
        ToolOutput::Transient(overlay)
    }

    /// The band overlay from `from` to `to`.
    fn band(from: (i64, i64), to: (i64, i64)) -> ToolOutput {
        let style = if to.0 >= from.0 {
            Style::solid(Token::RubberBand)
        } else {
            Style::dashed(Token::RubberBand)
        };
        ToolOutput::Transient(Overlay::new(vec![OverlayItem::Rect {
            r: rect_of(from, to),
            style,
        }]))
    }

    /// A click on an entity.
    fn click_entity(entity: EntityRef, mods: Mods) -> ToolOutput {
        ToolOutput::Select(if mods.ctrl {
            SelectionChange::Toggle(entity)
        } else if mods.shift {
            SelectionChange::Add(vec![entity])
        } else {
            SelectionChange::Replace(vec![entity])
        })
    }

    /// A finished band. Left to right it encloses what a symbol draws, its texts left out: a terminal printing the
    /// strip's designation beside it was left out of a band over the whole row. An entity that draws texts only (a
    /// free text) is enclosed by its texts.
    fn finish_band(from: (i64, i64), to: (i64, i64), mods: Mods, cx: &ToolCx<'_>) -> ToolOutput {
        let encloses = to.0 >= from.0;
        let picked = if encloses {
            let mut drawn = cx
                .page
                .list
                .entity_bounds_where(|i| !matches!(i.kind, ew_dl::ItemKind::Glyphs(_)));
            let has_drawing: std::collections::BTreeSet<ew_api::output::Uuid> =
                drawn.iter().map(|(e, _)| e.0).collect();
            let texts_only: Vec<(EntityRef, Rect)> = cx
                .page
                .entities
                .iter()
                .filter(|(e, _)| !has_drawing.contains(&e.0))
                .copied()
                .collect();
            drawn.extend(texts_only);
            band_selection(&drawn, rect_of(from, to), true)
        } else {
            band_selection(&cx.page.entities, rect_of(from, to), false)
        };
        ToolOutput::Select(if mods.shift {
            SelectionChange::Add(picked)
        } else {
            SelectionChange::Replace(picked)
        })
    }

    /// Whether a pending drag or keyboard move no longer stands: the
    /// selection changed under it, the page's revision changed (a delete, an undo, a redo, another commit) or one of
    /// its entities is gone (none of the representations, page items and structure boxes holds it). The host then
    /// escapes it, so no stale entity reaches a preview.
    pub fn pending_move_stale(&self, cx: &ToolCx<'_>) -> bool {
        let moved = match &self.state {
            State::Dragging { moved, .. } | State::Moving { moved, .. } => moved,
            State::Segment { .. } | State::Grip { .. } | State::BoxCp { .. } => {
                return self.origin.1 != cx.page.rev;
            }
            _ => return false,
        };
        let tables = &cx.page.tables;
        self.origin != (cx.selection.generation, cx.page.rev)
            || moved.iter().any(|e| {
                !tables.reps.iter().any(|r| r.id == e.0)
                    && !tables.items.iter().any(|i| i.id == e.0)
                    && !tables.structure_boxes.iter().any(|b| b.id == e.0)
            })
    }

    /// Starts the keyboard move (M) of the selection's movable entities from the grid cursor and
    /// answers its first overlay; `None` (and nothing changes) without a movable entity selected, without a grid
    /// cursor or in another state than idle.
    pub fn start_move(&mut self, cx: &ToolCx<'_>) -> Option<ToolOutput> {
        if self.state != State::Idle {
            return None;
        }
        let moved = selected_movable(cx.selection, cx.page);
        let from = self.cursor?;
        if moved.is_empty() {
            return None;
        }
        let out = self.move_out(cx, &moved, (0, 0), Vec::new());
        self.origin = (cx.selection.generation, cx.page.rev);
        self.state = State::Moving {
            moved,
            from,
            steps: (0, 0),
            readout: readout(cx, (0, 0)),
        };
        Some(out)
    }

    /// A grip or a CP of the selected black box under `at` ([`black_box::handle_at`]).
    fn box_handle(cx: &ToolCx<'_>, at: (i64, i64)) -> Option<State> {
        let rep = black_box::selected_black_box(cx)?;
        let e = EntityRef(rep.id);
        Some(match black_box::handle_at(cx, rep, at)? {
            black_box::BoxHandle::Grip(grip) => State::Grip {
                rep: e,
                grip,
                to: None,
                held: false,
            },
            black_box::BoxHandle::Pin(idx) => State::BoxCp {
                rep: e,
                idx,
                to: None,
            },
        })
    }

    /// The command of a grip or CP drag at its current point; `Ok(None)` while it changes nothing or cannot be done,
    /// `Err` with the refusal the grip itself produces (an inside-out box).
    fn box_command(&self, cx: &ToolCx<'_>) -> Result<Option<Box<ew_api::AnyCommand>>, Key<'static>> {
        Ok(match &self.state {
            State::Grip { rep, grip, to, .. } => {
                let Some(r) = black_box::black_box_rep(cx, *rep) else {
                    return Ok(None);
                };
                let Some(b) = r.black_box.as_ref() else {
                    return Ok(None);
                };
                let Some(to) = *to else { return Ok(None) };
                let new = black_box::reshape_by_grip(&b.outline, *grip, to)?;
                (new != b.outline).then(|| black_box::reshape_command(r, &new, None))
            }
            State::BoxCp { rep, idx, to } => {
                let Some(r) = black_box::black_box_rep(cx, *rep) else {
                    return Ok(None);
                };
                let Some(b) = r.black_box.as_ref() else {
                    return Ok(None);
                };
                let Some((p, dir)) = *to else { return Ok(None) };
                let mut cps = b.cps.clone();
                let Some(c) = cps.iter_mut().find(|c| c.0 == *idx) else {
                    return Ok(None);
                };
                if c.1 == p {
                    return Ok(None);
                }
                *c = (*idx, p, dir);
                Some(black_box::reshape_command(r, &b.outline, Some(&cps)))
            }
            _ => None,
        })
    }

    /// A grip or CP drag moved to `at`: the snapped point and the overlay of the reshaped box.
    fn box_drag(&mut self, at: (i64, i64), cx: &ToolCx<'_>) -> ToolOutput {
        let p = cx.snapper.snap_grid(at).page_nm;
        let grid = PageGridMap::new(cx.page.tables.grid);
        let overlay = match &mut self.state {
            State::Grip { rep, grip, to, held } => {
                *to = Some(p);
                let Some(r) = black_box::black_box_rep(cx, *rep) else {
                    return ToolOutput::Transient(Overlay::default());
                };
                let Some(b) = r.black_box.as_ref() else {
                    return ToolOutput::Transient(Overlay::default());
                };
                // The box goes no smaller than its pins need: the grip stops there, and the hint says why.
                let (stop, new) = match black_box::grip_stop(grid, &b.outline, &b.cps, b.room, *grip, p) {
                    Ok(stop) => stop,
                    // An inside-out grip is the same refusal on the drag and on its release; the box stays as it is.
                    Err(reason_key) => return ToolOutput::Refused(reason_key),
                };
                *held = stop != p;
                *to = Some(stop);
                Some(black_box::reshape_overlay(cx, &new, &[]))
            }
            State::BoxCp { rep, idx, to } => {
                let r = black_box::black_box_rep(cx, *rep);
                r.and_then(|r| {
                    let b = r.black_box.as_ref()?;
                    let hit = black_box::pin_target(grid, &b.outline, &b.cps, *idx, p)?;
                    *to = Some(hit);
                    let cps: Vec<(i64, i64)> = b
                        .cps
                        .iter()
                        .map(|c| if c.0 == *idx { hit.0 } else { c.1 })
                        .collect();
                    Some(black_box::reshape_overlay(cx, &b.outline, &cps))
                })
            }
            _ => None,
        };
        ToolOutput::Transient(overlay.unwrap_or_default())
    }

    fn press(&mut self, at: (i64, i64), mods: Mods, cx: &ToolCx<'_>) -> ToolOutput {
        self.cp_hover = None;
        if let Some(link) = cx.link_at(at) {
            self.state = State::Link { dest: link.dest, at };
            return ToolOutput::None;
        }
        // A grip or a CP of the selected black box.
        if let Some(state) = SelectTool::box_handle(cx, at) {
            self.origin = (cx.selection.generation, cx.page.rev);
            self.state = state;
            return ToolOutput::None;
        }
        // A segment or a bend of a selected connection, also where it runs into a symbol's rectangle (to its pin): a
        // selected item's handles come before what lies under them, as the selected black box's grips do.
        if let Some((connection, line, part)) = part_at(cx, at) {
            self.origin = (cx.selection.generation, cx.page.rev);
            self.state = State::Segment {
                connection,
                mods,
                line,
                part,
                from: at,
                steps: (0, 0),
            };
            return ToolOutput::None;
        }
        let stack = cx.pick_stack(at);
        if let Some(&entity) = stack.first() {
            let tables = &cx.page.tables;
            let movable = |e: EntityRef| {
                matches!(
                    entity_kind(tables, e),
                    Some(EntityKind::Rep | EntityKind::Item | EntityKind::StructureBox)
                )
            };
            // A wire's line picked inside a representation's rectangle: a drag still moves the representation,
            // as before the wires took the press there.
            let drag = if movable(entity) {
                Some(entity)
            } else if entity_kind(tables, entity) == Some(EntityKind::Connection) {
                stack
                    .iter()
                    .copied()
                    .find(|e| entity_kind(tables, *e) != Some(EntityKind::Connection))
                    .filter(|e| entity_kind(tables, *e) == Some(EntityKind::Rep))
            } else {
                None
            };
            self.state = State::Pressed {
                entity,
                at,
                mods,
                drag,
            };
            return ToolOutput::None;
        }
        self.state = State::Band {
            from: at,
            to: at,
            mods,
        };
        SelectTool::band(at, at)
    }

    fn release(&mut self, at: (i64, i64), mods: Mods, cx: &ToolCx<'_>) -> ToolOutput {
        if matches!(self.state, State::Grip { .. } | State::BoxCp { .. }) {
            // A release without a move between is a click on the black box.
            let cmd = self.box_command(cx);
            let rep = match &self.state {
                State::Grip { rep, .. } | State::BoxCp { rep, .. } => *rep,
                _ => return ToolOutput::None,
            };
            self.state = State::Idle;
            self.last = None;
            return match cmd {
                Ok(Some(c)) => ToolOutput::Commit(c),
                Ok(None) => SelectTool::click_entity(rep, mods),
                Err(reason_key) => ToolOutput::Refused(reason_key),
            };
        }
        let state = std::mem::replace(&mut self.state, State::Idle);
        // Every release but a click forgets the last click; a click sets it again.
        let last = self.last.take();
        match state {
            State::Idle | State::Grip { .. } | State::BoxCp { .. } => ToolOutput::None,
            State::Link { dest, at: from } => {
                if cx.within(from, at, CLICK_SLOP_PT) {
                    ToolOutput::Follow(dest)
                } else {
                    ToolOutput::None
                }
            }
            State::Pressed {
                entity,
                at: from,
                mods: pressed,
                ..
            } => {
                let held = Mods {
                    shift: pressed.shift || mods.shift,
                    ctrl: pressed.ctrl || mods.ctrl,
                    alt: pressed.alt || mods.alt,
                };
                if cx.within(from, at, CLICK_SLOP_PT) {
                    self.click(last, entity, from, held, cx)
                } else {
                    SelectTool::finish_band(from, at, held, cx)
                }
            }
            State::Band {
                from, mods: pressed, ..
            } => {
                let held = Mods {
                    shift: pressed.shift || mods.shift,
                    ..pressed
                };
                SelectTool::finish_band(from, at, held, cx)
            }
            State::Dragging {
                pressed,
                mods: held,
                moved,
                from,
                ..
            } => {
                let (steps, _) = drag_steps(cx, &moved, from, at, mods.alt);
                if steps == (0, 0) {
                    self.click(last, pressed, from, held, cx)
                } else {
                    // The re-solved routes, and the proposals unless Alt is held at the release.
                    let connect = cx.connect_on_move && !(held.alt || mods.alt);
                    ToolOutput::Commit(Box::new(release_command(cx, &moved, steps, connect)))
                }
            }
            moving @ State::Moving { .. } => {
                self.state = moving;
                self.last = last;
                ToolOutput::None
            }
            State::Segment {
                connection,
                mods: held,
                line,
                part,
                from,
                ..
            } => {
                let steps = part_steps(cx, &line, part, from, at);
                let grid = PageGridMap::new(cx.page.tables.grid);
                match moved_part(&line, part, steps, grid).filter(|_| steps != (0, 0)) {
                    Some(route) => ToolOutput::Commit(Box::new(route_command(connection, &route))),
                    // A press that did not move is a click where it was pressed, on what a click there picks: a
                    // junction on the wire, the next wire of an overlap (the overlap walk), else the wire itself.
                    None => {
                        let picked = cx.pick_stack(from).first().copied().unwrap_or(connection);
                        self.click(last, picked, from, held, cx)
                    }
                }
            }
        }
    }

    fn moved(&mut self, at: (i64, i64), alt: bool, cx: &ToolCx<'_>) -> ToolOutput {
        match self.state.clone() {
            State::Idle => {
                // A connection point within reach shows its ring, so a wire can be started at the zoom the page
                // fits at (the points were one or two pixels).
                let near = cp_near(cx, at);
                let was = std::mem::replace(&mut self.cp_hover, near);
                match near {
                    Some(p) if was != near => {
                        ToolOutput::Transient(Overlay::new(vec![OverlayItem::Marker {
                            at: p,
                            kind: super::MarkerKind::Cp,
                        }]))
                    }
                    None if was.is_some() => ToolOutput::Transient(Overlay::default()),
                    _ => ToolOutput::None,
                }
            }
            State::Moving { .. } => ToolOutput::None,
            State::Grip { .. } | State::BoxCp { .. } => self.box_drag(at, cx),
            State::Segment {
                connection,
                mods,
                line,
                part,
                from,
                ..
            } => {
                let steps = part_steps(cx, &line, part, from, at);
                let out = ToolOutput::Transient(part_overlay(cx, &line, part, steps));
                self.state = State::Segment {
                    connection,
                    mods,
                    line,
                    part,
                    from,
                    steps,
                };
                out
            }
            State::Link { at: from, .. } => {
                if !cx.within(from, at, CLICK_SLOP_PT) {
                    self.state = State::Idle;
                }
                ToolOutput::None
            }
            State::Pressed {
                entity,
                at: from,
                mods,
                drag,
            } => {
                if cx.within(from, at, CLICK_SLOP_PT) {
                    return ToolOutput::None;
                }
                if let Some(dragged) = drag {
                    let moved = moved_set(cx, dragged);
                    let (steps, guides) = drag_steps(cx, &moved, from, at, alt);
                    let out = self.move_out(cx, &moved, steps, guides);
                    self.origin = (cx.selection.generation, cx.page.rev);
                    self.state = State::Dragging {
                        pressed: entity,
                        mods,
                        moved,
                        from,
                        steps,
                        readout: readout(cx, steps),
                    };
                    return out;
                }
                self.state = State::Band { from, to: at, mods };
                SelectTool::band(from, at)
            }
            State::Band { from, mods, .. } => {
                self.state = State::Band { from, to: at, mods };
                SelectTool::band(from, at)
            }
            State::Dragging {
                pressed,
                mods,
                moved,
                from,
                ..
            } => {
                let (steps, guides) = drag_steps(cx, &moved, from, at, alt);
                let out = self.move_out(cx, &moved, steps, guides);
                self.state = State::Dragging {
                    pressed,
                    mods,
                    moved,
                    from,
                    steps,
                    readout: readout(cx, steps),
                };
                out
            }
        }
    }

    fn key(&mut self, key: ToolKey, cx: &ToolCx<'_>) -> ToolOutput {
        if self.state != State::Idle {
            return ToolOutput::None;
        }
        let reps = selected_reps(cx.selection, cx.page);
        let orient = match reps.as_slice() {
            [one] => cx
                .page
                .tables
                .reps
                .iter()
                .find(|r| r.id == one.0)
                .map(|r| r.orient),
            _ => None,
        };
        match transform_command(key, &reps, orient) {
            Some(cmd) => ToolOutput::Commit(cmd),
            None => ToolOutput::None,
        }
    }
}

impl Tool for SelectTool {
    fn name(&self) -> &'static str {
        "select"
    }

    fn reads_selection(&self) -> bool {
        true
    }

    fn state(&self) -> &'static str {
        match &self.panel {
            Some(PanelPress { gesture: Some(_), .. } | PanelPress { moved: Some(_), .. }) => {
                return "dragging";
            }
            Some(_) => return "pressed",
            None => {}
        }
        match &self.text {
            Some(TextPress { to: Some(_), .. }) => return "dragging",
            Some(_) => return "pressed",
            None => {}
        }
        match self.state {
            State::Idle | State::Link { .. } => "idle",
            State::Pressed { .. } => "pressed",
            State::Band { .. } => "rubber-band",
            State::Dragging { .. } | State::Segment { .. } | State::Grip { .. } | State::BoxCp { .. } => {
                "dragging"
            }
            State::Moving { .. } => "moving",
        }
    }

    fn on_event(&mut self, ev: &CanvasEvent, cx: &ToolCx<'_>) -> ToolOutput {
        // A press on a placement or a carrier of a panel page.
        if cx.page.panel.is_some()
            && let Some(out) = self.panel_event(ev, cx)
        {
            return out;
        }
        // A press on a text of the one selected symbol.
        if cx.page.panel.is_none()
            && let Some(out) = self.text_event(ev, cx)
        {
            return out;
        }
        match ev {
            CanvasEvent::Press {
                at,
                button: Button::Primary,
                mods,
            } => {
                if matches!(self.state, State::Moving { .. }) {
                    return ToolOutput::None;
                }
                self.state = State::Idle;
                self.press(*at, *mods, cx)
            }
            CanvasEvent::Release {
                at,
                button: Button::Primary,
                mods,
            } => self.release(*at, *mods, cx),
            CanvasEvent::Press { .. } | CanvasEvent::Release { .. } => ToolOutput::None,
            CanvasEvent::PointerMove { at, mods } => self.moved(*at, mods.alt, cx),
            CanvasEvent::CursorMove { at } => {
                self.cursor = Some(*at);
                if let State::Moving { moved, from, .. } = self.state.clone() {
                    let steps = steps_between(cx, from, *at);
                    let out = self.move_out(cx, &moved, steps, Vec::new());
                    self.state = State::Moving {
                        moved,
                        from,
                        steps,
                        readout: readout(cx, steps),
                    };
                    return out;
                }
                ToolOutput::None
            }
            CanvasEvent::Activate => {
                if let State::Moving { moved, steps, .. } = self.state.clone() {
                    self.state = State::Idle;
                    return if steps == (0, 0) {
                        ToolOutput::Cancel
                    } else {
                        ToolOutput::Commit(Box::new(release_command(cx, &moved, steps, cx.connect_on_move)))
                    };
                }
                let Some(at) = self.cursor else {
                    return ToolOutput::None;
                };
                self.state = State::Idle;
                match self.press(at, Mods::default(), cx) {
                    ToolOutput::None | ToolOutput::Transient(_) => self.release(at, Mods::default(), cx),
                    other => other,
                }
            }
            CanvasEvent::Dwell { ms } if *ms >= super::PREVIEW_DWELL_MS => match &self.state {
                State::Dragging { moved, steps, .. } | State::Moving { moved, steps, .. }
                    if *steps != (0, 0) =>
                {
                    ToolOutput::Preview(Box::new(move_command(&cx.page.tables, moved, *steps)))
                }
                State::Segment {
                    connection,
                    line,
                    part,
                    steps,
                    ..
                } if *steps != (0, 0) => {
                    let grid = PageGridMap::new(cx.page.tables.grid);
                    match moved_part(line, *part, *steps, grid) {
                        Some(route) => ToolOutput::Preview(Box::new(route_command(*connection, &route))),
                        None => ToolOutput::None,
                    }
                }
                State::Grip { .. } | State::BoxCp { .. } => match self.box_command(cx) {
                    Ok(Some(cmd)) => ToolOutput::Preview(cmd),
                    Ok(None) => ToolOutput::None,
                    Err(reason_key) => ToolOutput::Refused(reason_key),
                },
                _ => ToolOutput::None,
            },
            CanvasEvent::Escape => {
                if self.state == State::Idle {
                    ToolOutput::None
                } else {
                    self.state = State::Idle;
                    ToolOutput::Cancel
                }
            }
            CanvasEvent::Key(key) => self.key(*key, cx),
            CanvasEvent::Dwell { .. } | CanvasEvent::Back | CanvasEvent::Text(_) => ToolOutput::None,
        }
    }

    fn follows(&self, cmd: &dyn super::DynCommand) -> super::Follows {
        let name = cmd.name();
        // After a move or a transform, the selection is what moved, texts, graphics and boxes too (one selection
        // change, no command); a move into a valve terminal's box says where the device sits now.
        let moved = matches!(name, MoveReps::NAME | TransformReps::NAME).then(|| {
            let any = AnyCommand::of(cmd).ok();
            let reps: Vec<String> = match any
                .as_ref()
                .map(|a| (a.parse::<MoveReps>(), a.parse::<TransformReps>()))
            {
                Some((Ok(Some(m)), _)) => (m.reps.iter().map(ToString::to_string))
                    .chain(m.items.iter().map(ToString::to_string))
                    .collect(),
                Some((_, Ok(Some(t)))) => t.reps.iter().map(ToString::to_string).collect(),
                _ => Vec::new(),
            };
            super::MovedReps {
                reps,
                seat: name == MoveReps::NAME,
                turn: name == TransformReps::NAME,
            }
        });
        super::Follows {
            layout: super::layout::layout_follows(cmd),
            moved,
            ..super::Follows::default()
        }
    }

    fn status_hint(&self) -> super::Hint {
        match self.state {
            State::Grip { held: true, .. } => {
                super::Hint::new(key!("hint-box-pins-room"), &[super::ENTER, super::ESCAPE])
            }
            State::Dragging { .. }
            | State::Moving { .. }
            | State::Segment { .. }
            | State::Grip { .. }
            | State::BoxCp { .. } => {
                super::Hint::new(key!("hint-select-move"), &[super::ENTER, super::ESCAPE])
            }
            // Which way the band is drawn says what it takes (doc 16 §4.6).
            State::Band { from, to, .. } if from != to => super::Hint::plain(if to.0 >= from.0 {
                key!("hint-select-band-encloses")
            } else {
                key!("hint-select-band-touches")
            }),
            State::Idle if self.cp_hover.is_some() => {
                super::Hint::new(key!("hint-select-cp"), &["tool.wire"])
            }
            _ => super::Hint::plain(key!("hint-select")),
        }
    }

    fn wants_hover(&self) -> bool {
        true
    }

    /// A double click on a free text opens it for editing (the host turns `tool.finish` into text edit).
    fn finishes_on_double_click(&self) -> bool {
        true
    }

    fn ghost(&self) -> Option<Ghost> {
        if let Some(g) = self.panel.as_ref().and_then(|p| p.gesture.as_ref()) {
            return g.ghost();
        }
        match &self.state {
            State::Dragging {
                moved,
                steps,
                readout,
                ..
            }
            | State::Moving {
                moved,
                steps,
                readout,
                ..
            } => Some(Ghost::Move {
                count: moved.len(),
                steps: *steps,
                readout: readout.clone(),
                proposals: self.proposals.clone(),
                connect: self.connect,
            }),
            _ => None,
        }
    }

    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }

    fn on_preview(&mut self, info: &super::PreviewInfo) -> Option<Overlay> {
        let g = self.panel.as_mut()?.gesture.as_mut()?;
        g.on_preview(info);
        Some(g.overlay())
    }

    fn conflict_lines(&self) -> Vec<Vec<(i64, i64)>> {
        self.panel
            .as_ref()
            .and_then(|p| p.gesture.as_ref())
            .map(super::layout::LayoutGesture::conflict_lines)
            .unwrap_or_default()
    }

    fn layout_gesture(&self) -> Option<&super::layout::LayoutGesture> {
        self.panel.as_ref().and_then(|p| p.gesture.as_ref())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ew_units::{Nm, Pt2};

    fn rect(x0: i64, y0: i64, x1: i64, y1: i64) -> Rect {
        Rect::from_points(Pt2::new(Nm(x0), Nm(y0)), Pt2::new(Nm(x1), Nm(y1)))
    }

    fn e(n: u128) -> EntityRef {
        EntityRef(format!("{n:032x}").parse().unwrap())
    }

    /// A band lists what it selects in reading order of each entity's centre (y, then x), ties by ID; never in
    /// paint order, which follows the IDs.
    #[test]
    fn a_band_selects_in_reading_order_not_in_paint_order() {
        // Painted by ID: 1 (lower right), 2 (upper left, two rectangles), 3 (upper right), 4 and 5 at one point.
        let entities = vec![
            (e(1), rect(50, 50, 60, 60)),
            (e(2), rect(0, 0, 10, 10)),
            (e(3), rect(50, 0, 60, 10)),
            (e(2), rect(0, 20, 10, 30)),
            (e(5), rect(70, 70, 80, 80)),
            (e(4), rect(70, 70, 80, 80)),
        ];
        // Entity 2's centre is that of its two rectangles together, (5, 15): after 3's (55, 5).
        assert_eq!(
            band_selection(&entities, rect(-5, -5, 100, 100), true),
            [e(3), e(2), e(1), e(4), e(5)]
        );
        assert_eq!(
            band_selection(&entities, rect(-5, -5, 100, 12), false),
            [e(3), e(2)]
        );
        assert_eq!(band_selection(&entities, rect(-5, -5, 100, 12), true), [e(3)]);
    }
}
