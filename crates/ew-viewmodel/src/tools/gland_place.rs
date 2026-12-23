// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The glands of cables dragged from Unplaced devices over a panel page ([`GlandPlaceTool`], armed by
//! `tool.place_glands {cables}` while the row hovers the canvas, as a device's row arms the layout place tool): the
//! outline of each gland's nut, in the row `layout.glands_place` lays, floats under the pointer until the drop, where
//! the host places them as the action does ([`HostStep::GlandsPlace`]). Where the first gland stands is the tool
//! options card's, as for every thing placed on a face ([`Tool::place_card`]): its Centre X and Y, typed there to place
//! it by keys (doc 12-3d §12.7 item 5).

use super::{
    Button, CanvasEvent, Hint, HostStep, Overlay, OverlayItem, Style, Token, Tool, ToolCx, ToolOutput,
};

/// Where glands dropped at `at` (the surface frame) go (doc 12 §3.9): a single gland at the end of a row placed already
/// (`snap`), else on the layout grid measured from the face's datum, so that the drill reads whole millimetres. The one
/// rule of the outline that floats, of its drop and of `layout.glands_place` at a sheet point.
pub fn drop_at(
    panel: &ew_api::output::PanelTables,
    snap: Option<&ew_api::output::GlandSnap>,
    grid: i128,
    at: (i128, i128),
) -> (i128, i128) {
    snap.and_then(|s| s.snap(at)).unwrap_or_else(|| {
        let (x, y) = panel.measured(at);
        panel.from_measured((super::layout::round_to(x, grid), super::layout::round_to(y, grid)))
    })
}

/// The corners of a nut's outline: a hexagon.
const CORNERS: usize = 6;

/// The tool that floats the glands of cables over a panel page and places them on release.
#[derive(Clone, Debug)]
pub struct GlandPlaceTool {
    /// The cables, as the dragged row names them (`id:<ID>`, separated by commas).
    cables: String,
    /// Their glands in their row: each nut's centre along the surface's first axis from the first's, and its room
    /// across its corners, surface nm (`Session::gland_row`).
    row: Vec<(i128, i128)>,
    /// What a single gland snaps to (`Session::gland_snap_of`): its outline stands where its drop puts it.
    snap: Option<ew_api::output::GlandSnap>,
    /// The last pointer or cursor point, sheet nm.
    last: Option<(i64, i64)>,
    /// The glands as the card names them: their cables' tags.
    label: String,
    /// Where the first gland's centre stands, from the face's datum, as the card shows it.
    place: Option<super::layout::Place>,
    /// The place came as typed (a move with Shift, as a measure typed on the card sends it): placed there, unsnapped.
    typed: bool,
    /// The glands float by keys (Place next, the arrows, a measure typed on the card), not under a held pointer: the
    /// hint says that Enter places them.
    by_keys: bool,
}

impl GlandPlaceTool {
    /// The tool armed with the glands of `cables` laid as `row`, a single gland snapping by `snap`, named `label` on the
    /// card.
    pub fn new(
        cables: String,
        row: Vec<(i128, i128)>,
        snap: Option<ew_api::output::GlandSnap>,
        label: String,
    ) -> GlandPlaceTool {
        GlandPlaceTool {
            cables,
            row,
            snap,
            last: None,
            label,
            place: None,
            typed: false,
            by_keys: false,
        }
    }

    /// The outline of the glands with the first centred where its drop puts it ([`drop_at`]; `typed`: at `at` itself,
    /// sheet nm, unsnapped): each nut a dashed hexagon in the ghost's colour.
    fn track(&mut self, at: (i64, i64), typed: bool, cx: &ToolCx<'_>) -> ToolOutput {
        self.last = Some(at);
        self.typed = typed;
        let Some(panel) = cx.page.panel.as_deref() else {
            return ToolOutput::None;
        };
        let at = super::layout::surface_of_sheet(cx, panel, at);
        let (u, v) = if typed {
            at
        } else {
            drop_at(panel, self.snap.as_ref(), cx.layout.grid(), at)
        };
        // A typed place is the measure as typed: the way through the sheet's nanometres is undone to 0.01 mm.
        let (x, y) = panel.measured((u, v));
        let typed_mm = |n: i128| {
            if typed {
                (n + 5_000).div_euclid(10_000) * 10_000
            } else {
                n
            }
        };
        self.place = Some(super::layout::Place::Face((typed_mm(x), typed_mm(y))));
        let items = self
            .row
            .iter()
            .map(|(du, nut)| {
                let (cu, r) = (u + du, (nut / 2) as f64);
                let points = (0..=CORNERS)
                    .map(|k| {
                        let a = std::f64::consts::TAU * (k % CORNERS) as f64 / CORNERS as f64;
                        let p = (
                            cu + (r * a.cos()).round() as i128,
                            v + (r * a.sin()).round() as i128,
                        );
                        super::layout::sheet_of_surface(cx, panel, p)
                    })
                    .collect();
                OverlayItem::Polyline {
                    points,
                    style: Style::dashed(Token::Ghost),
                }
            })
            .collect();
        ToolOutput::Transient(Overlay::new(items))
    }
}

impl Tool for GlandPlaceTool {
    fn name(&self) -> &'static str {
        "gland_place"
    }

    fn state(&self) -> &'static str {
        match self.last {
            None => "armed",
            Some(_) => "placing",
        }
    }

    fn on_event(&mut self, ev: &CanvasEvent, cx: &ToolCx<'_>) -> ToolOutput {
        if cx.page.panel.is_none() {
            return match ev {
                CanvasEvent::Press { .. } | CanvasEvent::Activate => {
                    ToolOutput::Refused(crate::key!("reason-no-panel-page"))
                }
                _ => ToolOutput::None,
            };
        }
        match ev {
            // A drag's moves keep the drag's words; a place sent as typed (Place next, a measure on the card) is by keys.
            CanvasEvent::PointerMove { at, mods } => {
                self.by_keys |= mods.shift;
                self.track(*at, mods.shift, cx)
            }
            CanvasEvent::CursorMove { at } => {
                self.by_keys = true;
                self.track(*at, false, cx)
            }
            CanvasEvent::Press {
                at,
                button: Button::Primary,
                ..
            } => {
                self.by_keys = false;
                self.track(*at, false, cx)
            }
            CanvasEvent::Release {
                at,
                button: Button::Primary,
                ..
            } => ToolOutput::Host(HostStep::GlandsPlace {
                cables: self.cables.clone(),
                at: *at,
                measured: None,
            }),
            CanvasEvent::Activate => match self.last {
                Some(at) => ToolOutput::Host(HostStep::GlandsPlace {
                    cables: self.cables.clone(),
                    at,
                    measured: match &self.place {
                        Some(super::layout::Place::Face(m)) if self.typed => Some(*m),
                        _ => None,
                    },
                }),
                None => ToolOutput::None,
            },
            _ => ToolOutput::None,
        }
    }

    // The drop ends the drag that armed it.
    fn gives_way_after_step(&self) -> bool {
        true
    }

    fn place_card(&self) -> Option<(&str, &super::layout::Place)> {
        Some((&self.label, self.place.as_ref()?))
    }

    fn status_hint(&self) -> Hint {
        if self.by_keys {
            Hint::new(
                crate::key!("hint-gland-place-keys"),
                &[super::ENTER, super::ESCAPE],
            )
        } else {
            Hint::new(crate::key!("hint-gland-place"), &[super::ESCAPE])
        }
    }
}
