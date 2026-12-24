// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Supply tool (the Draw tab's Supply): the supply marks of what comes in (L1, L2, L3, N, PE; 24V, 0V; …) float
//! as one group under the pointer or the grid cursor, one under the other two grid steps apart,
//! each drawn with the target form of an interruption point and its name.
//!
//! State `floating` (not sticky). `PointerMove` or `CursorMove` → `Transient`; `Press` or `Activate` → the host step
//! [`HostStep::SupplyPlace`]: the host places the points with their origin and their potentials in one undo step.
//! `Escape` is the host's: it returns to the form the marks came from.
//!
//! **At terminals** (doc 08 §14.3): pointing at a terminal's free side stands each mark at a terminal of its own, from
//! that one on along its strip ([`marks_at_pins`]), as the form does on selected terminals; with fewer terminals than
//! marks those that have one are placed. Two marks never join one potential, by one terminal or by two that are joined
//! already: the strip's next terminal with a potential of its own takes the next mark, and a column that would is refused.
//! What stands at a terminal already is the host's to judge, as the form does: the click is refused in its words.
//!
//! **A mark on a pin joins it**, as a point of the IP tool does: the pointer within the catch distance of a pin
//! ([`super::snap::Snapper::snap_cp`]) puts the CP of the first mark that comes so near on it, the group on the grid
//! with it; a mark whose CP then lies on a pin joins it with `connection.draw_to_ip`, and the ghost names each pin a
//! mark joins ([`Ghost::Supply`](super::Ghost::Supply)). What a mark may join is the IP tool's rule
//! ([`super::ip::drop_on_cp`]): on another interruption point, or with its arrow into a drawn box, the click is refused
//! in that rule's words ([`SupplyTool::refusal`]); on a box's upper or lower side, off which the IP tool stands its
//! point with a wire, a mark stands free. Alt places the marks free.

use std::collections::BTreeSet;
use std::sync::Arc;

use super::{
    Anchor, Button, CanvasEvent, Ghost, HostStep, MarkerKind, Overlay, OverlayItem, Tool, ToolCx, ToolOutput,
};
use crate::key;
use ew_api::geometry::Dir;
use ew_api::output::{PageTables, SymbolShape, TableCp, Uuid};

use super::ip::{DropOn, box_side, drop_on_cp};
use super::overlay::{Style, Token};
use super::wire::PageGridMap;
use crate::canvas::CanvasPage;

/// The marks' spacing in grid steps.
pub const SUPPLY_STEPS: i64 = 2;

/// Where a mark stands, and what it joins.
#[derive(Clone, Debug)]
pub struct MarkPlace {
    /// Its insertion point (page nm).
    pub pos: (i64, i64),
    /// The pin it joins with the wire's route from the pin to the arrow's tip; an empty route on the pin itself.
    pub join: Option<(TableCp, Vec<(i64, i64)>)>,
}

/// The room of a mark's name left of its arrow: the arrow of one grid step, then the name, 1.4 mm a character at its
/// 2.5 mm height (the IP tool's rule of thumb), with a millimetre around it.
fn name_room(name: &str, step: i64) -> i64 {
    step + 1_400_000 * name.chars().count() as i64 + 1_000_000
}

/// The places of the marks `names` at the free terminal sides `pins`, one each (doc 08 §14.3): the arrow points right and
/// its wire starts at its tip.
///
/// - A side that faces up or down: the tip two grid steps beyond the pin, straight over or under it; where a name does
///   not fit beside the terminal before it, every mark of the row stands two steps farther out than the one before. Where
///   another connection point stands in that line (a strip drawn as a column), the wire turns after one step and the tip
///   stands two steps to the left.
/// - A side that faces left: two steps left of the pin, in its line.
/// - A side that faces right: one step above the pin's line, as far right as the longest name needs, one corner under
///   the tip; a mark in the line itself would stand on its own terminal.
///
/// # Errors
///
/// In words, where a mark would stand outside the drawing area.
pub fn marks_at_pins(
    pins: &[TableCp],
    names: &[String],
    shape: &SymbolShape,
    page: &CanvasPage,
) -> Result<Vec<MarkPlace>, String> {
    let grid = PageGridMap::new(page.tables.grid);
    let step = grid.step();
    let out = |v: i64, steps: i64| grid.coord(grid.index(v) + steps) - grid.coord(grid.index(v)) + v;
    let far = names
        .iter()
        .map(|n| (name_room(n, step) + step - 1) / step + 1)
        .max()
        .unwrap_or(2);
    let cp = shape.cps.first().map_or((0, 0), |c| c.at);
    let mut places = Vec::new();
    for pin in pins {
        let (x, y) = pin.at;
        let row = |v: i64| {
            pins.iter()
                .zip(names)
                .filter(move |(p, _)| p.dir == pin.dir && p.at.1 == v)
        };
        // Something in the line a mark over or under the pin would stand in, with the room of its name.
        let ahead = |at: (i64, i64)| match pin.dir {
            Some(Dir::Up) => at.1 < y && at.1 >= out(y, -4),
            _ => at.1 > y && at.1 <= out(y, 4),
        };
        let in_line = (page.tables.cps.iter()).any(|c| c.at.0 == x && ahead(c.at));
        let route = match pin.dir {
            Some(Dir::Up | Dir::Down) if in_line => {
                let turn = out(y, if pin.dir == Some(Dir::Up) { -1 } else { 1 });
                vec![(x, y), (x, turn), (out(x, -2), turn)]
            }
            Some(Dir::Up | Dir::Down) => {
                let mut along: Vec<(i64, &str)> = row(y).map(|(p, n)| (p.at.0, n.as_str())).collect();
                along.sort_unstable();
                let tight = along
                    .windows(2)
                    .any(|w| w[1].0 - w[0].0 < name_room(w[1].1, step));
                let before = along.iter().filter(|(at, _)| *at < x).count() as i64;
                let steps = 2 + if tight { 2 * before } else { 0 };
                let away = if pin.dir == Some(Dir::Up) { -steps } else { steps };
                vec![(x, y), (x, out(y, away))]
            }
            Some(Dir::Right) => {
                let corner = (out(x, far), y);
                vec![(x, y), corner, (corner.0, out(y, -1))]
            }
            Some(Dir::Left) | None => vec![(x, y), (out(x, -2), y)],
        };
        let tip = route.last().copied().unwrap_or(pin.at);
        places.push(MarkPlace {
            pos: (tip.0 - cp.0, tip.1 - cp.1),
            join: Some((pin.clone(), route)),
        });
    }
    let first = places.first().map_or((0, 0), |p| p.pos);
    let marks: Vec<(i64, i64)> = places
        .iter()
        .map(|p| (p.pos.0 - first.0, p.pos.1 - first.1))
        .collect();
    match super::area::outside_words(page, first, &marks) {
        Some(why) => Err(why),
        None => Ok(places),
    }
}

/// Whether the terminals of the strip of `from` run down the page: the nearest of its other terminals with a side that
/// faces as `from` does stands under or over it. Where none is in line with it, the way it faces tells: up and down in a
/// row, left and right in a column.
fn runs_down(tables: &PageTables, from: &TableCp) -> bool {
    let beside = tables.cps.iter().filter(|c| {
        c.side.is_some() && c.function != from.function && c.dir == from.dir && strip_of(c) == strip_of(from)
    });
    let nearest = beside
        .filter(|c| (c.at.0 == from.at.0) != (c.at.1 == from.at.1))
        .min_by_key(|c| (c.at.0 - from.at.0).abs() + (c.at.1 - from.at.1).abs());
    nearest.map_or(!matches!(from.dir, Some(Dir::Up | Dir::Down)), |c| {
        c.at.0 == from.at.0
    })
}

/// The strip of the terminal clamp `c`, as its label names it (`-X1` of `-X1:3/a`).
fn strip_of(c: &TableCp) -> Option<&str> {
    c.label.split(':').next()
}

/// The free sides of at most `n` terminals of one strip from `from` on, in the line the strip is drawn in: to the right in
/// a row, down in a column (doc 08 §14.3 rule 6). Each faces as `from` does; passed over are the levels an infeed stands
/// at and the terminals joined to one that is taken already. None where `from` is no free side of a terminal.
fn strip_run(tables: &PageTables, from: &TableCp, n: usize) -> Vec<TableCp> {
    let free = |c: &TableCp| c.side.is_some() && c.dir.is_some() && !c.fluid && !c.taken;
    if !free(from) {
        return Vec::new();
    }
    let down = runs_down(tables, from);
    let along = |c: &TableCp| if down { (c.at.1, c.at.0) } else { (c.at.0, c.at.1) };
    let mut run: Vec<&TableCp> = tables
        .cps
        .iter()
        .filter(|c| free(c) && !c.infeed && c.dir == from.dir && strip_of(c) == strip_of(from))
        .filter(|c| along(c).1 == along(from).1 && along(c).0 >= along(from).0)
        .collect();
    run.sort_by_key(|c| along(c).0);
    let mut held: BTreeSet<Uuid> = BTreeSet::new();
    run.retain(|c| held.insert(c.node));
    run.into_iter().take(n).cloned().collect()
}

/// Why the marks `joins`, each with the pin it joins, cannot stand there: two of them on one potential, which would make
/// their conductors one. `None` where each has a potential of its own.
pub fn one_potential_words(joins: &[(&str, &TableCp)]) -> Option<String> {
    let (a, b) = joins.iter().enumerate().find_map(|(i, a)| {
        let b = joins[i + 1..].iter().find(|b| b.1.node == a.1.node)?;
        Some((a, b))
    })?;
    let terminal = |c: &TableCp| c.label.split('/').next().unwrap_or_default().to_owned();
    if a.1.side.is_some() && a.1.function == b.1.function && a.1.level == b.1.level {
        let at = crate::describe::terminal_in_sentence(&terminal(a.1));
        return Some(crate::strings::format(
            key!("notice-supply-one-terminal"),
            &[a.0, b.0, &at],
        ));
    }
    let pin = |c: &TableCp| crate::describe::pin_in_sentence(&c.label);
    Some(crate::strings::format(
        key!("notice-supply-one-potential"),
        &[a.0, b.0, &pin(a.1), &pin(b.1)],
    ))
}

/// The Supply tool.
pub struct SupplyTool {
    /// The marks' names, top to bottom.
    names: Vec<String>,
    /// The target form the marks are drawn with.
    shape: Arc<SymbolShape>,
    /// Its outline, shared with the overlay.
    outline: Arc<[Vec<(i64, i64)>]>,
    /// The snapped anchor of the first mark: (sheet nm, page nm), `None` before the first move.
    at: Option<((i64, i64), (i64, i64))>,
    /// The library documents of the interruption-point forms the first command carries.
    copies: Vec<serde_json::Value>,
    /// The terminals' free sides the marks stand at, while the pointer is on one.
    pins: Vec<TableCp>,
    /// Alt was held on the last move: the marks join no pin.
    free: bool,
    /// The pin each mark joins where the last overlay stood the group, in words, by the mark's name.
    shown_joins: Vec<(String, String)>,
}

impl SupplyTool {
    /// A tool floating the marks `names`, drawn with `shape`; `copies` go with the first command.
    pub fn new(names: Vec<String>, shape: Arc<SymbolShape>, copies: Vec<serde_json::Value>) -> SupplyTool {
        let outline: Arc<[Vec<(i64, i64)>]> = shape.outline.clone().into();
        SupplyTool {
            names,
            shape,
            outline,
            at: None,
            copies,
            pins: Vec::new(),
            free: false,
            shown_joins: Vec::new(),
        }
    }

    /// The library documents the first command carries.
    pub fn copies(&self) -> &[serde_json::Value] {
        &self.copies
    }

    /// The marks' names.
    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// The symbol the marks are drawn with.
    pub fn shape(&self) -> &Arc<SymbolShape> {
        &self.shape
    }

    /// The page points of the marks with the first at `first` (page nm), [`SUPPLY_STEPS`] grid steps apart, each on
    /// the grid (a step of a QET grid is no whole number of nm).
    pub fn positions(&self, first: (i64, i64), cx: &ToolCx<'_>) -> Vec<(i64, i64)> {
        let step = grid_step(cx);
        (0..self.names.len())
            .map(|i| {
                let p = (first.0, first.1 + i as i64 * SUPPLY_STEPS * step);
                cx.snapper.snap_grid(cx.snapper.page_to_sheet(p)).page_nm
            })
            .collect()
    }

    /// Where the marks stand with the first at `first` (page nm), as the ghost shows them and the click places them: one
    /// per name, or at terminals as many as have one.
    pub fn marks(&self, first: (i64, i64), cx: &ToolCx<'_>) -> Vec<MarkPlace> {
        if let Some(Ok(places)) = self.at_terminals(cx) {
            return places;
        }
        let positions = self.positions(first, cx);
        let joins = self.joins(&positions, &cx.page.tables);
        positions
            .into_iter()
            .zip(joins)
            .map(|(pos, pin)| MarkPlace {
                pos,
                join: pin.map(|p| (p, Vec::new())),
            })
            .collect()
    }

    /// The marks as they stand now, each with its name, and the overlay that shows them; `None` before the first move.
    pub fn standing(&mut self, cx: &ToolCx<'_>) -> Option<(Vec<(String, MarkPlace)>, Overlay)> {
        let (_, first) = self.at?;
        let marks = self.marks(first, cx);
        Some((self.names.iter().cloned().zip(marks).collect(), self.overlay(cx)))
    }

    /// The marks at the terminals pointed at; `None` where none is.
    fn at_terminals(&self, cx: &ToolCx<'_>) -> Option<Result<Vec<MarkPlace>, String>> {
        (!self.pins.is_empty())
            .then(|| marks_at_pins(&self.pins, &self.names[..self.pins.len()], &self.shape, cx.page))
    }

    /// The CP of a mark at `pos` (page nm), where a pin there stands.
    fn cp_of(&self, pos: (i64, i64), tables: &PageTables) -> Option<(i64, i64)> {
        let c = self.shape.cps.first()?;
        Some(super::ip::pin_point(tables, (pos.0 + c.at.0, pos.1 + c.at.1)))
    }

    /// What the mark at `pos` (page nm) does where its CP lands ([`mark_drop`]).
    fn drop_on(&self, pos: (i64, i64), tables: &PageTables) -> DropOn {
        self.cp_of(pos, tables)
            .map_or(DropOn::Free, |c| mark_drop(tables, c, self.free))
    }

    /// The pin each mark at `positions` (page nm) joins ([`Self::drop_on`]); none with Alt held.
    pub fn joins(&self, positions: &[(i64, i64)], tables: &PageTables) -> Vec<Option<TableCp>> {
        positions
            .iter()
            .map(|&pos| match self.drop_on(pos, tables) {
                DropOn::Pin(pin) => Some(pin),
                DropOn::Free | DropOn::Refused(_) => None,
            })
            .collect()
    }

    /// The words of the refusal of a click at the press point `at` (sheet nm, and whether Alt is held; `None` for Enter
    /// at the current point), with the overlay there (the ghost stays); `None` where the click places the marks. A
    /// mark the IP tool's rule refuses there refuses the click in that rule's words ([`Self::drop_on`]), as the IP
    /// tool's refusal does: the host asks before it sends the click.
    pub fn refusal(&mut self, at: Option<((i64, i64), bool)>, cx: &ToolCx<'_>) -> Option<(String, Overlay)> {
        if let Some((at, alt)) = at {
            let _ = self.moved(at, alt, true, cx);
        }
        let (_, first) = self.at?;
        if let Some(at_terminals) = self.at_terminals(cx) {
            return at_terminals.err().map(|why| (why, self.overlay(cx)));
        }
        // The mark that is refused is named: the marks stand one under the other, so a mark below the clicked pin can
        // fall on another point (a click on a breaker's input put a lower mark on the point at its output, and the
        // words named that point as "here").
        let positions = self.positions(first, cx);
        let refused = self.names.iter().zip(&positions).find_map(|(name, &pos)| {
            match self.drop_on(pos, &cx.page.tables) {
                DropOn::Refused(text) => Some(crate::strings::format(
                    key!("notice-supply-mark-refused"),
                    &[name, &text],
                )),
                DropOn::Free | DropOn::Pin(_) => None,
            }
        });
        // Two marks on one potential would join their conductors.
        let refused = refused.or_else(|| {
            let pins = self.joins(&positions, &cx.page.tables);
            let joins: Vec<(&str, &TableCp)> = (self.names.iter().zip(&pins))
                .filter_map(|(name, pin)| Some((name.as_str(), pin.as_ref()?)))
                .collect();
            one_potential_words(&joins)
        });
        // The marks stand inside the page's drawing area, as everything placed by one click.
        let text = match refused {
            Some(text) => text,
            None => {
                let marks: Vec<(i64, i64)> =
                    positions.iter().map(|p| (p.0 - first.0, p.1 - first.1)).collect();
                super::area::outside_words(cx.page, first, &marks)?
            }
        };
        Some((text, self.overlay(cx)))
    }

    /// The group moved to the sheet point `at`: on the grid point under it; by the pointer (`pointer`) without Alt,
    /// with the CP of the first mark within the catch distance of a pin on that pin.
    fn moved(&mut self, at: (i64, i64), alt: bool, pointer: bool, cx: &ToolCx<'_>) -> ToolOutput {
        self.free = alt;
        let s = cx.snapper.snap_grid(at);
        self.at = Some((s.at_nm, s.page_nm));
        let tables = &cx.page.tables;
        // A terminal's free side under the pointer, or exactly under the grid cursor.
        let on = if pointer {
            cx.snapper.snap_cp(at, cx.points_per_nm).map(|pin| pin.page_nm)
        } else {
            Some(s.page_nm)
        };
        let side = on
            .filter(|_| !alt)
            .map(|p| super::ip::pin_point(tables, p))
            .and_then(|p| tables.cps.iter().find(|c| c.at == p && c.side.is_some()));
        self.pins = side.map_or_else(Vec::new, |c| strip_run(tables, c, self.names.len()));
        if !self.pins.is_empty() {
            return ToolOutput::Transient(self.overlay(cx));
        }
        if let (true, false, Some(c)) = (pointer, alt, self.shape.cps.first()) {
            let p = cx.snapper.sheet_to_page(at);
            let step = SUPPLY_STEPS * grid_step(cx);
            let caught = (0..self.names.len() as i64).find_map(|i| {
                let cp = (p.0 + c.at.0, p.1 + i * step + c.at.1);
                let pin = cx
                    .snapper
                    .snap_cp(cx.snapper.page_to_sheet(cp), cx.points_per_nm)?;
                let on = super::ip::pin_point(tables, pin.page_nm);
                matches!(mark_drop(tables, on, false), DropOn::Pin(_))
                    .then_some((pin.page_nm.0 - c.at.0, pin.page_nm.1 - c.at.1 - i * step))
            });
            if let Some(first) = caught {
                let g = cx.snapper.snap_grid(cx.snapper.page_to_sheet(first));
                self.at = Some((g.at_nm, g.page_nm));
            }
        }
        ToolOutput::Transient(self.overlay(cx))
    }

    fn overlay(&mut self, cx: &ToolCx<'_>) -> Overlay {
        let Some((_, first)) = self.at else {
            return Overlay::default();
        };
        let marks = self.marks(first, cx);
        self.shown_joins = self
            .names
            .iter()
            .zip(&marks)
            .filter_map(|(name, mark)| {
                let (pin, _) = mark.join.as_ref()?;
                Some((name.clone(), crate::describe::pin_in_sentence(&pin.label)))
            })
            .collect();
        let mut items = Vec::new();
        for (name, MarkPlace { pos, join }) in self.names.iter().zip(marks) {
            items.push(OverlayItem::Paths {
                paths: Arc::clone(&self.outline),
                transform: (0, pos),
            });
            if let Some((pin, route)) = join {
                if !route.is_empty() {
                    items.push(OverlayItem::Polyline {
                        points: route.iter().map(|p| cx.snapper.page_to_sheet(*p)).collect(),
                        style: Style::dashed(Token::Ghost),
                    });
                }
                items.push(OverlayItem::Marker {
                    at: cx.snapper.page_to_sheet(pin.at),
                    kind: MarkerKind::Cp,
                });
            }
            // The name stands left of its own arrow, as it prints.
            let step = grid_step(cx);
            let left_of = |steps: i64| cx.snapper.page_to_sheet((pos.0 - steps * step, pos.1));
            items.push(OverlayItem::Label {
                at: left_of(1),
                text: name.clone(),
                anchor: Anchor::Beyond { towards: left_of(2) },
            });
        }
        Overlay::new(items)
    }

    fn place(&self) -> ToolOutput {
        match self.at {
            Some((_, at)) => ToolOutput::Host(HostStep::SupplyPlace { at }),
            None => ToolOutput::None,
        }
    }
}

/// What a mark whose CP lands on the page point `c` does there, by the IP tool's rule ([`drop_on_cp`]) for a target
/// of EW's form: it joins a pin, is refused, or stands free (no pin there, Alt held (`free`), or a pin on a drawn box's
/// upper or lower side, off which the IP tool stands its point with a wire and the marks, one under the other, do not).
fn mark_drop(tables: &PageTables, c: (i64, i64), free: bool) -> DropOn {
    match drop_on_cp(tables, c, true, free, || true) {
        Some(DropOn::Pin(pin)) if matches!(box_side(tables, &pin, true), Some(Dir::Up | Dir::Down)) => {
            DropOn::Free
        }
        Some(drop) => drop,
        None => DropOn::Free,
    }
}

/// The page's grid step (nm, rounded down), at least 1.
fn grid_step(cx: &ToolCx<'_>) -> i64 {
    let (num, den) = cx.page.tables.grid;
    (num / den.max(1)).max(1)
}

impl Tool for SupplyTool {
    fn name(&self) -> &'static str {
        "supply"
    }

    fn state(&self) -> &'static str {
        "floating"
    }

    fn on_event(&mut self, ev: &CanvasEvent, cx: &ToolCx<'_>) -> ToolOutput {
        match ev {
            CanvasEvent::PointerMove { at, mods } => self.moved(*at, mods.alt, true, cx),
            CanvasEvent::CursorMove { at } => self.moved(*at, false, false, cx),
            CanvasEvent::Press {
                at,
                button: Button::Primary,
                mods,
            } => {
                let _ = self.moved(*at, mods.alt, true, cx);
                self.place()
            }
            CanvasEvent::Activate => self.place(),
            _ => ToolOutput::None,
        }
    }

    fn status_hint(&self) -> super::Hint {
        super::Hint::new(key!("hint-supply"), &[super::ENTER, super::ESCAPE])
    }

    fn ghost(&self) -> Option<Ghost> {
        Some(Ghost::Supply {
            at_nm: self.at.map(|(_, p)| p),
            joins: self.shown_joins.clone(),
        })
    }

    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
}
