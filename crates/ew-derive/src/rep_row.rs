// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The row a symbol stands in, and what its texts leave to another symbol (docs/design/06a-texts-window.md §5.6 rules
//! 1, 2, 4 and 7): [`RepRowsOf`] and [`QuietSlotsOf`]. Both are worked out from what is drawn; nothing is stored.

use std::collections::BTreeMap;
use std::sync::Arc;

use ew_ids::Id;
use ew_schema::{ContactKind, Device, FunctionKind, Page, RepType, Representation, SlotKind, SymbolDef};
use ew_units::{Orient2, Pt2};

use crate::query::{Policy, Query};
use crate::tag::MainFunction;
use crate::{Q, drawn, oriented_dir, page_grid, rep_drawn_cps, rep_point, slot_shown, slot_words};

/// Ticks to a grid step of a page, for the distances of a row.
const TICKS: u32 = 16;
/// The furthest two symbols of one device stand apart in a row: four grid steps, the pitch at which a tag of usual width
/// no longer fits between two symbols.
const ROW_PITCH: i64 = 4 * TICKS as i64;

/// The value of [`RepRowsOf`]: the rows of a page, each two symbols or more in reading order.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct RepRows {
    rows: Vec<Vec<Id<Representation>>>,
    of: BTreeMap<Id<Representation>, usize>,
}

impl RepRows {
    /// The symbols of the row `rep` stands in, itself among them, the first first; empty where it stands in none.
    pub fn row_of(&self, rep: Id<Representation>) -> &[Id<Representation>] {
        self.of
            .get(&rep)
            .and_then(|r| self.rows.get(*r))
            .map_or(&[], Vec::as_slice)
    }
}

/// `rep_rows(page)`: the rows of one device's symbols on a drawn page (rule 1). Symbols form a row when they draw one
/// device with one symbol, turned and mirrored alike, their origins on one line across their wires, each at most
/// [`ROW_PITCH`] from the next, and no symbol of another device has a connection point between them. The first is the
/// leftmost, of symbols whose wires leave sideways the topmost. Left out: a drawn box and a bus symbol's body, a
/// terminal and a strip's segment, an interruption point, a contact image, a cylinder sensor's mark and a valve in its
/// cell.
#[derive(Debug)]
pub struct RepRowsOf;

impl Query for RepRowsOf {
    type Key = Id<Page>;
    type Value = RepRows;
    const FAMILY: &'static str = "rep_rows";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, key: &Id<Page>) -> Arc<RepRows> {
        let grid = page_grid(q, *key);
        let tick = |p: Pt2, level: bool| {
            let (x, y) = (grid.tick_of(p.x, TICKS).0, grid.tick_of(p.y, TICKS).0);
            if level { (x, y) } else { (y, x) }
        };
        // What makes two symbols alike, with the line they stand on; each symbol's place along it.
        type Alike = (Id<Device>, Id<SymbolDef>, Orient2, bool, i64);
        let mut alike: BTreeMap<Alike, Vec<(i64, Id<Representation>)>> = BTreeMap::new();
        // A symbol, its device and its connection points.
        type Points = (Id<Representation>, Option<Id<Device>>, Vec<Pt2>);
        let mut points: Vec<Points> = Vec::new();
        for rid in q.idx().reps_by_page(*key) {
            let Some(stored) = q.reps().get(rid) else { continue };
            let Some((symbol, rep)) = drawn(q, stored) else {
                continue;
            };
            let first = rep.functions.first().and_then(|f| q.functions().get(*f));
            let device = first.and_then(|f| f.device);
            points.push((
                rid,
                device,
                rep_drawn_cps(&rep, &symbol)
                    .iter()
                    .filter_map(|cp| rep_point(&rep, grid, cp.local))
                    .collect(),
            ));
            let (Some(f), Some(device)) = (first, device) else {
                continue;
            };
            let left_out = symbol.cps.is_empty()
                || rep.box_.is_some()
                || crate::is_bus_symbol(&symbol)
                || matches!(rep.rep_type, RepType::StripSegment | RepType::ContactImage)
                || matches!(f.kind, FunctionKind::Ip(_))
                || crate::terminal_symbol(q, &symbol)
                || crate::mark_function(q, device).is_some_and(|m| rep.functions.first() == Some(&m))
                || crate::seated_tag_at(q, rid).is_some();
            if left_out {
                continue;
            }
            // Wires that leave up or down stand side by side; else one under the other.
            let level = (symbol.cps.iter())
                .filter_map(|cp| oriented_dir(&cp.dir, rep.orient))
                .any(|d| crate::dir_vertical(&d) == Some(true));
            let (along, across) = tick(grid.settle_point(rep.pos), level);
            alike
                .entry((device, rep.symbol, rep.orient, level, across))
                .or_default()
                .push((along, rid));
        }
        let mut out = RepRows::default();
        for ((device, _, _, level, _), mut symbols) in alike {
            symbols.sort_unstable();
            // The places of `rep`'s connection points along the row and across it.
            let of = |rep: Id<Representation>| {
                (points.iter())
                    .filter(move |p| p.0 == rep)
                    .flat_map(|p| p.2.iter().map(|at| tick(*at, level)))
            };
            let between = |a: (i64, Id<Representation>), b: (i64, Id<Representation>)| {
                let across = |points: &mut dyn Iterator<Item = (i64, i64)>| {
                    points
                        .map(|p| (p.1, p.1))
                        .reduce(|x, y| (x.0.min(y.0), x.1.max(y.1)))
                };
                let Some(wires) = across(&mut of(a.1).chain(of(b.1))) else {
                    return false;
                };
                points.iter().filter(|p| p.1 != Some(device)).any(|p| {
                    let inside =
                        (p.2.iter().map(|at| tick(*at, level))).filter(|at| a.0 < at.0 && at.0 < b.0);
                    across(&mut inside.into_iter())
                        .is_some_and(|other| other.0 <= wires.1 && wires.0 <= other.1)
                })
            };
            let mut row: Vec<(i64, Id<Representation>)> = Vec::new();
            let mut close = |row: &mut Vec<(i64, Id<Representation>)>| {
                if row.len() > 1 {
                    out.of.extend(row.iter().map(|(_, r)| (*r, out.rows.len())));
                    out.rows.push(row.iter().map(|(_, r)| *r).collect());
                }
                row.clear();
            };
            for symbol in symbols {
                if let Some(&last) = row.last()
                    && (symbol.0 - last.0 > ROW_PITCH || between(last, symbol))
                {
                    close(&mut row);
                }
                row.push(symbol);
            }
            close(&mut row);
        }
        Arc::new(out)
    }
}

/// Where the words are that a slot leaves unprinted ([`QuietSlotsOf`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Quiet {
    /// At this symbol of its row (rule 2).
    InRow(Id<Representation>),
    /// At this symbol, its device's main one (rule 4).
    AtMain(Id<Representation>),
}

/// `quiet_slots(page)`: the text slots of a drawn page, by representation and slot, that are shown, have words and print
/// none, and where those words are (rules 2 and 4):
///
/// - a contact's function text, at its device's main symbol: the symbol draws an auxiliary function of a normally open,
///   normally closed or change-over contact, and the main symbol is drawn in the project with a symbol that has a
///   function-text slot, shown or hidden (a cylinder sensor's mark takes no text over);
/// - of the symbols of a row, the words a symbol before it prints in a slot of the same kind. A pin's designation, a PLC
///   address and a bus port's address and termination say what is its own pin's, and always print.
///
/// A text a person or an import set ([`text_is_set`]) always prints, and is then its row's.
#[derive(Debug)]
pub struct QuietSlotsOf;

impl Query for QuietSlotsOf {
    type Key = Id<Page>;
    type Value = BTreeMap<(Id<Representation>, u16), Quiet>;
    const FAMILY: &'static str = "quiet_slots";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, key: &Id<Page>) -> Arc<Self::Value> {
        let mut out: Self::Value = BTreeMap::new();
        let rows = q.get::<RepRowsOf>(*key);
        for rid in q.idx().reps_by_page(*key) {
            let Some(stored) = q.reps().get(rid) else { continue };
            let Some(main) = contact_main(q, stored) else {
                continue;
            };
            let Some((symbol, _)) = drawn(q, stored) else {
                continue;
            };
            for (i, _) in slots(&symbol).filter(|(_, kind)| **kind == SlotKind::FunctionText) {
                if slot_shown(stored, &symbol, i)
                    && !text_is_set(stored, i)
                    && slot_words(q, *key, stored, &symbol, usize::from(i)).is_some()
                {
                    out.insert((rid, i), Quiet::AtMain(main));
                }
            }
        }
        for row in &rows.rows {
            // Every text of the row that shows, the set ones first: its kind, its words, its symbol and slot.
            let mut texts: Vec<(bool, SlotKind, String, Id<Representation>, u16)> = Vec::new();
            for rid in row {
                let Some(rep) = q.reps().get(*rid) else { continue };
                let Some((symbol, _)) = drawn(q, rep) else {
                    continue;
                };
                for (i, kind) in slots(&symbol) {
                    let own = matches!(
                        kind,
                        SlotKind::CpDesignation(_)
                            | SlotKind::PlcAddress
                            | SlotKind::BusAddress
                            | SlotKind::BusTermination
                    );
                    if own || !slot_shown(rep, &symbol, i) || out.contains_key(&(*rid, i)) {
                        continue;
                    }
                    if let Some(words) = slot_words(q, *key, rep, &symbol, usize::from(i)) {
                        texts.push((!text_is_set(rep, i), kind.clone(), words.text, *rid, i));
                    }
                }
            }
            texts.sort_by_key(|t| t.0);
            let mut printed: Vec<(SlotKind, String, Id<Representation>)> = Vec::new();
            for (free, kind, words, rid, i) in texts {
                let said = (printed.iter())
                    .find(|p| p.2 != rid && p.0 == kind && p.1 == words)
                    .map(|p| p.2);
                match said.filter(|_| free) {
                    Some(at) => {
                        out.insert((rid, i), Quiet::InRow(at));
                    }
                    None => printed.push((kind, words, rid)),
                }
            }
        }
        Arc::new(out)
    }
}

/// The text slots of `symbol` by index, with their kinds.
fn slots(symbol: &SymbolDef) -> impl Iterator<Item = (u16, &SlotKind)> {
    (0..).zip(symbol.text_slots.iter().map(|s| &s.kind))
}

/// The main symbol of the device `rep` draws a contact of, where that says the contact's function text (rule 4).
fn contact_main(q: &Q, rep: &Representation) -> Option<Id<Representation>> {
    let &function = rep.functions.first()?;
    let f = q.functions().get(function)?;
    let device = f.device?;
    let contact = matches!(
        q.fndefs().get(f.def)?.item.contact_kind,
        ContactKind::No | ContactKind::Nc | ContactKind::Co
    );
    if !contact || *q.get::<MainFunction>(device) == Some(function) {
        return None;
    }
    // A cylinder sensor's mark says where the sensor sits; what it reports stands at the contact, at the input it
    // switches.
    if crate::mark_function(q, device).is_some() {
        return None;
    }
    let main = crate::xref::xref_main_rep(q, device)?;
    let (symbol, _) = drawn(q, q.reps().get(main)?)?;
    let says = slots(&symbol).any(|(_, kind)| *kind == SlotKind::FunctionText);
    says.then_some(main)
}

/// Whether a person or an import set the text of slot `slot` of `rep` (rule 7): an override with a place or an angle that
/// is not the program's, or one that shows it.
pub fn text_is_set(rep: &Representation, slot: u16) -> bool {
    rep.text_slots.iter().any(|o| {
        o.slot == slot && (o.visible == Some(true) || !o.by_program && (o.pos.is_some() || o.angle.is_some()))
    })
}

/// Whether `rep`'s page says the words of its slot `slot` at another symbol ([`QuietSlotsOf`]).
pub fn slot_quiet(q: &Q, rep: &Representation, slot: u16) -> bool {
    q.get::<QuietSlotsOf>(rep.page).contains_key(&(rep.id, slot))
}

/// Whether slot `slot` of `symbol`, which `rep` is drawn with, prints on `rep`'s page: it is shown, it has words, and
/// the page does not say them at another symbol.
pub fn slot_prints(q: &Q, rep: &Representation, symbol: &SymbolDef, slot: u16) -> bool {
    slot_shown(rep, symbol, slot)
        && slot_words(q, rep.page, rep, symbol, usize::from(slot)).is_some()
        && !slot_quiet(q, rep, slot)
}

/// What slot `slot` prints at the place `symbol` gives it on `rep`, for [`crate::slot_places`]: `prints` says whether it
/// prints.
pub fn slot_line(rep: &Representation, slot: u16, prints: bool) -> crate::SlotLine {
    use crate::SlotLine;
    let over = rep.text_slots.iter().find(|o| o.slot == slot);
    let own = over.is_none_or(|o| o.pos.is_none() && o.angle.is_none());
    match (prints, own) {
        (false, _) => SlotLine::Quiet,
        (true, true) => (rep.kept_texts.iter().find(|k| k.slot == slot))
            .map_or(SlotLine::Prints, |k| SlotLine::Kept(k.rect.into())),
        // (A text the program placed left its line, as one that is not there.)
        (true, false) if over.is_some_and(|o| o.by_program) => SlotLine::Quiet,
        (true, false) => SlotLine::Set,
    }
}
