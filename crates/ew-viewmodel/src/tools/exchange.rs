// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The change-symbol tool (`exchange`; FR-SYM-022): one selected representation shown with another
//! symbol, committed with `rep.exchange_symbol`.
//!
//! State `armed`. The overlay is the new shape's outline at the representation's position and orientation with a
//! `cp` marker per CP it draws and a dashed rectangle around each function CP that would become unmapped, known at
//! once from the current and the new symbol's shapes by the command's own rule (`ew_api::output::exchange_map`:
//! by index for the same FnDef, else by designation), so the ghost names them before the dwell. `Dwell`
//! previews, `Activate` or a press commits `rep.exchange_symbol {rep, symbol}`, `Escape` answers `None` (the host
//! returns to Select).

use crate::key;
use std::sync::Arc;

use ew_api::commands::ExchangeSymbol;
use ew_api::geometry::orient_point;
use ew_api::output::{Id, SymbolShape, exchange_map};
use ew_dl::EntityRef;
use ew_units::{Nm, Pt2, Rect};
use serde_json::Value;

use super::{
    Button, CanvasEvent, Ghost, MarkerKind, Overlay, OverlayItem, Style, Token, Tool, ToolCx, ToolOutput,
};

/// Half the side of the dashed rectangle around an unmapped CP, sheet nm.
const UNMAPPED_HALF_NM: i64 = 1_000_000;

/// One function CP the representation draws now: index, designation, sheet point.
#[derive(Clone, Debug)]
struct DrawnCp {
    idx: u16,
    designation: String,
    at: (i64, i64),
}

/// The change-symbol tool.
#[derive(Clone, Debug)]
pub struct ExchangeTool {
    rep: EntityRef,
    shape: Arc<SymbolShape>,
    /// The symbol's name as the picker shows it.
    name: String,
    /// The outline and markers of the new shape, sheet nm.
    base: Vec<OverlayItem>,
    /// The function CPs the representation draws now (its first function's).
    drawn: Vec<DrawnCp>,
    /// The function CP indices left unmapped (`exchange_map`).
    unmapped: Vec<u16>,
    /// The library documents the exchange embeds (`rep.exchange_symbol`'s `copies`); the host sends only those
    /// the project lacks.
    copies: Vec<Value>,
}

impl ExchangeTool {
    /// The tool for representation `rep` of the page of `cx`, which draws the symbol of shape `current` (`None` when
    /// its shape is unknown: no CP is marked), and the new symbol's `shape`.
    pub fn new(
        rep: EntityRef,
        shape: Arc<SymbolShape>,
        current: Option<&SymbolShape>,
        cx: &ToolCx<'_>,
    ) -> ExchangeTool {
        let tables = &cx.page.tables;
        let row = tables.reps.iter().find(|r| r.id == rep.0);
        let mut base = Vec::new();
        let mut drawn = Vec::new();
        if let Some(r) = row {
            base.push(OverlayItem::Paths {
                paths: shape.outline.clone().into(),
                transform: (r.orient, r.pos),
            });
            for cp in &shape.cps {
                let o = orient_point(r.orient, cp.at);
                base.push(OverlayItem::Marker {
                    at: cx.snapper.page_to_sheet((r.pos.0 + o.0, r.pos.1 + o.1)),
                    kind: MarkerKind::Cp,
                });
            }
            if let Some(f) = r.functions.first() {
                drawn = tables
                    .cps
                    .iter()
                    .filter(|c| c.rep == r.id && c.function == *f)
                    .map(|c| DrawnCp {
                        idx: c.idx,
                        designation: c
                            .label
                            .rsplit_once(':')
                            .map_or(c.label.as_str(), |(_, d)| d)
                            .to_owned(),
                        at: cx.snapper.page_to_sheet(c.at),
                    })
                    .collect();
            }
        }
        let unmapped = current.map_or_else(Vec::new, |c| exchange_map(c, &shape).unmapped);
        ExchangeTool {
            rep,
            shape,
            name: String::new(),
            base,
            drawn,
            unmapped,
            copies: Vec::new(),
        }
    }

    /// The tool with the symbol's name as the picker shows it.
    pub fn with_name(mut self, name: String) -> ExchangeTool {
        self.name = name;
        self
    }

    /// The tool with the library documents its exchange embeds (`rep.exchange_symbol`'s `copies`).
    pub fn with_copies(mut self, copies: Vec<Value>) -> ExchangeTool {
        self.copies = copies;
        self
    }

    /// The overlay (see the module documentation).
    pub fn overlay(&self) -> Overlay {
        let mut items = self.base.clone();
        for c in self.drawn.iter().filter(|c| self.unmapped.contains(&c.idx)) {
            let s = c.at;
            items.push(OverlayItem::Rect {
                r: Rect::from_points(
                    Pt2::new(Nm(s.0 - UNMAPPED_HALF_NM), Nm(s.1 - UNMAPPED_HALF_NM)),
                    Pt2::new(Nm(s.0 + UNMAPPED_HALF_NM), Nm(s.1 + UNMAPPED_HALF_NM)),
                ),
                style: Style::dashed(Token::Ghost),
            });
        }
        Overlay::new(items)
    }

    fn command(&self) -> Box<ExchangeSymbol> {
        Box::new(ExchangeSymbol {
            rep: Id::from_uuid(self.rep.0),
            symbol: Id::from_uuid(self.shape.copy),
            copies: self.copies.clone(),
        })
    }
}

impl Tool for ExchangeTool {
    fn name(&self) -> &'static str {
        "exchange"
    }

    fn reads_selection(&self) -> bool {
        true
    }

    fn state(&self) -> &'static str {
        "armed"
    }

    fn on_event(&mut self, ev: &CanvasEvent, _cx: &ToolCx<'_>) -> ToolOutput {
        match ev {
            CanvasEvent::PointerMove { .. } | CanvasEvent::CursorMove { .. } => {
                ToolOutput::Transient(self.overlay())
            }
            CanvasEvent::Dwell { ms } if *ms >= super::PREVIEW_DWELL_MS => {
                ToolOutput::Preview(self.command())
            }
            CanvasEvent::Activate
            | CanvasEvent::Press {
                button: Button::Primary,
                ..
            } => ToolOutput::Commit(self.command()),
            _ => ToolOutput::None,
        }
    }

    fn status_hint(&self) -> super::Hint {
        super::Hint::new(key!("hint-exchange"), &[super::ENTER, super::ESCAPE])
    }

    fn ghost(&self) -> Option<Ghost> {
        Some(Ghost::Exchange {
            symbol: self.shape.key.clone(),
            name: self.name.clone(),
            unmapped: self
                .drawn
                .iter()
                .filter(|c| self.unmapped.contains(&c.idx))
                .map(|c| c.designation.clone())
                .collect(),
        })
    }
}
