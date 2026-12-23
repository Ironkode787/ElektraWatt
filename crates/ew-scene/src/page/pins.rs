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
/// a card's cell the room it keeps within.
pub(crate) type PlacedPin = (EntityRef, u16, String, Pt2, Angle2, Align, Option<CellRoom>);

/// The room a card's cell has for its text.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CellRoom {
    pub(crate) width: Nm,
    pub(crate) height: Nm,
}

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
        let Some(outline) = box_outline(view.grid, rv) else {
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

/// The box around the outline of a drawn box on a page of `grid`.
fn box_outline(grid: Grid, rv: &RepView) -> Option<Rect> {
    (rv.rep.box_.as_ref()?.outline.iter())
        .filter_map(|p| ew_derive::rep_point(&rv.rep, grid, *p).map(Rect::from_point))
        .reduce(Rect::union)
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
            let dir = ew_derive::transform_dir(&cp.dir, rv.rep.orient);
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
        // pin and the function text under it inside the box, kept within the cell.
        let cells = cell_pins(view.grid, rv);
        let pitch = cells
            .windows(2)
            .map(|w| w[1].0.x.0 - w[0].0.x.0)
            .filter(|d| *d > 0)
            .min();
        let high = box_outline(view.grid, rv).map_or(0, |o| o.height().0);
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
                let room = CellRoom {
                    width: Nm(pitch.saturating_sub(2 * g.0)),
                    height: Nm(high.saturating_sub(2 * g.0)),
                };
                out.push((
                    EntityRef(rep.id.as_uuid()),
                    pin.idx,
                    text,
                    *at + offset,
                    Angle2::ZERO,
                    align,
                    Some(room),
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
                pin_text_place(&ew_derive::transform_dir(&cp.dir, rep.orient), &pin.text)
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

/// Where the tag of valve symbol `rep` standing in a cell of one of `cells` prints ([`ew_derive::SlotFrame::tag_at`],
/// which the fit of a column of Drive a cylinder measures too): the layout, which reads the box as a frame, put its
/// symbol's tag slot on the galleries; with the part the cell is of. `None` for a symbol standing in no cell (or whose
/// tag a person placed).
pub(crate) fn seated_tag_at(
    cells: &[ValveCellsView],
    rep: Id<Representation>,
) -> Option<(&ValveCellsView, Pt2)> {
    cells.iter().find_map(|v| {
        let i = v
            .cells
            .iter()
            .position(|(_, c)| matches!(c, CellView::Valve { seated: Some(r), .. } if *r == rep))?;
        Some((v, v.frame.tag_at(i)))
    })
}

/// One text a valve terminal's part prints with its cells ([`Builder::cell_texts`]).
pub(crate) struct CellText {
    pub(crate) text: String,
    pub(crate) at: Pt2,
    pub(crate) align: Align,
    pub(crate) entity: EntityRef,
    pub(crate) link: Option<Link>,
}

impl Builder<'_> {
    /// The texts a valve terminal's part `v` prints with its cells, which the page draws and the layout keeps the other
    /// texts clear of: each cell's number under the galleries; the tag of a valve drawn on no page or on another page,
    /// with the place it is drawn at under it, a link to it; and the marks at its cut edges (doc 11 §3.2, *A terminal
    /// over several pages*, rule 4): under the box, a text line below its valves' tags ([`seated_tag_at`]), ending at a
    /// right edge and starting at a left one, each a link to the other part.
    pub(crate) fn cell_texts(&self, view: &PageView, v: &ValveCellsView) -> Vec<CellText> {
        let f = &v.frame;
        let (top, band, bottom) = f.rows();
        let step = f.step();
        let mut out = Vec::new();
        let Some(end) = v.cells.len().checked_sub(1) else {
            return out;
        };
        let last = f.gallery_y(ew_derive::GALLERY_PORTS.len() - 1);
        let mut push = |text: String, at: Pt2, align: Align, link: Option<Link>| {
            out.push(CellText {
                text,
                at,
                align,
                entity: EntityRef(v.rep.as_uuid()),
                link,
            });
        };
        let short = self.short_cell_tags(view, v);
        let to = |rep: Id<Representation>| Some(Link::Source(Destination::Representation(rep.as_uuid())));
        for (i, (number, cell)) in v.cells.iter().enumerate() {
            let (l, r) = f.cell_x(i);
            let cx = Nm(l.0 + (r.0 - l.0) / 2);
            let under = Nm(last.0 + (bottom.0 - last.0) / 2);
            push(number.to_string(), Pt2::new(cx, under), Align::Centre, None);
            let CellView::Valve {
                elsewhere: Some(tag),
                drawn_at,
                ..
            } = cell
            else {
                continue;
            };
            // The middle of the cell above the sub-base, a quarter step inside its lines, half a step more at its top.
            let mid = Pt2::new(cx, Nm(top.0 + (band.0 - top.0) * 19 / 32));
            let tag = if short { own_cell_tag(view, v, tag) } else { tag };
            push(tag.to_owned(), mid, Align::BottomCentre, None);
            if let Some((place, rep)) = drawn_at {
                push(format!("({place})"), mid, Align::TopCentre, to(*rep));
            }
        }
        for m in &v.marks {
            let (x, align) = if m.right {
                (f.cell_x(end).1, Align::TopRight)
            } else {
                (f.end_x(), Align::TopLeft)
            };
            let at = Pt2::new(x, bottom + Nm(step.0 * 5 / 2));
            push(m.text.clone(), at, align, to(m.target));
        }
        out
    }

    /// Whether the valves of `v` print the end of their tags alone ([`own_cell_tag`]): the whole tag of one of them is
    /// wider than its cell, so that it would print over its neighbour's. The cells of a part are alike.
    pub(crate) fn short_cell_tags(&self, view: &PageView, v: &ValveCellsView) -> bool {
        let wide = |text: &str, style_key: &str| {
            self.text_box(
                &TextSpec {
                    text,
                    at: Pt2::new(Nm::ZERO, Nm::ZERO),
                    angle: Angle2::ZERO,
                    align: &Align::BottomCentre,
                    style_key,
                    entity: EntityRef(v.rep.as_uuid()),
                    link: None,
                    items: &[],
                },
                LineRule::About,
            )
            .map_or(0, |b| b.width().0)
        };
        v.cells.iter().enumerate().any(|(i, (_, cell))| {
            let (l, r) = v.frame.cell_x(i);
            let CellView::Valve {
                elsewhere, seated, ..
            } = cell
            else {
                return false;
            };
            let width = match (elsewhere, seated) {
                (Some(tag), _) => wide(tag, VALVE_GLYPH_STYLE),
                (None, Some(rep)) => {
                    let Some((rv, slot, tag)) = tag_of(view, *rep) else {
                        return false;
                    };
                    wide(tag, symbol::slot_style_key(rv.terminal, slot, self.styles).0)
                }
                (None, None) => 0,
            };
            width > r.0 - l.0
        })
    }
}

/// The tag `rep` prints through its tag slot, with that slot.
fn tag_of(view: &PageView, rep: Id<Representation>) -> Option<(&RepView, &ew_schema::TextSlot, &str)> {
    let rv = view.reps.iter().find(|r| r.rep.id == rep)?;
    let i = ew_derive::tag_slot_shown(&rv.rep, rv.symbol.as_ref()?)?;
    let slot = rv.symbol.as_ref()?.text_slots.get(usize::from(i))?;
    let value = rv.slots.iter().find(|s| s.slot == i)?;
    Some((rv, slot, value.text.as_str()))
}

/// The end of the tag `tag` of a valve of `v` that names it in its terminal ("-Q1" of "-201K1-Q1"): what follows the
/// terminal's own tag, which the box prints. The whole tag where it does not begin with that, or goes on in the same
/// name ("-201K10-Q1" at the terminal -201K1): a piece of a name would read as another one.
pub(crate) fn own_cell_tag<'a>(view: &PageView, v: &ValveCellsView, tag: &'a str) -> &'a str {
    let Some((.., terminal)) = tag_of(view, v.rep).filter(|t| !t.2.is_empty()) else {
        return tag;
    };
    // The terminal's tag may print its location before it where the valve's does not.
    let product = terminal.find('-').map_or(terminal, |i| &terminal[i..]);
    [terminal, product]
        .iter()
        .find_map(|t| tag.strip_prefix(t).filter(|own| own.starts_with('-')))
        .unwrap_or(tag)
}
