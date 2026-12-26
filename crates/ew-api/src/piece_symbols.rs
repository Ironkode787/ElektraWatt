// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The parts a symbol draws (doc 07 §5.6): the parts a page draws with a symbol, which its sheet lists (Parts drawn
//! with it), and Use it for every part with this piece…, which gives a piece's own symbol to every part of his own with
//! a piece of that function and that many pins. One function finds the parts of a piece ([`Session::parts_drawing`]);
//! both read it.

use ew_ids::Uuid;
use ew_schema::{Kind, LibCopy, LibDocument, LibRef, Part};

use crate::Session;
use crate::library_ops::UpdatePlan;

/// A part a symbol draws, or a piece of it does.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DrawnPart {
    /// Its number.
    pub number: String,
    /// Its maker's name, as the library or the project names it.
    pub maker: String,
    /// The library that holds it (`None`: only the project's).
    pub library: Option<Uuid>,
    /// Its item in that library, or its copy in the project.
    pub item: Uuid,
    /// Whether a library he can write holds it: his own, which Use it for every part changes.
    pub mine: bool,
    /// Whether the project holds a copy of it.
    pub held: bool,
}

/// Whether `a` and `b` name the same library item.
fn same(a: &LibRef, b: &LibRef) -> bool {
    a.library == b.library && a.item == b.item
}

impl Session {
    /// The parts of the installed libraries and of the project with a template entry that `wanted` picks, each once (a
    /// library's part the project holds is its library row, marked held): what a symbol's sheet lists and what Use it
    /// for every part changes.
    pub fn parts_drawing(&self, wanted: &dyn Fn(&ew_schema::TemplateFn) -> bool) -> Vec<DrawnPart> {
        let q = self.query();
        let registry = self.libraries();
        let maker = |p: &Part| {
            p.manufacturer
                .extra
                .get("key")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
                .to_owned()
        };
        let drawn = |p: &Part| p.function_template.iter().any(wanted);
        let mut out: Vec<DrawnPart> = Vec::new();
        for library in registry.libraries() {
            for doc in registry.documents(library.id, Kind::Part) {
                let LibDocument::Part(c) = doc else { continue };
                if !drawn(&c.item) {
                    continue;
                }
                let held = q
                    .parts()
                    .iter()
                    .any(|(_, h)| h.library_id == c.library_id && h.item_id == c.item_id);
                out.push(DrawnPart {
                    number: c.item.part_number.as_str().to_owned(),
                    maker: maker(&c.item),
                    library: Some(c.library_id.as_uuid()),
                    item: c.item_id.as_uuid(),
                    mine: library.writable,
                    held,
                });
            }
        }
        for (id, c) in q.parts().iter() {
            let in_library = out
                .iter()
                .any(|d| d.library == Some(c.library_id.as_uuid()) && d.item == c.item_id.as_uuid());
            if in_library || !drawn(&c.item) {
                continue;
            }
            out.push(DrawnPart {
                number: c.item.part_number.as_str().to_owned(),
                maker: maker(&c.item),
                library: None,
                item: id.as_uuid(),
                mine: false,
                held: true,
            });
        }
        out.sort_by(|a, b| (&a.number, &a.maker).cmp(&(&b.number, &b.maker)));
        out
    }

    /// The parts a page draws with symbol `symbol` (Parts drawn with it, doc 07 §5.6): those with a piece that
    /// [`ew_derive::placed_symbol`] draws with `symbol` on a page of its kind and grid.
    pub fn parts_drawn_with(&self, symbol: Option<&LibRef>, fndef: &LibRef) -> Vec<DrawnPart> {
        let Some(symbol) = symbol else {
            return Vec::new();
        };
        let target = ew_ids::v5::lib_copy_id::<ew_schema::SymbolDef>(
            symbol.library.as_uuid(),
            symbol.item.as_uuid(),
        );
        let q = self.query();
        let symbols = self.symbols_at_hand(&q);
        let Some(sym) = symbols.iter().find(|s| s.id == target) else {
            return Vec::new();
        };
        let def = ew_ids::v5::lib_copy_id(fndef.library.as_uuid(), fndef.item.as_uuid());
        let candidates: Vec<&LibCopy<ew_schema::SymbolDef>> = symbols
            .iter()
            .map(AsRef::as_ref)
            .filter(|s| {
                let r = &s.item.fndef;
                ew_ids::v5::lib_copy_id::<ew_schema::FnDef>(r.library.as_uuid(), r.item.as_uuid()) == def
            })
            .collect();
        let kinds = std::slice::from_ref(&sym.item.rep_type);
        let grid = Some(sym.item.grid);
        self.parts_drawing(&|t| {
            same(&t.fndef, fndef)
                && ew_derive::placed_symbol(Some(t), def, Some(kinds), grid, candidates.iter().copied())
                    .is_some_and(|s| s.id == target)
        })
    }

    /// The parts Use it for every part with this piece… changes: his own (a library he can write holds them), not
    /// `except` (the part being drawn, a library item), with a piece of function `fndef` and `pins` pins (0: unnamed, as
    /// many as its function has points) that `symbol` does not draw yet. Never a starter part; a project's copy only
    /// through the library's update, which its card names.
    pub fn parts_with_piece(
        &self,
        fndef: &LibRef,
        pins: usize,
        symbol: &LibRef,
        except: Option<Uuid>,
    ) -> Vec<DrawnPart> {
        let mut out = self.parts_drawing(&self.piece_wanted(fndef, pins, symbol));
        out.retain(|d| d.mine && Some(d.item) != except);
        out
    }

    /// Whether a piece is one of [`Session::parts_with_piece`].
    fn piece_wanted<'a>(
        &self,
        fndef: &'a LibRef,
        pins: usize,
        symbol: &'a LibRef,
    ) -> impl Fn(&ew_schema::TemplateFn) -> bool + use<'a> {
        let def = self.template_fndef(&self.query(), fndef);
        let points = def.as_ref().map_or(0, |d| d.cps.len());
        move |t| {
            // An unnamed piece has its function's points.
            let count = match t.pins(def.as_ref()) {
                ew_schema::PiecePins::Named(named) => named.len(),
                _ => points,
            };
            same(&t.fndef, fndef)
                && count == if pins == 0 { points } else { pins }
                && t.symbol.as_ref().is_none_or(|s| !same(s, symbol))
        }
    }

    /// Use it for every part with this piece…: each part of [`Session::parts_with_piece`] written into its library with
    /// its pieces of that function and pin count naming `symbol`; and the `library.update` that gives the project's
    /// copies of them the symbol too, in one undo step (`None` when the project holds none of them). Each keeps the
    /// rest of what it is, and both take the version above the one that leads (doc 07 §5.8).
    ///
    /// # Errors
    ///
    /// A library that cannot be written, in its words.
    pub fn use_symbol_for_pieces(
        &mut self,
        fndef: &LibRef,
        pins: usize,
        symbol: &LibRef,
        except: Option<Uuid>,
    ) -> Result<Option<UpdatePlan>, String> {
        let parts = self.parts_with_piece(fndef, pins, symbol, except);
        let piece = self.piece_wanted(fndef, pins, symbol);
        let drawn = |c: LibCopy<Part>, version: &str| {
            let mut item = c.item.clone();
            for t in item.function_template.iter_mut().filter(|t| piece(t)) {
                t.symbol = Some(symbol.clone());
            }
            let version = version.to_owned();
            crate::part_new::finish(LibCopy { version, item, ..c }, LibDocument::Part)
        };
        let mut held: Vec<LibDocument> = Vec::new();
        for d in &parts {
            let Some(library) = d.library else { continue };
            let current = self
                .libraries()
                .documents(library, Kind::Part)
                .into_iter()
                .find_map(|doc| match doc {
                    LibDocument::Part(c) if c.item_id.as_uuid() == d.item => Some(c),
                    _ => None,
                });
            let Some(c) = current else { continue };
            let leads =
                (self.leading_part(library, d.item)).map_or_else(|| c.version.clone(), |(l, _)| l.version);
            let version = ew_schema::next_patch(&leads).ok_or(leads)?;
            let in_project = (self.query().parts())
                .get(ew_ids::v5::lib_copy_id(library, d.item))
                .map(|h| (**h).clone())
                .filter(|h| h.item.function_template.iter().any(&piece));
            let doc = LibDocument::Part(drawn(c, &version));
            self.libraries_mut()
                .write(library, std::slice::from_ref(&doc))
                .map_err(|e| e.to_string())?;
            held.extend(in_project.map(|h| LibDocument::Part(drawn(h, &version))));
        }
        if held.is_empty() {
            return Ok(None);
        }
        self.update_from_documents(&held, &[])
            .map(Some)
            .map_err(|e| e.to_string())
    }
}
