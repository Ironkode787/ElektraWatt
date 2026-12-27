// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a drawing in Parts is drawn for ([`Drawing`]) and what the editor says of it: its strip, its way back and
//! its Save.

use super::SymbolEditor;
use crate::{key, strings};
use ew_api::output::Uuid;
use ew_api::symbols::schema;

/// What a drawing in Parts is drawn for: what its strip says, what its next step does.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Drawing {
    /// A symbol of his own, opened from the Symbols shelf or made with New symbol in the place: Save saves it.
    Symbol,
    /// A new symbol for a page: Save and place on it, or Save and use for the symbol `exchange` names.
    Page(PageDrawing),
    /// The symbol of a piece of the open part: Done saves it and gives the piece the symbol.
    Piece(PieceDrawing),
    /// The open part's bus symbol of his own (Make my own from it…, doc 10 §2.7): Done saves it and the part names it.
    BusSymbol(BusDrawing),
}

/// The part whose bus symbol of his own is drawn.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct BusDrawing {
    /// The part's number.
    pub part: String,
    /// The part as its sheet read when the drawing opened: To do names a socket of its network ports the drawing lacks.
    pub ports: Box<schema::Part>,
}

/// The piece of the open part a symbol is drawn for.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PieceDrawing {
    /// Its row in the part's Drawn as table.
    pub index: usize,
    /// The piece in words: what it is and its pins ("Coil, rectangular (pins A1, A2)").
    pub piece: String,
    /// The part's number.
    pub part: String,
    /// The piece row's actual pin names (`A1`, `A2`, etc.) for previewing designations without mutating `draft.function`.
    pub pins: Vec<String>,
}

/// The page a new symbol is drawn for.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PageDrawing {
    /// The page.
    pub page: Uuid,
    /// Its folio ("102").
    pub folio: String,
    /// The page in words ("102 Control 24 V DC").
    pub words: String,
    /// Its connection grid, nanometres per step as `(num, den)`.
    pub grid: (u64, u64),
    /// The placed symbol a drawing like it is for (Draw a symbol like this one…), which Save exchanges: its representation and
    /// its device's tag.
    pub exchange: Option<(Uuid, String)>,
}

impl SymbolEditor {
    /// The strip over the drawing: what is drawn and for what; `None` for a symbol of his own.
    pub fn strip(&self) -> Option<String> {
        if let Some(b) = &self.device_box {
            return Some(strings::format(key!("parts-strip-box"), &[&b.title()]));
        }
        match &self.purpose {
            Drawing::Symbol => None,
            Drawing::Page(p) => {
                let errand = match &p.exchange {
                    Some((_, tag)) => strings::format(key!("parts-strip-symbol-like"), &[tag, &p.words]),
                    None => strings::format(key!("parts-strip-symbol-page"), &[&p.words]),
                };
                // A drawing whose connection grid is no longer the page's says so before it is saved, naming both
                // grids as the status bar does.
                let (num, den) = (self.draft.symbol.grid.num(), self.draft.symbol.grid.den());
                if (num, den) == p.grid {
                    return Some(errand);
                }
                let words = |(n, d): (u64, u64)| {
                    crate::status::grid_words(
                        i64::try_from(n).unwrap_or(0),
                        i64::try_from(d).unwrap_or(1),
                        strings::LengthOf::Library,
                    )
                };
                let other = strings::format(
                    key!("parts-strip-other-grid"),
                    &[&words((num, den)), &p.folio, &words(p.grid)],
                );
                Some(format!("{errand} {other}"))
            }
            Drawing::Piece(p) => Some(strings::format(
                key!("parts-strip-symbol-piece"),
                &[&p.piece, &p.part],
            )),
            Drawing::BusSymbol(b) => Some(strings::format(key!("parts-strip-bus-symbol"), &[&b.part])),
        }
    }

    /// The way back's label: Back without it from a page, To the part from a piece, else Back.
    pub fn back_label(&self) -> &'static str {
        if self.device_box.is_some() {
            return strings::text(key!("parts-to-the-part"));
        }
        match &self.purpose {
            Drawing::Page(_) => strings::text(key!("symbol-back-without-it")),
            Drawing::Piece(_) | Drawing::BusSymbol(_) => strings::text(key!("parts-to-the-part")),
            Drawing::Symbol => strings::text(key!("parts-back")),
        }
    }

    /// The next step's label: Save and place on the page, Save and use for the symbol, Done for a piece, else Save.
    pub fn save_label(&self) -> String {
        if self.device_box.is_some() {
            return strings::text(key!("parts-done")).to_owned();
        }
        match &self.purpose {
            Drawing::Page(PageDrawing {
                exchange: Some((_, tag)),
                ..
            }) => strings::format(key!("parts-save-use"), &[tag]),
            Drawing::Page(p) => strings::format(key!("parts-save-place"), &[&p.folio]),
            Drawing::Piece(_) | Drawing::BusSymbol(_) => strings::text(key!("parts-done")).to_owned(),
            Drawing::Symbol => strings::text(key!("parts-save")).to_owned(),
        }
    }

    /// Why the symbol in hand cannot be saved now, in words: it is not his (Make my own from it), or the first thing
    /// To do lists, which Save says above the drawing.
    pub fn save_refusal(&self) -> Option<super::Why> {
        if let Some(locked) = &self.locked {
            return Some(locked.clone());
        }
        self.outline().todo.into_iter().next().map(|t| t.text)
    }
}
