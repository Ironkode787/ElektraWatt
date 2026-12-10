// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The macro tool (FR-MAC-006): a macro chosen in the Macros navigator floats at the snapped grid point
//! under the pointer or the grid cursor, as the paste tool floats a fragment (its ghost is the macro's whole extent,
//! its symbols' bodies and texts as `MacroThumbnail::extent` reads them, and the label "Insert `<name>`"). The ghost
//! stands inside the frame's drawing area with its whole extent, moved in by whole grid steps by the one rule of what a
//! tool puts down (`area::fit_on_page`); a macro larger than the area is refused with both sizes in words and the tool
//! stays armed.
//!
//! State `floating` (not sticky). `PointerMove` or `CursorMove` → `Transient`; `Press` or `Activate` → the host step
//! [`HostStep::MacroPlace`] (`ToolOutput::Host`), which is no command: the host composes `macro.insert` there
//! (`Session::insert_macro`, which reads the libraries) and opens its card with the conflicts, and Apply on the card
//! commits it. `Escape` answers nothing, so the Escape chain ends the tool. The tool reads no `Session`.

use super::{Anchor, Button, CanvasEvent, HostStep, Overlay, OverlayItem, Tool, ToolCx, ToolOutput, rect_of};
use crate::key;
use crate::strings;

/// The macro tool.
pub struct MacroTool {
    /// The Macros navigator's row key of the macro.
    key: String,
    /// The macro's name, for the label.
    name: String,
    /// The ghost about the anchor, `[x0, y0, x1, y1]` in nm.
    extent: Option<[i64; 4]>,
    /// The snapped anchor: (sheet nm, page nm), `None` before the first pointer or cursor move.
    at: Option<((i64, i64), (i64, i64))>,
}

impl MacroTool {
    /// A tool floating the macro of row `key`.
    pub fn new(key: String, name: String, extent: Option<[i64; 4]>) -> MacroTool {
        MacroTool {
            key,
            name,
            extent,
            at: None,
        }
    }

    fn moved(&mut self, at: (i64, i64), cx: &ToolCx<'_>) -> ToolOutput {
        let s = cx.snapper.snap_grid(at);
        let page = self.fit(s.page_nm, cx).unwrap_or(s.page_nm);
        self.at = Some((cx.snapper.page_to_sheet(page), page));
        ToolOutput::Transient(self.overlay(cx))
    }

    /// The anchor `page` (page nm) moved so that the macro's extent stands inside the page's drawing area, else the
    /// refusal of a macro larger than the area.
    fn fit(&self, page: (i64, i64), cx: &ToolCx<'_>) -> Result<(i64, i64), ToolOutput> {
        match self.extent {
            Some(g) => super::area::fit_on_page(cx.page, page, &[(g[0], g[1]), (g[2], g[3])]),
            None => Ok(page),
        }
    }

    /// The ghost rectangle at the anchor and the label.
    fn overlay(&self, cx: &ToolCx<'_>) -> Overlay {
        let Some((sheet, page)) = self.at else {
            return Overlay::default();
        };
        let rects = self
            .extent
            .iter()
            .map(|g| {
                let a = cx
                    .snapper
                    .page_to_sheet((page.0.saturating_add(g[0]), page.1.saturating_add(g[1])));
                let b = cx
                    .snapper
                    .page_to_sheet((page.0.saturating_add(g[2]), page.1.saturating_add(g[3])));
                rect_of(a, b)
            })
            .collect();
        Overlay::new(vec![
            OverlayItem::Ghost {
                rects,
                offset: (0, 0),
            },
            OverlayItem::Label {
                at: sheet,
                text: strings::format(key!("label-macro"), &[&self.name]),
                anchor: Anchor::Beside,
            },
        ])
    }

    /// The host step at the anchor, or the refusal of a macro larger than the drawing area; `None` before the first
    /// move.
    fn place(&self, cx: &ToolCx<'_>) -> Option<ToolOutput> {
        let (_, at) = self.at?;
        if let Err(refused) = self.fit(at, cx) {
            return Some(refused);
        }
        Some(ToolOutput::Host(HostStep::MacroPlace {
            key: self.key.clone(),
            at,
        }))
    }
}

impl Tool for MacroTool {
    fn name(&self) -> &'static str {
        "macro"
    }

    fn state(&self) -> &'static str {
        "floating"
    }

    fn on_event(&mut self, ev: &CanvasEvent, cx: &ToolCx<'_>) -> ToolOutput {
        match ev {
            CanvasEvent::PointerMove { at, .. } | CanvasEvent::CursorMove { at } => self.moved(*at, cx),
            CanvasEvent::Press {
                at,
                button: Button::Primary,
                ..
            } => {
                let _ = self.moved(*at, cx);
                self.place(cx).unwrap_or(ToolOutput::None)
            }
            CanvasEvent::Activate => self.place(cx).unwrap_or(ToolOutput::None),
            _ => ToolOutput::None,
        }
    }

    // Its click opens the macro's card, which places it: the tool's work is done.
    fn gives_way_after_step(&self) -> bool {
        true
    }

    fn status_hint(&self) -> super::Hint {
        super::Hint::new(key!("hint-macro"), &[super::ENTER, super::ESCAPE])
    }

    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
}
