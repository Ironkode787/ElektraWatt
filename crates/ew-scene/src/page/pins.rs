// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The pin texts of a black box and the notes beside a plug's pins (see the module documentation of `page`, "Pin
//! texts"): where each stands, its style, and the measures the session sizes a box by.

#[allow(clippy::wildcard_imports)]
use super::*;

/// The distance of a black box's pin text from its pin, inward along the pin's normal: 1 mm.
pub const PIN_TEXT_GAP: Nm = Nm(1_000_000);

/// The text style of a black box's pin texts and of the notes beside a plug's pins.
pub const PIN_TEXT_STYLE: &str = super::DATA_SMALL_STYLE;

/// The length in nanometres of the pin text `text` on one line in [`PIN_TEXT_STYLE`] of `styles` with `fonts`, the
/// project's table and fonts the page prints it in: how far a text of a top or bottom side, turned a quarter, reaches
/// into the box, as the session sizes a drawn box.
pub fn pin_text_length(text: &str, styles: &TextStyleTable, fonts: &FontSet) -> i64 {
    let Some(style) = styles.resolve(PIN_TEXT_STYLE) else {
        return 0;
    };
    fonts.shape(text, &style, None).advance().0
}

/// The height in nanometres of one line of pin text ([`PIN_TEXT_STYLE`] of `styles` with `fonts`: its ascent and
/// descent, as the scene's text box measures it), as [`pin_text_length`] measures; `None` without the style.
pub fn pin_text_line(styles: &TextStyleTable, fonts: &FontSet) -> Option<i64> {
    let style = styles.resolve(PIN_TEXT_STYLE)?;
    let m = fonts.vertical_metrics(&style);
    Some(m.ascent.0.saturating_add(m.descent.0))
}

/// A placed pin text: its entity, its pin's connection-point index, text, point, angle and alignment, and for a text in
/// a card's cell the width it keeps within.
pub(crate) type PlacedPin = (EntityRef, u16, String, Pt2, Angle2, Align, Option<Nm>);

/// The cells of the PLC cards drawn in one row (doc 10 §3.6, "A card drawn in cells"): a thin line between each two
/// neighbouring channel pins, at the middle between them, across the box from edge to edge. The labels layer draws them
/// with the pin texts, which tell which pins are a card's channels.
pub(crate) fn cell_dividers(view: &PageView) -> Vec<Item> {
    let stroke = wire_stroke(view.grid);
    let thin = Stroke {
        width: Nm(stroke.width.0 / 2),
        ..stroke
    };
    let mut out = Vec::new();
    for rv in sorted_reps(view) {
        let pins = cell_pins(view.grid, rv);
        let Some(outline) = rv.rep.box_.as_ref().and_then(|b| {
            b.outline
                .iter()
                .filter_map(|p| ew_derive::rep_point(&rv.rep, view.grid, *p).map(Rect::from_point))
                .reduce(Rect::union)
        }) else {
            continue;
        };
        for pair in pins.windows(2) {
            let x = Nm(pair[0].0.x.0 + (pair[1].0.x.0 - pair[0].0.x.0) / 2);
            out.push(
                Item::path(
                    Path::polyline(&[Pt2::new(x, outline.min().y), Pt2::new(x, outline.max().y)]),
                    Some(thin.clone()),
                    None,
                )
                .with_entity(EntityRef(rv.rep.id.as_uuid())),
            );
        }
    }
    out
}

/// The channel pins of a PLC card drawn in one row (its [`PinText`]s with a `cell`), on a page of `grid` and with the way
/// their wires leave, from left to right; empty for any other representation. Only a pin whose wire leaves up or down on
/// the page has a cell: a card's box turned a quarter keeps its pin texts as any box does.
fn cell_pins(grid: Grid, rv: &RepView) -> Vec<(Pt2, Dir4, &PinText)> {
    let Some(b) = &rv.rep.box_ else {
        return Vec::new();
    };
    let mut out: Vec<(Pt2, Dir4, &PinText)> = b
        .cps
        .iter()
        .filter_map(|cp| {
            let pin = rv.pins.iter().find(|p| p.idx == cp.idx && p.cell.is_some())?;
            let dir = symbol::transform_dir(&cp.dir, rv.rep.orient);
            if !matches!(dir, Dir4::Up | Dir4::Down) {
                return None;
            }
            Some((ew_derive::rep_point(&rv.rep, grid, cp.pos)?, dir, pin))
        })
        .collect();
    out.sort_by_key(|(at, _, pin)| (at.x, pin.idx));
    out
}

/// Where the text `text` of a pin that a wire leaves along `dir` stands (module documentation, "Pin texts"): its
/// anchor from the pin, its angle and its alignment, inside the body [`PIN_TEXT_GAP`] from the pin. The one rule for a
/// black box's pin texts and for the number text the symbol editor gives a new connection point; `None` for a pin of
/// an unknown direction.
pub fn pin_text_place(dir: &Dir4, text: &str) -> Option<(Pt2, Angle2, Align)> {
    let g = PIN_TEXT_GAP;
    // A text of signs only ("+", "−") reads the same horizontally, and turned a minus would read as a tick.
    let signs = !text.chars().any(char::is_alphanumeric);
    Some(match dir {
        Dir4::Up if signs => (Pt2::new(Nm::ZERO, g), Angle2::ZERO, Align::TopCentre),
        Dir4::Down if signs => (Pt2::new(Nm::ZERO, Nm(-g.0)), Angle2::ZERO, Align::BottomCentre),
        Dir4::Up => (Pt2::new(Nm::ZERO, g), Angle2(90_000), Align::MiddleRight),
        Dir4::Down => (Pt2::new(Nm::ZERO, Nm(-g.0)), Angle2(90_000), Align::MiddleLeft),
        Dir4::Left => (Pt2::new(g, Nm::ZERO), Angle2::ZERO, Align::MiddleLeft),
        Dir4::Right => (Pt2::new(Nm(-g.0), Nm::ZERO), Angle2::ZERO, Align::MiddleRight),
        Dir4::Unknown(_) => return None,
    })
}

/// Default placement for a symbol editor connection point's designation label: horizontal (`Angle2::ZERO`) and
/// offset by [`PIN_TEXT_GAP`] so the label sits clear of the wire line regardless of wire direction.
pub fn symbol_pin_text_place(dir: &Dir4) -> Option<(Pt2, Angle2, Align)> {
    let g = PIN_TEXT_GAP;
    Some(match dir {
        Dir4::Up => (Pt2::new(g, g), Angle2::ZERO, Align::MiddleLeft),
        Dir4::Down => (Pt2::new(g, Nm(-g.0)), Angle2::ZERO, Align::MiddleLeft),
        Dir4::Left => (Pt2::new(g, Nm(-g.0)), Angle2::ZERO, Align::BottomLeft),
        Dir4::Right => (Pt2::new(Nm(-g.0), Nm(-g.0)), Angle2::ZERO, Align::BottomRight),
        Dir4::Unknown(_) => return None,
    })
}

/// The pin texts of the page's black boxes, by representation ID then box-CP order (module documentation, "Pin
/// texts").
pub(crate) fn pin_texts(view: &PageView) -> Vec<PlacedPin> {
    let mut out = Vec::new();
    for rv in sorted_reps(view) {
        let rep = &rv.rep;
        let (Some(def), Some(b)) = (&rv.symbol, &rep.box_) else {
            continue;
        };
        if rv.pins.is_empty() || !def.cps.is_empty() {
            continue;
        }
        // A card drawn in cells: each channel pin's texts level in its cell, the designation and address next to the
        // pin and the function text under it inside the box, kept within the cell's width.
        let cells = cell_pins(view.grid, rv);
        let pitch = cells
            .windows(2)
            .map(|w| w[1].0.x.0 - w[0].0.x.0)
            .filter(|d| *d > 0)
            .min();
        for (at, dir, pin) in &cells {
            let (Some(function_text), Some(pitch)) = (&pin.cell, pitch) else {
                continue;
            };
            let g = PIN_TEXT_GAP;
            let lines = |first: &str, second: &str| match (first.is_empty(), second.is_empty()) {
                (true, _) => second.to_owned(),
                (_, true) => first.to_owned(),
                _ => format!("{first}\n{second}"),
            };
            let (text, offset, align) = match dir {
                Dir4::Up => (
                    lines(&pin.text, function_text),
                    Pt2::new(Nm::ZERO, g),
                    Align::TopCentre,
                ),
                Dir4::Down => (
                    lines(function_text, &pin.text),
                    Pt2::new(Nm::ZERO, Nm(-g.0)),
                    Align::BottomCentre,
                ),
                _ => continue,
            };
            if !text.is_empty() {
                let width = Nm(pitch.saturating_sub(2 * g.0));
                out.push((
                    EntityRef(rep.id.as_uuid()),
                    pin.idx,
                    text,
                    *at + offset,
                    Angle2::ZERO,
                    align,
                    Some(width),
                ));
            }
        }
        for cp in &b.cps {
            if pitch.is_some() && cells.iter().any(|(_, _, p)| p.idx == cp.idx) {
                continue;
            }
            let Some(pin) = rv.pins.iter().find(|p| p.idx == cp.idx) else {
                continue;
            };
            if pin.text.is_empty() {
                continue;
            }
            let Some(at) = ew_derive::rep_point(rep, view.grid, cp.pos) else {
                continue;
            };
            let Some((offset, angle, align)) =
                pin_text_place(&symbol::transform_dir(&cp.dir, rep.orient), &pin.text)
            else {
                continue;
            };
            out.push((
                EntityRef(rep.id.as_uuid()),
                pin.idx,
                pin.text.clone(),
                at + offset,
                angle,
                align,
                None,
            ));
        }
    }
    out
}

/// Where the text beside a plug's pin stands (module documentation of [`Builder::plug_notes`]): its anchor, angle
/// and alignment.
pub(crate) fn plug_note_place(n: &PlugNoteView) -> (Pt2, Angle2, Align) {
    let gap = PIN_TEXT_GAP;
    let side = Nm(700_000);
    let out = if n.forward { gap } else { Nm(-gap.0) };
    match (n.vertical, n.forward) {
        (true, false) => (
            Pt2::new(n.at.x - side, n.at.y + out),
            Angle2(90_000),
            Align::MiddleLeft,
        ),
        (true, true) => (
            Pt2::new(n.at.x - side, n.at.y + out),
            Angle2(90_000),
            Align::MiddleRight,
        ),
        (false, true) => (
            Pt2::new(n.at.x + out, n.at.y - Nm(gap.0 / 2)),
            Angle2(0),
            Align::BottomLeft,
        ),
        (false, false) => (
            Pt2::new(n.at.x + out, n.at.y - Nm(gap.0 / 2)),
            Angle2(0),
            Align::BottomRight,
        ),
    }
}

/// A grid step of a valve terminal's box: its sub-base is four steps high.
fn cell_step(f: &ew_derive::SlotFrame) -> Nm {
    let (top, band, _) = f.rows();
    Nm((band.0 - top.0) / 4)
}

/// Where the tag of valve symbol `rep` standing in a cell of one of `cells` prints (doc 11 §3.2): centred under its cell,
/// its foot two grid steps below the box's bottom edge (aligned bottom centre, as a tag stands on its anchor). Beside the tubes that leave the valve upwards its
/// symbol's tag slot found no place clear of the output above it, and the layout, which reads the box as a frame,
/// put it on the galleries. `None` for a symbol standing in no cell (or whose tag a person placed).
pub(crate) fn seated_tag_at(cells: &[ValveCellsView], rep: Id<Representation>) -> Option<Pt2> {
    cells.iter().find_map(|v| {
        let i = v
            .cells
            .iter()
            .position(|(_, c)| matches!(c, CellView::Valve { seated: Some(r), .. } if *r == rep))?;
        let (l, r) = v.frame.cell_x(i);
        let (_, _, bottom) = v.frame.rows();
        Some(Pt2::new(
            Nm(l.0 + (r.0 - l.0) / 2),
            bottom + Nm(cell_step(&v.frame).0 * 2),
        ))
    })
}

/// One mark a valve terminal's part prints under its bottom edge ([`cell_texts`]).
pub(crate) struct CellText<'a> {
    pub(crate) text: &'a str,
    pub(crate) at: Pt2,
    pub(crate) align: Align,
    pub(crate) entity: EntityRef,
    pub(crate) link: Option<Link>,
}

/// The marks at the cut edges of a valve terminal's part `v` (doc 11 §3.2, *A terminal over several pages*, rule 4),
/// which the page draws with its cells and the layout keeps the other texts clear of: under the box, a text line below
/// its valves' tags ([`seated_tag_at`]), ending at a right edge and starting at a left one, each a link to the other
/// part.
pub(crate) fn cell_texts(v: &ValveCellsView) -> Vec<CellText<'_>> {
    let f = &v.frame;
    let (_, _, bottom) = f.rows();
    let step = cell_step(f);
    let mut out = Vec::new();
    let Some(last) = v.cells.len().checked_sub(1) else {
        return out;
    };
    for m in &v.marks {
        let (x, align) = if m.right {
            (f.cell_x(last).1, Align::TopRight)
        } else {
            (f.end_x(), Align::TopLeft)
        };
        out.push(CellText {
            text: &m.text,
            at: Pt2::new(x, bottom + Nm(step.0 * 5 / 2)),
            align,
            entity: EntityRef(v.rep.as_uuid()),
            link: Some(Link::Source(Destination::Representation(m.target.as_uuid()))),
        });
    }
    out
}
