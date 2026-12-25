// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The labels layer of a schematic page: the page as the layout sees it ([`ew_drafting::DraftPage`], built here
//! once from the view, docs/design/06a-drafting.md §2.1 and §2.2) and its texts drawn where
//! [`ew_drafting::settle_labels`] sets them (doc 06a §5).
//!
//! # The model of the page
//!
//! In ticks of 1/16 of the page's grid step, by [`Grid::tick_of`] (a point within 1 nm of a half-grid position takes
//! that position's tick; any other is flagged off grid) and [`Grid::tick_span`] (a box rounded outward):
//!
//! - **Parts:** every representation with its symbol: its origin, its body (a drawn box's outline, else the bounds of
//!   its symbol's graphics in its orientation), its drawn connection points as pins with their sides (the
//!   representation that draws a function CP first, by ID, owns it), `frame_only` for a valve terminal drawn as its
//!   cells, `locked` when the representation is kept in place. Its role is [`Role::Other`](ew_drafting::Role) here.
//! - **Wires:** every connection whose ends the page draws: its drawn polyline when it has a stored route, else no
//!   route (unrouted). **Junctions** at their points. **Marks:** each cable mark and wire marker, by its line, ticks,
//!   core names and texts, each also relative to the crossing or the end of its line it stands at, so that the layout
//!   draws it where a plan's routes put it ([`ew_drafting::marks::draw_marks`], which sets its line and texts here too).
//! - **Labels** (doc 06a §5.2): the slot texts that no override moves or turns, by their slot's kind; a drawn box's texts
//!   (its tag, and its other texts as its data); a cylinder sensor's mark's texts, one block beside the mark's square,
//!   else above it on the page (doc 11 §3.4 rule 3); the strip tags; the wire numbers (along the wire; an unrouted wire's
//!   beside its dashed line); a cable mark's tag and type line.
//! - **Kept places:** a label the program keeps a place for (`Representation.kept_texts`, doc 06a §5.5) has its box, on
//!   the layout's ticks relative to its symbol's origin; an override that moves or turns the text wins over it.
//! - **Fixed texts:** a slot text that an override moves or turns, the pin texts of a drawn box, the texts beside a
//!   plug's pins, free texts, the texts of wire markers, a cable mark's core names and a moved cable tag, the captions
//!   of structure boxes.
//! - **Area:** the frame's drawing area (the page without a frame), rounded inward; the frame's bands are `keep_out`.
//!
//! # Drawing
//!
//! Each label is measured once at a reference anchor (its slot's place, else a place of its own kind); it prints
//! where the text placer set its box: the reference anchor moved by the box's move, in nm. A wire number set turned
//! prints at 90° from its turned reference. Every other text prints where it stands. The order is the layer's: the
//! slot texts by representation and slot, the pin texts, the strip tags, the wire numbers and markers by connection,
//! the free texts, wire markers and cable marks by item, the structure boxes' captions. The box of every text printed
//! but a mark's that a line of the page runs through is listed for the wires layer to cut its lines round
//! ([`crate::page::LayerList::knockouts`], [`crate::knockout`]).

use std::collections::BTreeMap;
use std::sync::Arc;

use ew_dl::{EntityRef, Item, Link, Path};
use ew_drafting::consts::{
    CABLE_TEXT_GAP, CABLE_TICK, LABEL_CLEAR, MARKER_GAP, MARKER_REACH, TEXT_LINES, TEXT_ROW_PITCH,
    TICKS_PER_STEP,
};
use ew_drafting::{
    Anchor, DraftPage, End, FixedText, Follow, Junction, JunctionId, Label, LabelId, LabelKind, Letters,
    Mark, MarkAt, MarkId, Owner, Part, PartId, Piece, Pin, PinId, Places, Role, Settled, Side, TextAlign,
    Tick, Wire, WireClass, WireId,
};
use ew_ids::Id;
use ew_schema::{Align, ConnectionKind, Dir4, Endpoint, MARKER_STYLE, MIN_CAP_HEIGHT, SlotKind, em_for_cap};
use ew_text::TextStyle;
use ew_units::{Angle2, Nm, Orient2, Pt2, Rect};

use crate::forms::FrameGeometry;
use crate::line_break::broken;
use crate::page::{
    Builder, CABLE_KIND_STYLE, CABLE_TAG_STYLE, CellRoom, ItemLink, LineRule, MarkerText, PageFinding,
    PageView, PrintedText, Printer, RepView, SlotTextBox, SlotValue, TextSpec, bottom_align, cp_owners,
    drawing_area, layout_bounds, page_rect, pin_texts, polyline_of, sorted_connections, sorted_reps, up_by,
    wire_stroke,
};
use crate::symbol;
use crate::ticks::Ticks;

/// The gap between a row's place of origin and the first mark's name.
const BEFORE_NAME: Nm = Nm(1_500_000);

/// A text of the labels layer before it prints.
#[derive(Clone, Debug)]
pub(crate) struct Text {
    text: String,
    at: Pt2,
    angle: Angle2,
    align: Align,
    style_key: String,
    entity: EntityRef,
    link: Option<Link>,
    items: Vec<ItemLink>,
    /// Where its lines stand to its point.
    lines: LineRule,
    /// It prints more than its place was made for (`ew_derive::FieldFit::overfull`).
    overfull: bool,
    /// A person or an import set it where it stands ([`FixedText::set`]).
    pub(crate) set: bool,
    /// Its cell is too small for it ([`FixedText::cramped`]).
    cramped: bool,
    /// The text's own size, where it has one (a free text).
    pub(crate) size: Option<Nm>,
    /// A wire marker's text or a cable mark's core name: it stands across its wires by the marker's rule, so no line is
    /// cut round it ([`crate::knockout`]).
    of_mark: bool,
    /// What printed it where that is no slot of its representation (a drawn box's pin, a terminal's strip tag): the
    /// slot's record says it for a slot text.
    printer: Option<Printer>,
}

impl Text {
    pub(crate) fn plain(
        text: &str,
        at: Pt2,
        angle: Angle2,
        align: Align,
        style_key: &str,
        entity: EntityRef,
    ) -> Text {
        Text {
            text: text.to_owned(),
            at,
            angle,
            align,
            style_key: style_key.to_owned(),
            entity,
            link: None,
            items: Vec::new(),
            lines: LineRule::About,
            overfull: false,
            set: false,
            cramped: false,
            size: None,
            of_mark: false,
            printer: None,
        }
    }

    /// The text in its own size `size`, where it has one.
    pub(crate) fn sized(self, size: Option<Nm>) -> Text {
        Text { size, ..self }
    }

    /// The text as printed by `printer` of its representation.
    fn printed_by(self, printer: Printer) -> Text {
        Text {
            printer: Some(printer),
            ..self
        }
    }

    /// The text as a mark's (a wire marker's text, a cable mark's core name).
    fn of_mark(self) -> Text {
        Text {
            of_mark: true,
            ..self
        }
    }

    fn spec(&self) -> TextSpec<'_> {
        TextSpec {
            text: &self.text,
            at: self.at,
            angle: self.angle,
            align: &self.align,
            style_key: &self.style_key,
            entity: self.entity,
            link: self.link,
            items: &self.items,
        }
    }
}

/// `r` turned by `turns` quarters counter-clockwise on the sheet about `c`, page nm.
fn turned_rect(r: Rect, c: Pt2, turns: u8) -> Rect {
    let turn = |p: Pt2| {
        let (dx, dy) = (p.x.0 - c.x.0, p.y.0 - c.y.0);
        // Counter-clockwise on the sheet with y down: (dx, dy) to (dy, −dx).
        let (x, y) = (0..turns % 4).fold((dx, dy), |(x, y), _| (y, -x));
        Pt2::new(Nm(c.x.0 + x), Nm(c.y.0 + y))
    };
    Rect::from_points(turn(r.min()), turn(r.max()))
}

/// A slot text's record for [`crate::page::LayerList::slot_texts`] and the findings.
#[derive(Clone, Debug)]
pub(crate) struct Slot {
    rep: ew_ids::Uuid,
    slot: u16,
    moved: bool,
    /// The box the program keeps the text in (doc 06a §5.5), on the layout's ticks relative to its symbol's origin.
    kept: Option<ew_drafting::Rect>,
    /// The alignment a position stored for the slot prints with (`ew_derive::slot_align`), where it may differ from the
    /// printed one (a level text of a symbol turned a quarter, placed anew round its body); `None`: the printed one.
    stored: Option<Align>,
    /// The slot's own alignment in the symbol frame, which a text turned to another angle is placed by
    /// (`ew_derive::placed_align`).
    own: Align,
    frame: ew_derive::TextFrame,
    /// Its symbol is drawn on another grid than the page's, so its lines end between the page's ticks.
    off_ticks: bool,
    tag: bool,
    pin: bool,
    /// Whether the symbol holds the text in its place (a bus symbol's, doc 10 §2.7): no drag grabs it alone.
    held: bool,
    symbol: ew_ids::Uuid,
    unknown: Option<String>,
    conflict: bool,
}

/// The texts of one symbol's slots before the placer ([`Builder::rep_texts`]).
struct RepTexts<'v> {
    rv: &'v RepView,
    def: &'v ew_schema::SymbolDef,
    frame: ew_derive::TextFrame,
    texts: Vec<SlotText<'v>>,
}

/// One of them, with its slot.
struct SlotText<'v> {
    value: &'v SlotValue,
    slot: &'v ew_schema::TextSlot,
    text: Text,
    /// An override moves or turns it.
    moved: bool,
    /// The style its slot names and the project does not know.
    unknown: Option<String>,
    conflict: bool,
}

impl SlotText<'_> {
    /// Whether its lines follow its row ([`Builder::fit_rows`]): it stands where its symbol puts it, reads level and has
    /// no value line, which the fit of a drive's column measures.
    fn breaks(&self) -> bool {
        !self.moved && !self.value.fit.value && self.text.angle.normalized() == Angle2::ZERO
    }
}

/// How a label prints from where the placer sets its box.
#[derive(Clone, Debug)]
pub(crate) struct Placed {
    id: LabelId,
    /// The box of the text at its anchor, in ticks.
    reference: ew_drafting::Rect,
    /// The text turned a quarter at the same anchor and its box (a wire number).
    turned: Option<ew_drafting::Rect>,
}

/// One thing the layer draws, in order.
#[derive(Clone, Debug)]
pub(crate) enum Op {
    Text {
        text: Text,
        label: Option<Placed>,
        slot: Option<Box<Slot>>,
    },
    Path(Item),
}

/// The page as the layout sees it, and what the labels layer draws.
struct Gathered {
    page: DraftPage,
    ops: Vec<Op>,
}

impl Builder<'_> {
    /// The texts of one card, each with its cell's room, fitted to their cells (doc 10 §3.6): every line wrapped at its
    /// words where it is wider than its cell, and all of them in one size, the largest from their own down to the
    /// smallest readable one at which each stands within its cell's height. What wrapping does not serve is its cell's
    /// alone: a text with a word wider than the cell, or still too high at the readable size, gets smaller by itself, down
    /// to half its size. One that ends below the readable size or out of its cell is a finding ([`FixedText::cramped`]).
    fn fit_cells(&self, texts: &mut [(Text, CellRoom)]) {
        let Some(full) =
            (texts.first()).and_then(|(t, _)| self.styles.resolve(&t.style_key).map(|s| s.size.0))
        else {
            return;
        };
        let readable = em_for_cap(MIN_CAP_HEIGHT).0.clamp(full / 2, full);
        let mut sizes: Vec<i64> = (4..=8).map(|n| full * n / 8).chain([readable]).collect();
        sizes.sort_unstable_by(|a, b| b.cmp(a));
        // The text of a cell at `size`, and whether it stands within the cell's width and height.
        let fitted = |(t, room): &(Text, CellRoom), size: i64| {
            let t = self.wrapped(t.clone().sized((size < full).then_some(Nm(size))), room.width);
            let b = self.box_of(&t);
            let wide = b.is_none_or(|b| b.width() <= room.width);
            let high = b.is_none_or(|b| b.height() <= room.height);
            (t, wide, high)
        };
        let together = (sizes.iter().copied())
            .filter(|size| *size >= readable)
            .find(|size| texts.iter().all(|c| fitted(c, *size).2))
            .unwrap_or(readable);
        for cell in texts {
            let mut size = full / 2;
            for own in sizes.iter().copied().filter(|size| *size <= together) {
                let (_, wide, high) = fitted(cell, own);
                if wide && high {
                    size = own;
                    break;
                }
            }
            let (t, wide, high) = fitted(cell, size);
            cell.0 = Text {
                cramped: size < readable || !wide || !high,
                ..t
            };
        }
    }

    /// `t` with each line wider than `width` wrapped at its words ([`broken`]).
    fn wrapped(&self, t: Text, width: Nm) -> Text {
        let lines: Vec<String> = (t.text.lines())
            .flat_map(|line| {
                broken(line, width.0, |text| {
                    self.line_box(&t, text).map_or(0, |b| b.width().0)
                })
            })
            .collect();
        Text {
            text: lines.join("\n"),
            ..t
        }
    }

    /// The box of `line` printed as `t` prints.
    fn line_box(&self, t: &Text, line: &str) -> Option<Rect> {
        self.box_of(&Text {
            text: line.to_owned(),
            lines: LineRule::About,
            ..t.clone()
        })
    }

    /// The box of `t` as it prints.
    fn box_of(&self, t: &Text) -> Option<Rect> {
        match t.size {
            Some(size) => {
                let mut style: TextStyle = self.style_quiet(&t.style_key);
                style.size = size;
                self.text_box_in(&t.spec(), &style, t.lines)
            }
            None => self.text_box(&t.spec(), t.lines),
        }
    }

    /// The letters of `t` ([`Letters`]) in its box `rect`: its box as it would read level, less the fonts' line gap over
    /// and under it, turned as it is.
    fn letters(&self, ticks: Ticks, t: &Text, rect: ew_drafting::Rect) -> Letters {
        let level = Text {
            angle: Angle2::ZERO,
            ..t.clone()
        };
        let b = self.box_of(&level).unwrap_or(Rect::from_point(t.at));
        let lines = i64::try_from(t.text.lines().count()).unwrap_or(i64::MAX).max(1);
        let gap = Nm(b.height().0 / lines / Letters::GAP);
        let (x0, y0, x1, y1) = (b.min().x, b.min().y + gap, b.max().x, b.max().y - gap);
        Letters([(x0, y0), (x0, y1), (x1, y1), (x1, y0)].map(|(x, y)| {
            let corner = ew_dl::num::rotate(Pt2::new(x, y), t.angle, t.at);
            ticks.point(corner).0.minus(rect.top_left())
        }))
    }

    /// The text `t` of `owner` as the layout reads one it may not place; `None` for an empty text.
    fn as_fixed(&self, ticks: Ticks, t: &Text, owner: ew_ids::Uuid) -> Option<FixedText> {
        let rect = ticks.outward(self.box_of(t)?);
        Some(FixedText {
            owner,
            rect,
            letters: self.letters(ticks, t, rect),
            overfull: t.overfull,
            set: t.set,
            cramped: t.cramped,
        })
    }

    /// The labels layer of a schematic page (module documentation).
    pub(crate) fn labels(&mut self, view: &PageView) {
        let g = self.gather(view);
        let settled: BTreeMap<LabelId, Settled> = ew_drafting::settle_labels(&g.page)
            .into_iter()
            .map(|s| (s.id, s))
            .collect();
        let ticks = Ticks::of(view.grid);
        for op in g.ops {
            match op {
                Op::Path(item) => self.push(item),
                Op::Text {
                    mut text,
                    label,
                    slot,
                } => {
                    if let Some(p) = &label
                        && let Some(s) = settled.get(&p.id)
                    {
                        let reference = match p.turned {
                            Some(r) if s.turned => {
                                text.angle = Angle2(90_000);
                                r
                            }
                            _ => p.reference,
                        };
                        let (dx, dy) = ticks.move_nm(s.rect.top_left().minus(reference.top_left()));
                        text.at = text.at + Pt2::new(Nm(dx), Nm(dy));
                    }
                    self.print(text, slot.map(|s| *s));
                }
            }
        }
        // Of the texts printed, those a line of the page runs through.
        let (cps, page) = (crate::page::cp_map(view), page_rect(view));
        let lines: Vec<Vec<Pt2>> = sorted_connections(view)
            .into_iter()
            .filter_map(|cv| polyline_of(view, &cps, &cv.connection, page))
            .collect();
        self.out.knockouts = crate::knockout::crossed(&lines, &self.out.knockouts);
        self.out.draft = Some(Arc::new(with_facts(view, g.page)));
    }
}

/// The page as the layout reads it whole, its texts settled: the page's kind, each wire's supply rank, each part's
/// role ([`role`]) and the parts inside a structure box kept where they stand (docs/design/06a-drafting.md §2.2: in
/// the first build its outline is a fence the placer does not cross, rounded outward as the bodies it holds are).
fn with_facts(view: &PageView, mut page: DraftPage) -> DraftPage {
    use ew_schema::PotentialType as P;
    let facts = &view.draft;
    page.kind = facts.kind;
    // The wires that carry protective or functional earth (PEN, PE, FE).
    let mut earth: std::collections::BTreeSet<WireId> = std::collections::BTreeSet::new();
    for w in &mut page.wires {
        let ptype = facts.supply.get(&w.id.0);
        w.supply = ptype.and_then(supply_rank);
        if matches!(ptype, Some(P::Pen | P::Pe | P::Fe)) {
            earth.insert(w.id);
        }
    }
    let ticks = Ticks::of(view.grid);
    let fences: Vec<ew_drafting::Rect> = (view.structure_boxes.iter())
        .filter_map(|b| {
            let outline = b.sbox.outline.iter().map(|p| Rect::from_point(*p));
            Some(ticks.outward(outline.reduce(Rect::union)?))
        })
        .collect();
    let wires = page.wires.clone();
    for part in &mut page.parts {
        let none = crate::page::PartFacts::default();
        let part_facts = facts.parts.get(&part.id.0).unwrap_or(&none);
        let earthed = part.pins.iter().all(|p| {
            let at: Vec<_> = (wires.iter())
                .filter(|w| w.ends.contains(&End::Pin(p.id)))
                .collect();
            !at.is_empty() && at.iter().all(|w| earth.contains(&w.id))
        });
        part.role = role(part_facts, &part.pins, earthed);
        if fences.iter().any(|f| f.holds(part.bounds())) {
            part.locked = true;
        }
    }
    page
}

/// A supply type as a wire's supply rank, in the order of the supply potentials (doc 06a §2.2): L1, L2, L3, L, N, PEN,
/// PE, FE, L+, M, L−; `None` for a signal, undefined or unknown type.
fn supply_rank(t: &ew_schema::PotentialType) -> Option<u8> {
    use ew_schema::PotentialType as P;
    Some(match t {
        P::L1 => 0,
        P::L2 => 1,
        P::L3 => 2,
        P::L => 3,
        P::N => 4,
        P::Pen => 5,
        P::Pe => 6,
        P::Fe => 7,
        P::LPlus => 8,
        P::M => 9,
        P::LMinus => 10,
        P::Signal | P::Undefined | P::Unknown(_) => return None,
    })
}

/// What part a representation is for the rules of the placer (docs/design/06a-drafting.md §1.6, §2.2): an
/// interruption point by its direction (a target comes in, a source goes out; an undirected one by the side its wire
/// leaves on); else the role its records give ([`crate::page::PartFacts::role`]); a part with one pin whose wires all
/// carry protective or functional earth an earth symbol (`earthed`); anything else [`Role::Other`].
fn role(facts: &crate::page::PartFacts, pins: &[Pin], earthed: bool) -> Role {
    use ew_schema::IpDirection;
    if let Some(direction) = &facts.ip {
        return match direction {
            IpDirection::Target => Role::MarkIn,
            IpDirection::Source => Role::MarkOut,
            IpDirection::Undirected | IpDirection::Unknown(_) => match pins.first().and_then(|p| p.side) {
                Some(Side::Left) => Role::MarkOut,
                _ => Role::MarkIn,
            },
        };
    }
    if let Some(role) = facts.role {
        return role;
    }
    if earthed && pins.len() == 1 {
        return Role::Earth;
    }
    Role::Other
}

impl Builder<'_> {
    /// Prints one text of the layer, with its slot's records.
    fn print(&mut self, text: Text, slot: Option<Slot>) {
        if let Some(s) = &slot {
            if let Some(name) = &s.unknown {
                self.out.findings.push(PageFinding::UnknownSlotStyle {
                    entity: s.rep,
                    symbol: s.symbol,
                    slot: s.slot,
                    name: name.clone(),
                });
            }
            if s.conflict {
                self.out.findings.push(PageFinding::ConflictingLinks {
                    entity: s.rep,
                    slot: s.slot,
                });
            }
            if s.tag {
                self.out.tags.entry(s.rep).or_insert(text.at);
            }
            if !s.held
                && let Some(rect) = self.box_of(&text)
            {
                // The anchor that, with the alignment a stored position prints with, gives the same box; its lines
                // stand about it there.
                let align = s.stored.as_ref().unwrap_or(&text.align);
                let drop_at = match text.lines {
                    LineRule::About if *align == text.align => text.at,
                    _ => self
                        .box_of(&Text {
                            align: align.clone(),
                            lines: LineRule::About,
                            ..text.clone()
                        })
                        .map_or(text.at, |b| {
                            Pt2::new(
                                text.at.x + (rect.min().x - b.min().x),
                                text.at.y + (rect.min().y - b.min().y),
                            )
                        }),
                };
                // Turned by the Rotate key, the text takes the angle's alignment (as a text with a stored angle
                // prints): the anchor at which that text's box is its box turned about `drop_at`.
                let turned = [1u8, 2, 3].map(|turns| {
                    let want = turned_rect(rect, drop_at, turns);
                    let rot = Angle2(
                        (i64::from(text.angle.normalized().0) + i64::from(turns) * 90_000).rem_euclid(360_000)
                            as i32,
                    );
                    let at = self
                        .box_of(&Text {
                            angle: ew_derive::upright_angle(rot),
                            align: ew_derive::placed_align(&s.own, rot, Orient2::R0),
                            lines: LineRule::About,
                            ..text.clone()
                        })
                        .map_or(drop_at, |b| {
                            Pt2::new(
                                text.at.x + (want.min().x - b.min().x),
                                text.at.y + (want.min().y - b.min().y),
                            )
                        });
                    (at, want)
                });
                self.out.slot_texts.push(SlotTextBox {
                    rep: s.rep,
                    slot: s.slot,
                    at: text.at,
                    drop_at,
                    turned,
                    angle: text.angle,
                    moved: s.moved,
                    kept: s.kept.is_some(),
                    pin: s.pin,
                    rect,
                    frame: s.frame,
                });
            }
        }
        let start = self.out.list.items.len();
        match text.size {
            Some(size) => {
                let mut own = self.style(&text.style_key, text.entity);
                own.size = size;
                let shaped = self.fonts.shape(&text.text, &own, None);
                self.text_shaped(&text.spec(), &own, &shaped);
            }
            None => self.text_placed(&text.spec(), text.lines),
        }
        let printed = match &slot {
            Some(s) => Some((s.rep, Printer::Slot(s.slot))),
            None => text.printer.map(|by| (text.entity.0, by)),
        };
        if let Some((rep, by)) = printed {
            let items = start..self.out.list.items.len();
            self.out.printed.push(PrintedText { rep, by, items });
        }
        // Its box as printed, which the wires are cut round where one runs through it ([`crate::knockout`]).
        if !text.of_mark
            && let Some(b) = layout_bounds(&self.out.list.items[start..])
        {
            self.out.knockouts.push(b);
        }
    }

    /// The page in ticks and the layer's texts and lines (module documentation).
    fn gather(&self, view: &PageView) -> Gathered {
        let ticks = Ticks::of(view.grid);
        let mut page = DraftPage {
            area: ticks.inward(drawing_area(view)),
            ..DraftPage::default()
        };
        if let Some(f) = &view.frame
            && let Some(geo) = FrameGeometry::of(&f.form, f.title_block.as_deref())
        {
            let (o, d) = (geo.outer, geo.drawing_area);
            let band = |a: Pt2, b: Pt2| Rect::from_points(a, b);
            for r in [
                band(o.min(), Pt2::new(o.max().x, d.min().y)),
                band(Pt2::new(o.min().x, d.max().y), o.max()),
                band(Pt2::new(o.min().x, d.min().y), Pt2::new(d.min().x, d.max().y)),
                band(Pt2::new(d.max().x, d.min().y), Pt2::new(o.max().x, d.max().y)),
            ] {
                if r.width() > Nm::ZERO && r.height() > Nm::ZERO {
                    page.keep_out.push(ticks.outward(r));
                }
            }
        }
        // A strip's drawn bridge (doc 08 §6.5) is no record the layout moves or routes round: a text keeps clear of
        // its line, a tick to either side, as of the frame's bands; the router does not read it.
        for (_, points) in Self::bridge_rows(view) {
            if let (Some(first), Some(last)) = (points.first(), points.last()) {
                page.keep_out
                    .push(ticks.outward(Rect::from_points(first.at, last.at)).grown(1));
            }
        }
        // A valve terminal's galleries and cell numbers (doc 11 §3.2) are drawn by the cells, no record: the box round
        // them is frame only, so a valve's tag driven off its slot by the tubes took a place on the galleries. A text
        // keeps clear of them, from the first gallery's line down, as of the frame's bands; the router does not read it.
        for v in &view.valve_cells {
            let Some(last) = v.cells.len().checked_sub(1) else {
                continue;
            };
            let (_, _, bottom) = v.frame.rows();
            let right = v.frame.cell_x(last).1;
            page.keep_out.push(ticks.outward(Rect::from_points(
                Pt2::new(v.frame.end_x(), v.frame.gallery_y(0)),
                Pt2::new(right, bottom),
            )));
        }
        // A closed port's mark (doc 11 §8.4 rule 6) is derived, no record: a text keeps clear of its bars or its box
        // as of a bridge's line; its stub is a line like a tube's, beside which the port's number stands.
        for port in &view.closed_ports {
            for (_, points) in port.strokes(view.grid).into_iter().skip(1) {
                if let Some(r) = points.into_iter().map(Rect::from_point).reduce(Rect::union) {
                    page.keep_out.push(ticks.outward(r));
                }
            }
        }
        let owners = cp_owners(view);
        let frames: Vec<ew_ids::Uuid> = view.valve_cells.iter().map(|v| v.rep.as_uuid()).collect();
        let mut origins: BTreeMap<ew_ids::Uuid, ew_drafting::Pt> = BTreeMap::new();
        for (unit, rv) in sorted_reps(view).into_iter().enumerate() {
            let Some(def) = &rv.symbol else { continue };
            let rep = &rv.rep;
            // Whether a point of the part lay beyond the layout's reach (doc 06a §2.1): it is kept where it stands.
            let (at, on_grid, mut beyond) = ticks.convert(rep.pos);
            let outline: Vec<Pt2> = rep
                .box_
                .as_ref()
                .filter(|_| def.cps.is_empty())
                .map(|b| {
                    b.outline
                        .iter()
                        .filter_map(|p| ew_derive::rep_point(rep, view.grid, *p))
                        .collect()
                })
                .unwrap_or_default();
            let body = match outline.iter().copied().map(Rect::from_point).reduce(Rect::union) {
                Some(r) => Some(r),
                None => symbol::lower(def, rep.orient)
                    .graphics
                    .bounds()
                    .map(|b| Rect::from_points(rep.pos + b.min(), rep.pos + b.max())),
            };
            let body = body.map_or(ew_drafting::Rect::default(), |r| {
                let (r, far) = ticks.outward_reach(r);
                beyond |= far;
                r.moved(ew_drafting::Pt::new(-at.x, -at.y))
            });
            let pins = owners
                .get(&rep.id.as_uuid())
                .map(|cps| {
                    cps.iter()
                        .map(|(function, idx, pos, dir)| {
                            let (p, on, far) = ticks.convert(*pos);
                            beyond |= far;
                            Pin {
                                id: pin_id(*function, *idx),
                                at: p.minus(at),
                                side: side(dir),
                                off_grid: !on,
                            }
                        })
                        .collect()
                })
                .unwrap_or_default();
            origins.insert(rep.id.as_uuid(), at);
            if beyond {
                page.beyond.insert(rep.id.as_uuid());
            }
            page.parts.push(Part {
                id: PartId(rep.id.as_uuid()),
                at,
                body,
                frame_only: frames.contains(&rep.id.as_uuid()),
                pins,
                unit: u32::try_from(unit).unwrap_or(u32::MAX),
                role: Role::Other,
                locked: rep.locked || beyond,
                off_grid: !on_grid,
            });
        }
        let cps = crate::page::cp_map(view);
        let page_box = page_rect(view);
        for jv in &view.junctions {
            let (at, _, beyond) = ticks.convert(jv.junction.at);
            if beyond {
                page.beyond.insert(jv.junction.id.as_uuid());
            }
            page.junctions.push(Junction {
                id: JunctionId(jv.junction.id.as_uuid()),
                at,
            });
        }
        let end = |e: &Endpoint| match e {
            Endpoint::Cp(f, idx) => Some(End::Pin(pin_id(*f, *idx))),
            Endpoint::Junction(j) => Some(End::Junction(JunctionId(j.as_uuid()))),
            Endpoint::Unknown(_) => None,
        };
        let mut polylines: BTreeMap<ew_ids::Uuid, Vec<Pt2>> = BTreeMap::new();
        for cv in sorted_connections(view) {
            let c = &cv.connection;
            let (Some(a), Some(b), Some(pts)) = (end(&c.a), end(&c.b), polyline_of(view, &cps, c, page_box))
            else {
                continue;
            };
            polylines.insert(c.id.as_uuid(), pts.clone());
            let route: Vec<(ew_drafting::Pt, bool)> = if c.route.is_empty() {
                Vec::new()
            } else {
                pts.iter()
                    .map(|p| {
                        let (at, _, beyond) = ticks.convert(*p);
                        (at, beyond)
                    })
                    .collect()
            };
            if route.iter().any(|(_, beyond)| *beyond) {
                page.beyond.insert(c.id.as_uuid());
            }
            page.wires.push(Wire {
                id: WireId(c.id.as_uuid()),
                ends: [a, b],
                route: route.into_iter().map(|(at, _)| at).collect(),
                computed: c.computed,
                // A stored route that misses an end: the drawn path joins it by one straight stretch.
                stale: !c.route.is_empty()
                    && (pts.first() != c.route.first() || pts.last() != c.route.last()),
                class: match &c.kind {
                    ConnectionKind::Fluid(_) => WireClass::Tube,
                    ConnectionKind::Bus(_) => WireClass::Bus,
                    _ => WireClass::Wire,
                },
                supply: None,
            });
        }
        let mut ops: Vec<Op> = Vec::new();
        let mut ctx = Ctx {
            ticks,
            origins: &origins,
            page: &mut page,
            ops: &mut ops,
        };
        self.slot_texts(view, &mut ctx);
        let mut in_cells: Vec<(Text, CellRoom)> = Vec::new();
        let mut pins = pin_texts(view).into_iter().peekable();
        while let Some((entity, idx, text, at, angle, align, room)) = pins.next() {
            let t = Text::plain(&text, at, angle, align, crate::page::PIN_TEXT_STYLE, entity)
                .printed_by(Printer::Pin(idx));
            match room {
                Some(room) => in_cells.push((t, room)),
                None => self.fixed(&mut ctx, t, None),
            }
            // The cells of a card are fitted together.
            if pins.peek().is_none_or(|p| p.0 != entity) {
                self.fit_cells(&mut in_cells);
                for (t, _) in in_cells.drain(..) {
                    self.fixed(&mut ctx, t, None);
                }
            }
        }
        ctx.ops
            .extend(crate::page::cell_dividers(view).into_iter().map(Op::Path));
        for n in &view.plug_notes {
            let (at, angle, align) = crate::page::plug_note_place(n);
            let t = Text::plain(
                &n.text,
                at,
                angle,
                align,
                crate::page::PIN_TEXT_STYLE,
                EntityRef(n.rep.as_uuid()),
            );
            // A note stands right beside the line its own pin's wire leaves along: its box is cut back to a quarter of
            // a step from that line, so the pin's own wire runs past its note, never across it.
            if let Some(b) = self.box_of(&t) {
                let (mut r, line) = (ticks.outward(b), ticks.point(n.at).0);
                let clear = TICKS_PER_STEP / 4;
                let cut = |lo: Tick, hi: Tick, line: Tick| {
                    if i64::from(lo) + i64::from(hi) <= 2 * i64::from(line) {
                        (lo, hi.min(line - clear))
                    } else {
                        (lo.max(line + clear), hi)
                    }
                };
                if n.vertical {
                    (r.x0, r.x1) = cut(r.x0, r.x1, line.x);
                } else {
                    (r.y0, r.y1) = cut(r.y0, r.y1, line.y);
                }
                if r.x0 < r.x1 && r.y0 < r.y1 {
                    ctx.page.fixed_texts.push(FixedText {
                        owner: n.rep.as_uuid(),
                        rect: r,
                        letters: self.letters(ticks, &t, r),
                        overfull: false,
                        set: false,
                        cramped: false,
                    });
                }
            }
        }
        // The texts of a valve terminal's part print with its cells: fixed texts.
        for v in &view.valve_cells {
            for c in self.cell_texts(view, v) {
                let t = Text::plain(
                    &c.text,
                    c.at,
                    Angle2(0),
                    c.align,
                    crate::page::VALVE_GLYPH_STYLE,
                    c.entity,
                );
                ctx.page.fixed_texts.extend(self.as_fixed(ticks, &t, c.entity.0));
            }
        }
        self.strip_tags(view, &mut ctx);
        self.connection_texts(view, &polylines, &mut ctx);
        self.item_labels(view, &mut ctx);
        // The marks as the layout draws them from the routes, so that a plan's page and the page stored agree.
        ew_drafting::marks::draw_marks(&mut page);
        // One page whatever the order of the view's records.
        page.junctions.sort_by_key(|j| j.id);
        page.labels.sort_by_key(|l| l.id);
        page.fixed_texts.sort_by_key(|t| (t.owner, t.rect));
        page.marks.sort_by_key(|m| m.id);
        Gathered { page, ops }
    }

    /// A fixed text: its box joins the page, and it prints where it stands.
    pub(crate) fn fixed(&self, ctx: &mut Ctx<'_>, text: Text, slot: Option<Slot>) {
        let owner = text.entity.0;
        self.fixed_of(ctx, text, slot, owner);
    }

    /// A fixed text of `owner`: the record it moves with (a text of a symbol belongs to the symbol, doc 06 §3.8).
    pub(crate) fn fixed_of(&self, ctx: &mut Ctx<'_>, text: Text, slot: Option<Slot>, owner: ew_ids::Uuid) {
        let fixed = self.as_fixed(ctx.ticks, &text, owner);
        ctx.page.fixed_texts.extend(fixed);
        ctx.ops.push(Op::Text {
            text,
            label: None,
            slot: slot.map(Box::new),
        });
    }

    /// A label of `owner`: measured at its anchor, with that place as its first when `first` says so, and turned at
    /// the same anchor when it may stand along a vertical stretch of wire.
    #[allow(clippy::too_many_arguments)]
    fn label(
        &self,
        ctx: &mut Ctx<'_>,
        text: Text,
        (owner, n, kind): (Owner, u32, LabelKind),
        origin: ew_drafting::Pt,
        first: bool,
        along: bool,
        slot: Option<Slot>,
    ) {
        let Some(b) = self.box_of(&text) else {
            ctx.ops.push(Op::Text {
                text,
                label: None,
                slot: slot.map(Box::new),
            });
            return;
        };
        // A symbol's text is rounded from its symbol's origin: flush lines stay flush on a symbol off the grid.
        let from = (slot.as_ref().filter(|_| matches!(owner, Owner::Part(_))))
            .map_or(Pt2::ORIGIN, |s| s.frame.origin);
        let own = Rect::from_points(b.min() - from, b.max() - from);
        let mut reference = ctx.ticks.outward(own);
        // Between two ticks a line's end and the next one's begin go to the same tick, not each outward over the other.
        if slot.as_ref().is_some_and(|s| s.off_ticks) {
            (reference.y0, reference.y1) = (ctx.ticks.point(own.min()).0.y, ctx.ticks.point(own.max()).0.y);
        }
        let reference = reference.moved(ctx.ticks.point(from).0);
        let turned = along
            .then(|| {
                let mut t = text.clone();
                t.angle = Angle2(90_000);
                self.box_of(&t).map(|b| ctx.ticks.outward(b))
            })
            .flatten();
        let owner_id = match owner {
            Owner::Part(p) => p.0,
            Owner::Wire(w) => w.0,
            Owner::Mark(m) => m.0,
        };
        let id = LabelId { owner: owner_id, n };
        ctx.page.labels.push(Label {
            id,
            owner,
            kind,
            size: reference.size(),
            align: match (
                text.angle.normalized() == Angle2::ZERO,
                ew_derive::align_parts(&text.align),
            ) {
                (true, Some((-1, _))) => TextAlign::Left,
                (true, Some((1, _))) => TextAlign::Right,
                _ => TextAlign::Middle,
            },
            kept: slot.as_ref().and_then(|s| s.kept),
            overfull: text.overfull,
            places: if along {
                Places::AlongWire
            } else if first {
                Places::At(vec![reference.top_left().minus(origin)])
            } else {
                Places::At(Vec::new())
            },
        });
        ctx.ops.push(Op::Text {
            text,
            label: Some(Placed {
                id,
                reference,
                turned,
            }),
            slot: slot.map(Box::new),
        });
    }

    /// The texts of `rv`'s slots as its symbol and its overrides place them, by slot.
    fn rep_texts<'v>(&self, rv: &'v RepView) -> Option<RepTexts<'v>> {
        let def: &'v ew_schema::SymbolDef = rv.symbol.as_deref()?;
        let rep = &rv.rep;
        let frame = ew_derive::text_frame(rep, def);
        let mut values: Vec<_> = rv.slots.iter().collect();
        values.sort_by_key(|v| v.slot);
        // What each slot prints where its symbol puts it (`ew_derive::slot_places`).
        let line = |i: usize| {
            let n = u16::try_from(i).unwrap_or(u16::MAX);
            let prints = ew_derive::slot_shown(rep, def, n)
                && rv.slots.iter().any(|v| v.slot == n && !v.text.is_empty());
            ew_derive::slot_line(rep, n, prints)
        };
        let places = ew_derive::slot_places(def, frame.orient, |s| self.line_high(rv.terminal, s), line);
        // The mark's name, for the reference that stands left of it (a symbol that sets the name after the reference
        // keeps the reference at its slot).
        let mut name_box: Option<Rect> = None;
        let mut texts = Vec::new();
        for value in values {
            let Some(slot) = def.text_slots.get(usize::from(value.slot)) else {
                continue;
            };
            if value.text.is_empty() || !ew_derive::slot_shown(rep, def, value.slot) {
                continue;
            }
            let ov = rep.text_slots.iter().find(|o| o.slot == value.slot);
            let moved = ov.and_then(|o| o.pos).is_some();
            let turned = ov.and_then(|o| o.angle).is_some();
            let (place, align) = places[usize::from(value.slot)].clone();
            let rot = ov.and_then(|o| o.angle).unwrap_or(slot.rot);
            let (style_key, unknown) = symbol::slot_style_key(rv.terminal, slot, self.styles);
            let conflict = value.link.is_some() && !value.item_links.is_empty();
            let text = Text {
                text: value.text.clone(),
                at: match ov.and_then(|o| o.pos) {
                    Some(pos) => frame.origin + frame.orient.apply(pos),
                    None if turned => frame.origin + frame.orient.apply(slot.pos),
                    None => frame.origin + place,
                },
                angle: if turned {
                    ew_derive::upright_angle(rot)
                } else {
                    ew_derive::slot_angle(def, rot, frame.orient)
                },
                // An angle a person set (or an import) is the sheet's: the text keeps its own alignment.
                align: if turned {
                    ew_derive::placed_align(&slot.align, rot, Orient2::R0)
                } else {
                    align
                },
                style_key: style_key.to_owned(),
                entity: EntityRef(rep.id.as_uuid()),
                link: value.link.filter(|_| !conflict).map(Link::Source),
                items: value.item_links.clone(),
                lines: match value.fit.grows {
                    Some((way, further)) => LineRule::Grown(way, further),
                    None if matches!(slot.kind, SlotKind::Xref) && !moved => LineRule::FirstLine,
                    None => LineRule::About,
                },
                overfull: value.fit.overfull,
                set: (moved || turned) && !ov.is_some_and(|o| o.by_program),
                cramped: false,
                size: None,
                of_mark: false,
                printer: None,
            };
            let text = match name_box.filter(|_| value.before_name && !moved && !turned) {
                Some(name) => Text {
                    at: Pt2::new(
                        name.min().x - BEFORE_NAME,
                        Nm((name.min().y.0 + name.max().y.0) / 2),
                    ),
                    align: Align::MiddleRight,
                    lines: LineRule::About,
                    ..text
                },
                None => text,
            };
            if matches!(slot.kind, SlotKind::FunctionText) {
                name_box = self.box_of(&text);
            }
            texts.push(SlotText {
                value,
                slot,
                text,
                moved: moved || turned,
                unknown: unknown.map(str::to_owned),
                conflict,
            });
        }
        Some(RepTexts {
            rv,
            def,
            frame,
            texts,
        })
    }

    /// **A function text is as wide as its row allows** (docs/design/06a-texts-window.md §5.6 rule 6). Symbols with the
    /// same pins that stand level, each at most [`TEXT_ROW_PITCH`] from the next, are a row, whatever they are. The room
    /// of a text that stands where its symbol puts it runs from its edge at the symbol to the next symbol on its side,
    /// the numbers of that one's pins with it, less [`LABEL_CLEAR`] at both ends; of a text centred on its symbol it is
    /// the distance to the next less the same. The smallest room of the row is every one's: a line wider than it is
    /// broken ([`broken`]).
    ///
    /// Out of it: a drawn box, a bus symbol, an interruption point (its function text is its name) and a sensor's mark.
    fn fit_rows(&self, view: &PageView, ctx: &Ctx<'_>, all: &mut [RepTexts<'_>]) {
        /// A symbol of a row: where it stands, how far it reaches, and its function texts as (rep, text) indexes.
        struct Stands {
            x: Tick,
            reach: (Tick, Tick),
            texts: Vec<(usize, usize)>,
        }
        let parts: BTreeMap<ew_ids::Uuid, &Part> = ctx.page.parts.iter().map(|p| (p.id.0, p)).collect();
        let width_of = |b: Option<Rect>| b.map_or(0, |b| i64::from(ctx.ticks.outward(b).w()));
        let mut levels: BTreeMap<_, Vec<Stands>> = BTreeMap::new();
        for (r, texts) in all.iter().enumerate() {
            let id = texts.rv.rep.id.as_uuid();
            let Some(part) = parts.get(&id).filter(|p| !p.pins.is_empty()) else {
                continue;
            };
            let left_out = texts.rv.rep.box_.is_some()
                || ew_derive::is_bus_symbol(texts.def)
                || (view.draft.parts.get(&id))
                    .is_some_and(|f| f.ip.is_some() || f.role == Some(Role::SensorMark));
            if left_out {
                continue;
            }
            let mut reach = (part.bounds().x0, part.bounds().x1);
            let mut own = Vec::new();
            for (t, text) in texts.texts.iter().enumerate() {
                match text.slot.kind {
                    SlotKind::CpDesignation(_) => {
                        if let Some(b) = self.box_of(&text.text).map(|b| ctx.ticks.outward(b)) {
                            reach = (reach.0.min(b.x0), reach.1.max(b.x1));
                        }
                    }
                    SlotKind::FunctionText if text.breaks() => own.push((r, t)),
                    _ => {}
                }
            }
            levels.entry(part.row_key()).or_default().push(Stands {
                x: part.at.x,
                reach,
                texts: own,
            });
        }
        for mut level in levels.into_values() {
            level.sort_by_key(|s| s.x);
            for row in level.chunk_by(|a, b| b.x - a.x <= TEXT_ROW_PITCH) {
                let texts_of: &[RepTexts<'_>] = all;
                let rooms = row.iter().flat_map(|s| {
                    let before = row.iter().rev().find(|o| o.x < s.x);
                    let after = row.iter().find(|o| o.x > s.x);
                    s.texts.iter().filter_map(move |&(r, t)| {
                        let text = &texts_of[r].texts[t].text;
                        let b = ctx.ticks.outward(self.box_of(text)?);
                        match ew_derive::align_parts(&text.align)?.0 {
                            1 => before.map(|o| b.x1 - o.reach.1),
                            -1 => after.map(|o| o.reach.0 - b.x0),
                            _ => (before.map(|o| s.x - o.x).into_iter())
                                .chain(after.map(|o| o.x - s.x))
                                .min(),
                        }
                    })
                });
                let Some(room) = rooms.min().map(|room| i64::from(room - 2 * LABEL_CLEAR)) else {
                    continue;
                };
                let texts: Vec<(usize, usize)> = row.iter().flat_map(|s| s.texts.iter().copied()).collect();
                for (r, t) in texts {
                    let text = &all[r].texts[t].text;
                    let measure = |line: &str| width_of(self.line_box(text, line));
                    if text.text.split_whitespace().any(|word| measure(word) > room) {
                        continue;
                    }
                    let lines: Vec<String> = (text.text.lines())
                        .flat_map(|line| match measure(line) > room {
                            true => broken(line, room, measure),
                            false => vec![line.to_owned()],
                        })
                        .collect();
                    if lines.len() <= TEXT_LINES && lines.len() > text.text.lines().count() {
                        self.set_lines(ctx.ticks, &mut all[r].texts, t, &lines);
                    }
                }
            }
        }
    }

    /// Prints text `t` of a symbol's `texts` in `lines`. The line it stood on stays and the others grow away from the
    /// symbol's tag; what stands in one column with it that way moves on by as much.
    fn set_lines(&self, ticks: Ticks, texts: &mut [SlotText<'_>], t: usize, lines: &[String]) {
        use ew_derive::Growth;
        let was = texts[t].text.clone();
        let further = lines.len() - 1;
        let grown = |way| Text {
            text: lines.join("\n"),
            lines: LineRule::Grown(way, further),
            overfull: true,
            ..was.clone()
        };
        let tag = (texts.iter())
            .find(|o| o.slot.kind == SlotKind::Tag)
            .and_then(|o| self.box_of(&o.text));
        let (Some(b), v) = (
            self.box_of(&was),
            ew_derive::align_parts(&was.align).map_or(0, |(_, v)| v),
        ) else {
            return;
        };
        let middle = |r: Rect| (r.min().y.0, r.max().y.0);
        let up = match v {
            0 => tag.is_some_and(|tag| middle(tag) > middle(b)),
            _ => v > 0,
        };
        let on_tag = |text: &Text| {
            tag.zip(self.box_of(text)).is_some_and(|(a, b)| {
                a.min().x < b.max().x
                    && b.min().x < a.max().x
                    && a.min().y < b.max().y
                    && b.min().y < a.max().y
            })
        };
        let ways = if up {
            [Growth::Up, Growth::Down]
        } else {
            [Growth::Down, Growth::Up]
        };
        let way = ways
            .into_iter()
            .find(|way| !on_tag(&grown(*way)))
            .unwrap_or(ways[0]);
        let text = grown(way);
        // In whole ticks, by which the texts' boxes are rounded: what stood clear of the text stays clear.
        let more = self.box_of(&text).map_or(0, |n| n.height().0 - b.height().0);
        let more = ticks.nm(ticks
            .outward(Rect::from_points(Pt2::ORIGIN, Pt2::new(Nm::ZERO, Nm(more))))
            .y1);
        texts[t].text = text;
        // The lines of its column past it, each at most a column's pitch from the one before.
        let down = |p: Pt2| match way {
            Growth::Down => ticks.point(p).0.y,
            Growth::Up => -ticks.point(p).0.y,
        };
        let mut column: Vec<(Tick, usize)> = (texts.iter().enumerate())
            .filter(|(i, o)| {
                *i != t
                    && !o.moved
                    && !matches!(o.slot.kind, SlotKind::Tag | SlotKind::CpDesignation(_))
                    && (o.text.at.x, &o.text.align, o.text.angle) == (was.at.x, &was.align, was.angle)
                    && down(o.text.at) > down(was.at)
            })
            .map(|(i, o)| (down(o.text.at), i))
            .collect();
        column.sort_unstable();
        let mut last = down(was.at);
        for (at, i) in column {
            if at - last > TICKS_PER_STEP * 3 / 2 {
                break;
            }
            last = at;
            texts[i].text.at.y += Nm(match way {
                Growth::Down => more,
                Growth::Up => -more,
            });
        }
    }

    /// The slot texts of every representation, by representation and slot.
    fn slot_texts(&self, view: &PageView, ctx: &mut Ctx<'_>) {
        let mut all: Vec<RepTexts<'_>> = (sorted_reps(view).into_iter())
            .filter_map(|rv| self.rep_texts(rv))
            .collect();
        self.fit_rows(view, ctx, &mut all);
        for RepTexts {
            rv,
            def,
            frame,
            texts,
        } in all
        {
            let rep = &rv.rep;
            let black_box = def.cps.is_empty() && rep.box_.is_some();
            // A drawn box's outline on the page.
            let outline = rep.box_.as_ref().filter(|_| black_box).and_then(|b| {
                b.outline
                    .iter()
                    .filter_map(|p| ew_derive::rep_point(rep, view.grid, *p).map(Rect::from_point))
                    .reduce(Rect::union)
            });
            let one_pin = def.cps.len() == 1;
            let terminal = rv.terminal;
            // A bus symbol's texts stand where it puts them, inside its body (doc 10 §2.7): never moved onto a cable.
            let bus = ew_derive::is_bus_symbol(def);
            let origin = ctx.origins.get(&rep.id.as_uuid()).copied().unwrap_or_default();
            let sensor_mark = view
                .draft
                .parts
                .get(&rep.id.as_uuid())
                .is_some_and(|f| f.role == Some(Role::SensorMark));
            let first_label = ctx.page.labels.len();
            for SlotText {
                value,
                slot,
                text,
                moved,
                unknown,
                conflict,
            } in texts
            {
                let xref = matches!(slot.kind, SlotKind::Xref);
                let record = Slot {
                    rep: rep.id.as_uuid(),
                    slot: value.slot,
                    moved: moved || ew_derive::shown_by_hand(rep, def, value.slot),
                    kept: (rep.kept_texts.iter())
                        .find(|k| k.slot == value.slot)
                        .and_then(|k| ctx.ticks.kept(k.rect.into(), rep.pos)),
                    stored: (!moved).then(|| ew_derive::slot_align(def, slot, slot.rot, frame.orient)),
                    own: slot.align.clone(),
                    frame,
                    off_ticks: def.grid != ctx.ticks.grid(),
                    tag: matches!(slot.kind, SlotKind::Tag),
                    pin: matches!(slot.kind, SlotKind::CpDesignation(_)),
                    held: bus,
                    symbol: rep.symbol.as_uuid(),
                    unknown,
                    conflict,
                };
                if moved || bus {
                    self.fixed(ctx, text, Some(record));
                    continue;
                }
                // A valve standing in its cell prints its tag under the box (doc 11 §3.2): a fixed text, the end of the tag
                // alone where the whole tag is wider than the cell.
                if let (SlotKind::Tag, Some((v, at))) =
                    (&slot.kind, crate::page::seated_tag_at(&view.valve_cells, rep.id))
                {
                    let own = match self.short_cell_tags(view, v) {
                        true => crate::page::own_cell_tag(view, v, &text.text).to_owned(),
                        false => text.text.clone(),
                    };
                    let text = Text {
                        text: own,
                        at,
                        align: Align::BottomCentre,
                        ..text
                    };
                    self.fixed(ctx, text, Some(record));
                    continue;
                }
                let kind = match slot.kind {
                    _ if sensor_mark => LabelKind::SensorMark,
                    SlotKind::Tag if black_box => LabelKind::BoxTag,
                    _ if black_box => LabelKind::BoxData,
                    SlotKind::Tag if terminal => LabelKind::TerminalName,
                    SlotKind::Tag | SlotKind::FunctionText if one_pin => LabelKind::MarkName,
                    SlotKind::Tag => LabelKind::Tag,
                    SlotKind::FunctionText => LabelKind::PathFunction,
                    SlotKind::Xref if one_pin => LabelKind::MarkXref,
                    SlotKind::Xref if value.text.contains('\n') => LabelKind::ContactList,
                    SlotKind::Xref => LabelKind::Xref,
                    SlotKind::CpDesignation(idx) => match designated_pin(rep, def, idx) {
                        Some(pin) => LabelKind::PinNumber(pin),
                        None => LabelKind::Data,
                    },
                    _ => LabelKind::Data,
                };
                let owner = (Owner::Part(PartId(rep.id.as_uuid())), u32::from(value.slot), kind);
                // A drawn box's tag takes the places of its kind: the box is stretched past its symbol's slots. Its data
                // keep their slot where the slot lies inside the outline (a function text in its middle); its
                // cross-reference, which names its other drawings, takes a line of its own beside its other data,
                // never the corner of its pins (a card's first channel and its supply pins) or a valve terminal's
                // first cell (the valve standing in it).
                let first = match outline {
                    None => true,
                    Some(_) if xref => false,
                    Some(o) => kind == LabelKind::BoxData && self.box_of(&text).is_some_and(|b| o.holds(b)),
                };
                self.label(ctx, text, owner, origin, first, false, Some(record));
                if let LabelKind::PinNumber(pin) = kind {
                    Self::past_closure(view, ctx, pin, origin);
                }
            }
            let mark = (ctx.page.parts.iter())
                .find(|p| p.id == PartId(rep.id.as_uuid()))
                .map(|p| p.body)
                .filter(|_| sensor_mark);
            if let Some(body) = mark {
                sensor_mark_block(&mut ctx.page.labels[first_label..], body, frame.orient);
            }
        }
    }

    /// The second place of the number of pin `pin`, the label just made for a symbol at `origin`, where the pin is a
    /// closed port and the number's own place lies on the plug's bars or the silencer's box: level with that place, just
    /// past them, beside the stub.
    fn past_closure(view: &PageView, ctx: &mut Ctx<'_>, pin: PinId, origin: ew_drafting::Pt) {
        let at =
            (ctx.page.parts.iter()).find_map(|p| Some(p.at.plus(p.pins.iter().find(|x| x.id == pin)?.at)));
        let Some(port) = (view.closed_ports.iter()).find(|c| Some(ctx.ticks.point(c.at).0) == at) else {
            return;
        };
        let bars = (port.strokes(view.grid).into_iter().skip(1).flat_map(|(_, p)| p))
            .map(Rect::from_point)
            .reduce(Rect::union);
        let (Some(bars), Some(label)) = (bars.map(|b| ctx.ticks.outward(b)), ctx.page.labels.last_mut())
        else {
            return;
        };
        let (true, Places::At(places)) = (label.kind == LabelKind::PinNumber(pin), &mut label.places) else {
            return;
        };
        let Some(own) = places
            .first()
            .map(|p| ew_drafting::Rect::sized(origin.plus(*p), label.size))
            .filter(|r| r.overlaps(bars))
        else {
            return;
        };
        let (w, h) = label.size;
        let past = |own: Tick, mid: (Tick, Tick), bars: (Tick, Tick), size: Tick, across: bool| match across {
            false => own,
            true if mid.0 >= mid.1 => bars.1,
            true => bars.0 - size,
        };
        let (o, b, upright) = (own.centre(), bars.centre(), port.out.0 == 0);
        let to = ew_drafting::Pt::new(
            past(own.x0, (o.x, b.x), (bars.x0, bars.x1), w, upright),
            past(own.y0, (o.y, b.y), (bars.y0, bars.y1), h, !upright),
        );
        places.push(to.minus(origin));
    }

    /// The strip tags of terminals drawn alone ([`PageView::strip_tags`]), by representation ID, measured where the
    /// terminal's tag slot stands one step up.
    fn strip_tags(&self, view: &PageView, ctx: &mut Ctx<'_>) {
        let step = view.grid.at(1).unwrap_or(Nm::ZERO);
        let mut tags: Vec<_> = view.strip_tags.iter().collect();
        tags.sort_by_key(|t| t.rep);
        for tag in tags {
            let Some(rv) = view.reps.iter().find(|r| r.rep.id == tag.rep) else {
                continue;
            };
            let Some(def) = &rv.symbol else { continue };
            let rep = &rv.rep;
            // The caller picks a terminal whose tag slot is shown; a hidden one prints no strip tag either.
            let Some(i) = ew_derive::tag_slot_shown(rep, def) else {
                continue;
            };
            let Some(slot) = def.text_slots.get(usize::from(i)) else {
                continue;
            };
            let frame = ew_derive::text_frame(rep, def);
            let ov = rep.text_slots.iter().find(|o| o.slot == i);
            let moved = ov.and_then(|o| o.pos).is_some();
            // (Asked alone: no line stands beside it.)
            let line = |n: usize| {
                let n = u16::try_from(n).unwrap_or(u16::MAX);
                ew_derive::slot_line(rep, n, n == i && !moved)
            };
            let (place, slot_align) =
                ew_derive::slot_places(def, frame.orient, |_| Nm::ZERO, line).swap_remove(usize::from(i));
            let rot = ov.and_then(|o| o.angle).unwrap_or(slot.rot);
            let angle = ew_derive::upright_angle(rot);
            let align = match ov.and_then(|o| o.angle) {
                Some(_) => bottom_align(&ew_derive::placed_align(&slot.align, rot, Orient2::R0)),
                None => bottom_align(&slot_align),
            };
            let at = match ov.and_then(|o| o.pos) {
                Some(pos) => frame.origin + frame.orient.apply(pos),
                None if ov.and_then(|o| o.angle).is_some() => frame.origin + frame.orient.apply(slot.pos),
                None => frame.origin + place,
            } + up_by(angle, step);
            let (style_key, _) = symbol::slot_style_key(rv.terminal, slot, self.styles);
            let text = Text::plain(
                &tag.text,
                at,
                angle,
                align,
                style_key,
                EntityRef(rep.id.as_uuid()),
            )
            .printed_by(Printer::StripTag);
            let origin = ctx.origins.get(&rep.id.as_uuid()).copied().unwrap_or_default();
            let owner = (
                Owner::Part(PartId(rep.id.as_uuid())),
                STRIP_TAG,
                LabelKind::StripTag,
            );
            self.label(ctx, text, owner, origin, false, false, None);
        }
    }

    /// The per-connection wire markers and numbers, by connection ID: a marker's line and text where its wire's
    /// longest segment has its middle, a number alone along its wire.
    fn connection_texts(
        &self,
        view: &PageView,
        polylines: &BTreeMap<ew_ids::Uuid, Vec<Pt2>>,
        ctx: &mut Ctx<'_>,
    ) {
        for cv in sorted_connections(view) {
            let c = &cv.connection;
            let marker = cv.marker.as_deref().filter(|m| !m.is_empty());
            let number = cv.number.as_deref().filter(|n| !n.is_empty());
            if marker.is_none() && number.is_none() {
                continue;
            }
            let Some(pts) = polylines.get(&c.id.as_uuid()) else {
                continue;
            };
            let Some((at, vertical)) = ew_drafting::marks::middle(pts) else {
                continue;
            };
            let entity = EntityRef(c.id.as_uuid());
            // One text: the wire's number first, then its marker's values.
            let text = [number, marker]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" ");
            if marker.is_some() {
                let (place, crossing) = if vertical {
                    (MarkerText::Right, at.x)
                } else {
                    (MarkerText::Above, at.y)
                };
                let wires = [WireId(c.id.as_uuid())];
                self.wire_marker(view, ctx, (at, &[crossing]), (place, &wires), &text, entity, true);
                continue;
            }
            // A bus line's number is its cable's tag (it was too small to read).
            let style_key = if matches!(c.kind, ConnectionKind::Bus(_)) {
                CABLE_TAG_STYLE
            } else {
                MARKER_STYLE
            };
            let owner = (Owner::Wire(WireId(c.id.as_uuid())), 0, LabelKind::WireNumber);
            if c.route.is_empty() {
                // Beside the dashed line of an unrouted wire, as a marker's text stands.
                let (at, align) = if vertical {
                    (Pt2::new(at.x + MARKER_GAP, at.y), Align::MiddleLeft)
                } else {
                    (Pt2::new(at.x, at.y - MARKER_GAP), Align::BottomCentre)
                };
                let t = Text::plain(&text, at, Angle2::ZERO, align, style_key, entity);
                self.label(ctx, t, owner, ew_drafting::Pt::default(), true, false, None);
            } else {
                let t = Text::plain(&text, at, Angle2::ZERO, Align::Centre, style_key, entity);
                self.label(ctx, t, owner, ew_drafting::Pt::default(), false, true, None);
            }
        }
    }

    /// One wire marker (module documentation of [`crate::page`], "Wire markers"): the line through `at` across the
    /// wires it crosses at `crossings` (along the line; `at` itself without one), then `text` beyond the line's end as
    /// `place` says, a fixed text. `own`: the marker of its one wire, standing at the middle of the wire's longest
    /// segment (else a marker's own point).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn wire_marker(
        &self,
        view: &PageView,
        ctx: &mut Ctx<'_>,
        (at, crossings): (Pt2, &[Nm]),
        (place, wires): (MarkerText, &[WireId]),
        text: &str,
        entity: EntityRef,
        own: bool,
    ) {
        let (at_ticks, _, mut beyond) = ctx.ticks.convert(at);
        let point = if own {
            MarkAt::Middle
        } else {
            MarkAt::Point(at_ticks)
        };
        let horizontal = place == MarkerText::Right;
        let mine = if horizontal { at.x } else { at.y };
        let lo = crossings.iter().copied().min().unwrap_or(mine) - MARKER_REACH;
        let hi = crossings.iter().copied().max().unwrap_or(mine) + MARKER_REACH;
        let on_line = |v: Nm| {
            if horizontal {
                Pt2::new(v, at.y)
            } else {
                Pt2::new(at.x, v)
            }
        };
        let (a, b) = (on_line(lo), on_line(hi));
        ctx.ops.push(Op::Path(
            Item::path(Path::line(a, b), Some(wire_stroke(view.grid)), None).with_entity(entity),
        ));
        let (at, angle, align) = match place {
            MarkerText::Right => (Pt2::new(hi + MARKER_GAP, at.y), Angle2::ZERO, Align::MiddleLeft),
            MarkerText::Above => (Pt2::new(at.x, lo - MARKER_GAP), Angle2::ZERO, Align::BottomCentre),
            MarkerText::Up => (Pt2::new(at.x, lo - MARKER_GAP), Angle2(90_000), Align::MiddleLeft),
        };
        let text = Text::plain(text, at, angle, align, MARKER_STYLE, entity).of_mark();
        // The marker is a mark across its wires, its text drawn beside its line by the marker rule.
        let text_box = self.box_of(&text);
        let line = text_box.map_or(Rect::from_points(a, b), |t| t.union(Rect::from_points(a, b)));
        // It follows its wires: its line's ends past the outer crossings, its text beyond the end it stands at.
        let (first, last) = (on_line(lo + MARKER_REACH), on_line(hi - MARKER_REACH));
        let ticks = ctx.ticks;
        let mut pieces = vec![
            (Anchor::First, ticks.outward(Rect::from_points(a, first)), None),
            (Anchor::Last, ticks.outward(Rect::from_points(last, b)), None),
        ];
        if let Some(t) = self.as_fixed(ticks, &text, entity.0) {
            let end = if place == MarkerText::Right {
                Anchor::Last
            } else {
                Anchor::First
            };
            pieces.push((end, t.rect, Some(t.letters)));
        }
        let (line, far) = ctx.ticks.outward_reach(line);
        beyond |= far;
        if beyond {
            ctx.page.beyond.insert(entity.0);
        }
        let mark = Mark {
            id: MarkId(entity.0),
            line,
            horizontal,
            wires: wires.to_vec(),
            follow: None,
        };
        follow_mark(ctx, mark, point, &pieces);
        self.fixed(ctx, text, None);
    }

    /// One cable's mark ([`crate::page`], "Cable marks"): the line through the marker's `at` across the cable's wires,
    /// a slanted stroke and the core's designation at each core it crosses, and the tag and the type line as labels
    /// of the mark (fixed where the person moved the tag).
    pub(crate) fn cable_mark(
        &self,
        view: &PageView,
        ctx: &mut Ctx<'_>,
        m: &ew_schema::WireMarker,
        mark: &ew_derive::CableMark,
        entity: EntityRef,
    ) {
        // Turned 90° the line is vertical, across horizontal wires; else horizontal, across vertical ones.
        let horizontal = m.angle != Angle2(90_000);
        let cps = crate::page::cp_map(view);
        let page = page_rect(view);
        let mut crossings: Vec<(WireId, Nm, &str)> = mark
            .cores
            .iter()
            .filter_map(|(id, core)| {
                let cv = view.connections.iter().find(|c| c.connection.id == *id)?;
                let pts = polyline_of(view, &cps, &cv.connection, page)?;
                let along = ew_drafting::marks::crossing(&pts, m.at, horizontal)?;
                Some((WireId(id.as_uuid()), along, core.as_str()))
            })
            .collect();
        crossings.sort_by_key(|(wire, along, _)| (*along, *wire));
        let mine = if horizontal { m.at.x } else { m.at.y };
        let lo = crossings.iter().map(|c| c.1).min().unwrap_or(mine) - MARKER_REACH;
        let hi = crossings.iter().map(|c| c.1).max().unwrap_or(mine) + MARKER_REACH;
        let on_line = |along: Nm| {
            if horizontal {
                Pt2::new(along, m.at.y)
            } else {
                Pt2::new(m.at.x, along)
            }
        };
        let step_nm = i128::from(view.grid.num()) / i128::from(view.grid.den());
        let min_pitch = crossings
            .windows(2)
            .map(|w| i128::from(w[1].1.0 - w[0].1.0).abs())
            .filter(|&d| d > 0)
            .min();
        let tight_horiz = horizontal
            && (min_pitch.is_some_and(|p| p <= 2 * step_nm)
                || crossings.windows(2).any(|w| {
                    if w[0].2.is_empty() {
                        return false;
                    }
                    let p = on_line(w[0].1);
                    let probe = Text::plain(
                        w[0].2,
                        Pt2::new(p.x + CABLE_TICK + CABLE_TEXT_GAP, p.y - CABLE_TEXT_GAP),
                        Angle2::ZERO,
                        Align::BottomLeft,
                        MARKER_STYLE,
                        entity,
                    );
                    self.box_of(&probe)
                        .is_some_and(|b| b.max().x + CABLE_TEXT_GAP >= w[1].1)
                }));
        let tight_vert = !horizontal && min_pitch.is_some_and(|p| p <= 2 * step_nm);
        let stroke = wire_stroke(view.grid);
        let (start, end) = (on_line(lo), on_line(hi));
        ctx.ops.push(Op::Path(
            Item::path(Path::line(start, end), Some(stroke.clone()), None).with_entity(entity),
        ));
        let mut line = Rect::from_points(start, end);
        // It follows its wires: its line's ends past the outer crossings, a tick and a core name at each crossing.
        // Core-name boxes stay out of `line` (they remain FixedText obstacles so `m.line.centre()` stays on the bar).
        let ticks = ctx.ticks;
        let mut pieces = vec![
            (
                Anchor::First,
                ticks.outward(Rect::from_points(start, on_line(lo + MARKER_REACH))),
                None,
            ),
            (
                Anchor::Last,
                ticks.outward(Rect::from_points(on_line(hi - MARKER_REACH), end)),
                None,
            ),
        ];
        let mut core_idx: usize = 0;
        for (wire, along, core) in &crossings {
            let p = on_line(*along);
            let (a, b) = (
                Pt2::new(p.x - CABLE_TICK, p.y + CABLE_TICK),
                Pt2::new(p.x + CABLE_TICK, p.y - CABLE_TICK),
            );
            line = line.union(Rect::from_points(a, b));
            pieces.push((
                Anchor::Crossing(*wire),
                ticks.outward(Rect::from_points(a, b)),
                None,
            ));
            ctx.ops.push(Op::Path(
                Item::path(Path::line(a, b), Some(stroke.clone()), None).with_entity(entity),
            ));
            // A bus line has no core name: the cable carries the whole line.
            if core.is_empty() {
                continue;
            }
            let odd = core_idx % 2 == 1;
            core_idx += 1;
            let (at, angle, align, knockout) = if tight_horiz {
                if odd {
                    (
                        Pt2::new(p.x + CABLE_TEXT_GAP, p.y + CABLE_TICK + CABLE_TEXT_GAP),
                        Angle2(90_000),
                        Align::TopRight,
                        true,
                    )
                } else {
                    (
                        Pt2::new(p.x + CABLE_TEXT_GAP, p.y - CABLE_TICK - CABLE_TEXT_GAP),
                        Angle2(90_000),
                        Align::TopLeft,
                        true,
                    )
                }
            } else if tight_vert && odd {
                (
                    Pt2::new(p.x - CABLE_TICK - CABLE_TEXT_GAP, p.y - CABLE_TEXT_GAP),
                    Angle2::ZERO,
                    Align::BottomRight,
                    false,
                )
            } else {
                (
                    Pt2::new(p.x + CABLE_TICK + CABLE_TEXT_GAP, p.y - CABLE_TEXT_GAP),
                    Angle2::ZERO,
                    Align::BottomLeft,
                    false,
                )
            };
            let mut name = Text::plain(core, at, angle, align, MARKER_STYLE, entity);
            if !knockout {
                name = name.of_mark();
            }
            if let Some(t) = self.as_fixed(ticks, &name, entity.0) {
                pieces.push((Anchor::Crossing(*wire), t.rect, Some(t.letters)));
            }
            self.fixed(ctx, name, None);
        }
        let (at_ticks, _, at_beyond) = ctx.ticks.convert(m.at);
        let (line_ticks, line_beyond) = ctx.ticks.outward_reach(line);
        if at_beyond || line_beyond {
            ctx.page.beyond.insert(entity.0);
        }
        let point = MarkAt::Point(at_ticks);
        let mark_id = MarkId(entity.0);
        let tag = Text::plain(
            &mark.tag,
            start,
            Angle2::ZERO,
            Align::MiddleRight,
            CABLE_TAG_STYLE,
            entity,
        );
        // The tag is moved as a symbol's text is, in the frame of the marker's point.
        let record = Slot {
            rep: entity.0,
            slot: 0,
            moved: m.tag_at.is_some(),
            kept: None,
            stored: None,
            own: Align::MiddleRight,
            frame: ew_derive::TextFrame {
                origin: m.at,
                orient: Orient2::R0,
            },
            off_ticks: false,
            tag: false,
            pin: false,
            held: false,
            symbol: ew_ids::Uuid::nil(),
            unknown: None,
            conflict: false,
        };
        let moved = m.tag_at.and_then(|d| {
            Some(Pt2::new(
                Nm(m.at.x.0.checked_add(d.x.0)?),
                Nm(m.at.y.0.checked_add(d.y.0)?),
            ))
        });
        if let Some(at) = moved {
            // Where the person put it: the tag there and its type line under it.
            let tag = Text { at, set: true, ..tag };
            let Some(tag_box) = self.box_of(&tag) else { return };
            let kind = Text::plain(
                &mark.kind,
                Pt2::new(tag_box.min().x, tag_box.max().y + CABLE_TEXT_GAP),
                Angle2::ZERO,
                Align::TopLeft,
                CABLE_KIND_STYLE,
                entity,
            );
            let kind = Text { set: true, ..kind };
            // They stay with the marker's point.
            for t in [&tag, &kind] {
                if let Some(t) = self.as_fixed(ticks, t, entity.0) {
                    pieces.push((Anchor::Point, t.rect, Some(t.letters)));
                }
            }
            let cable = Mark {
                id: mark_id,
                line: line_ticks,
                horizontal,
                wires: mark.cores.iter().map(|(id, _)| WireId(id.as_uuid())).collect(),
                follow: None,
            };
            follow_mark(ctx, cable, point, &pieces);
            self.fixed(ctx, tag, Some(record));
            self.fixed(ctx, kind, None);
            return;
        }
        let cable = Mark {
            id: mark_id,
            line: line_ticks,
            horizontal,
            wires: mark.cores.iter().map(|(id, _)| WireId(id.as_uuid())).collect(),
            follow: None,
        };
        follow_mark(ctx, cable, point, &pieces);
        let origin = line_ticks.top_left();
        self.label(
            ctx,
            tag,
            (Owner::Mark(mark_id), 0, LabelKind::CableTag),
            origin,
            false,
            false,
            Some(record),
        );
        let kind = Text::plain(
            &mark.kind,
            start,
            Angle2::ZERO,
            Align::TopLeft,
            CABLE_KIND_STYLE,
            entity,
        );
        self.label(
            ctx,
            kind,
            (Owner::Mark(mark_id), 1, LabelKind::CableType),
            origin,
            false,
            false,
            None,
        );
    }
}

/// Mark `mark` onto the page, drawn from its wires as the layout draws it again where a plan changes their routes
/// (doc 06a §3.10, [`ew_drafting::marks::draw_marks`]): its line through `at`, and each of `pieces` (the anchor it stands
/// at, its box on the page, the letters of a text) relative to where that anchor stands on the page's routes.
fn follow_mark(
    ctx: &mut Ctx<'_>,
    mark: Mark,
    at: MarkAt,
    pieces: &[(Anchor, ew_drafting::Rect, Option<Letters>)],
) {
    let mut mark = Mark {
        follow: Some(Follow {
            at,
            pieces: Vec::new(),
        }),
        ..mark
    };
    let placed: Option<Vec<Piece>> = ew_drafting::marks::anchors(ctx.page, &mark).map(|anchors| {
        pieces
            .iter()
            .filter_map(|(anchor, r, text)| {
                let p = anchors.at(*anchor)?;
                Some(Piece {
                    anchor: *anchor,
                    rect: r.moved(ew_drafting::Pt::new(-p.x, -p.y)),
                    text: *text,
                })
            })
            .collect()
    });
    // (A mark whose anchors the page cannot tell stands as it is.)
    mark.follow = placed.map(|pieces| Follow { at, pieces });
    ctx.page.marks.push(mark);
}

/// The places of the block of a sensor mark's texts `labels` (doc 11 §3.4 rule 3), derived from the mark's square
/// `body` on the page (both relative to the mark's origin) and its orientation `orient`, whatever the slots of its
/// symbol: the lines level, one under the other in slot order, aligned at the edge they start from.
///
/// - **Beside**, a quarter step off the square on its outer side: the way its texts run, the symbol's right turned and
///   mirrored as the mark is (N-FL-6 sets it away from its cylinder's middle along the side). Beside a right side the
///   tag stands above the square's top, beside a left side at the square's middle (so that the blocks of two
///   neighbouring columns of Drive a cylinder meeting between them stand at different heights, doc 11 §7.1 rule 9),
///   and the other lines under it; beside its top or its foot the lines run away from the actuator (the way from the
///   mark's foot to its top).
/// - **Beside, lifted** (a left side alone): the tag above the square's top there too, for a block whose last line
///   reaches the tag of its cylinder, which starts left of the outline where the location stands before it.
/// - **Above** the square on the page, one step beyond the first place's top (past the texts beside the neighbouring
///   marks, whose tags rise above their squares), starting over the square's edge nearer its cylinder's middle and
///   running as beside, so that it reads as this mark's and not a neighbour's; then, over a mark that stands above its
///   cylinder, up to [`HIGHER`] steps higher, past the texts of a neighbour that stands higher than this mark or whose
///   own block went above it. A block whose first place is above the square has no other.
fn sensor_mark_block(labels: &mut [Label], body: ew_drafting::Rect, orient: Orient2) {
    let lines: Vec<usize> = (0..labels.len())
        .filter(|&i| labels[i].kind == LabelKind::SensorMark)
        .collect();
    let Some(&first) = lines.first() else { return };
    let w = lines.iter().map(|&i| labels[i].size.0).max().unwrap_or(0);
    let h = lines
        .iter()
        .fold(0, |h: Tick, &i| h.saturating_add(labels[i].size.1));
    let gap = TICKS_PER_STEP / 4;
    let run = orient.apply(Pt2::new(Nm(1), Nm::ZERO));
    let away = orient.apply(Pt2::new(Nm::ZERO, Nm(-1)));
    // The tag above the square's top.
    let lifted = body.y0.saturating_sub(labels[first].size.1);
    // The top-left corner of the block beside the square, and whether its lines run left (aligned at their right).
    let (beside, leftward) = if run.y.0 == 0 {
        let left = run.x.0 < 0;
        let x0 = if left {
            body.x0.saturating_sub(gap).saturating_sub(w)
        } else {
            body.x1.saturating_add(gap)
        };
        // A block running right lifts its tag above the square's top; one running left stands its tag at the square's
        // middle, so that the blocks of two neighbouring columns meeting between them stand at different heights.
        let y0 = if left {
            body.y0
                .saturating_add((body.y1.saturating_sub(body.y0)) / 2)
                .saturating_sub(labels[first].size.1 / 2)
        } else {
            lifted
        };
        (ew_drafting::Pt::new(x0, y0), left)
    } else {
        let left = away.x.0 < 0;
        let y0 = if run.y.0 < 0 {
            body.y0.saturating_sub(gap).saturating_sub(h)
        } else {
            body.y1.saturating_add(gap)
        };
        (
            ew_drafting::Pt::new(if left { body.x1.saturating_sub(w) } else { body.x0 }, y0),
            left,
        )
    };
    let beside_lifted =
        (run.y.0 == 0 && leftward).then(|| ew_drafting::Pt::new(beside.x, lifted.min(beside.y)));
    let higher = if away.y.0 < 0 { HIGHER } else { 0 };
    let above = (run.y.0 >= 0)
        .then_some(0..=higher)
        .into_iter()
        .flatten()
        .map(|k| {
            let x0 = match (run.y.0 == 0, leftward) {
                (true, true) => body.x1.saturating_sub(w),
                (true, false) => body.x0,
                (false, _) => beside.x,
            };
            let y0 = beside
                .y
                .min(body.y0)
                .saturating_sub(TICKS_PER_STEP * (1 + k))
                .saturating_sub(h);
            ew_drafting::Pt::new(x0, y0)
        });
    let mut down: Tick = 0;
    for &i in &lines {
        let (wi, hi) = labels[i].size;
        let line = ew_drafting::Pt::new(if leftward { w.saturating_sub(wi) } else { 0 }, down);
        labels[i].places = Places::At(
            std::iter::once(beside)
                .chain(beside_lifted)
                .chain(above.clone())
                .map(|p| p.plus(line))
                .collect(),
        );
        down = down.saturating_add(hi);
    }
}

/// How many steps higher than its first place above the mark a sensor mark's block may stand: a block of three lines and
/// the room between two.
const HIGHER: Tick = 4;

/// The label number of a strip tag at its terminal (past every slot index).
const STRIP_TAG: u32 = 1 << 16;

/// The pin of a representation that slot `CpDesignation(idx)` names: its symbol CP `idx`'s function CP.
fn designated_pin(rep: &ew_schema::Representation, def: &ew_schema::SymbolDef, idx: u16) -> Option<PinId> {
    let cp = def.cps.iter().find(|c| c.idx == idx)?;
    let (function, fn_idx) = rep.fn_cp_of(cp)?;
    Some(pin_id(function, fn_idx))
}

/// The pin of function CP `idx` of `function`: its CP's ID.
fn pin_id(function: Id<ew_schema::Function>, idx: u16) -> PinId {
    let cp: Id<()> = ew_ids::v5::cp_id(function, u32::from(idx));
    PinId(cp.as_uuid())
}

/// The side of a direction; `None` for an unknown one.
pub(crate) fn side(d: &Dir4) -> Option<Side> {
    match d {
        Dir4::Up => Some(Side::Up),
        Dir4::Down => Some(Side::Down),
        Dir4::Left => Some(Side::Left),
        Dir4::Right => Some(Side::Right),
        Dir4::Unknown(_) => None,
    }
}

/// What the gathering writes to: the page being built and the layer's draw list.
pub(crate) struct Ctx<'a> {
    ticks: Ticks,
    origins: &'a BTreeMap<ew_ids::Uuid, ew_drafting::Pt>,
    page: &'a mut DraftPage,
    ops: &'a mut Vec<Op>,
}
