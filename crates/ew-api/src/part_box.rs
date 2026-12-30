// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The device box of a part (doc 07 §2.5, "The device box"): the pins a part of one's own has and where they stand
//! on the box a device of it is drawn as.
//!
//! **The pins** are the part's CP pattern, drawn by its main function, a black box. The sheet's draft holds
//! them as rows ([`PinRow`]: name and potential) which a person adds to, removes from and renames; Save writes the
//! pattern and the main template entry's pins. A part with a PLC section, with bus interfaces, or drawn with a
//! symbol of its own keeps its pins: they come from its channels, its ports or its symbol ([`PinsFrom`]). Where a
//! card's or a bus device's pins stand on its box is the box's, edited as any box's ([`PartSheet::places_pins`]).
//!
//! **The layout** ([`ew_schema::PartBox`], `Part.box`) is the box's size and, for each pin, the edge it stands on
//! and its distance along that edge. [`steps`] reads it onto a connection grid: distances taken up to whole grid
//! steps, every pin at least one step from the corners and from its neighbours, the box widened where the pins need
//! it. A part without a layout is laid out as the black box tool always did ([`split`], [`spread`]): the first
//! half of the pins on top, the rest below, a source's outputs below.

use ew_commands::commands::ReshapeBox;
use ew_ids::{Id, Uuid};
use ew_mltext::Ident;
use ew_schema::{AcDc, BoxCp, CpData, Part, PinOutput, PotentialType, Representation, TemplateFn};
pub use ew_schema::{Dir4, PartBox, PartBoxPin};
use ew_units::{Dec3, Grid, Nm, Pt2};

use crate::Session;
use crate::part_editor::{DraftMessage, PartDraftError, PartSheet, enum_words, message};

/// The connection grid's step the device box is edited on, in nanometres: the native 4 mm.
pub const EDIT_STEP: i64 = 4_000_000;

/// The height in grid steps of a box that was given none.
const DEFAULT_HEIGHT: i64 = 5;

/// One pin of a part's draft.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PinRow {
    /// The pin's index in the CP pattern, which a placed device's wires hold on to.
    pub idx: u16,
    /// Its printed designation.
    pub name: String,
    /// The potential it carries, as the file spells it (`l_plus`, `pe`), else empty.
    pub role: String,
    /// The voltage it gives, which makes it an output, as a person types it (`24 V DC`; `0 V` at the return), else
    /// empty.
    pub gives: String,
}

/// What `text`, typed at Gives, says a pin gives; `None` for an empty text.
///
/// # Errors
///
/// That it is no voltage, in words; that its number reads two ways to who typed it (`comma`, their mark).
fn read_gives(text: &str, comma: Option<bool>) -> Result<Option<PinOutput>, crate::Text> {
    if text.trim().is_empty() {
        return Ok(None);
    }
    if let Some(why) = comma.and_then(|c| crate::output::two_readings(text, c)) {
        return Err(why);
    }
    let (number, current) = crate::output::table_edit::potential_input("potential_def", "voltage", text);
    let voltage = (Dec3::parse_lenient(&number).ok())
        .filter(|v| *v >= Dec3::ZERO)
        .ok_or_else(|| text!("refusal-potential-voltage", text.trim()))?;
    let ac_dc = current.and_then(|(_, word)| serde_json::from_value(word).ok());
    Ok(Some(PinOutput {
        voltage,
        ac_dc,
        extra: Default::default(),
    }))
}

/// The field of the sheet at which what pin `idx` gives is refused.
pub fn gives_field(idx: u16) -> String {
    format!("pins[{idx}].gives")
}

/// What a pin gives as Gives shows it; empty for a pin that is no output.
fn gives_text(output: Option<&PinOutput>) -> String {
    output.map_or_else(String::new, |o| {
        ew_derive::volts_text(o.voltage, o.ac_dc.as_ref())
    })
}

/// Where a part's pins come from when they are not the person's to change here.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PinsFrom {
    /// The channels of its PLC section.
    Channels,
    /// The symbol it is drawn with.
    Symbol,
}

/// A device box on a connection grid: its size and its pins in whole grid steps.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct BoxSteps {
    /// The box's width in steps.
    pub w: i64,
    /// Its height in steps.
    pub h: i64,
    /// The pins: (index, the edge by the direction a wire leaves in, steps along the edge from the top-left corner).
    pub pins: Vec<(u16, Dir4, i64)>,
}

/// The potentials a pin takes, as the file spells them, in the list's order.
pub fn pin_roles() -> Vec<String> {
    enum_words::<PotentialType>()
}

pub use ew_derive::box_edges::{by_block, split, spread};

/// A card's box as "Draw on a page" draws it from the station view (docs/design/06a-drafting.md §7.5): `row`, the pins
/// of its channels, in one row on its upper edge (`up`: a card of inputs, set at the foot of the drawing area) or its
/// lower edge (a card of outputs, set at its head), `pitch` steps ([`card_pitch`]) apart and centred (half a step to the left when
/// they cannot be), the box as wide as the row's pitches and two steps more and `CARD_HEIGHT` high; `left`, its other
/// pins (its supply), down its left side `MARK_PITCH` apart so that the marks of their wires stack, the lowest that far
/// above the lower edge of a card of inputs, whose pin texts hang from its upper edge, the highest that far under the
/// upper edge of a card of outputs, the box higher where they need it.
pub fn card_box(row: &[u16], up: bool, left: &[u16], pitch: i64) -> BoxSteps {
    use crate::drafting::consts::{CARD_HEIGHT, MARK_PITCH, TICKS_PER_STEP};
    let count = |n: usize| i64::try_from(n).unwrap_or(i64::MAX / 64);
    let gap = i64::from(MARK_PITCH / TICKS_PER_STEP);
    let w = count(row.len()).max(1) * pitch + 2;
    let h = i64::from(CARD_HEIGHT / TICKS_PER_STEP).max(gap * (count(left.len()) + 1));
    let start = (w - (count(row.len()) - 1).max(0) * pitch) / 2;
    let edge = if up { Dir4::Up } else { Dir4::Down };
    let n = count(left.len());
    let pins = (0..)
        .zip(row)
        .map(|(k, idx)| (*idx, edge.clone(), start + k * pitch))
        .chain((0..).zip(left).map(|(k, idx)| {
            let at = if up { h - gap * (n - k) } else { gap * (k + 1) };
            (*idx, Dir4::Left, at)
        }))
        .collect();
    BoxSteps { w, h, pins }
}

/// How far apart, in grid steps, a card's row of `pins` channel pins stands on a drawing area `room` steps wide:
/// `CARD_PIN_PITCH`, or `CARD_PIN_PITCH_CLOSE` where only that keeps the whole row in one box.
pub fn card_pitch(pins: usize, room: i64) -> i64 {
    use crate::drafting::consts::{CARD_PIN_PITCH, CARD_PIN_PITCH_CLOSE, TICKS_PER_STEP};
    let [usual, close] = [CARD_PIN_PITCH, CARD_PIN_PITCH_CLOSE].map(|p| i64::from(p / TICKS_PER_STEP));
    let fits = |pitch: i64| i64::try_from(pins).is_ok_and(|n| n.saturating_mul(pitch) <= room - 2);
    if !fits(usual) && fits(close) { close } else { usual }
}

/// How many of a row of `pins` channel pins one box of a card takes on a drawing area `room` grid steps wide
/// ([`card_box`]): all of them where their box fits, else as many as fit and at most `CARD_PINS_MOST` (at least one).
pub fn card_share(pins: usize, room: i64) -> usize {
    use crate::drafting::consts::CARD_PINS_MOST;
    let fit = usize::try_from((room - 2) / card_pitch(pins, room))
        .unwrap_or(0)
        .max(1);
    if pins <= fit {
        pins
    } else {
        fit.min(CARD_PINS_MOST)
    }
}

fn horizontal(side: &Dir4) -> bool {
    matches!(side, Dir4::Up | Dir4::Down)
}

/// A card's box `b` with pins on both its upper and its lower edge made at least twice `CARD_HEIGHT` high: the texts
/// of each edge's pins hang into the box, and so the two rows' stay apart.
fn rows_apart(b: &mut BoxSteps) {
    use crate::drafting::consts::{CARD_HEIGHT, TICKS_PER_STEP};
    let on = |side: Dir4| b.pins.iter().any(|p| p.1 == side);
    if on(Dir4::Up) && on(Dir4::Down) {
        b.h = b.h.max(2 * i64::from(CARD_HEIGHT / TICKS_PER_STEP));
    }
}

/// The device box of the pins `cps` (in the pattern's order) on a connection grid of `step` nanometres: with
/// `layout` each listed pin on its edge in the layout's order, each distance (from the corner to the first pin, from
/// pin to pin, from the last pin to the far corner) taken up to whole steps and at least one, so that a layout drawn
/// on another grid keeps its order and sides and comes out no tighter (by more than a quarter of a step); a pin the layout does not list on the bottom
/// edge after the others. Without a layout, [`split`] and [`spread`] on a box as wide as its longer row needs.
pub fn steps(cps: &[u16], outputs: &[u16], layout: Option<&PartBox>, step: i64) -> BoxSteps {
    let step = step.max(1);
    let count = |n: usize| i64::try_from(n).unwrap_or(i64::MAX / 4);
    let Some(layout) = layout else {
        let (order, top) = split(cps, outputs);
        let bottom = order.len() - top;
        let w = (count(top.max(bottom)) + 1).max(4);
        let pins = order
            .iter()
            .enumerate()
            .map(|(i, idx)| {
                if i < top {
                    (*idx, Dir4::Up, spread(w, count(top), count(i)))
                } else {
                    (*idx, Dir4::Down, spread(w, count(bottom), count(i - top)))
                }
            })
            .collect();
        return BoxSteps {
            w,
            h: DEFAULT_HEIGHT,
            pins,
        };
    };
    // A distance in whole steps, taken up to the next step: a layout drawn on another grid comes out no tighter. One less
    // than a quarter of a step over is not taken up: 8 mm is three steps of the QET grid (7.94 mm), as the poles of the
    // starter's symbols stand on it.
    let up = |nm: i64| -> i64 {
        let (nm, step) = (i128::from(nm.max(0)), i128::from(step));
        i64::try_from((nm + step - 1 - step / 4) / step).unwrap_or(i64::MAX / 4)
    };
    let mut sides: [Vec<(u16, i64)>; 4] = Default::default();
    let slot = |side: &Dir4| match side {
        Dir4::Up => 0,
        Dir4::Down => 1,
        Dir4::Left => 2,
        _ => 3,
    };
    let mut listed = Vec::new();
    for pin in layout.pins.iter().filter(|p| cps.contains(&p.idx)) {
        if !listed.contains(&pin.idx) {
            listed.push(pin.idx);
            sides[slot(&pin.side)].push((pin.idx, pin.at.0));
        }
    }
    // Along each edge in the order of their distances, each the distance from the one before (from the corner for
    // the first) in whole steps after it, at least one; then the edge's length past the last pin, at least a step.
    let edge = |length: Nm, side: &mut Vec<(u16, i64)>| -> i64 {
        side.sort_by_key(|(_, at)| *at);
        let (mut last_nm, mut last) = (0_i64, 0_i64);
        for (_, at) in side.iter_mut() {
            let k = last.saturating_add(up(at.saturating_sub(last_nm)).max(1));
            last_nm = *at;
            *at = k;
            last = k;
        }
        last.saturating_add(up(length.0.saturating_sub(last_nm)).max(1))
    };
    let [top, bottom, left, right] = &mut sides;
    let w = edge(layout.width, top).max(edge(layout.width, bottom));
    let h = edge(layout.height, left).max(edge(layout.height, right));
    for idx in cps.iter().filter(|c| !listed.contains(c)) {
        let last = sides[1].last().map_or(0, |(_, at)| *at);
        sides[1].push((*idx, last + 1));
    }
    let need =
        |a: &[(u16, i64)], b: &[(u16, i64)]| a.iter().chain(b).map(|(_, at)| at + 1).max().unwrap_or(0);
    let w = w.max(need(&sides[0], &sides[1])).max(2);
    let h = h.max(need(&sides[2], &sides[3])).max(2);
    let dirs = [Dir4::Up, Dir4::Down, Dir4::Left, Dir4::Right];
    let pins = sides
        .iter()
        .zip(dirs)
        .flat_map(|(side, dir)| side.iter().map(move |(idx, at)| (*idx, dir.clone(), *at)))
        .collect();
    BoxSteps { w, h, pins }
}

/// [`steps`] of the named pins `cps` (index, name). A box without a layout takes them block by block ([`by_block`])
/// and is at least `across` nanometres high ([`names_across`]), so that the names of its two edges stand apart.
pub fn named_steps<S: AsRef<str>>(
    cps: &[(u16, S)],
    outputs: &[u16],
    layout: Option<&PartBox>,
    step: i64,
    across: i64,
) -> BoxSteps {
    let step = step.max(1);
    if layout.is_some() {
        let pins: Vec<u16> = cps.iter().map(|c| c.0).collect();
        return steps(&pins, outputs, layout, step);
    }
    let mut b = steps(&by_block(cps), outputs, None, step);
    b.h = b.h.max(across.saturating_add(step - 1) / step);
    b
}

/// How high in nanometres a box of the pins `cps` without a layout is at least, for the longest name of its top edge and
/// that of its bottom edge to stand apart as the page prints them in `styles` and `fonts`, by the rule of a drawn box's
/// pin texts (`box_text_room`); 0 without a name on one of them.
pub fn names_across<S: AsRef<str>>(
    cps: &[(u16, S)],
    outputs: &[u16],
    styles: &ew_text::TextStyleTable,
    fonts: &ew_text::FontSet,
) -> i64 {
    let (order, top) = split(&by_block(cps), outputs);
    let line = ew_scene::page::pin_text_line(styles, fonts).unwrap_or(0);
    let longest = |edge: &[u16]| {
        (cps.iter()
            .filter(|c| edge.contains(&c.0) && !c.1.as_ref().is_empty()))
        .map(|c| crate::output::pin_reach(c.1.as_ref(), true, line, styles, fonts))
        .max()
    };
    match (longest(&order[..top]), longest(&order[top..])) {
        // Half a millimetre between them.
        (Some(a), Some(b)) => a + b + 500_000,
        _ => 0,
    }
}

impl crate::Session {
    /// [`names_across`] in the project's text styles and fonts.
    pub fn box_names_across(&self, cps: &[(u16, String)], outputs: &[u16]) -> i64 {
        let q = self.query();
        let styles = crate::output::text_style_table(&q);
        names_across(cps, outputs, &styles, crate::output::fonts(&q))
    }
}

impl BoxSteps {
    /// Puts pin `idx` on the edge `side` at the step `at`, the box made as long as that edge then needs.
    fn put(&mut self, idx: u16, side: Dir4, at: i64) {
        let length = if horizontal(&side) {
            &mut self.w
        } else {
            &mut self.h
        };
        *length = (*length).max(at + 1);
        match self.pins.iter_mut().find(|p| p.0 == idx) {
            Some(pin) => (pin.1, pin.2) = (side, at),
            None => self.pins.push((idx, side, at)),
        }
    }

    /// Sizes the box `w` by `h` steps with the change of width made at its left edge when `from_left` (else at its
    /// right) and of height at its top when `from_top` (else at its bottom): the pins on the edge that moves go with
    /// it, the others stay where they stand, and the box stops where a pin would come nearer than one step to its
    /// moving edge.
    pub fn resize(&mut self, w: i64, h: i64, from_left: bool, from_top: bool) {
        // The least and the most distance of the pins on the top and bottom edges (`true`) or the left and right ones.
        let extent = |across: bool| {
            let at = self
                .pins
                .iter()
                .filter(|p| horizontal(&p.1) == across)
                .map(|p| p.2);
            (at.clone().min(), at.max())
        };
        let fit = |want: i64, now: i64, (lo, hi): (Option<i64>, Option<i64>), from_start: bool| {
            let need = if from_start {
                lo.map_or(0, |lo| now - lo + 1)
            } else {
                hi.map_or(0, |hi| hi + 1)
            };
            let length = want.max(need).max(2);
            (length, if from_start { length - now } else { 0 })
        };
        let (w, dx) = fit(w, self.w, extent(true), from_left);
        let (h, dy) = fit(h, self.h, extent(false), from_top);
        for pin in &mut self.pins {
            pin.2 += if horizontal(&pin.1) { dx } else { dy };
        }
        self.w = w;
        self.h = h;
    }

    /// The layout the part stores for the box, on a grid of `step` nanometres.
    pub fn layout(&self, step: i64) -> PartBox {
        PartBox {
            width: Nm(self.w * step),
            height: Nm(self.h * step),
            pins: self
                .pins
                .iter()
                .map(|(idx, side, at)| PartBoxPin {
                    idx: *idx,
                    side: side.clone(),
                    at: Nm(at * step),
                    extra: Default::default(),
                })
                .collect(),
            extra: Default::default(),
        }
    }

    /// [`BoxSteps::on_page`] for a grid given as its `(num, den)` nanometres per step, as the page tables give it.
    pub fn on_grid(&self, grid: (i64, i64), at: (i64, i64)) -> Option<PlacedBox> {
        let grid = Grid::new(u64::try_from(grid.0).ok()?, u64::try_from(grid.1).ok()?).ok()?;
        self.on_page(grid, at)
    }

    /// The box on a page of grid `grid` with its top-left corner at the grid point nearest `at` (page nm): the
    /// insertion point, the outline relative to it (the top-left corner first, then clockwise) and each pin's index,
    /// point relative to it and direction, as `box.black` and `box.reshape` take them. `None` when a coordinate
    /// overflows.
    pub fn on_page(&self, grid: Grid, at: (i64, i64)) -> Option<PlacedBox> {
        let (kx, ky) = (grid.snap(Nm(at.0)), grid.snap(Nm(at.1)));
        let x = |k: i64| grid.at(kx + k).map(|n| n.0);
        let y = |k: i64| grid.at(ky + k).map(|n| n.0);
        let pos = (x(0)?, y(0)?);
        let (w, h) = (x(self.w)? - pos.0, y(self.h)? - pos.1);
        let mut cps = Vec::with_capacity(self.pins.len());
        for (idx, side, k) in &self.pins {
            let point = match side {
                Dir4::Up => (x(*k)? - pos.0, 0),
                Dir4::Down => (x(*k)? - pos.0, h),
                Dir4::Left => (0, y(*k)? - pos.1),
                _ => (w, y(*k)? - pos.1),
            };
            cps.push((*idx, point, side.clone()));
        }
        Some((pos, vec![(0, 0), (w, 0), (w, h), (0, h)], cps))
    }
}

/// A device box on a page: the insertion point (page nm), the outline relative to it and the pins `(index, point
/// relative to it, direction)`.
pub type PlacedBox = ((i64, i64), Vec<(i64, i64)>, Vec<(u16, (i64, i64), Dir4)>);

impl PartSheet {
    /// Where the pins come from when they are not edited here; `None` for a part whose pins are the person's to
    /// change: a part drawn as a box, or one with neither pins nor functions yet.
    pub fn pins_from(&self) -> Option<PinsFrom> {
        // A section without a role is none (a part made by an earlier build's form may carry one), and a multipin
        // terminal has none, whatever it was opened as.
        let card = self
            .original
            .sections
            .plc
            .as_ref()
            .is_some_and(|s| !matches!(s.role, ew_schema::PlcRole::Unknown(_)))
            && self.terminal.kind != crate::part_terminal::MULTIPIN;
        if card || !self.plc.role.trim().is_empty() {
            Some(PinsFrom::Channels)
        } else if self.drawn_piece.is_some() || !(self.box_part || self.original.function_template.is_empty())
        {
            Some(PinsFrom::Symbol)
        } else {
            None
        }
    }

    /// Whether the places of the pins on the box (each pin's edge and its distance along it) and the box's size are
    /// edited here: on a part drawn as a box, and on a PLC card's or a bus device's box, whose pins' names and
    /// potentials come from its channels or interfaces; not on a part drawn with a symbol, whose connection
    /// points are the symbol's.
    pub fn places_pins(&self) -> bool {
        !matches!(self.pins_from(), Some(PinsFrom::Symbol))
    }

    /// Whether a device of the part is drawn as a box with pins that are edited here: pins of its own, or a black box
    /// for its main function.
    pub fn drawn_as_box(&self) -> bool {
        self.pins_from().is_none() && (self.box_part || !self.pins.is_empty())
    }

    /// The place of the part's main function in its template (`place.pick`'s `template`): the entry a box is drawn
    /// from.
    pub fn main_entry(&self) -> u16 {
        let at = self
            .original
            .function_template
            .iter()
            .position(|t| t.main)
            .unwrap_or(0);
        u16::try_from(at).unwrap_or(0)
    }

    /// The pins a device of the part is drawn with, which Save writes: the sheet's, and of a PLC card or station also
    /// every pin its form gives that the sheet does not hold yet ([`merged_pins`]); a pin a person gave is never
    /// dropped by the role.
    pub(crate) fn drawn_pins(&self) -> Vec<PinRow> {
        match matches!(self.pins_from(), Some(PinsFrom::Channels))
            .then(|| crate::part_plc::formed_pins(&self.plc))
            .flatten()
        {
            Some(formed) => {
                let outputs = self.plc.output_pins();
                merged_pins(&self.pins, &formed, |name| !outputs.iter().any(|o| o == name))
            }
            None => self.pins.clone(),
        }
    }

    /// Whether the pin named `name` is one the PLC form gives (a channel's or a supply pin), whose name and what it
    /// carries are changed under PLC; any other pin of a card or a station is the person's, added, named and removed
    /// with the pins.
    pub fn given_by_form(&self, name: &str) -> bool {
        self.formed.iter().any(|n| n == name)
    }

    /// Whether the pin named `name` is a digital output of a card: the PLC form names it, and what it carries and gives is
    /// typed at the pin, as at any source's output.
    pub fn is_channel_output(&self, name: &str) -> bool {
        self.given_by_form(name) && self.plc.output_pins().iter().any(|n| n == name)
    }

    /// The pins follow the PLC form (doc 07 §5.4) after a field of it changed, once it reads: a pin it gave when it last
    /// read and gives no more goes, a pin it gives that the sheet lacks comes ([`merged_pins`]), and every other pin a
    /// person gave stays with what it carries; the Connections table follows.
    pub(crate) fn pins_follow_plc(&mut self) {
        if let Some(formed) = crate::part_plc::formed_pins(&self.plc) {
            self.pins_follow(&formed);
        }
    }

    /// Takes the pins the sheet gave away, each with its row of Connection points set aside.
    pub(crate) fn drop_formed(&mut self) {
        let formed = std::mem::take(&mut self.formed);
        self.pins.retain(|p| !formed.contains(&p.name));
        self.pins_to_table();
    }

    /// The pins follow `formed`, those the PLC form gives, or a multipin terminal's plug
    /// ([`PartSheet::terminal_follows`]).
    pub(crate) fn pins_follow(&mut self, formed: &[CpData]) {
        let gives = |n: &str| formed.iter().any(|c| c.designation.as_str() == n);
        let before = std::mem::take(&mut self.formed);
        // A pin the form names anew at the place of one it gave (L+ typed as 24V, X2:1 for 1) is that pin renamed: it
        // keeps its index, so what is wired to it stays.
        for (k, old) in before.iter().enumerate() {
            let Some(new) = formed.get(k).map(|c| c.designation.as_str()) else {
                continue;
            };
            if !gives(old) && !self.pins.iter().any(|p| p.name == new) {
                if let Some(p) = self.pins.iter_mut().find(|p| p.name == *old) {
                    new.clone_into(&mut p.name);
                }
                // Its row of Connections goes with its new name.
                if let Some(t) = self.tables.iter_mut().find(|t| t.key.is_some()) {
                    for k in t.keys.iter_mut().filter(|k| **k == *old) {
                        new.clone_into(k);
                    }
                }
            }
        }
        self.pins.retain(|p| !before.contains(&p.name) || gives(&p.name));
        // An output made an input carries and gives nothing any more. A terminal's plug clears only what the
        // form itself gave (a signal): what a person typed for a pin of it stays.
        let card = self.terminal.kind.is_empty();
        let input = |p: &PinRow| {
            (formed.iter()).any(|c| c.designation.as_str() == p.name && c.potential_role.is_none())
        };
        for p in self
            .pins
            .iter_mut()
            .filter(|p| input(p) && (card || p.role == "signal"))
        {
            p.role.clear();
            p.gives.clear();
        }
        let had = self.pins.len();
        self.pins = merged_pins(&self.pins, formed, |_| true);
        // A terminal's new pin takes no index a pin of the part as opened has: what is wired to that one, before Kind
        // took it away, is never wired to another.
        if !self.terminal.kind.is_empty()
            && let Some(first) = self.pins.get(had).map(|p| p.idx)
        {
            let above = (self.original.cp_pattern.iter()).map(|c| c.idx + 1).max();
            let up = above.unwrap_or(0).saturating_sub(first);
            for p in &mut self.pins[had..] {
                p.idx += up;
            }
        }
        // A pin the form gave back ("16" typed by way of "1") is the one it took: its index again where it is free.
        for k in had..self.pins.len() {
            let back = (self.set_aside.iter())
                .find(|(n, ..)| *n == self.pins[k].name)
                .and_then(|(_, idx, ..)| *idx)
                .filter(|idx| !self.pins.iter().any(|p| p.idx == *idx));
            if let Some(idx) = back {
                self.pins[k].idx = idx;
            }
        }
        self.formed = formed.iter().map(|c| c.designation.as_str().to_owned()).collect();
        let new = self.order_pins();
        self.take_from_like(&new);
    }

    /// The pins in the order a person numbers them (doc 07 §5.4): a PLC card's or station's as its form gives them,
    /// its channels' then its supply pins, then each pin of his own in its order; Connection points follows. The names
    /// of the pins that got an empty row there ([`PartSheet::pins_to_table`]).
    pub(crate) fn order_pins(&mut self) -> Vec<String> {
        let at: Vec<usize> = (self.pins.iter())
            .map(|p| {
                self.formed
                    .iter()
                    .position(|n| *n == p.name)
                    .unwrap_or(usize::MAX)
            })
            .collect();
        let mut order: Vec<usize> = (0..self.pins.len()).collect();
        order.sort_by_key(|i| at[*i]);
        if self.drawn_faces.len() == self.pins.len() {
            self.drawn_faces = order.iter().map(|i| self.drawn_faces[*i].clone()).collect();
        }
        self.pins = order.iter().map(|i| self.pins[*i].clone()).collect();
        self.pins_to_table()
    }

    fn pin_indices(&self) -> Vec<u16> {
        self.drawn_pins().iter().map(|p| p.idx).collect()
    }

    /// The device box as it will be drawn, on the 4 mm grid it is edited on: as the part lays it out, else a PLC card's
    /// as a card's every pin in one box ([`crate::output::CardPins::one_box`], doc 10 §3.6), else the plain box.
    pub fn box_steps(&self) -> BoxSteps {
        if self.box_.is_none()
            && let Some(card) = self.card_pins().filter(crate::output::CardPins::is_card)
        {
            return card.one_box();
        }
        let pins = self.drawn_pins();
        let named: Vec<(u16, &str)> = pins.iter().map(|p| (p.idx, p.name.as_str())).collect();
        let outputs = self.outputs();
        let styles = crate::output::new_project_text_style_table();
        let across = names_across(&named, &outputs, &styles, ew_text::bundled());
        named_steps(&named, &outputs, self.box_.as_ref(), EDIT_STEP, across)
    }

    /// The pins by kind of a PLC card's draft: by its form's PLC section (a part of one's own), else the held one's;
    /// `None` for a part without one.
    fn card_pins(&self) -> Option<crate::output::CardPins> {
        // The form's section only once every field of it reads (the section is made from checked texts).
        let formed = crate::part_plc::check_plc(&self.plc)
            .is_empty()
            .then(|| crate::part_plc::plc_section(&self.plc))
            .flatten()
            .map(|(s, _)| s);
        let plc = formed.or_else(|| self.original.sections.plc.clone())?;
        let pins = self.drawn_pins();
        let pairs = pins.iter().map(|p| (p.idx, p.name.as_str()));
        Some(crate::output::card_pins(&plc, pairs))
    }

    /// A PLC card whose box as it will be drawn is wider than a drawing area `area` nanometres wide (doc 10 §3.6): how
    /// many boxes a page draws its first row as, each on a page of its own, the most channel pins one of them takes,
    /// and the box's width in nanometres. `None` for a box that fits and a part that is no card.
    pub fn wide_card(&self, area: i64) -> Option<(usize, usize, i64)> {
        let card = self.card_pins().filter(crate::output::CardPins::is_card)?;
        let width = self.box_steps().w.saturating_mul(EDIT_STEP);
        if width <= area {
            return None;
        }
        let up = |s: &BoxSteps| s.pins.iter().any(|p| p.1 == Dir4::Up);
        let boxes = card.boxes(area / EDIT_STEP);
        let first = boxes.first().map(up)?;
        let row: Vec<BoxSteps> = boxes.into_iter().take_while(|s| up(s) == first).collect();
        if row.len() == 1 {
            return None;
        }
        let most = (row.iter())
            .map(|s| s.pins.iter().filter(|p| p.1 != Dir4::Left).count())
            .max()?;
        Some((row.len(), most, width))
    }

    /// Moves the pins `pins` onto the edge `side` in the order given, packed from the edge's first corner at the pitch
    /// of the box's pins (a card's channel pitch, else one step); the pins on that edge already that are not moved
    /// follow them in their order; a card's box with pins on both its upper and its lower edge then grows high enough
    /// for both rows ([`rows_apart`]). One edit of the layout (doc 07 §5.6, many pins at once). Whether any pin was the
    /// part's.
    pub fn move_pins(&mut self, pins: &[u16], side: Dir4) -> bool {
        use crate::drafting::consts::{CARD_PIN_PITCH, TICKS_PER_STEP};
        let pins: Vec<u16> = (pins.iter().copied())
            .filter(|i| self.pins.iter().any(|p| p.idx == *i))
            .collect();
        if pins.is_empty() {
            return false;
        }
        let pitch = if self.card_pins().is_some_and(|c| c.is_card()) {
            i64::from(CARD_PIN_PITCH / TICKS_PER_STEP)
        } else {
            1
        };
        self.relayout(|b| {
            let mut stay: Vec<(u16, i64)> = (b.pins.iter())
                .filter(|p| p.1 == side && !pins.contains(&p.0))
                .map(|p| (p.0, p.2))
                .collect();
            stay.sort_by_key(|(_, at)| *at);
            let row: Vec<u16> = pins
                .iter()
                .copied()
                .chain(stay.into_iter().map(|(i, _)| i))
                .collect();
            let first = ((pitch + 2) / 2).max(1);
            let n = i64::try_from(row.len()).unwrap_or(1);
            let need = 2 * first + (n - 1) * pitch;
            if horizontal(&side) {
                b.w = b.w.max(need);
            } else {
                b.h = b.h.max(need);
            }
            for (k, i) in (0_i64..).zip(&row) {
                if let Some(pin) = b.pins.iter_mut().find(|p| p.0 == *i) {
                    pin.1 = side.clone();
                    pin.2 = first + k * pitch;
                }
            }
            if pitch > 1 {
                rows_apart(b);
            }
        });
        true
    }

    /// Changes the layout with `change` and keeps what [`steps`] makes of it: every edit leaves a whole layout.
    fn relayout(&mut self, change: impl FnOnce(&mut BoxSteps)) {
        let mut b = self.box_steps();
        change(&mut b);
        let layout = b.layout(EDIT_STEP);
        let checked = steps(&self.pin_indices(), &self.outputs(), Some(&layout), EDIT_STEP);
        self.box_ = Some(checked.layout(EDIT_STEP));
    }

    /// Adds a pin named `name` (else [`PartSheet::next_pin`]'s) and returns its index. On a box with a layout it
    /// stands on the bottom edge, after the others.
    pub fn add_pin(&mut self, name: Option<&str>) -> u16 {
        self.add_pin_after(None, name)
    }

    /// The pin [`PartSheet::add_pin`] adds next: its index, and its name where none is given, the number after the
    /// highest the pins have ([`ew_schema::next_terminal_number`]).
    pub fn next_pin(&self) -> (u16, String) {
        let idx = self.pins.iter().map(|p| p.idx + 1).max().unwrap_or(0);
        let name = ew_schema::next_terminal_number(self.pins.iter().map(|p| p.name.as_str()));
        (idx, name)
    }

    /// [`PartSheet::add_pin`] after pin `after`: listed after it, and on a box with a layout at the first free place past
    /// it on its edge, the edge made longer where it needs it; the other pins stay.
    pub fn add_pin_after(&mut self, after: Option<u16>, name: Option<&str>) -> u16 {
        let (idx, free) = self.next_pin();
        let at = after.and_then(|a| self.pins.iter().position(|p| p.idx == a));
        self.pins.insert(
            at.map_or(self.pins.len(), |at| at + 1),
            PinRow {
                idx,
                name: name
                    .map(str::trim)
                    .filter(|n| !n.is_empty())
                    .map_or(free, str::to_owned),
                role: String::new(),
                gives: String::new(),
            },
        );
        if self.box_.is_some() {
            self.relayout(|b| {
                let Some((_, side, at)) = b.pins.iter().find(|p| Some(p.0) == after).cloned() else {
                    return;
                };
                b.pins.retain(|p| p.0 != idx);
                let taken = |k: i64| b.pins.iter().any(|p| p.1 == side && p.2 == k);
                let at = (at + 1..).find(|k| !taken(*k)).unwrap_or(at + 1);
                b.put(idx, side, at);
            });
        }
        self.pins_to_table();
        idx
    }

    /// Removes pin `idx`; whether the part had it.
    pub fn remove_pin(&mut self, idx: u16) -> bool {
        let before = self.pins.len();
        self.pins.retain(|p| p.idx != idx);
        if let Some(b) = &mut self.box_ {
            b.pins.retain(|p| p.idx != idx);
        }
        self.pins_to_table();
        self.pins.len() != before
    }

    /// The definition's pin that pin `pin` stands for: of a piece the one at its place in the piece, else the main
    /// function's.
    fn defined(&self, pin: &PinRow) -> Option<&ew_schema::CpDef> {
        let of_piece = self.pieces.iter().find_map(|p| {
            let at = p.pins.iter().position(|n| n.trim() == pin.name)?;
            crate::output::starter_fndef_by_key(&p.what)?
                .item
                .cps
                .as_slice()
                .get(at)
        });
        of_piece.or_else(|| {
            self.defined
                .iter()
                .find(|(idx, _)| *idx == pin.idx)
                .map(|(_, c)| c)
        })
    }

    /// What the definition's pin at the place of `pin` carries, as the file spells it, where the part itself says nothing.
    pub fn carries_unsaid(&self, pin: &PinRow) -> Option<String> {
        let carries = pin.role.is_empty().then(|| self.carries(pin)).flatten();
        carries.as_ref().map(crate::part_editor::stored_word)
    }

    /// The potential pin `pin` carries (doc 08 §14.1, R18): what the part says, else what the definition's pin at its
    /// place does.
    fn carries(&self, pin: &PinRow) -> Option<PotentialType> {
        let own = (!pin.role.is_empty())
            .then(|| serde_json::from_value(serde_json::Value::String(pin.role.clone())).ok())
            .flatten();
        own.or_else(|| self.defined(pin)?.potential_role.clone())
    }

    /// The pins that are a source's outputs, by what the part or its definition says (R17): a box without a layout lays
    /// them along its lower edge.
    fn outputs(&self) -> Vec<u16> {
        let output = |p: &&PinRow| !p.gives.is_empty() || self.defined(p).is_some_and(|c| c.source_output);
        self.pins.iter().filter(output).map(|p| p.idx).collect()
    }

    /// The electrical pins of a part drawn with symbols, which say what they carry and give in a table of their own; a
    /// port says neither.
    pub fn electrical_pins(&self) -> Vec<&PinRow> {
        let port = |p: &PinRow| {
            self.defined(p)
                .is_some_and(|c| ew_derive::part_fields::is_fluid(&c.discipline))
        };
        self.pins.iter().filter(|p| !port(p)).collect()
    }

    /// Whether a pin says what it carries or gives, or one is an output by its definition: the table of a part drawn
    /// with symbols then stands open.
    pub fn pins_say(&self) -> bool {
        !self.outputs().is_empty() || self.pins.iter().any(|p| !p.role.is_empty())
    }

    /// Whether what pin `pin` gives and what it carries are of one conductor (doc 08 §14.1, R20).
    ///
    /// # Errors
    ///
    /// That a return gives a voltage, or that a DC conductor gives AC or an AC one DC, in words.
    pub(crate) fn check_gives(&self, pin: &PinRow) -> Result<(), DraftMessage> {
        use PotentialType::{L, L1, L2, L3, LMinus, LPlus, M, N};
        let refuse = |text| Err(crate::part_editor::said("pins", text));
        let gives =
            read_gives(&pin.gives, self.comma).map_err(|why| crate::part_editor::said("pins", why))?;
        let (Some(gives), Some(carries)) = (gives, self.carries(pin)) else {
            return Ok(());
        };
        let kind = ew_derive::text::potential_type(&carries);
        if gives.voltage > Dec3::ZERO && ew_derive::is_return(&carries) {
            return refuse(text!("error-part-pin-gives-return", pin.name.clone(), kind));
        }
        let current = match carries {
            LPlus | LMinus | M => (AcDc::Dc, "DC"),
            L | L1 | L2 | L3 | N => (AcDc::Ac, "AC"),
            _ => return Ok(()),
        };
        if gives.ac_dc.as_ref().is_some_and(|said| *said != current.0) {
            return refuse(text!(
                "error-part-pin-gives-current",
                pin.name.clone(),
                kind,
                current.1,
                pin.gives.clone()
            ));
        }
        Ok(())
    }

    /// Names pin `idx` `name` (a designation as a part prints it) and, with `role`, gives it the potential it
    /// carries (one of [`pin_roles`], or empty for none), with `gives` the voltage it gives (empty for none).
    ///
    /// # Errors
    ///
    /// [`PartDraftError::Field`] on `pins` for a pin the part does not have, a name that is empty or no designation,
    /// a role that is none of the list, a text at Gives that is no voltage, and one the pin's conductor cannot give
    /// ([`PartSheet::check_gives`]).
    pub fn set_pin(
        &mut self,
        idx: u16,
        name: Option<&str>,
        role: Option<&str>,
        gives: Option<&str>,
    ) -> Result<(), PartDraftError> {
        let refuse = |key, arg: &str| PartDraftError::Field(message("pins", key, &[arg]));
        let Some(at) = self.pins.iter().position(|p| p.idx == idx) else {
            return Err(refuse(key!("error-part-pin-unknown"), &idx.to_string()));
        };
        if role.is_some_and(|role| !role.is_empty() && !pin_roles().iter().any(|r| r == role)) {
            return Err(refuse(key!("error-part-pin-role"), role.unwrap_or_default()));
        }
        if let Some(name) = name.filter(|n| Ident::from_input(n.trim()).is_err() || n.trim().is_empty()) {
            return Err(refuse(key!("error-part-pin-name"), name.trim()));
        }
        // What the pin would say is judged before anything of it is changed.
        if role.is_some() || gives.is_some() {
            let mut said = self.pins[at].clone();
            if let Some(role) = role {
                role.clone_into(&mut said.role);
            }
            let read = read_gives(gives.unwrap_or(&said.gives), self.comma)
                .map_err(|why| PartDraftError::Field(crate::part_editor::said("pins", why)))?;
            said.gives = gives_text(read.as_ref());
            self.check_gives(&said).map_err(PartDraftError::Field)?;
            self.pins[at] = said;
            self.set_message(&gives_field(idx), None);
        }
        let pin = &mut self.pins[at];
        let mut renamed = None;
        if let Some(name) = name {
            renamed = Some(std::mem::replace(&mut pin.name, name.trim().to_owned()));
        }
        // The pin's row of Connections goes with its new name.
        if let Some(old) = renamed
            && let Some(name) = name
            && let Some(t) = self.tables.iter_mut().find(|t| t.key.is_some())
        {
            for k in t.keys.iter_mut().filter(|k| **k == old) {
                name.trim().clone_into(k);
            }
        }
        self.pins_to_table();
        Ok(())
    }

    /// [`PartSheet::set_pin`] as the sheet of Parts takes it (doc 07 §5.4): a voltage the pin cannot give stays as it was
    /// typed, with its message, and Save refuses it until it is mended. It is judged again when the pin carries another
    /// conductor or takes another name.
    ///
    /// # Errors
    ///
    /// As [`PartSheet::set_pin`].
    pub fn type_pin(
        &mut self,
        idx: u16,
        name: Option<&str>,
        role: Option<&str>,
        gives: Option<&str>,
    ) -> Result<(), PartDraftError> {
        if name.is_some() {
            self.set_pin(idx, name, None, None)?;
        }
        let field = gives_field(idx);
        if role.is_none() && gives.is_none() && self.message(&field).is_none() {
            return Ok(());
        }
        let stood = self.pins.iter().find(|p| p.idx == idx).map(|p| p.gives.clone());
        let gives = gives.map(str::to_owned).or(stood).unwrap_or_default();
        let result = self.set_pin(idx, None, role, Some(&gives));
        // A conductor that is none of the list is a caller's mistake: nothing of it stays.
        let known = role.is_none_or(|r| r.is_empty() || pin_roles().iter().any(|k| k == r));
        if let Err(PartDraftError::Field(m)) = &result
            && known
            && let Some(pin) = self.pins.iter_mut().find(|p| p.idx == idx)
        {
            if let Some(role) = role {
                role.clone_into(&mut pin.role);
            }
            pin.gives = gives;
            self.set_message(&field, Some(crate::part_editor::said(&field, m.text.clone())));
            self.pins_to_table();
        }
        result
    }

    /// Puts pin `idx` on the edge `side` at `at` nanometres along it (rounded to the grid, kept clear of the corners
    /// and of its neighbours), a card's box as high as both rows need ([`rows_apart`]); whether the part has the pin.
    pub fn place_pin(&mut self, idx: u16, side: Dir4, at: i64) -> bool {
        if !self.pins.iter().any(|p| p.idx == idx) {
            return false;
        }
        let k = ((at as f64) / (EDIT_STEP as f64)).round() as i64;
        let card = self.card_pins().is_some_and(|c| c.is_card());
        self.relayout(|b| {
            let length = if horizontal(&side) { b.w } else { b.h };
            let k = k.clamp(1, (length - 1).max(1));
            // A pin already at that place gives way: the two change places.
            let own = b.pins.iter().find(|p| p.0 == idx).map(|p| (p.1.clone(), p.2));
            if let (Some((old_side, old_at)), Some(other)) = (
                own,
                b.pins.iter_mut().find(|p| p.0 != idx && p.1 == side && p.2 == k),
            ) {
                other.1 = old_side;
                other.2 = old_at;
            }
            if let Some(pin) = b.pins.iter_mut().find(|p| p.0 == idx) {
                pin.1 = side;
                pin.2 = k;
            }
            if card {
                rows_apart(b);
            }
        });
        true
    }

    /// Moves pin `idx` in the order the pin table lists them (the edges top, bottom, left, right, each from its
    /// start): onto the edge `side`, before pin `before` there, or last on it. On its own edge the pins keep the
    /// edge's places and change order. Last on another edge it stands a step past that edge's last pin, or in the middle
    /// of an empty edge, and the others stay where they stand; before a pin there that edge's pins are spread anew. A
    /// card's box is made as high as both rows need ([`rows_apart`]). Whether the part has the pin.
    pub fn move_pin(&mut self, idx: u16, side: Dir4, before: Option<u16>) -> bool {
        if !self.pins.iter().any(|p| p.idx == idx) {
            return false;
        }
        let card = self.card_pins().is_some_and(|c| c.is_card());
        self.relayout(|b| {
            let same = b.pins.iter().any(|p| p.0 == idx && p.1 == side);
            let mut row: Vec<(u16, i64)> = b
                .pins
                .iter()
                .filter(|p| p.1 == side && p.0 != idx)
                .map(|p| (p.0, p.2))
                .collect();
            row.sort_by_key(|(_, at)| *at);
            if !same && before.is_none() {
                let length = if horizontal(&side) { b.w } else { b.h };
                let at = row.last().map_or(spread(length, 1, 0), |(_, at)| at + 1);
                b.put(idx, side, at);
                if card {
                    rows_apart(b);
                }
                return;
            }
            let at = before
                .and_then(|other| row.iter().position(|(i, _)| *i == other))
                .unwrap_or(row.len());
            let mut places: Vec<i64> = b.pins.iter().filter(|p| p.1 == side).map(|p| p.2).collect();
            places.sort_unstable();
            row.insert(at, (idx, 0));
            let m = i64::try_from(row.len()).unwrap_or(1);
            let length = if horizontal(&side) { b.w } else { b.h };
            // A longer row may need a longer edge.
            let length = length.max(m + 1);
            if horizontal(&side) {
                b.w = length;
            } else {
                b.h = length;
            }
            for (k, (i, _)) in row.iter().enumerate() {
                let Some(pin) = b.pins.iter_mut().find(|p| p.0 == *i) else {
                    continue;
                };
                pin.1 = side.clone();
                pin.2 = if same {
                    places[k]
                } else {
                    spread(length, m, i64::try_from(k).unwrap_or(0))
                };
            }
            if card {
                rows_apart(b);
            }
        });
        true
    }

    /// Sizes the box `width` by `height` nanometres, each rounded to the grid, the width changed at the left edge when
    /// `from_left` and the height at the top when `from_top` ([`BoxSteps::resize`]): no smaller than its pins need.
    pub fn size_box(&mut self, width: i64, height: i64, from_left: bool, from_top: bool) {
        let whole = |nm: i64| ((nm as f64) / (EDIT_STEP as f64)).round() as i64;
        self.relayout(|b| b.resize(whole(width), whole(height), from_left, from_top));
    }
}

/// The pins `held` (the sheet's) with the pins `formed` (a PLC form's channels' and supply pins): every pin the sheet
/// holds in its order, with what the form gives it to carry where it carries nothing, then each pin the form gives
/// that the sheet lacks with the next free index, in the form's order; so the pins stand in their indexes' order, as
/// Save stores them.
pub(crate) fn merged_pins(
    held: &[PinRow],
    formed: &[CpData],
    fill_role: impl Fn(&str) -> bool,
) -> Vec<PinRow> {
    let carries = |cp: &CpData| {
        cp.potential_role
            .as_ref()
            .map(crate::part_editor::stored_word)
            .unwrap_or_default()
    };
    let mut out: Vec<PinRow> = held
        .iter()
        .map(
            |p| match formed.iter().find(|c| c.designation.as_str() == p.name) {
                Some(cp) if p.role.is_empty() && fill_role(&p.name) => PinRow {
                    role: carries(cp),
                    ..p.clone()
                },
                _ => p.clone(),
            },
        )
        .collect();
    let mut next = held.iter().map(|p| p.idx + 1).max().unwrap_or(0);
    for cp in formed {
        if !out.iter().any(|p| p.name == cp.designation.as_str()) {
            out.push(PinRow {
                idx: next,
                name: cp.designation.as_str().to_owned(),
                role: carries(cp),
                gives: String::new(),
            });
            next += 1;
        }
    }
    out
}

/// The pins of a part as a draft's rows.
pub(crate) fn pin_rows(part: &Part) -> Vec<PinRow> {
    part.cp_pattern.iter().map(pin_row).collect()
}

/// The pins of the stored CP pattern `pattern`, as a change of a part names it ([`crate::FieldChange`]), as rows.
pub fn pattern_rows(pattern: Option<&serde_json::Value>) -> Vec<PinRow> {
    let cps: Option<Vec<CpData>> = pattern.and_then(|v| serde_json::from_value(v.clone()).ok());
    cps.unwrap_or_default().iter().map(pin_row).collect()
}

fn pin_row(cp: &CpData) -> PinRow {
    PinRow {
        idx: cp.idx,
        name: cp.designation.as_str().to_owned(),
        role: cp
            .potential_role
            .as_ref()
            .map(crate::part_editor::stored_word)
            .unwrap_or_default(),
        gives: gives_text(cp.output.as_ref()),
    }
}

impl Session {
    /// The draft's pins and device box over the part `p`: the CP pattern with the rows' names and potentials (a kept
    /// pin keeps its other members), the main template entry drawing every pin (a part without a template gets the
    /// black box as its main function), and the layout; where it is listed stays the person's. A PLC card's or
    /// station's pins are the sheet's with those its form gives ([`PartSheet::drawn_pins`]): a pin a person gave
    /// stays, with its clamp; of one drawn with symbols, whose pins the table of Connection points writes, only what each
    /// carries and gives.
    ///
    /// # Errors
    ///
    /// [`PartDraftError::Field`] on `pins` for a name that is no designation.
    pub(crate) fn apply_pins(&self, draft: &PartSheet, p: &mut Part) -> Result<(), PartDraftError> {
        let bad = |why: crate::Text| PartDraftError::Field(crate::part_editor::said("pins", why));
        let rows = draft.drawn_pins();
        let role_of = |row: &PinRow| {
            (!row.role.is_empty())
                .then(|| serde_json::from_value(serde_json::Value::String(row.role.clone())))
                .transpose()
                .map_err(|_| bad(text!("error-part-pin-role", row.role.clone())))
        };
        // What a pin gives, the stored one where the text still says it.
        let output_of = |row: &PinRow, held: Option<&CpData>| {
            let held = held.and_then(|c| c.output.clone());
            if gives_text(held.as_ref()) == row.gives {
                return Ok(held);
            }
            // Judged above by `check_gives`.
            read_gives(&row.gives, None).map_err(bad)
        };
        for row in rows.iter().filter(|r| !r.gives.is_empty()) {
            draft.check_gives(row).map_err(PartDraftError::Field)?;
        }
        if draft.pins_from() == Some(PinsFrom::Symbol) {
            let before = pin_rows(&draft.original);
            for row in &rows {
                let same = |b: &&PinRow| b.idx == row.idx && b.role == row.role && b.gives == row.gives;
                let Some(mut cp) = (p.cp_pattern.iter())
                    .find(|c| c.designation.as_str() == row.name && !before.iter().any(|b| same(&b)))
                    .cloned()
                else {
                    continue;
                };
                cp.potential_role = role_of(row)?;
                cp.output = output_of(row, Some(&cp))?;
                p.cp_pattern.insert(cp);
            }
            return Ok(());
        }
        if rows != pin_rows(&draft.original) {
            // A kept pin keeps what the draft gave it besides its name and role (its clamp, from the Pins table).
            let current = p.cp_pattern.clone();
            let mut pattern = Vec::with_capacity(rows.len());
            for row in &rows {
                let designation =
                    Ident::from_input(row.name.trim()).map_err(|e| bad(crate::ident_error_text(&e)))?;
                let role = role_of(row)?;
                let held = current.iter().find(|c| c.idx == row.idx);
                let output = output_of(row, held)?;
                let cp = match held {
                    Some(held) => CpData {
                        designation,
                        potential_role: role,
                        output,
                        ..held.clone()
                    },
                    None => {
                        let mut cp: CpData = serde_json::from_value(serde_json::json!({
                            "idx": row.idx,
                            "designation": designation.as_str(),
                        }))
                        .map_err(|_| bad(text!("error-part-internal")))?;
                        cp.potential_role = role;
                        cp.output = output;
                        cp
                    }
                };
                pattern.push(cp);
            }
            p.cp_pattern =
                ew_schema::KeyedList::from_vec(pattern).map_err(|e| bad(crate::schema_error_text(&e)))?;
            let pins: Vec<u16> = p.cp_pattern.iter().map(|c| c.idx).collect();
            if p.function_template.is_empty() {
                if !pins.is_empty()
                    && let Some(ew_schema::LibDocument::Fndef(def)) =
                        crate::part_new::starter_doc(ew_schema::starter::FN_BLACKBOX)
                {
                    p.function_template = vec![TemplateFn {
                        fndef: crate::part_new::fndef_ref(&def),
                        main: true,
                        cps: pins,
                        symbol: None,
                        extra: Default::default(),
                    }];
                }
            } else {
                // The main entry draws the box: it takes the new pins; no entry keeps a pin that is gone.
                let main = p.function_template.iter().position(|t| t.main).unwrap_or(0);
                for (i, entry) in p.function_template.iter_mut().enumerate() {
                    entry.cps.retain(|c| pins.contains(c));
                    if i == main {
                        let new: Vec<u16> = pins.iter().copied().filter(|c| !entry.cps.contains(c)).collect();
                        entry.cps.extend(new);
                    }
                }
            }
        }
        // Only a box arranged in this edit writes its layout (Done on it, `close_box`): a box nobody arranged keeps
        // none, so Save draws none of its placed boxes anew; Parts and the browsers picture it laid out as Arrange…
        // would.
        if draft.box_ != draft.original.box_ {
            p.box_.clone_from(&draft.box_);
        }
        Ok(())
    }

    /// The boxes drawn of devices that use the part copy `copy`, each the drawing of a function the part's main
    /// template entry made: what a changed layout draws anew.
    fn boxes_of_part(&self, copy: Uuid) -> Vec<Id<Representation>> {
        let q = self.query();
        let Some(part) = q.parts().get(Id::from_uuid(copy)) else {
            return Vec::new();
        };
        let main = part
            .item
            .function_template
            .iter()
            .position(|t| t.main)
            .unwrap_or(0);
        let mut out: Vec<Id<Representation>> =
            q.reps()
                .iter()
                .filter(|(_, rep)| {
                    rep.box_.is_some()
                        && rep.functions.iter().any(|f| {
                            q.functions().get(*f).is_some_and(|function| {
                                function.template_entry.map(usize::from) == Some(main)
                                    && function.device.and_then(|d| q.devices().get(d)).is_some_and(|d| {
                                        d.parts.iter().any(|u| u.part.copy.as_uuid() == copy)
                                    })
                            })
                        })
                })
                .map(|(id, _)| id)
                .collect();
        out.sort();
        out
    }

    /// The boxes a part's new layout draws anew (its box arranged, doc 07 §5.6): each box of a device that uses the
    /// part copy `copy` ([`Session::boxes_of_part`]) as `box.reshape` takes it, where it stands, its outline the
    /// layout's rectangle and its pins on their edges on the page's grid. None when `after` lays its box out as
    /// `before` does, or not at all. `library.update` and `part.edit_copy` carry them (`redraw`).
    pub(crate) fn box_redraws(&self, copy: Uuid, before: &Part, after: &Part) -> Vec<ReshapeBox> {
        let Some(layout) = after.box_.as_ref().filter(|l| before.box_.as_ref() != Some(*l)) else {
            return Vec::new();
        };
        let q = self.query();
        let pins: Vec<u16> = after.cp_pattern.iter().map(|c| c.idx).collect();
        let point = |p: (i64, i64)| Pt2::new(Nm(p.0), Nm(p.1));
        self.boxes_of_part(copy)
            .into_iter()
            .filter_map(|rep| {
                let record = q.reps().get(rep)?;
                record.box_.as_ref()?;
                let page = q.pages().get(record.page)?;
                let step = page.grid.at(1)?.0;
                let (_, outline, cps) = steps(&pins, &[], Some(layout), step)
                    .on_page(page.grid, (record.pos.x.0, record.pos.y.0))?;
                Some(ReshapeBox {
                    rep,
                    outline: outline.into_iter().map(point).collect(),
                    cps: Some(
                        cps.into_iter()
                            .map(|(idx, pos, dir)| BoxCp {
                                idx,
                                pos: point(pos),
                                dir,
                                name: None,
                                extra: Default::default(),
                            })
                            .collect(),
                    ),
                    centre: false,
                })
            })
            .collect()
    }
}

impl PartSheet {
    /// The picture of a part drawn as a box (doc 07 §5.6): its box with a stub at each pin, laid out as Save would
    /// lay it out; `None` for a part drawn with symbols or as a terminal's levels, or without pins.
    pub fn box_picture(&self) -> Option<(ew_dl::DisplayList, (ew_units::Nm, ew_units::Nm))> {
        let boxed = self.box_part || self.original.function_template.is_empty();
        if self.drawn_as_pieces() || self.drawn_as_levels() || self.drawn_pins().is_empty() || !boxed {
            return None;
        }
        let layout = self
            .box_
            .clone()
            .unwrap_or_else(|| self.box_steps().layout(EDIT_STEP));
        ew_scene::panel::part_box(&layout)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pin(idx: u16, side: Dir4, at: i64) -> PartBoxPin {
        PartBoxPin {
            idx,
            side,
            at: Nm(at),
            extra: Default::default(),
        }
    }

    /// A layout is read onto the grid as it says: each pin on its edge at its distance, the box its size; a pin too
    /// near the one before it moves one step on, and the box widens for a pin past its edge.
    #[test]
    fn a_layout_is_read_onto_the_grid_with_room_for_every_pin() {
        let layout = PartBox {
            width: Nm(16_000_000),
            height: Nm(12_000_000),
            pins: vec![
                pin(0, Dir4::Up, 4_000_000),
                pin(1, Dir4::Up, 4_000_000),
                pin(2, Dir4::Left, 8_000_000),
                pin(3, Dir4::Down, 24_000_000),
            ],
            extra: Default::default(),
        };
        let b = steps(&[0, 1, 2, 3, 4], &[], Some(&layout), EDIT_STEP);
        assert_eq!(
            b.pins,
            [
                (0, Dir4::Up, 1),
                (1, Dir4::Up, 2),
                (3, Dir4::Down, 6),
                // Not listed: on the bottom edge, after the others.
                (4, Dir4::Down, 7),
                (2, Dir4::Left, 2),
            ]
        );
        assert_eq!((b.w, b.h), (8, 3));
        // What the part stores reads back as itself.
        assert_eq!(
            steps(&[0, 1, 2, 3, 4], &[], Some(&b.layout(EDIT_STEP)), EDIT_STEP),
            b
        );
    }

    /// Without a layout the box is the black box tool's: the first half of the pins on top, the rest below, a
    /// source's outputs below.
    #[test]
    fn a_part_without_a_layout_has_its_pins_half_on_top_and_half_below() {
        let b = steps(&[0, 1, 2, 3, 4], &[], None, EDIT_STEP);
        let on = |side: Dir4| -> Vec<u16> { b.pins.iter().filter(|p| p.1 == side).map(|p| p.0).collect() };
        assert_eq!((on(Dir4::Up), on(Dir4::Down)), (vec![0, 1, 2], vec![3, 4]));
        let source = steps(&[0, 1, 2, 3], &[0, 1], None, EDIT_STEP);
        let below: Vec<u16> = source
            .pins
            .iter()
            .filter(|p| p.1 == Dir4::Down)
            .map(|p| p.0)
            .collect();
        assert_eq!(below, [0, 1]);
    }

    /// A box nobody arranged takes pins with their terminal block in front block by block, and is as high as the names
    /// of its two edges need; with a pin without a block, and with a layout, the order is the list's.
    #[test]
    fn a_box_without_a_layout_stands_its_blocks_together_and_as_high_as_its_names() {
        let on = |b: &BoxSteps, side: Dir4| -> Vec<u16> {
            b.pins.iter().filter(|p| p.1 == side).map(|p| p.0).collect()
        };
        let edges = |b: &BoxSteps| (on(b, Dir4::Up), on(b, Dir4::Down));
        let cps: Vec<(u16, &str)> = (0..).zip(["X10:1", "X11:1", "X10:2", "X11:2"]).collect();
        let b = named_steps(&cps, &[], None, EDIT_STEP, 0);
        assert_eq!((edges(&b), b.h), ((vec![0, 2], vec![1, 3]), DEFAULT_HEIGHT));
        let one_bare = [(0, "X10:1"), (1, "X11:1"), (2, "X10:2"), (3, "PE")];
        let b = named_steps(&one_bare, &[], None, EDIT_STEP, 0);
        assert_eq!(edges(&b), (vec![0, 1], vec![2, 3]));
        // On a page of the 2.65 mm grid two such names are longer than the box of five steps is high.
        let step = 2_645_833;
        let long: Vec<(u16, &str)> = (0..).zip(["X1/P1:13", "X1/P2:14"]).collect();
        let styles = crate::output::new_project_text_style_table();
        let across = names_across(&long, &[], &styles, ew_text::bundled());
        let b = named_steps(&long, &[], None, step, across);
        assert!(b.h > DEFAULT_HEIGHT && b.h * step >= across, "{} {across}", b.h);
        assert_eq!(
            names_across(&long[..1], &[], &styles, ew_text::bundled()),
            0,
            "one edge"
        );
        let layout = b.layout(step);
        assert_eq!(named_steps(&long, &[], Some(&layout), step, 10 * across), b);
    }
}
