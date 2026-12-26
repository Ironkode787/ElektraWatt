// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The chips of a canvas (doc 16a §7.3 to §7.5): the tool overlay's labels (the Place ghost's one
//! label with the tag it will get; the measurement readout), the highlights' name chips and the kept
//! preview's semantic ghost (its header with the command and status, one chip per changed tag or cross-reference
//! text), each placed by `ew-viewmodel`'s one rule, [`place_chip`], in that order, so that a later chip
//! keeps off the earlier ones.
//!
//! **Obstacles**: the outside of the canvas, the frame-statistics panel, the chrome the caller reports
//! over the canvas (the tool HUD, the zoom control and the tool options card,
//! [`crate::canvas::CanvasHost::set_chrome_obstacles`]), the
//! pointer's 16-point box, and every chip placed before. **Targets**: a label stands by its point, and the label
//! of a floating shape (the Place ghost) by the shape's outline together with the pointer's reach around its
//! point, so it stands still beside the shape while the pointer moves it ([`floating_target`]); a
//! highlight's name chip by the first vertex of its first drawn wire; a tag change by the printed tag text of
//! the device's first representation on the page (`TableRep::tag_at`), else the top-left corner of its body (the
//! change of a device the page does not draw yet has no chip: the floating shape's label names its tag); a
//! cross-reference change by its representation's body; the header right above the first placed change (its target is a point 8 points left of that chip's top-left corner, so the rule's
//! preferred anchor is straight above it); changes the page does not draw, and the header without a placed change,
//! stack from the canvas's top-left corner, below the chrome there ([`clear_corner`]).
//!
//! **Look** (doc 16a §7.4, §4.6): a canvas chip is `canvas.chip` (the inverse surface at 94 %) with
//! `canvas.chip_text` in `type.small`, `radius.sm`, `space.2` by `space.1` padding and `elevation.1`; a highlight
//! name chip is filled with its slot's hue with a black `type.caption` SemiBold label, `radius.sm`, 20 points high
//! (the mockup). A chip that found no free place is drawn at 80 % opacity.
//!
//! [`plan`] is the layout (deterministic for equal input and fonts), [`paint`] draws it; the window keeps the plan of
//! the last frame for tests. Chips are never composited into `canvas.snapshot`; `ui.describe` lists the labels and
//! the preview.

use egui::{Pos2, Rect, Ui, Vec2};
use ew_render2d::view::DrawTransform;
use ew_viewmodel::canvas::CanvasModel;
use ew_viewmodel::canvas::chip::{self as vm, FADED_OPACITY, place_chip};
use ew_viewmodel::highlight::{MAX_HIGHLIGHTS, SLOT_COLOURS};
use ew_viewmodel::key;
use ew_viewmodel::shell::ShellModel;
use ew_viewmodel::strings;
use ew_viewmodel::tools::{self, OverlayItem, PreviewStatus};

use crate::theme::{Rgba, Tokens, TypeToken};

/// What a chip shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ChipKind {
    /// A tool overlay label (the Place ghost's label, a measurement readout).
    Label,
    /// A highlight's name chip, with its slot.
    Highlight(u8),
    /// The kept preview's header (command and status).
    PreviewHeader,
    /// One change of the kept preview (`before → after`).
    PreviewChange,
}

/// One chip of a canvas as [`plan`] places it.
#[derive(Clone, PartialEq, Debug)]
pub struct CanvasChip {
    /// What it shows.
    pub kind: ChipKind,
    /// Its text.
    pub text: String,
    /// Its frame in points (the fill's rectangle).
    pub rect: Rect,
    /// No candidate place was free: drawn at the preferred anchor at 80 % opacity.
    pub faded: bool,
    /// The fill (before the fade).
    pub fill: Rgba,
    /// The text colour (before the fade).
    pub text_colour: Rgba,
    /// The corner radius.
    pub radius: f32,
}

/// The height of a highlight name chip (doc 16a §4.6, the mockup's 20 px).
pub const HIGHLIGHT_CHIP_HEIGHT: f32 = 20.0;

/// The chip rule's offset (8 points) in egui's type.
const OFFSET: f32 = vm::CHIP_OFFSET;

/// What a canvas's chips are placed from.
pub struct ChipInput<'a> {
    /// The canvas pane (points); its top-left corner is the pane's origin.
    pub rect: Rect,
    /// Physical pixels per point.
    pub ppp: f32,
    /// Sheet nm to the pane's physical pixels.
    pub transform: &'a DrawTransform,
    /// The group of the canvas.
    pub group: usize,
    /// Whether the group has the focus: only the focused canvas shows the tool's labels and the preview.
    pub focused: bool,
    /// The statistics panel and the chrome over the canvas (points).
    pub obstacles: &'a [Rect],
    /// The pointer, when it is over the canvas.
    pub pointer: Option<Pos2>,
}

fn to_vm(r: Rect) -> vm::Rect {
    vm::Rect::from_min_max(vm::Pos2::new(r.min.x, r.min.y), vm::Pos2::new(r.max.x, r.max.y))
}

fn from_vm(r: vm::Rect) -> Rect {
    Rect::from_min_max(Pos2::new(r.min.x, r.min.y), Pos2::new(r.max.x, r.max.y))
}

fn point(p: Pos2) -> vm::Rect {
    vm::Rect::point(vm::Pos2::new(p.x, p.y))
}

/// The font of a highlight name chip: `type.caption` SemiBold.
fn caption_semibold(t: &Tokens) -> TypeToken {
    TypeToken {
        semibold: true,
        ..t.type_caption
    }
}

/// `texts` without the entries that read the same as an earlier one (the first keeps its place).
fn drop_repeats<T>(texts: &mut Vec<(String, T)>) {
    let mut seen = std::collections::BTreeSet::new();
    texts.retain(|(text, _)| seen.insert(text.clone()));
}

/// `chip` moved the least that puts it inside `bounds`; when it is larger than `bounds`, its top left stays in.
fn clamp_inside(chip: Rect, bounds: Rect) -> Rect {
    let dx = (bounds.right() - chip.right())
        .min(0.0)
        .max(bounds.left() - chip.left());
    let dy = (bounds.bottom() - chip.bottom())
        .min(0.0)
        .max(bounds.top() - chip.top());
    chip.translate(Vec2::new(dx, dy))
}

/// The nearest place for a chip whose candidates are all taken (doc 16a §7.4): stacked inward from
/// its first candidate `first` (moved inside `bounds`) by its height and `gap`, towards the canvas's vertical middle,
/// the first that overlaps none of the `chips` already placed and stays inside `bounds`; `None` when there is none.
fn stack_inward(first: Rect, chips: &[Rect], bounds: Rect, gap: f32) -> Option<Rect> {
    let mut at = clamp_inside(first, bounds);
    let step = (at.height() + gap).max(1.0);
    let step = if at.center().y <= bounds.center().y {
        step
    } else {
        -step
    };
    while bounds.contains_rect(at) {
        if !chips.iter().any(|c| to_vm(*c).overlaps(&to_vm(at))) {
            return Some(at);
        }
        at = at.translate(Vec2::new(0.0, step));
    }
    None
}

/// The places taken so far and the pointer.
struct Placer<'u> {
    ui: &'u Ui,
    tokens: &'u Tokens,
    obstacles: Vec<vm::Rect>,
    pointer: Option<vm::Pos2>,
    /// The canvas: a chip no candidate fits for is clamped inside it.
    bounds: Rect,
    out: Vec<CanvasChip>,
}

impl Placer<'_> {
    /// The size of a chip of `kind` showing `text`.
    fn size(&self, kind: ChipKind, text: &str) -> Vec2 {
        let t = self.tokens;
        let (font, pad) = match kind {
            ChipKind::Highlight(_) => (caption_semibold(t), Vec2::new(t.space_3, 0.0)),
            _ => (t.type_small, Vec2::new(t.space_2, t.space_1)),
        };
        let galley = self.ui.painter().layout_no_wrap(
            text.to_owned(),
            crate::theme::font(&font),
            crate::theme::NO_TINT,
        );
        let s = galley.size() + 2.0 * pad;
        match kind {
            ChipKind::Highlight(_) => Vec2::new(s.x, HIGHLIGHT_CHIP_HEIGHT),
            _ => s,
        }
    }

    /// Places a chip of `kind` showing `text` by `target` and returns its frame.
    fn put(&mut self, kind: ChipKind, text: String, target: vm::Rect) -> Rect {
        let t = self.tokens;
        let size = self.size(kind, &text);
        let p = place_chip(
            target,
            vm::Vec2::new(size.x, size.y),
            &self.obstacles,
            self.pointer,
        );
        // Doc 16a §7.4: where no candidate is free the chip stacks inward clear of the chips placed
        // so far; where that finds no place it stands at the rule's first candidate, faded; that one
        // may lie off the canvas, so the chip is moved in (its top left wins in a canvas too small for it).
        let placed: Vec<Rect> = self.out.iter().map(|c| c.rect).collect();
        let stacked = p
            .faded
            .then(|| stack_inward(from_vm(p.rect), &placed, self.bounds, t.space_1))
            .flatten();
        let faded = p.faded && stacked.is_none();
        let rect = match stacked {
            Some(rect) => rect,
            None if p.faded => clamp_inside(from_vm(p.rect), self.bounds),
            None => from_vm(p.rect),
        };
        self.push(kind, text, rect, faded)
    }

    /// A chip of `kind` showing `text` beyond `at` the way to `towards` (`Anchor::Beyond`: a terminal's clamp letter
    /// beyond its end), its near edge `space.1` from `at`; the candidate rule does not move it.
    fn put_beyond(&mut self, kind: ChipKind, text: String, at: Pos2, towards: Pos2) -> Rect {
        let size = self.size(kind, &text);
        let way = (towards - at).normalized();
        // From the point to the chip's centre: the gap, and half the chip's extent along the way.
        let reach = self.tokens.space_1 + (way.x.abs() * size.x + way.y.abs() * size.y) / 2.0;
        self.push(kind, text, Rect::from_center_size(at + way * reach, size), false)
    }

    /// A chip of `kind` showing `text` centred on `at`, for a label whose point means it (a duct's fill); the candidate
    /// rule does not move it.
    fn put_centred(&mut self, kind: ChipKind, text: String, at: Pos2) -> Rect {
        let size = self.size(kind, &text);
        self.push(kind, text, Rect::from_center_size(at, size), false)
    }

    /// Adds the chip of `kind` showing `text` in `rect`, an obstacle for the chips placed after it.
    fn push(&mut self, kind: ChipKind, text: String, rect: Rect, faded: bool) -> Rect {
        let t = self.tokens;
        self.obstacles.push(to_vm(rect));
        let (fill, text_colour) = match kind {
            ChipKind::Highlight(slot) => {
                let (r, g, b) = SLOT_COLOURS[usize::from(slot) % MAX_HIGHLIGHTS];
                (Rgba { r, g, b, a: u8::MAX }, t.canvas_highlight_label)
            }
            _ => (t.canvas_chip, t.canvas_chip_text),
        };
        self.out.push(CanvasChip {
            kind,
            text,
            rect,
            faded,
            fill,
            text_colour,
            radius: t.radius_sm,
        });
        rect
    }
}

/// The chips of the canvas of `input.group` (see the module documentation), in paint order.
pub fn plan(ui: &Ui, input: &ChipInput<'_>, canvas: &CanvasModel, shell: &ShellModel) -> Vec<CanvasChip> {
    let tokens = crate::theme::current(ui.ctx());
    let mut obstacles: Vec<vm::Rect> = vm::outside(to_vm(input.rect)).to_vec();
    obstacles.extend(input.obstacles.iter().copied().map(to_vm));
    let mut placer = Placer {
        ui,
        tokens: &tokens,
        obstacles,
        pointer: input.pointer.map(|p| vm::Pos2::new(p.x, p.y)),
        bounds: input.rect,
        out: Vec::new(),
    };
    let screen = |at: (i64, i64)| {
        let (x, y) = input.transform.to_screen((at.0 as f64, at.1 as f64));
        input.rect.min + Vec2::new(x as f32, y as f32) / input.ppp
    };
    if input.focused {
        let overlay = shell.tool_overlay();
        let floating = floating_bounds(overlay, canvas, &screen);
        // The labels that keep their place first, so that the others stand clear of them.
        for item in &overlay.items {
            if let OverlayItem::Label { at, text, anchor } = item
                && let tools::Anchor::Beyond { towards } = anchor
            {
                placer.put_beyond(ChipKind::Label, text.clone(), screen(*at), screen(*towards));
            }
        }
        for item in &overlay.items {
            if let OverlayItem::Label { at, text, anchor } = item {
                match (floating, anchor) {
                    (_, tools::Anchor::Beyond { .. }) => {}
                    // The pointer moves the shape, so its box is inside the target already: the label keeps its
                    // place beside the shape.
                    (Some(shape), tools::Anchor::Beside) => {
                        let target = floating_target(shape, screen(*at), reach(canvas, &screen));
                        let pointer = placer.pointer.take();
                        placer.put(ChipKind::Label, text.clone(), to_vm(target));
                        placer.pointer = pointer;
                    }
                    (None, tools::Anchor::Beside) => {
                        placer.put(ChipKind::Label, text.clone(), point(screen(*at)));
                    }
                }
            }
        }
    }
    for (item, _) in shell.highlight_overlay(input.group) {
        let OverlayItem::Highlight { polylines, slot } = item else {
            continue;
        };
        let Some(first) = polylines.first().and_then(|l| l.first()) else {
            continue;
        };
        let name = shell
            .highlights()
            .items()
            .iter()
            .find(|h| h.slot == slot)
            .map(|h| h.name.clone())
            .unwrap_or_default();
        placer.put(ChipKind::Highlight(slot), name, point(screen(*first)));
    }
    if input.focused {
        preview(&mut placer, input, canvas, shell, &screen);
    }
    // An open cabinet Route card's chip on each duct, its fill where fullest, and the note of the wires that leave for
    // the door where they leave the plate; a selected duct's fill chip on its fullest piece (doc 12-3d §12.5).
    let marks = shell.cabinet_marks(input.group);
    let selected = shell
        .selected_duct_marks(input.group)
        .into_iter()
        .map(|m| (m.chip, m.words));
    for (at, words) in marks.chips.into_iter().chain(selected) {
        placer.put_centred(
            ChipKind::Label,
            words,
            screen(canvas.page().snapper.page_to_sheet(at)),
        );
    }
    // The Drive card's column: the actuator's tag and function, or "Choose the actuator" on its frame (doc 11 §7.1
    // rule 15). Its point is in sheet nm already.
    if let Some((at, words)) = shell.drive_marks(input.group).chip {
        placer.put(ChipKind::Label, words, point(screen(at)));
    }
    // A note stands beside its point, clear of the chips placed before it: Route's door note, and a selected wire's
    // chip and its door label.
    for (at, words) in marks
        .notes
        .into_iter()
        .chain(shell.selected_way_labels(input.group))
    {
        placer.put(
            ChipKind::Label,
            words,
            point(screen(canvas.page().snapper.page_to_sheet(at))),
        );
    }
    placer.out
}

/// The frame of the floating shape of `overlay` (its outline paths, the Place ghost), in points; `None` for an
/// overlay without one.
fn floating_bounds(
    overlay: &tools::Overlay,
    canvas: &CanvasModel,
    screen: &dyn Fn((i64, i64)) -> Pos2,
) -> Option<Rect> {
    let snapper = &canvas.page().snapper;
    let mut bounds: Option<Rect> = None;
    for item in &overlay.items {
        let OverlayItem::Paths { paths, transform } = item else {
            continue;
        };
        for p in tools::paths_on_sheet(paths, *transform, snapper).iter().flatten() {
            let p = screen(*p);
            bounds = Some(bounds.map_or(Rect::from_min_max(p, p), |b| b.union(Rect::from_min_max(p, p))));
        }
    }
    bounds
}

/// How far the pointer can stand from a floating shape's point, in points: half a step of the page's grid or the
/// reach of a snap to a connection point, whichever is more, and half the pointer's box.
fn reach(canvas: &CanvasModel, screen: &dyn Fn((i64, i64)) -> Pos2) -> f32 {
    let snapper = &canvas.page().snapper;
    let step = screen((snapper.sheet_of_index(1, 0), 0)).x - screen((snapper.sheet_of_index(0, 0), 0)).x;
    (step.abs() / 2.0).max(ew_viewmodel::pointer::CP_SNAP_PT as f32) + vm::POINTER_BOX / 2.0
}

/// The target of a floating shape's label: the shape's frame `shape` and the square of `reach` around its point
/// `at`. Both move with the shape alone, so the label stands still beside it whatever the pointer does inside.
pub fn floating_target(shape: Rect, at: Pos2, reach: f32) -> Rect {
    shape.union(Rect::from_center_size(at, Vec2::splat(2.0 * reach)))
}

/// The kept preview's chips (by the rule).
fn preview(
    placer: &mut Placer<'_>,
    input: &ChipInput<'_>,
    canvas: &CanvasModel,
    shell: &ShellModel,
    screen: &dyn Fn((i64, i64)) -> Pos2,
) {
    let (Some(p), Some(status)) = (shell.preview_state(), shell.preview_status()) else {
        return;
    };
    // A refusal the HUD line and the toast already say gets no chip that says there is no preview.
    if p.result.is_err() && shell.preview_refusal_in_hud() {
        return;
    }
    // A ready preview that changes no tag and no cross-reference text says nothing a chip should stand for (a route
    // edit, a move): the tool's readout and the HUD carry it.
    if status == PreviewStatus::Ready
        && p.result.is_ok()
        && p.derived.tags.is_empty()
        && p.derived.xrefs.is_empty()
    {
        return;
    }
    let title = strings::command_title(&p.name);
    let header = match (p.refusal_words(), status) {
        (Some(refusal), _) => strings::format(key!("preview-chip-failed"), &[title, &refusal]),
        (_, PreviewStatus::Stale) => strings::format(key!("preview-chip-stale"), &[title]),
        _ => strings::format(key!("preview-chip"), &[title]),
    };
    let page = canvas.page();
    let tables = &page.tables;
    let corner_of = |body: [i64; 4]| {
        screen(
            page.snapper
                .page_to_sheet((body[0].min(body[2]), body[1].min(body[3]))),
        )
    };
    // The Place tool's floating shape names the tag of its new device in its own label, so a device the page does
    // not draw yet gets no chip, and a preview that changes nothing else no header (three chips around
    // one ghost, each keeping off the others and the pointer, jumped about as it moved).
    let floating = matches!(
        shell.tool_ghost(),
        Some(tools::Ghost::Place { at_nm: Some(_), .. })
    );
    let mut texts: Vec<(String, Option<Pos2>)> = Vec::new();
    for c in &p.derived.tags {
        let id = c.key.as_uuid();
        let rep = tables.reps.iter().find(|r| r.device == Some(id));
        if floating && rep.is_none() {
            continue;
        }
        // By the printed tag text where the page tables give it, else by the body.
        let at = rep
            .map(|r| r.tag_at.map_or(r.body, |t| [t.0, t.1, t.0, t.1]))
            .map(corner_of);
        // A strip without a tag yet reads in words, never as "-?X?".
        let before = shell.device_tag_label(id, &c.before);
        texts.push((
            strings::format(key!("preview-chip-change"), &[&before, &c.after]),
            at,
        ));
    }
    for c in &p.derived.xrefs {
        let id = c.key.as_uuid();
        let at = tables.reps.iter().find(|r| r.id == id).map(|r| corner_of(r.body));
        // As the tags: a reference that prints on another page, or beside the floating symbol itself, says nothing here.
        if floating && at.is_none() {
            continue;
        }
        texts.push((
            strings::format(key!("preview-chip-change"), &[&c.before, &c.after]),
            at,
        ));
    }
    // A text that reads the same as an earlier one (a tag and a cross-reference both going from -103S2 to
    // -103S2) shows once.
    drop_repeats(&mut texts);
    texts.truncate(11);
    if floating && texts.is_empty() && p.result.is_ok() && status == PreviewStatus::Ready {
        return;
    }
    let start = placer.out.len();
    // The placed changes first, by their targets.
    let mut frames: Vec<Option<Rect>> = vec![None; texts.len()];
    for (k, (text, at)) in texts.iter().enumerate() {
        if let Some(at) = at {
            frames[k] = Some(placer.put(ChipKind::PreviewChange, text.clone(), point(*at)));
        }
    }
    // The header straight above the first placed change, else in the corner; the unplaced changes below it. The
    // corner lies clear of the chrome there (the tool options card at the canvas's top left).
    let t = placer.tokens;
    let corner = clear_corner(
        input.rect,
        input.rect.min + Vec2::splat(t.space_4 - OFFSET),
        placer.size(ChipKind::PreviewHeader, &header),
        input.obstacles,
        t.space_2,
    );
    let corner = point(corner);
    let head_target = frames
        .iter()
        .flatten()
        .next()
        .map_or(corner, |first| point(first.left_top() - Vec2::new(OFFSET, 0.0)));
    let head = placer.put(ChipKind::PreviewHeader, header, head_target);
    let mut chain = if frames.iter().flatten().next().is_some() {
        corner
    } else {
        point(head.left_bottom() - Vec2::new(OFFSET, 0.0))
    };
    for (k, (text, at)) in texts.iter().enumerate() {
        if at.is_none() {
            let r = placer.put(ChipKind::PreviewChange, text.clone(), chain);
            chain = point(r.left_bottom() - Vec2::new(OFFSET, 0.0));
            frames[k] = Some(r);
        }
    }
    // Paint and report order: the header, then the changes in the preview's order.
    let mut chips: Vec<CanvasChip> = placer.out.drain(start..).collect();
    let head_index = chips
        .iter()
        .position(|c| c.kind == ChipKind::PreviewHeader)
        .unwrap_or(0);
    let head_chip = chips.remove(head_index);
    let mut ordered = vec![head_chip];
    for frame in frames.into_iter().flatten() {
        if let Some(i) = chips.iter().position(|c| c.rect == frame) {
            ordered.push(chips.remove(i));
        }
    }
    ordered.extend(chips);
    placer.out.extend(ordered);
}

/// The target in the canvas `canvas`'s corner that the preview's unplaced chips stack from: `corner`, moved down until
/// a chip of `size` below right of it (the rule's candidate there) overlaps none of the chrome `obstacles`, `gap`
/// under the lowest one it met (the preview chip lies below the tool options card, never behind it). A corner
/// pushed past the canvas's bottom stays where it was (the rule then fades the chip).
pub fn clear_corner(canvas: Rect, corner: Pos2, size: Vec2, obstacles: &[Rect], gap: f32) -> Pos2 {
    let mut at = corner;
    for _ in 0..=obstacles.len() {
        let chip = Rect::from_min_size(at + Vec2::splat(OFFSET), size);
        match obstacles.iter().find(|o| to_vm(**o).overlaps(&to_vm(chip))) {
            Some(o) => at.y = o.bottom() + gap - OFFSET,
            None => break,
        }
    }
    if at.y + OFFSET + size.y > canvas.bottom() {
        corner
    } else {
        at
    }
}

/// The places of the wire-colour view's code chips in a canvas `bounds`, each code
/// `(anchor, size)` by doc 16a §7.4's rule, in order: [`place_chip`] by its anchor (its stroke's middle in its lane)
/// clear of the canvas's outside, of the codes placed before it, of `obstacles` and of the `pointer`'s box; where every
/// candidate is taken, the nearest place stacked inward (`gap` apart) clear of the same; only where there is none, the
/// first candidate, faded (`true`). `obstacles` are what doc 16a §7.4 names besides: the HUD, the
/// frame-statistics panel, the other chips and the drawing's printed texts.
pub fn wire_code_chips(
    bounds: Rect,
    codes: &[(Pos2, Vec2)],
    gap: f32,
    obstacles: &[Rect],
    pointer: Option<Pos2>,
) -> Vec<(Rect, bool)> {
    let mut taken: Vec<Rect> = obstacles.to_vec();
    let mut obstacles: Vec<vm::Rect> = vm::outside(to_vm(bounds)).to_vec();
    obstacles.extend(taken.iter().copied().map(to_vm));
    let pointer = pointer.map(|p| vm::Pos2::new(p.x, p.y));
    // The stack keeps off the pointer's box as the rule's candidates do.
    taken.extend(pointer.map(|p| from_vm(vm::pointer_box(p))));
    let mut out = Vec::new();
    for (anchor, size) in codes {
        let p = place_chip(point(*anchor), vm::Vec2::new(size.x, size.y), &obstacles, pointer);
        let stacked = p
            .faded
            .then(|| stack_inward(from_vm(p.rect), &taken, bounds, gap))
            .flatten();
        let faded = p.faded && stacked.is_none();
        let rect = match stacked {
            Some(rect) => rect,
            None if p.faded => clamp_inside(from_vm(p.rect), bounds),
            None => from_vm(p.rect),
        };
        obstacles.push(to_vm(rect));
        taken.push(rect);
        out.push((rect, faded));
    }
    out
}

/// The colour `c` at the chip's opacity.
fn faded(c: Rgba, faded: bool) -> egui::Color32 {
    let c = c.color32();
    if faded { c.gamma_multiply(FADED_OPACITY) } else { c }
}

/// Paints `chips` in `clip`.
pub fn paint(ui: &Ui, clip: Rect, chips: &[CanvasChip]) {
    let t = crate::theme::current(ui.ctx());
    let painter = ui.painter_at(clip);
    for chip in chips {
        let font = match chip.kind {
            ChipKind::Highlight(_) => caption_semibold(&t),
            _ => t.type_small,
        };
        if !matches!(chip.kind, ChipKind::Highlight(_)) {
            let shadow = crate::theme::shadow(&t.elevation_1);
            painter.add(shadow.as_shape(chip.rect, crate::theme::radius(chip.radius)));
        }
        painter.rect_filled(
            chip.rect,
            crate::theme::radius(chip.radius),
            faded(chip.fill, chip.faded),
        );
        let colour = faded(chip.text_colour, chip.faded);
        let galley = painter.layout_no_wrap(chip.text.clone(), crate::theme::font(&font), colour);
        let at = chip.rect.center() - galley.size() / 2.0;
        painter.galley(at, galley, colour);
    }
}

/// The frame of the link preview popup: a popover (doc 16a §6.13's surface: `elevation.1`, a 1-px
/// `color.border.default` outline) around `rect` and the target's folio as a canvas chip above it, with `go` (how to go
/// there) on a line under the folio.
pub fn paint_popup_frame(ui: &Ui, clip: Rect, rect: Rect, folio: &str, go: &str) {
    let t = crate::theme::current(ui.ctx());
    let painter = ui.painter_at(clip);
    painter.add(crate::theme::shadow(&t.elevation_1).as_shape(rect, crate::theme::SQUARE));
    painter.rect_stroke(
        rect,
        crate::theme::SQUARE,
        crate::theme::stroke(t.border_width, t.border_default),
        egui::StrokeKind::Outside,
    );
    let text = strings::format(key!("link-preview-title"), &[folio]);
    let galley = painter.layout_no_wrap(
        text,
        crate::theme::font(&t.type_small),
        t.canvas_chip_text.color32(),
    );
    let go = painter.layout_no_wrap(
        go.to_owned(),
        crate::theme::font(&t.type_small),
        t.canvas_chip_text.color32(),
    );
    let pad = Vec2::new(t.space_2, t.space_1);
    let size = Vec2::new(
        galley.size().x.max(go.size().x),
        galley.size().y + t.space_1 + go.size().y,
    );
    let frame = Rect::from_min_size(
        rect.left_top() - Vec2::new(0.0, t.space_2 + size.y + 2.0 * pad.y),
        size + 2.0 * pad,
    );
    painter.rect_filled(frame, crate::theme::radius(t.radius_sm), t.canvas_chip.color32());
    let go_at = frame.min + pad + Vec2::new(0.0, galley.size().y + t.space_1);
    painter.galley(frame.min + pad, galley, t.canvas_chip_text.color32());
    painter.galley(go_at, go, t.canvas_chip_text.color32());
}

#[cfg(test)]
mod tests {
    use egui::{Rect, pos2, vec2};

    use super::{OFFSET, clamp_inside, clear_corner, drop_repeats};

    /// A chip no candidate was free for is moved inside the canvas: off its left and top edges
    /// by the least, off its right and bottom edges by the least, and in a canvas too small it keeps its top left.
    #[test]
    fn a_chip_with_no_free_candidate_is_clamped_inside_the_canvas() {
        let canvas = Rect::from_min_max(pos2(100.0, 50.0), pos2(500.0, 300.0));
        let chip = |x: f32, y: f32| Rect::from_min_size(pos2(x, y), vec2(120.0, 20.0));
        assert_eq!(
            clamp_inside(chip(150.0, 80.0), canvas),
            chip(150.0, 80.0),
            "inside: untouched"
        );
        assert_eq!(
            clamp_inside(chip(60.0, 30.0), canvas),
            chip(100.0, 50.0),
            "off the top left"
        );
        assert_eq!(
            clamp_inside(chip(450.0, 290.0), canvas),
            chip(380.0, 280.0),
            "off the bottom right"
        );
        let small = Rect::from_min_size(pos2(100.0, 50.0), vec2(80.0, 10.0));
        assert_eq!(
            clamp_inside(chip(60.0, 30.0), small),
            chip(100.0, 50.0),
            "larger than the canvas"
        );
    }

    /// At the floor's canvas the placer puts a chip whose every candidate is taken (the whole canvas is an
    /// obstacle) inside the canvas, though its first candidate lies above the canvas's top left corner.
    /// The chips that follow it at the same target stack inward (down from the top corner), clear of one
    /// another and whole; where the canvas has no such place left the chip is faded, inside the canvas.
    #[test]
    fn the_placer_clamps_a_chip_with_no_free_candidate() {
        use crate::theme::{Density, Theme, tokens};
        use ew_viewmodel::canvas::chip as vm;
        let t = tokens(Theme::Light, Density::Comfortable);
        let canvas = Rect::from_min_max(pos2(328.0, 125.0), pos2(1224.0, 758.0));
        let ctx = egui::Context::default();
        let mut checked = false;
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            let mut obstacles = vm::outside(super::to_vm(canvas)).to_vec();
            obstacles.push(super::to_vm(canvas));
            let mut placer = super::Placer {
                ui,
                tokens: &t,
                obstacles,
                pointer: None,
                bounds: canvas,
                out: Vec::new(),
            };
            let at = super::point(canvas.min + vec2(2.0, 2.0));
            let mut frames = Vec::new();
            for text in ["Preview: Place device", "-K1 → -K2", "-X1 → -X2"] {
                frames.push(placer.put(super::ChipKind::PreviewChange, text.to_owned(), at));
            }
            for (k, frame) in frames.iter().enumerate() {
                assert!(!placer.out[k].faded, "{k}: placed, not faded");
                assert!(canvas.contains_rect(*frame), "{frame:?} inside {canvas:?}");
                for other in &frames[..k] {
                    assert!(!frame.intersects(*other), "{frame:?} clear of {other:?}");
                }
            }
            assert!(
                frames[1].top() > frames[0].top(),
                "stacked down from the top corner"
            );
            // A canvas two chips high: the third chip finds no place and is faded, inside it.
            let short = Rect::from_min_size(
                canvas.min,
                vec2(canvas.width(), 2.0 * frames[0].height() + t.space_1),
            );
            placer.bounds = short;
            placer.out.clear();
            let mut faded = Vec::new();
            for text in ["a", "b", "c"] {
                let frame = placer.put(super::ChipKind::PreviewChange, text.to_owned(), at);
                assert!(short.contains_rect(frame), "{frame:?} inside {short:?}");
                faded.push(placer.out.last().unwrap().faded);
            }
            assert_eq!(faded, [false, false, true]);
            checked = true;
        });
        // The font atlas the pass built is never uploaded here.
        out.textures_delta.clear();
        assert!(checked);
    }

    /// The preview's texts drop an exact repeat (a tag and a cross-reference that both read "-103S2 →
    /// -103S2" show once), the first keeping its place; texts that differ stay.
    #[test]
    fn the_preview_shows_a_text_that_repeats_once() {
        let mut texts = vec![
            ("-103S2 → -103S2".to_owned(), Some(1)),
            ("-103S1 → -103S3".to_owned(), None),
            ("-103S2 → -103S2".to_owned(), None),
        ];
        drop_repeats(&mut texts);
        assert_eq!(
            texts,
            [
                ("-103S2 → -103S2".to_owned(), Some(1)),
                ("-103S1 → -103S3".to_owned(), None)
            ]
        );
    }

    /// The preview's corner moves below the tool options card at the canvas's top left, and stays put when
    /// nothing is there or when below the card would leave the canvas.
    #[test]
    fn the_preview_corner_lies_clear_of_the_tool_options_card() {
        let canvas = Rect::from_min_max(pos2(530.0, 150.0), pos2(1870.0, 1070.0));
        let corner = canvas.min + vec2(12.0 - OFFSET, 12.0 - OFFSET);
        let size = vec2(200.0, 20.0);
        // The card starts a little below the chip's top: it still overlaps the chip.
        let card = Rect::from_min_max(pos2(541.0, 165.0), pos2(843.0, 240.0));
        let at = clear_corner(canvas, corner, size, &[card], 4.0);
        let chip = Rect::from_min_size(at + vec2(OFFSET, OFFSET), size);
        assert_eq!(chip.top(), card.bottom() + 4.0, "below the card, a gap under it");
        assert_eq!(chip.left(), canvas.left() + 12.0, "in the same column");
        // Nothing there, or chrome elsewhere (the HUD at the bottom): the corner stays.
        assert_eq!(clear_corner(canvas, corner, size, &[], 4.0), corner);
        let hud = Rect::from_min_max(pos2(1000.0, 1020.0), pos2(1400.0, 1056.0));
        assert_eq!(clear_corner(canvas, corner, size, &[hud], 4.0), corner);
        // A card reaching the canvas's bottom: below it is outside, so the corner stays.
        let tall = Rect::from_min_max(pos2(541.0, 165.0), pos2(843.0, 1065.0));
        assert_eq!(clear_corner(canvas, corner, size, &[tall], 4.0), corner);
    }
}
