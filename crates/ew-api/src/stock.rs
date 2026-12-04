// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The workshop stock as Parts shows it (doc 07 §2.5 "The workshop stock", §5.10): the kinds a stock holds, where a part
//! stands in it, and the one `workshop.stock` of each change (a part added, taken out or moved to another place), one
//! undo step; and the stock a new project starts with (Use this stock for new projects).

use ew_commands::AnyCommand;
use ew_ids::{Id, Uuid, v5};
use ew_schema::{LibDocument, Part, PartKind, PartRef};
use serde_json::{Value, json};

use crate::Session;
use crate::part_offers::lib_ref;

/// The kinds a stock holds, in the order the Workshop stock view lists them (declared once in `ew-schema`).
pub use ew_schema::STOCK_KINDS;

/// The kinds of [`STOCK_KINDS`] as the file spells them (`wire`, `ferrule`, `marker`, `gland`), in that order.
pub fn stock_kind_words() -> Vec<String> {
    STOCK_KINDS.iter().map(crate::part_editor::stored_word).collect()
}

/// Whether a part of `kind` may stand in the stock.
pub fn holds(kind: &PartKind) -> bool {
    kind.in_stock()
}

/// A change of the stock, as Parts makes it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StockChange {
    /// The part of the project's copy `copy` added first of its kind (a part is added because the shop prefers it);
    /// where the project does not hold it, the library item `source` is embedded with it.
    Add {
        /// The copy the part has, or will have, in the project.
        copy: Uuid,
        /// The library and the item it comes from, for a part the project does not hold yet.
        source: Option<(Uuid, Uuid)>,
    },
    /// The part of copy `copy` taken out of the stock.
    Remove(Uuid),
    /// The part of copy `copy` moved to place `to` among the stock's parts of its kind (1 is the first, which is taken
    /// first).
    Move {
        /// The copy.
        copy: Uuid,
        /// Its new place among its kind, from 1; a place past the last is the last.
        to: usize,
    },
}

impl Session {
    /// The project's workshop stock, its copies in its order of preference.
    pub fn stock(&self) -> Vec<Uuid> {
        let q = self.query();
        q.project()
            .settings
            .workshop
            .stock
            .iter()
            .map(|r| r.copy.as_uuid())
            .collect()
    }

    /// The kind of the project's copy `copy`, if it holds it.
    fn held_kind(&self, copy: Uuid) -> Option<PartKind> {
        self.query()
            .parts()
            .get(Id::<Part>::from_uuid(copy))
            .map(|c| c.item.kind.clone())
    }

    /// The place in `stock` of its first part of kind `kind`, else its end: where a part of that kind is added.
    fn first_of(&self, stock: &[Uuid], kind: &PartKind) -> usize {
        (stock.iter())
            .position(|c| self.held_kind(*c).as_ref() == Some(kind))
            .unwrap_or(stock.len())
    }

    /// Where the project's copy `copy` stands in the stock: its place among the stock's parts of its kind (from 1) and
    /// how many of its kind the stock holds; `None` where it is not in the stock.
    pub fn stock_place(&self, copy: Uuid) -> Option<(usize, usize)> {
        let kind = self.held_kind(copy)?;
        let same: Vec<Uuid> = self
            .stock()
            .into_iter()
            .filter(|c| self.held_kind(*c).as_ref() == Some(&kind))
            .collect();
        let at = same.iter().position(|c| *c == copy)?;
        Some((at + 1, same.len()))
    }

    /// The `workshop.stock` that makes `change`, the cut increment kept; the command refuses what the stock cannot
    /// hold in its words.
    ///
    /// # Errors
    ///
    /// The refusal in words: a part added that is no wire, ferrule, marker or gland (`error-stock-kind`), or one the
    /// project does not hold whose library has it no more (`error-stock-gone`).
    pub fn stock_command(&self, change: StockChange) -> Result<AnyCommand, crate::Text> {
        let mut stock = self.stock();
        let mut copies: Vec<Value> = Vec::new();
        match change {
            StockChange::Add { copy, source } => {
                let kind = match (self.held_kind(copy), source) {
                    (Some(kind), _) => kind,
                    (None, Some((library, item))) => {
                        let r = lib_ref(library, item);
                        let docs = self
                            .closure_docs(std::slice::from_ref(&r))
                            .map_err(|_| text!("error-stock-gone"))?;
                        let kind = docs.iter().find_map(|d| match d {
                            LibDocument::Part(c) if c.item_id.as_uuid() == item => {
                                Some((c.item.kind.clone(), c.item.part_number.as_str().to_owned()))
                            }
                            _ => None,
                        });
                        let Some((kind, number)) = kind else {
                            return Err(text!("error-stock-gone"));
                        };
                        if !holds(&kind) {
                            return Err(text!("error-stock-kind", number));
                        }
                        copies = docs
                            .iter()
                            .map(|d| serde_json::to_value(d).expect("a library document has a JSON form"))
                            .collect();
                        let at = self.first_of(&stock, &kind);
                        stock.insert(at, v5::lib_copy_id::<Part>(library, item).as_uuid());
                        return Ok(stock_cmd(&stock, copies));
                    }
                    (None, None) => return Err(text!("error-stock-gone")),
                };
                if !holds(&kind) {
                    let number = self
                        .query()
                        .parts()
                        .get(Id::<Part>::from_uuid(copy))
                        .map(|c| c.item.part_number.as_str().to_owned())
                        .unwrap_or_default();
                    return Err(text!("error-stock-kind", number));
                }
                let at = self.first_of(&stock, &kind);
                stock.insert(at, copy);
            }
            StockChange::Remove(copy) => stock.retain(|c| *c != copy),
            StockChange::Move { copy, to } => {
                let kind = self.held_kind(copy);
                stock.retain(|c| *c != copy);
                let same: Vec<usize> = (0..stock.len())
                    .filter(|i| self.held_kind(stock[*i]) == kind)
                    .collect();
                let at = match same.get(to.saturating_sub(1)) {
                    Some(i) => *i,
                    None => same.last().map_or(stock.len(), |i| i + 1),
                };
                stock.insert(at, copy);
            }
        }
        Ok(stock_cmd(&stock, copies))
    }

    /// The stock's parts as the library items they are copies of (Use this stock for new projects): `(library, item)`
    /// in the stock's order.
    pub fn stock_items(&self) -> Vec<(Uuid, Uuid)> {
        let q = self.query();
        self.stock()
            .into_iter()
            .filter_map(|c| q.parts().get(Id::<Part>::from_uuid(c)))
            .map(|c| (c.library_id.as_uuid(), c.item_id.as_uuid()))
            .collect()
    }

    /// The `workshop.stock` of a new project whose stock is the library items `items` (Use this stock for new
    /// projects), with the documents that embed them; an item that no longer resolves, or is no part the stock holds,
    /// is left out. `None` where none is left.
    pub(crate) fn items_stock_command(&self, items: &[(Uuid, Uuid)]) -> Option<AnyCommand> {
        let refs: Vec<_> = items
            .iter()
            .map(|(l, i)| lib_ref(*l, *i))
            .filter(
                |r| matches!(self.libraries().resolve(r), Ok(LibDocument::Part(c)) if holds(&c.item.kind)),
            )
            .collect();
        if refs.is_empty() {
            return None;
        }
        let docs = self.closure_docs(&refs).ok()?;
        let stock: Vec<Uuid> = refs
            .iter()
            .map(|r| v5::lib_copy_id::<Part>(r.library.as_uuid(), r.item.as_uuid()).as_uuid())
            .collect();
        let copies = docs
            .iter()
            .map(|d| serde_json::to_value(d).expect("a library document has a JSON form"))
            .collect();
        Some(stock_cmd(&stock, copies))
    }
}

/// `workshop.stock` of `stock` with the documents `copies`; the cut increment is kept.
fn stock_cmd(stock: &[Uuid], copies: Vec<Value>) -> AnyCommand {
    let stock: Vec<PartRef> = stock
        .iter()
        .map(|c| PartRef::new(Id::<Part>::from_uuid(*c)))
        .collect();
    AnyCommand {
        name: "workshop.stock".into(),
        params: json!({ "stock": stock, "copies": copies }),
    }
}

/// What the workshop stock decides for the project (doc 07 §2.5), read before and after a change of the stock so that
/// the change says what followed from it ([`Session::stock_follows`]): the gland of each cable that leaves a cabinet
/// (`CableGlands`, the derivation EW-LAY-018 reads), and whether its placed hole is still its gland's thread; the parts
/// the wires consume by kind (`consumable_rows`: the wire parts, the ferrules and lugs, the markers).
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct StockReading {
    /// Per cabinet and cable: its gland part's copy (`None`: no gland of the stock seals it, or none is known) and
    /// whether its hole, where it is placed, is not its gland's thread.
    glands: std::collections::BTreeMap<(Uuid, Uuid), (Option<Uuid>, bool)>,
    /// The parts the consumables take, as (kind as stored, part number).
    consumed: std::collections::BTreeSet<(String, String)>,
}

impl Session {
    /// The stock's reading of the project now ([`StockReading`]).
    pub fn stock_reading(&self) -> StockReading {
        use ew_derive::layout::CableGlands;
        let q = self.query();
        let mut out = StockReading::default();
        let features = q.table::<ew_schema::SurfaceFeature>();
        for (space, _) in q.table::<ew_schema::LayoutSpace>().iter() {
            for g in q.get::<CableGlands>(space).iter() {
                let part = g.part.as_ref().ok();
                // The hole is not its gland's thread: EW-LAY-018's `differs` reads the same two.
                let differs = match (g.placed.and_then(|f| features.get(f)), part) {
                    (Some(f), Some(p)) => match (&f.hole, ew_derive::layout::gland_section(&q, p)) {
                        (ew_schema::Hole::Gland(thread), Some(s)) => *thread != s.thread,
                        _ => false,
                    },
                    _ => false,
                };
                out.glands.insert(
                    (space.as_uuid(), g.cable.as_uuid()),
                    (part.map(|p| p.copy.as_uuid()), differs),
                );
            }
        }
        let parts = q.parts();
        let number = |copy: Id<Part>| {
            parts.get(copy).map(|c| {
                (
                    crate::part_editor::stored_word(&c.item.kind),
                    c.item.part_number.as_str().to_owned(),
                )
            })
        };
        let used = ew_derive::consumable_rows(&q);
        out.consumed.extend(
            (used.wires.iter().filter_map(|w| w.part.as_ref().map(|p| p.copy)))
                .chain(used.ends.iter().filter_map(|e| e.part))
                .chain(used.markers.iter().filter_map(|m| m.part))
                .filter_map(number),
        );
        out
    }

    /// What followed from a change of the stock, against the reading `before` it, each a sentence by key: the cables
    /// whose gland is another part now (or that no gland of the stock seals now), the cables whose placed hole is no
    /// longer their gland's thread, the parts the consumables take now and no longer take, by kind; that nothing in the
    /// project changed where nothing did.
    pub fn stock_follows(&self, before: &StockReading) -> Vec<crate::Text> {
        let after = self.stock_reading();
        let q = self.query();
        let tag = |cable: Uuid| ew_derive::short_tag(&q, Id::from_uuid(cable));
        let number = |copy: Uuid| {
            q.parts()
                .get(Id::<Part>::from_uuid(copy))
                .map(|c| c.item.part_number.as_str().to_owned())
                .unwrap_or_default()
        };
        let mut out = Vec::new();
        // The glands by their new part, the cables in the derivation's order.
        let mut moved: Vec<(Option<Uuid>, Vec<String>)> = Vec::new();
        let mut unfit: Vec<String> = Vec::new();
        for (key, (part, differs)) in &after.glands {
            let (was, differed) = before.glands.get(key).cloned().unwrap_or((*part, *differs));
            if was != *part {
                match moved.iter_mut().find(|(p, _)| p == part) {
                    Some((_, cables)) => cables.push(tag(key.1)),
                    None => moved.push((*part, vec![tag(key.1)])),
                }
            }
            if *differs && !differed {
                unfit.push(tag(key.1));
            }
        }
        for (part, cables) in moved {
            out.push(match part {
                Some(p) => text!("stock-follows-gland", number(p), cables.join(", ")),
                None => text!("stock-follows-no-gland", cables.join(", ")),
            });
        }
        if !unfit.is_empty() {
            out.push(text!("stock-follows-hole", unfit.join(", ")));
        }
        for kind in STOCK_KINDS.iter().filter(|k| **k != PartKind::Gland) {
            let word = crate::part_editor::stored_word(kind);
            let of = |r: &StockReading| -> Vec<String> {
                (r.consumed.iter())
                    .filter(|(k, _)| *k == word)
                    .map(|(_, n)| n.clone())
                    .collect()
            };
            let (was, now) = (of(before), of(&after));
            let taken: Vec<String> = now.iter().filter(|n| !was.contains(n)).cloned().collect();
            let dropped: Vec<String> = was.iter().filter(|n| !now.contains(n)).cloned().collect();
            let words = ew_derive::text::part_kind_plural(kind);
            if !taken.is_empty() {
                out.push(text!("stock-follows-taken", words.clone(), taken.join(", ")));
            }
            if !dropped.is_empty() {
                out.push(text!("stock-follows-dropped", words, dropped.join(", ")));
            }
        }
        if out.is_empty() {
            out.push(text!("stock-follows-nothing"));
        }
        out
    }
}
