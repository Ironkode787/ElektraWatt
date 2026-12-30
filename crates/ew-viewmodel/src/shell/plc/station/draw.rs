// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A station drawn on pages from its view: Draw on a page… (the boxes of the station and its cards laid out on a
//! schematic page, `plc.draw_station`; by default each card on a page of its own), the To do list's next step
//! (`plc.rack_next`), Place here on a PLC part (`plc.module_place`), and Put a station on this page
//! (`bus.put_station`).
//!
//! The box layout (`station_boxes`) takes the page's free place, its drawing area's right and foot from
//! `Session::station_draw_params` and lays the boxes out here, in the view-model.
//!
//! Not here: what the view shows is in `shell/plc/station.rs`; the rack's edits in `station/rack.rs`.

use std::collections::BTreeSet;

use ew_api::AnyCommand;
use ew_api::commands::{
    Command as _, DrawStation, MoveReps, PasteFragment, PlaceBlackBox, PlaceSymbol, StationBox,
};
use ew_api::output::{Id, Uuid};
use serde_json::{Map, Value, json};

use crate::area::StationTab;
use crate::clipboard::Cut;
use crate::key;
use crate::notifications::{Note, Offer};
use crate::shell::card_pages::{ShareDraw, folio_run, laid_box};
use crate::shell::creation::PUT_STATION;
use crate::shell::forms::text_param;
use crate::shell::plc::State;
use crate::shell::steps::StepMark;
use crate::shell::whole::Area;
use crate::shell::whole::run_handler;
use crate::shell::{Mode, Outcome, failed, string_param};
use crate::strings;
use crate::strings::Key;
use crate::tools::PortsOf;
use crate::tools::black_box::SharePage;
use ew_api::commands::FaceCard;

/// The pages after its first of a card that a station's drawing lays out on a page (`station_boxes`): each with its
/// boxes at the places of the card's boxes on that page, which `Whole::continue_card` draws on pages of their own.
pub(super) struct CardRest {
    /// The card.
    device: Uuid,
    /// Its pages after the first.
    pages: Vec<SharePage>,
}

impl Area<State> {
    /// The one selected box when it is a PLC card drawn in the older form: channel pins on both its upper and
    /// its lower edge. With it its device, its station, and its part's black-box pins by kind ([`Session::card_pins`]);
    /// else why not.
    ///
    /// [`Session::card_pins`]: ew_api::Session::card_pins
    pub(crate) fn older_card(
        &self,
    ) -> Result<(ew_api::output::TableRep, Uuid, Uuid, ew_api::output::CardPins), Key<'static>> {
        use ew_api::geometry::Dir;
        let (rep, device, station, pins) = self.card_box(key!("reason-not-older-card"))?;
        let channel = |i: u16| pins.inputs.contains(&i) || pins.outputs.contains(&i);
        let b = rep.black_box.as_ref().ok_or(key!("reason-not-older-card"))?;
        let edge = |d: Dir| b.cps.iter().any(|(i, _, dir)| channel(*i) && *dir == d);
        if !(edge(Dir::Up) && edge(Dir::Down)) {
            return Err(key!("reason-not-older-card"));
        }
        Ok((rep, device, station, pins))
    }

    /// The one selected box when it is a box of a PLC card, in any form: its representation, its device, its station
    /// and its part's black-box pins by kind ([`Session::card_pins`], channel pins among them); else `not`.
    ///
    /// [`Session::card_pins`]: ew_api::Session::card_pins
    pub(crate) fn card_box(
        &self,
        not: Key<'static>,
    ) -> Result<(ew_api::output::TableRep, Uuid, Uuid, ew_api::output::CardPins), Key<'static>> {
        let c = self.canvas().ok_or(not)?;
        let rep = match self.selection().items.as_slice() {
            [one] => c.page().tables.reps.iter().find(|r| r.id == one.0),
            _ => None,
        }
        .ok_or(not)?;
        let b = rep.black_box.as_ref().ok_or(not)?;
        let device = rep.device.ok_or(not)?;
        let session = self.project_session().ok_or(not)?;
        let station = session.plc_station_of(device).ok_or(not)?;
        // The pins the old box draws, each with its designation as the page prints it (`-104A1:3`).
        let cps: Vec<(u16, String)> = b
            .cps
            .iter()
            .filter_map(|(i, _, _)| {
                let cp = c
                    .page()
                    .tables
                    .cps
                    .iter()
                    .find(|x| x.rep == rep.id && x.idx == *i)?;
                let designation = cp.label.split_once(':').map_or("", |(_, d)| d);
                Some((*i, designation.to_owned()))
            })
            .collect();
        let pins = session.card_pins(device, &cps);
        if pins.inputs.is_empty() && pins.outputs.is_empty() {
            return Err(not);
        }
        Ok((rep.clone(), device, station, pins))
    }

    /// `plc.card_redraw` (doc 10 §3.6): the selected card of the older form drawn again in one row in its
    /// place, in one undo step: one `plc.draw_station` of the card's boxes as Draw on a page lays a card out
    /// (`part_box::card_box`), its inputs in a box where the old box stood and its outputs in a box a gap under that,
    /// replacing the old box; a row wider than the drawing area from the old box's left edge to its right is split
    /// into boxes of as many pins as fit (`part_box::card_share`), each a gap under the one before, so that
    /// every pin stays on the page with its wire. The device, its channels and every connection stay; a toast says that
    /// Arrange and route draws the wires to the new pins.
    pub(crate) fn act_card_redraw(&mut self) -> Outcome {
        let (rep, device, station, pins) = match self.older_card() {
            Ok(card) => card,
            Err(why) => return Outcome::refused(why),
        };
        let (Some(page_grid), Some(page)) = (
            self.canvas().map(|c| c.page().tables.grid),
            self.page_rows().get(self.page_index()).map(|r| r.id),
        ) else {
            return Outcome::refused(key!("reason-no-page"));
        };
        let Some(draw) = self
            .project_session()
            .and_then(|s| s.station_draw_params(station, page))
        else {
            return Outcome::refused(key!("reason-rack-no-frame"));
        };
        let grid = crate::tools::wire::PageGridMap::new(page_grid);
        let right = draw.right;
        let room = grid.index(right).saturating_sub(grid.index(rep.pos.0));
        // As the Place tool lays a card's boxes: each a gap under the one before.
        let Some(column) = crate::tools::black_box::card_column(&pins.boxes(room), page_grid, rep.pos) else {
            return Outcome::refused(key!("reason-not-older-card"));
        };
        let boxes: Vec<StationBox> = column.into_iter().map(|laid| laid_box(device, laid).0).collect();
        let out = self.run_commit(&DrawStation {
            station: Id::from_uuid(station),
            page: Id::from_uuid(page),
            symbol: Id::from_uuid(draw.symbol),
            boxes,
            copies: draw.copies,
            replace: vec![Id::from_uuid(rep.id)],
        });
        if out == Outcome::Done {
            // The new box is selected in the old one's place.
            let new: Vec<String> = self.canvas().map_or_else(Vec::new, |c| {
                c.page()
                    .tables
                    .reps
                    .iter()
                    .filter(|r| r.device == Some(device) && r.black_box.is_some())
                    .map(|r| format!("id:{}", r.id))
                    .collect()
            });
            let _ = self.dispatch("select.set", &json!({ "refs": new }));
            let tag = self
                .project_session()
                .and_then(|s| s.device_tag(device))
                .unwrap_or_default();
            self.notify(strings::format(key!("toast-card-redrawn"), &[&tag]), true);
        }
        out
    }

    /// `plc.card_terminals_face` (doc 10 §3.6): the terminals wired to the selected card's channels take the
    /// wire to the card on their pin that faces it (`terminal.face_card`), in one undo step; a toast says that Arrange
    /// and route draws the wires.
    pub(crate) fn act_card_terminals_face(&mut self) -> Outcome {
        let device = match self.card_box(key!("reason-not-card-box")) {
            Ok((_, device, ..)) => device,
            Err(why) => return Outcome::refused(why),
        };
        let out = self.run_commit(&FaceCard {
            card: Some(Id::from_uuid(device)),
            strip: None,
        });
        if out == Outcome::Done {
            let tag = self
                .project_session()
                .and_then(|s| s.device_tag(device))
                .unwrap_or_default();
            self.notify(strings::format(key!("toast-card-terminals-faced"), &[&tag]), true);
        }
        out
    }

    /// How many pages after their first the devices `devices` of `station` (all it draws: `None`) take, drawn on a page
    /// like `like` (its drawing area and grid), as [`Self::station_boxes`] cuts them (doc 10 §3.6): for each card, the
    /// pages of the pins no electrical page draws yet after its first; none for a device that is no card or whose own
    /// box fits. The pages a drawing needs are found free before anything is made ([`Whole::card_folios`]).
    fn further_card_pages(&mut self, station: Uuid, like: Uuid, devices: Option<&[Uuid]>) -> usize {
        // The pins of each part's black-box entry and the part's device box, from the catalogue.
        type Entry = (Uuid, Vec<(u16, String)>, Option<ew_api::part_box::PartBox>);
        let entries: Vec<Entry> = match self.catalogue() {
            Some(cat) => (cat.parts.iter())
                .filter_map(|r| {
                    let f = r.functions.iter().find(|f| f.black_box)?;
                    Some((r.copy, f.cps.clone(), f.layout.clone()))
                })
                .collect(),
            None => return 0,
        };
        let folio = self
            .page_rows()
            .iter()
            .find(|r| r.id == like)
            .map(|r| r.folio.clone());
        let Some(session) = self.project_session() else {
            return 0;
        };
        let Some(draw) = session.station_draw_params(station, like) else {
            return 0;
        };
        let Some(g) = folio.and_then(|f| session.page_grid(&f)) else {
            return 0;
        };
        let grid = crate::tools::wire::PageGridMap::new((g.num_nm, g.den));
        let room = grid.index(draw.right) - grid.index(grid.coord(grid.index(draw.at.0)));
        (draw.devices.iter())
            .filter(|d| devices.is_none_or(|k| k.contains(&d.device)))
            .map(|d| {
                let Some((_, cps, layout)) = entries.iter().find(|(copy, ..)| *copy == d.part).cloned()
                else {
                    return 0;
                };
                let cps: Vec<(u16, String)> = cps.into_iter().filter(|(i, _)| !d.drawn.contains(i)).collect();
                let pins = session.card_pins(d.device, &cps);
                if let Some(layout) = layout {
                    let indices: Vec<u16> = cps.iter().map(|c| c.0).collect();
                    let s = ew_api::part_box::steps(&indices, &[], Some(&layout), grid.step().max(1));
                    if s.w <= room || !pins.is_card() {
                        return 0;
                    }
                }
                pins.pages(room).len().saturating_sub(1)
            })
            .sum()
    }

    /// `plc.draw_station`'s parameters for `station` on `page` (`Session::station_draw_params`): each device not drawn
    /// yet, and the rest of a card drawn in part, as boxes. A card, a device whose part's pin map gives its channels
    /// pins, is drawn as docs/design/06a-drafting.md §7.5 says (`ew_api::part_box::card_box`): its inputs in one row on
    /// the upper edge of a box at the foot of the drawing area, its outputs on the lower edge of a box at its head, its
    /// other pins down the left side of the first; a row wider than the drawing area is cut into shares of as many pins
    /// as fit, at most eight (`part_box::card_share`), and this page takes the first share of each row: the shares after
    /// it are each card's [`CardRest`], at the places of its boxes here, for pages of their own (doc 10 §3.6). A device
    /// whose part lays out its device box (doc 07 §2.5) is one box as it lays it out, placed as a card, where that box
    /// fits the drawing area's width; a card's that does not is drawn in shares as a card. Any other device is a box
    /// 39.7 × 31.75 mm (wider where its pins need it, so that their upright texts fit on one line), with its part's
    /// connection points laid out as the black box tool lays them (`tools::black_box::layout`); these stand in slot
    /// order beside each other from the next free place, a new row under the first where the next would pass the drawing
    /// area's right; one that would pass its foot takes the first clear place inside it from the head, after the cards.
    /// Each card's box then takes the first place that keeps a gap from what the page draws and what is
    /// drawn now: a card of inputs as near the foot as there is room, beside the boxes drawn now that are no card where
    /// its line has room, not under them, a card of outputs as near the head, each line from the left; a card that finds
    /// no room is named under `left` and waits for another page. A device whose part has no
    /// black-box entry is left out. With `keep` only those devices are laid out (a page of their own). `None` without the
    /// page shown, its frame or the catalogue.
    fn station_boxes(
        &mut self,
        station: Uuid,
        page: Uuid,
        keep: Option<&[Uuid]>,
    ) -> Option<(DrawStation, Vec<Uuid>, Vec<CardRest>)> {
        use ew_api::part_box::BoxSteps;
        const SIZE: (i64, i64, i64) = (39_687_500, 31_750_000, 7_937_500);
        /// One box to lay out: a box of a device that is no card, by its pins, or a card's.
        enum Piece {
            Plain(Vec<(u16, String)>),
            Card(BoxSteps),
        }
        let mut draw = self.project_session()?.station_draw_params(station, page)?;
        if let Some(keep) = keep {
            draw.devices.retain(|d| keep.contains(&d.device));
        }
        let page_grid = self.canvas()?.page().tables.grid;
        let grid = crate::tools::wire::PageGridMap::new(page_grid);
        // What the page draws already, and the highest line a card stands on: two gaps under the frame's head.
        let taken: Vec<[i64; 4]> = self
            .canvas()?
            .page()
            .tables
            .reps
            .iter()
            .map(|r| {
                // A drawn box by its outline, a symbol by its body.
                r.black_box.as_ref().map_or(r.body, |b| {
                    b.outline
                        .iter()
                        .fold([i64::MAX, i64::MAX, i64::MIN, i64::MIN], |a, p| {
                            [a[0].min(p.0), a[1].min(p.1), a[2].max(p.0), a[3].max(p.1)]
                        })
                })
            })
            .collect();
        let head_line = crate::tools::area::drawing_area(self.canvas()?.page())?[1] + 2 * SIZE.2;
        let grid_x = |k: i64| grid.coord(k);
        // The pins of each device's black-box entry and the part's device box, from the catalogue.
        type Entry = (Uuid, Vec<(u16, String)>, Option<ew_api::part_box::PartBox>);
        let entries: Vec<Entry> = {
            let cat = self.catalogue()?;
            cat.parts
                .iter()
                .filter_map(|r| {
                    let f = r.functions.iter().find(|f| f.black_box)?;
                    Some((r.copy, f.cps.clone(), f.layout.clone()))
                })
                .collect()
        };
        let session = self.project_session()?;
        let snap = |v: i64| grid.coord(grid.index(v));
        let (x0, y0, right) = (snap(draw.at.0), snap(draw.at.1), draw.right);
        let foot = draw.foot;
        let room = grid.index(right) - grid.index(x0);
        // The boxes in slot order, each with its device and whether it stands at the foot.
        let mut pieces: Vec<(Uuid, Piece, bool)> = Vec::new();
        // Each card's pages after its first (doc 10 §3.6).
        let mut later: Vec<(Uuid, Vec<Vec<BoxSteps>>)> = Vec::new();
        let up = |s: &BoxSteps| s.pins.iter().any(|p| p.1 == ew_api::part_box::Dir4::Up);
        for d in &draw.devices {
            let device = d.device;
            let Some((_, entry, layout)) = entries.iter().find(|(copy, ..)| *copy == d.part) else {
                continue;
            };
            let cps: Vec<(u16, String)> = entry
                .iter()
                .filter(|(i, _)| !d.drawn.contains(i))
                .cloned()
                .collect();
            let pins = session.card_pins(d.device, &cps);
            // A part whose device box is laid out is drawn as it lays it out, one box, where it fits the drawing area's
            // width; a card's that does not is drawn in shares as any card.
            if let Some(layout) = layout {
                let indices: Vec<u16> = cps.iter().map(|c| c.0).collect();
                let s = ew_api::part_box::steps(&indices, &[], Some(layout), grid.step().max(1));
                if s.w <= room || !pins.is_card() {
                    pieces.push((device, Piece::Card(s), false));
                    continue;
                }
            }
            if !pins.is_card() {
                pieces.push((device, Piece::Plain(cps), false));
                continue;
            }
            // The card's first page here: the first share of each row; its pages after it go on pages of their own.
            let mut pages = pins.pages(room).into_iter();
            for steps in pages.next().unwrap_or_default() {
                let at_foot = up(&steps);
                pieces.push((device, Piece::Card(steps), at_foot));
            }
            let rest: Vec<Vec<BoxSteps>> = pages.collect();
            if !rest.is_empty() {
                later.push((device, rest));
            }
        }
        let card_at =
            |steps: &BoxSteps, at: (i64, i64)| crate::tools::black_box::card_on_grid(steps, page_grid, at);
        let mut boxes: Vec<(usize, StationBox)> = Vec::new();
        let mut rects: Vec<[i64; 4]> = Vec::new();
        // The boxes that are no card, in a row from the next free place: (x, y, the lowest edge so far).
        let mut flow = (x0, y0, y0);
        let head = |flow: &mut (i64, i64, i64),
                    i: usize,
                    device: Uuid,
                    piece: &Piece,
                    boxes: &mut Vec<(usize, StationBox)>,
                    rects: &mut Vec<[i64; 4]>| {
            let width = match piece {
                Piece::Plain(_) => SIZE.0,
                Piece::Card(s) => grid.coord(grid.index(flow.0) + s.w) - flow.0,
            };
            if flow.0 > x0 && flow.0 + width > right {
                (flow.0, flow.1) = (x0, snap(flow.2 + 2 * SIZE.2));
            }
            let (x, y) = (flow.0, flow.1);
            let laid = match piece {
                Piece::Plain(cps) => crate::tools::black_box::layout(
                    grid,
                    (x, y),
                    (snap(x + SIZE.0), snap(y + SIZE.1)),
                    cps,
                    &[],
                ),
                Piece::Card(s) => card_at(s, (x, y)),
            };
            if let Some(laid) = laid {
                let (placed, rect) = laid_box(device, laid);
                boxes.push((i, placed));
                rects.push(rect);
                flow.2 = flow.2.max(rect[3]);
                flow.0 = snap(rect[2] + SIZE.2);
            }
        };
        // A box that is no card and would pass the drawing area's foot under what the page draws already (a station's
        // CPU drawn on a page of its cards) waits for the first clear place inside the area, below.
        let mut over: Vec<usize> = Vec::new();
        for (i, (device, piece, _)) in pieces.iter().enumerate() {
            if matches!(piece, Piece::Plain(_)) {
                let (before, count) = (flow, boxes.len());
                head(&mut flow, i, *device, piece, &mut boxes, &mut rects);
                if boxes.len() > count && rects.last().is_some_and(|r| r[3] > foot) {
                    boxes.pop();
                    rects.pop();
                    flow = before;
                    over.push(i);
                }
            }
        }
        // The first place of a card's box `s` that keeps a gap from what the page draws and what is drawn now: a card of
        // inputs (`up`) with its lower edge on the grid line at the foot, else one line higher; a card of outputs with its
        // upper edge on the line two gaps under the frame's head, else one line lower; each line from the left.
        // One gap beside a box, two over and under it, where its texts stand.
        let clear = |r: [i64; 4], drawn: &[[i64; 4]]| {
            !taken.iter().chain(drawn).any(|t| {
                t[0] - SIZE.2 < r[2]
                    && r[0] < t[2] + SIZE.2
                    && t[1] - 2 * SIZE.2 < r[3]
                    && r[1] < t[3] + 2 * SIZE.2
            })
        };
        // A card of inputs stands beside the boxes that are no card (the controller's), one gap off, where its line has
        // room, not under them: the supply wires from the head then cross none of its channels.
        let heads = rects.clone();
        let find = |s: &BoxSteps, up: bool, drawn: &[[i64; 4]]| -> Option<(i64, i64)> {
            let (lo, hi) = (grid.index(head_line), grid.index(foot));
            let lines: Vec<i64> = if up {
                (lo + s.h..=hi).rev().map(|k| k - s.h).collect()
            } else {
                (lo..=hi - s.h).collect()
            };
            let (first, last) = (grid.index(x0), grid.index(right) - s.w);
            let beside =
                |r: [i64; 4]| !up || !heads.iter().any(|h| h[0] - SIZE.2 < r[2] && r[0] < h[2] + SIZE.2);
            lines.into_iter().find_map(|k| {
                let (t, b) = (grid.coord(k), grid.coord(k + s.h));
                let at = |x: i64| [x, t, grid.coord(grid.index(x) + s.w), b];
                let free = || (first..=last).map(grid_x).filter(|x| clear(at(*x), drawn));
                free()
                    .find(|x| beside(at(*x)))
                    .or_else(|| free().next())
                    .map(|x| (x, t))
            })
        };
        let mut left: Vec<Uuid> = Vec::new();
        // Where each card's box of each row stands: its pages after this one put their shares there.
        let mut anchors: Vec<(Uuid, bool, (i64, i64))> = Vec::new();
        for (i, (device, piece, up)) in pieces.iter().enumerate() {
            let Piece::Card(s) = piece else { continue };
            match find(s, *up, &rects).and_then(|at| card_at(s, at)) {
                Some(laid) => {
                    anchors.push((*device, *up, laid.0));
                    let (placed, rect) = laid_box(*device, laid);
                    boxes.push((i, placed));
                    rects.push(rect);
                }
                // No room on the page: the card waits for another page, which the person chooses.
                None => {
                    if !left.iter().any(|d| d == device) {
                        left.push(*device);
                    }
                }
            }
        }
        // Each box that waited takes the first place that keeps a gap from what the page draws and what is drawn now,
        // from the line two gaps under the frame's head, each line from the left, as a card of outputs does; else it
        // waits for another page.
        // The wires the page draws, which such a box keeps off as well (a CPU standing across the 0 V line).
        let wires: Vec<[(i64, i64); 2]> = self
            .canvas()
            .map(|c| {
                c.page()
                    .tables
                    .connections
                    .iter()
                    .flat_map(|w| w.polyline.windows(2).map(|s| [s[0], s[1]]))
                    .collect()
            })
            .unwrap_or_default();
        let crosses = |r: [i64; 4]| {
            wires.iter().any(|[a, b]| {
                a.0.min(b.0) <= r[2] && r[0] <= a.0.max(b.0) && a.1.min(b.1) <= r[3] && r[1] <= a.1.max(b.1)
            })
        };
        for i in over {
            let (device, Piece::Plain(cps), _) = &pieces[i] else {
                continue;
            };
            let lay = |x: i64, y: i64| {
                crate::tools::black_box::layout(grid, (x, y), (snap(x + SIZE.0), snap(y + SIZE.1)), cps, &[])
            };
            let mut placed = None;
            'lines: for k in grid.index(head_line)..=grid.index(foot) {
                for c in grid.index(x0)..=grid.index(right) {
                    let Some(laid) = lay(grid_x(c), grid.coord(k)) else {
                        continue;
                    };
                    let (candidate, rect) = laid_box(*device, laid);
                    if rect[3] > foot {
                        break 'lines;
                    }
                    if rect[2] <= right && clear(rect, &rects) && !crosses(rect) {
                        placed = Some((candidate, rect));
                        break 'lines;
                    }
                }
            }
            match placed {
                Some((station_box, rect)) => {
                    boxes.push((i, station_box));
                    rects.push(rect);
                }
                None => {
                    if !left.iter().any(|d| d == device) {
                        left.push(*device);
                    }
                }
            }
        }
        boxes.sort_by_key(|b| b.0);
        let command = DrawStation {
            station: Id::from_uuid(draw.station),
            page: Id::from_uuid(draw.page),
            symbol: Id::from_uuid(draw.symbol),
            boxes: boxes.into_iter().map(|b| b.1).collect(),
            copies: draw.copies,
            replace: Vec::new(),
        };
        // The pages after the first of each card drawn here, each share where its row's box stands on this page.
        let rests = later
            .into_iter()
            .filter(|(device, _)| !left.contains(device))
            .map(|(device, pages)| CardRest {
                device,
                pages: pages
                    .into_iter()
                    .map(|page| {
                        page.into_iter()
                            .filter_map(|s| {
                                let row = up(&s);
                                let at = anchors.iter().find(|a| a.0 == device && a.1 == row)?.2;
                                Some((s, at))
                            })
                            .collect()
                    })
                    .collect(),
            })
            .collect();
        Some((command, left, rests))
    }

    /// Draws devices of `station` not drawn yet on a schematic page with one `plc.draw_station`: all of them (`only`
    /// absent: Draw on a page…), or the one device `only` (a card's Draw on a page…), each bound to its channels as a
    /// box drawn by hand is (normaliser N3). The page is `folio` of `p` (`new`: a new page, asking nothing), else the
    /// page the view was opened from; the page is shown with what was drawn. A refusal brings the view back and
    /// stays in it.
    pub(super) fn draw_from_rack(
        &mut self,
        station: Uuid,
        only: Option<Uuid>,
        p: &Map<String, Value>,
    ) -> Outcome {
        let cursor = self.station_tab().and_then(|t| t.cursor);
        let mut made_new = false;
        // Pages a drawing on a new page needs, found free before it is made: the page and its cards' further shares.
        let mut planned: Vec<String> = Vec::new();
        let folio = match string_param(p, "folio") {
            Ok(Some("new")) => {
                let shown = (self.page_rows().get(self.page_index()))
                    .filter(|r| r.kind.is_schematic())
                    .map(|r| r.id);
                let only_one = only.map(|m| vec![m]);
                let further = shown.map_or(0, |like| {
                    self.further_card_pages(station, like, only_one.as_deref())
                });
                let tag = (self.project_session())
                    .and_then(|s| s.device_tag(only.unwrap_or(station)))
                    .unwrap_or_default();
                planned = match self.card_folios(None, 1 + further, &tag) {
                    Ok(folios) => folios,
                    Err(why) => return self.rack_refuse(cursor, why),
                };
                let folio = planned.remove(0);
                let title = strings::text(key!("rack-draw-page-title"));
                let mut new_page = json!({ "folio": folio, "type": "multi_line", "title": title });
                if let Some(at) = self.station_page_key(station) {
                    new_page["at"] = Value::String(at);
                }
                let made = self.dispatch("page.new", &new_page);
                if made != Outcome::Done {
                    return made;
                }
                made_new = true;
                folio
            }
            Ok(Some(f)) if self.schematic_pages().iter().any(|(x, _)| x == f) => f.to_owned(),
            Ok(Some(f)) => return failed(key!("reason-rack-not-schematic-page"), &[f]),
            Ok(None) => {
                let shown = self
                    .page_rows()
                    .get(self.page_index())
                    .filter(|r| r.kind.is_schematic())
                    .map(|r| r.folio.clone());
                match shown {
                    Some(folio) => folio,
                    None => {
                        return self
                            .rack_refuse(cursor, strings::text(key!("reason-rack-draw-page")).to_owned());
                    }
                }
            }
            Err(e) => return e,
        };
        let opened = self.dispatch("page.goto", &json!({ "folio": folio }));
        if opened != Outcome::Done {
            return opened;
        }
        // Back in the station's view, where a refusal is said.
        let back = |s: &mut Self, why: String| {
            let _ = s.open_station(StationTab {
                station: Some(station),
                ..StationTab::default()
            });
            s.rack_refuse(cursor, why)
        };
        let page = self.page_rows().get(self.page_index()).map(|r| r.id);
        let Some((page, (mut command, left, mut rests))) =
            page.and_then(|page| Some((page, self.station_boxes(station, page, None)?)))
        else {
            return back(self, strings::text(key!("reason-rack-no-frame")).to_owned());
        };
        rests.retain(|r| only.is_none_or(|m| m == r.device));
        // The cards that find no room on the page, by their tags (`station_boxes`).
        let mut left: Vec<String> = left
            .into_iter()
            .filter(|d| only.is_none_or(|m| m == *d))
            .filter_map(|d| self.project_session()?.device_tag(d))
            .collect();
        left.dedup();
        if let Some(module) = only {
            command.boxes.retain(|b| b.device.as_uuid() == module);
        }
        let folio = self
            .page_rows()
            .get(self.page_index())
            .map(|r| r.folio.clone())
            .unwrap_or_default();
        let no_room = strings::format(key!("rack-card-no-room"), &[&left.join(", "), &folio]);
        if command.boxes.is_empty() && !left.is_empty() {
            return back(self, no_room);
        }
        let retag = match AnyCommand::of(&command) {
            Ok(any) => self.redrawn_tags(&any),
            Err(e) => return back(self, crate::shell::tools::command_error_message(&e, &Value::Null)),
        };
        // The pages the cards' further shares take after this one, found free before anything is drawn; a refusal names
        // what is drawn, the station or the one card, as every path of a station does.
        if !made_new && !rests.is_empty() {
            let need = rests.iter().map(|r| r.pages.len()).sum();
            let tag = (self.project_session())
                .and_then(|s| s.device_tag(only.unwrap_or(station)))
                .unwrap_or_default();
            planned = match self.card_folios(Some(page), need, &tag) {
                Ok(folios) => folios,
                Err(why) => return back(self, why),
            };
        }
        let mut next = 0;
        let (start, mark) = (self.revision(), self.step_mark());
        let out = self.run_commit(&command);
        match out {
            Outcome::Done => {
                // A card wider than the page goes on: each share after the first on a page of its own, made after this
                // page (doc 10 §3.6), in the same undo step; this page is shown again.
                let mut said = Vec::new();
                let tags = self.retagged_words(DrawStation::NAME, &retag);
                let mut after = page;
                let continued = !rests.is_empty();
                // A page made for the drawing goes into its undo step: one Undo takes it with the card's pages.
                if continued && made_new {
                    self.fold_since(&mark);
                }
                for rest in rests {
                    let left = planned.get(next..).unwrap_or_default();
                    match self.continue_card(
                        rest.device,
                        &ShareDraw::Station(station),
                        after,
                        (&rest.pages, left),
                    ) {
                        Ok((made, last)) => {
                            after = last;
                            next += made.len();
                            let mut on = vec![folio.clone()];
                            on.extend(made);
                            said.push(self.card_drawn_on(rest.device, &on));
                        }
                        Err(why) => {
                            self.take_back_since(start);
                            return back(self, why);
                        }
                    }
                }
                // On a page made for the drawing, each card stands clear of the frame with what it draws, its shares all
                // drawn.
                let mut cards: Vec<Uuid> = (command.boxes.iter())
                    .map(|b| b.device.as_uuid())
                    .filter(|d| *d != station)
                    .collect();
                cards.dedup();
                if made_new && let Err(why) = self.keep_cards_inside(std::slice::from_ref(&folio), &cards) {
                    self.take_back_since(start);
                    return back(self, why);
                }
                let _ = self.dispatch("page.goto", &json!({ "folio": folio }));
                // One toast says it all: a newer toast would hide an older one.
                if !left.is_empty() {
                    said.push(no_room);
                }
                if !said.is_empty() || tags.is_some() {
                    let rack = self.rack_offer(station);
                    let offers = if continued {
                        [self.undo_offer(), rack]
                    } else {
                        [rack, None]
                    };
                    self.drawn_toast(said, tags, offers);
                }
                Outcome::Done
            }
            Outcome::Failed { message } => back(self, message),
            Outcome::Refused { reason: reason_key } => back(self, strings::render(&reason_key)),
        }
    }

    /// The one toast after a station's boxes were drawn, offering `offers`: the sentences `said`, then the tags the
    /// drawing changed, `tags`, which the toast leaves to the notifications' list where there is more to say, so that
    /// the pages each card stands on are read whole within its lines.
    fn drawn_toast(&mut self, said: Vec<String>, tags: Option<String>, offers: [Option<Offer>; 2]) {
        let brief = said.join(" ");
        let mut note = Note::of("edit", said.into_iter().chain(tags).collect());
        if !brief.is_empty() {
            note = note.briefly(brief);
        }
        self.notes.push(note.offering(offers));
    }

    /// The Pages row key (`p:<page>`) of the page the head of `station` is drawn on, which a page made for its cards
    /// from the rack is made after: it takes that page's location (doc 03 §8.2). `None` for a head drawn nowhere.
    fn station_page_key(&self, station: Uuid) -> Option<String> {
        let folio = self.rack_view(station)?.head.page?;
        self.page_rows()
            .iter()
            .find(|r| r.folio == folio)
            .map(|r| format!("p:{}", r.id))
    }

    /// Draw on a page's default (doc 10 §2.3): the devices of `station` that no electrical page draws, each module on a
    /// new page of its own in slot order, the station's head on the first, each page laid out as Draw on a page lays
    /// out one (`station_boxes`) and drawn with one `plc.draw_station`, all in one undo step. The pages are made in the
    /// station's section: after the schematic page its head stands on, else after the schematic page the view was
    /// opened from, else where New page puts a wiring page; each after the one before, titled from its card (`PLC
    /// 8 DI`, the head's page from its first card). A card wider than its page goes on: each share after its first on a
    /// page of its own after it (`Whole::continue_card`, doc 10 §3.6), and every page of such a card is titled by its
    /// share's channels (`PLC 32 DI I2.0–I2.7`). With `only` (Draw the rest on pages of their own), the rest of that
    /// card, drawn in part, on new pages after the last page that draws it, by the same rule. The first page is shown,
    /// and a toast names the pages. A refusal takes back what was made and is said in the view.
    pub(super) fn draw_own_pages(&mut self, station: Uuid, only: Option<Uuid>) -> Outcome {
        let cursor = self.station_tab().and_then(|t| t.cursor);
        let back = |s: &mut Self, why: String| {
            let _ = s.open_station(StationTab {
                station: Some(station),
                ..StationTab::default()
            });
            s.rack_refuse(cursor, why)
        };
        let Some(view) = self.rack_view(station) else {
            return back(self, strings::text(key!("reason-rack-closed")).to_owned());
        };
        let off = self
            .project_session()
            .map(|s| s.off_electrical_pages(station))
            .unwrap_or_default();
        // The pages: the head with the first module, then each module, in slot order, each with its title.
        let title = |r: Option<&ew_api::output::RackRow>| match r.map(|r| {
            if r.gives.is_empty() {
                r.part_number.clone()
            } else {
                r.gives.clone()
            }
        }) {
            Some(words) if !words.is_empty() => strings::format(key!("rack-card-page-title"), &[&words]),
            _ => strings::text(key!("rack-draw-page-title")).to_owned(),
        };
        let head: Vec<Uuid> = off
            .iter()
            .copied()
            .filter(|d| *d == station && only.is_none())
            .collect();
        let modules: Vec<&ew_api::output::RackRow> = view
            .rows
            .iter()
            .filter(|r| match only {
                Some(card) => r.module == Some(card),
                None => r.module.is_some_and(|m| m != station && off.contains(&m)),
            })
            .collect();
        let mut pages: Vec<(Vec<Uuid>, String)> = Vec::new();
        for (i, row) in modules.iter().enumerate() {
            let mut devices = if i == 0 { head.clone() } else { Vec::new() };
            devices.extend(row.module);
            pages.push((devices, title(Some(row))));
        }
        if pages.is_empty() && !head.is_empty() {
            pages.push((head, title(None)));
        }
        if pages.is_empty() {
            return back(self, strings::text(key!("reason-rack-drawn")).to_owned());
        }
        // The page the first one follows: the head's schematic page, else the schematic page the view was opened from;
        // the rest of a card after the last page that draws it.
        let schematic = |s: &Self, folio: Option<&String>| {
            s.page_rows()
                .iter()
                .find(|r| Some(&r.folio) == folio && r.kind.is_schematic())
                .map(|r| r.id)
        };
        let shown = self.page_rows().get(self.page_index()).map(|r| r.folio.clone());
        let after = match only {
            Some(card) => self.last_page_of(card),
            None => schematic(self, view.head.page.as_ref()).or_else(|| schematic(self, shown.as_ref())),
        };
        // Every page the drawing makes, its cards' further shares counted, is found free before anything is made.
        let like = after.or_else(|| schematic(self, shown.as_ref()));
        let devices: Vec<Uuid> = pages.iter().flat_map(|(d, _)| d.iter().copied()).collect();
        let further = like.map_or(0, |like| self.further_card_pages(station, like, Some(&devices)));
        // A refusal names what is drawn, the station or the one card, as Draw on a page does.
        let tag = (self.project_session())
            .and_then(|s| s.device_tag(only.unwrap_or(station)))
            .unwrap_or_default();
        let folios = match self.card_folios(after, pages.len() + further, &tag) {
            Ok(folios) => folios,
            Err(why) => return back(self, why),
        };
        let mut next = 0;
        let start = self.revision();
        // Every step after the first goes into the first one's undo step.
        let fold = |s: &mut Self, before: Option<u64>, mark: &StepMark| {
            if before != start {
                s.fold_since(mark);
            }
        };
        let mut made: Vec<String> = Vec::new();
        let mut retag: Vec<(Uuid, String)> = Vec::new();
        // Each card's page takes the location of its station's page (doc 03 §8.2).
        let station_page = self.station_page_key(station);
        // The cards that went on onto pages of their own, each with the pages it stands on.
        let mut cards: Vec<(Uuid, Vec<String>)> = Vec::new();
        for (devices, title) in pages {
            let folio = folios.get(next).cloned().unwrap_or_default();
            next += 1;
            let rev = self.revision();
            let mut new_page = json!({ "folio": folio, "type": "multi_line", "title": title });
            if let Some(at) = &station_page {
                new_page["at"] = Value::String(at.clone());
            }
            let mark = self.step_mark();
            let page_made = self.dispatch("page.new", &new_page);
            fold(self, rev, &mark);
            let opened = match page_made {
                Outcome::Done => self.dispatch("page.goto", &json!({ "folio": folio })),
                other => other,
            };
            let (rev, mark) = (self.revision(), self.step_mark());
            let page = self.page_rows().get(self.page_index()).map(|r| r.id);
            let mut rests = Vec::new();
            let mut here: Vec<StationBox> = Vec::new();
            let mut drawn = match (
                opened,
                page.and_then(|p| self.station_boxes(station, p, Some(&devices))),
            ) {
                (Outcome::Done, Some((command, left, more))) => {
                    if left.is_empty() {
                        if let Ok(any) = AnyCommand::of(&command) {
                            retag.extend(self.redrawn_tags(&any));
                        }
                        rests = more;
                        here.clone_from(&command.boxes);
                        self.run_commit(&command)
                    } else {
                        Outcome::Failed {
                            message: strings::format(key!("rack-card-no-room"), &[&title, &folio]),
                        }
                    }
                }
                (Outcome::Done, None) => Outcome::Failed {
                    message: strings::text(key!("reason-rack-no-frame")).to_owned(),
                },
                (other, _) => other,
            };
            fold(self, rev, &mark);
            made.push(folio.clone());
            // A card wider than the page: this page titled by its first share's channels, the shares after it each on
            // a page of its own after this one; the rest of a card always by the channels it draws.
            let card = devices.iter().copied().find(|d| *d != station || only.is_some());
            if let (Outcome::Done, Some(page), Some(card)) = (&drawn, page, card)
                && (only.is_some() || !rests.is_empty())
            {
                let continued = rests.into_iter().find(|r| r.device == card);
                let pins: Vec<u16> = (here.iter())
                    .filter(|b| b.device.as_uuid() == card)
                    .flat_map(|b| b.box_.cps.iter().map(|c| c.idx))
                    .collect();
                let mut on = vec![folio.clone()];
                let went = self
                    .title_card_page(page, card, &pins)
                    .and_then(|()| match &continued {
                        Some(rest) => {
                            let left = folios.get(next..).unwrap_or_default();
                            self.continue_card(card, &ShareDraw::Station(station), page, (&rest.pages, left))
                        }
                        None => Ok((Vec::new(), page)),
                    });
                match went {
                    Ok((more, _)) => {
                        next += more.len();
                        on.extend(more.iter().cloned());
                        made.extend(more);
                        cards.push((card, on));
                    }
                    Err(why) => drawn = Outcome::Failed { message: why },
                }
            }
            // Each card on this page, made for it, stands clear of the frame with what it draws, its shares all drawn.
            let on_page: Vec<Uuid> = devices.iter().copied().filter(|d| *d != station).collect();
            if drawn == Outcome::Done
                && let Err(why) = self.keep_cards_inside(std::slice::from_ref(&folio), &on_page)
            {
                drawn = Outcome::Failed { message: why };
            }
            if drawn != Outcome::Done {
                // What was made goes back with it, silently: the refusal is said in the view.
                self.take_back_since(start);
                let why = match drawn {
                    Outcome::Failed { message } => message,
                    Outcome::Refused { reason } => strings::render(&reason),
                    Outcome::Done => String::new(),
                };
                return back(self, why);
            }
        }
        let _ = self.dispatch("page.goto", &json!({ "folio": made[0] }));
        // One toast: the pages made, each card that goes on over pages of its own by its pages, the tags the drawing
        // changed, with Undo.
        let tags = self.retagged_words(DrawStation::NAME, &retag);
        let mut said = match only {
            Some(_) => Vec::new(),
            None => vec![strings::format(
                key!("toast-rack-own-pages"),
                &[&folio_run(&made)],
            )],
        };
        said.extend(cards.iter().map(|(card, on)| self.card_drawn_on(*card, on)));
        let undo = self.undo_offer();
        self.drawn_toast(said, tags, [undo, None]);
        Outcome::Done
    }

    /// The last page in page order that draws `device` on an electrical page: where the rest of a card drawn in part
    /// goes on after.
    fn last_page_of(&self, device: Uuid) -> Option<Uuid> {
        let on: Vec<Uuid> = self
            .project_session()?
            .electrical_drawings(device)
            .into_iter()
            .map(|(_, page)| page)
            .collect();
        self.page_rows()
            .iter()
            .rev()
            .find(|r| on.contains(&r.id))
            .map(|r| r.id)
    }

    /// `plc.rack_next {step, folio?}`: what is left to do for the station on show, from its To do list, on the page
    /// `folio` names or a new one (`new`): `draw` draws the station and its cards that no electrical page draws yet on a
    /// schematic page ([`Self::draw_from_rack`]); `fluid` draws a valve terminal on a fluid page, without `folio`
    /// as `fluid.draw_terminal` chooses its page; `bus` opens a bus-topology page, without `folio` the only one or a
    /// new one, and puts the station's interfaces not drawn there on the pointer; `overview` makes a valve terminal's
    /// overview pages (`fluid.generate_overview`, previewed).
    pub(crate) fn act_plc_rack_next(&mut self, p: &Map<String, Value>) -> Outcome {
        let station = or_return!(self.rack_station());
        let cursor = self.station_tab().and_then(|t| t.cursor);
        match string_param(p, "step") {
            // A valve terminal on a fluid page: drawn as its positions there, on the fluid page named (`new`: a
            // new one), else the nearest one, else on one made then. A failure is said under the rack.
            Ok(Some("fluid")) => {
                let opened = match string_param(p, "folio") {
                    Ok(Some("new")) => match self.new_fluid_page() {
                        folio if folio.is_empty() => failed(key!("reason-fluid-page-not-made"), &[]),
                        folio => self.dispatch("page.goto", &json!({ "folio": folio })),
                    },
                    Ok(Some(f)) if self.fluid_pages().iter().any(|(x, _)| x == f) => {
                        self.dispatch("page.goto", &json!({ "folio": f }))
                    }
                    Ok(Some(_)) => return failed(key!("error-bad-param"), &["folio"]),
                    Ok(None) => Outcome::Done,
                    Err(e) => return e,
                };
                let out = match opened {
                    Outcome::Done => {
                        self.dispatch("fluid.draw_terminal", &json!({ "terminal": station.to_string() }))
                    }
                    other => other,
                };
                let why = match out {
                    Outcome::Done => return Outcome::Done,
                    Outcome::Failed { message } => message,
                    Outcome::Refused { reason: reason_key } => strings::render(&reason_key),
                };
                if self.station_tab().is_none() {
                    let _ = self.open_station(StationTab {
                        station: Some(station),
                        ..StationTab::default()
                    });
                }
                self.rack_refuse(cursor, why)
            }
            // The station and its cards not drawn yet, each card on a page of its own and the head on the first, one
            // undo step; a page named takes them all, in a row in slot order.
            Ok(Some("draw")) if matches!(string_param(p, "folio"), Ok(None)) => {
                self.draw_own_pages(station, None)
            }
            Ok(Some("draw")) => self.draw_from_rack(station, None, p),
            Ok(Some("overview")) => run_handler!(
                self,
                "fluid.generate_overview",
                &Map::from_iter([("station".to_owned(), Value::String(station.to_string()))])
            ),
            Ok(Some("bus")) => {
                // The bus page named, else the only one; with none one is made, asking nothing; with several the
                // window asks which (the button ended in "make one with New page first").
                // A station whose part has no bus interface cannot stand on a bus page: said in the view.
                let (tag, bus) = self.project_session().map_or((String::new(), false), |s| {
                    (
                        s.device_tag(station).unwrap_or_default(),
                        s.has_bus_interfaces(station),
                    )
                });
                if !bus {
                    return self.rack_refuse(cursor, strings::format(key!("rack-no-bus-interface"), &[&tag]));
                }
                let pages = self.bus_pages();
                let new = |s: &mut Self| {
                    let folio = s.free_folio("bus_topology");
                    let title = strings::text(key!("rack-bus-page-title"));
                    let made = s.dispatch(
                        "page.new",
                        &json!({ "folio": folio, "type": "bus_topology", "title": title }),
                    );
                    (made == Outcome::Done).then_some(folio)
                };
                let folio = match string_param(p, "folio") {
                    Ok(Some(f)) if pages.iter().any(|(x, _)| x == f) => Some(f.to_owned()),
                    Ok(Some("new")) => new(self),
                    Ok(Some(_)) => return failed(key!("error-bad-param"), &["folio"]),
                    Err(e) => return e,
                    Ok(None) => match pages.as_slice() {
                        [(only, _)] => Some(only.clone()),
                        [] => new(self),
                        _ => {
                            return self.rack_refuse(
                                cursor,
                                strings::text(key!("reason-rack-which-bus-page")).to_owned(),
                            );
                        }
                    },
                };
                let Some(folio) = folio else {
                    return self
                        .rack_refuse(cursor, strings::text(key!("reason-rack-no-bus-page")).to_owned());
                };
                // The station with its bus symbol, every interface of it (doc 10 §2.7).
                let interfaces = self
                    .project_session()
                    .map(|s| s.undrawn_interfaces(station, &folio))
                    .unwrap_or_default();
                if interfaces.is_empty() {
                    return self
                        .rack_refuse(cursor, strings::format(key!("rack-bus-drawn"), &[&tag, &folio]));
                }
                let opened = self.dispatch("page.goto", &json!({ "folio": folio }));
                if opened != Outcome::Done {
                    return opened;
                }
                self.put_station_here(station)
            }
            Ok(_) => failed(key!("error-bad-param"), &["step"]),
            Err(e) => e,
        }
    }

    /// `plc.card_rest {card?}` (Draw the rest on pages of their own, doc 10 §3.6): the channels of `card` (absent, the
    /// card under the station view's cursor), a card drawn in part, that no page draws (a share whose box or page was
    /// deleted, the outputs of a card placed by hand), on new pages after the last page that draws it
    /// ([`Self::draw_own_pages`] of the card), in one undo step. Refused in words for a card every page draws whole, and
    /// without `card` where no station view's cursor names one (the sentence says where a card offers it).
    pub(crate) fn act_plc_card_rest(&mut self, p: &Map<String, Value>) -> Outcome {
        let card = match p.get("card") {
            Some(_) => or_return!(self.record_param(p, "card")),
            None => match self.station_device() {
                Some(device) => device,
                None => return Outcome::refused(key!("reason-card-rest-no-card")),
            },
        };
        match self.card_rest_station(card) {
            Some(station) => self.draw_own_pages(station, Some(card)),
            None => Outcome::refused(key!("reason-card-rest-none")),
        }
    }

    /// The station of `card` when it is a card that electrical pages draw in part, whose rest `plc.card_rest` draws.
    pub(crate) fn card_rest_station(&self, card: Uuid) -> Option<Uuid> {
        let session = self.project_session()?;
        let station = session.plc_station_of(card)?;
        session
            .cards_drawn_in_part(station)
            .contains(&card)
            .then_some(station)
    }

    /// Place here on PLC part `device`: the side of it the page on show takes and no page of that kind
    /// draws yet, `draw` (its box on an electrical page), `bus` (its bus ports on a bus page) or `fluid` (a valve
    /// terminal's positions on a fluid page); else, for a side not drawn yet, why not in words: the page to open.
    /// `None` when every side of it is drawn, or for a device that is no PLC station's.
    pub fn place_here(&self, device: Uuid) -> Option<Result<&'static str, Key<'static>>> {
        let session = self.project_session()?;
        let station = session.plc_station_of(device)?;
        let electrical = session.off_electrical_pages(station).contains(&device);
        let bus = device == station
            && session.has_bus_interfaces(station)
            && !self
                .bus_pages()
                .iter()
                .any(|(folio, _)| session.undrawn_interfaces(station, folio).is_empty());
        let fluid = device == station
            && session
                .undrawn_fluid_terminals()
                .iter()
                .any(|(t, _)| *t == station);
        let kind = self.page_rows().get(self.page_index()).map(|r| &r.kind);
        Some(match kind {
            Some(k) if k.is_schematic() && electrical => Ok("draw"),
            Some(ew_api::PageType::BusTopology) if bus => Ok("bus"),
            Some(ew_api::PageType::Fluid) if fluid => Ok("fluid"),
            _ if electrical => Err(key!("reason-place-electrical")),
            _ if bus => Err(key!("reason-place-bus")),
            _ if fluid => Err(key!("reason-place-fluid")),
            _ => return None,
        })
    }

    /// Whether `station`'s bus side (its bus ports) stands on no bus page yet.
    pub(crate) fn bus_side_undrawn(&self, station: Uuid) -> bool {
        self.project_session().is_some_and(|session| {
            session.has_bus_interfaces(station)
                && !self
                    .bus_pages()
                    .iter()
                    .any(|(folio, _)| session.undrawn_interfaces(station, folio).is_empty())
        })
    }

    /// `plc.module_place {device?}`: Place here on a PLC part (`device`; absent, the device under the
    /// station view's cursor) that the page on show takes ([`Self::place_here`]): its box on the pointer on an
    /// electrical page, as after choosing it in the device browser; its bus ports on a bus page; a valve terminal's
    /// positions on a fluid page. From the station view the page the view stands on is shown first. Refused in words
    /// where that page does not take it.
    pub(crate) fn act_plc_module_place(&mut self, p: &Map<String, Value>) -> Outcome {
        let device = match p.get("device") {
            Some(_) => or_return!(self.record_param(p, "device")),
            None => match self.station_device() {
                Some(device) => device,
                None => return Outcome::refused(key!("reason-rack-no-module")),
            },
        };
        let step = match self.place_here(device) {
            Some(Ok(step)) => step,
            Some(Err(reason)) => return Outcome::refused(reason),
            None => return Outcome::refused(key!("reason-place-drawn")),
        };
        if self.station_tab().is_some() {
            let folio = self.station_page_folio().unwrap_or_default().to_owned();
            let shown = self.dispatch("page.goto", &json!({ "folio": folio }));
            if shown != Outcome::Done {
                return shown;
            }
        }
        match step {
            "bus" => self.put_station_here(device),
            "fluid" => run_handler!(
                self,
                "fluid.draw_terminal",
                &Map::from_iter([("terminal".to_owned(), Value::String(device.to_string()))])
            ),
            _ => self.arm_station_box(device),
        }
    }

    /// The box of PLC part `device` on the pointer on the electrical page shown, as its part's black-box entry lays
    /// its pins (the station view's Draw on a page… lays it out the same way); one click draws it with
    /// `plc.draw_station`, which makes its functions when it has none.
    fn arm_station_box(&mut self, device: Uuid) -> Outcome {
        let page = self.page_rows().get(self.page_index()).map(|r| r.id);
        let session = &or_return!(crate::shell::gated(&self.project)).session;
        let (Some(station), Some(part), Some(page)) =
            (session.plc_station_of(device), session.device_part(device), page)
        else {
            return Outcome::refused(key!("reason-place-no-box"));
        };
        let label = session.device_tag(device).unwrap_or_default();
        let Some(params) = session.station_draw_params(station, page) else {
            return Outcome::refused(key!("reason-rack-no-frame"));
        };
        let Some(cat) = self.catalogue() else {
            return Outcome::refused(key!("reason-no-catalogue"));
        };
        let entry = cat
            .parts
            .iter()
            .find(|r| r.copy == part)
            .and_then(|r| r.functions.iter().find(|f| f.black_box))
            .map(|f| (f.cps.clone(), f.layout.clone()));
        let Some((cps, layout)) = entry else {
            return Outcome::refused(key!("reason-place-no-box"));
        };
        let (symbol, copies) = (params.symbol.to_string(), params.copies);
        // A card is laid out as Draw on a page lays it (doc 10 §3.6).
        let card = self.project_session().map(|s| s.card_pins(device, &cps));
        let across = self
            .project_session()
            .map_or(0, |s| s.box_names_across(&cps, &[]));
        let target = crate::tools::black_box::BoxTarget::Station {
            station: station.to_string(),
            device: device.to_string(),
            label,
            cps,
            layout,
            card,
        };
        self.tools.picker = None;
        // Placed as a device, as Place and Insert device place a part: one click.
        self.activate_tool(Box::new(
            crate::tools::black_box::BlackBoxTool::new(symbol, target)
                .with_copies(copies)
                .with_drawn_as_box(true)
                .with_names_across(across),
        ));
        Outcome::Done
    }

    /// The devices that the box placement `command` draws again, each with its tag now: a station's or a card's box
    /// (`plc.draw_station`), an existing function drawn as a box or by a symbol (`existing_function`) or a new function
    /// of a device's (`join_device`), what a paste lands or what a move onto another page takes. Empty for any other
    /// command.
    pub(in crate::shell) fn redrawn_tags(&self, command: &AnyCommand) -> Vec<(Uuid, String)> {
        let Some(session) = self.project_session() else {
            return Vec::new();
        };
        let placed = match (command.parse::<PlaceBlackBox>(), command.parse::<PlaceSymbol>()) {
            (Ok(Some(black)), _) => Some(black.target),
            (_, Ok(Some(symbol))) => Some(symbol.target),
            _ => None,
        };
        let devices: Vec<Uuid> = if let Ok(Some(station)) = command.parse::<DrawStation>() {
            station.boxes.iter().map(|b| b.device.as_uuid()).collect()
        } else if let Some(target) = placed {
            match target {
                ew_api::commands::PlaceTarget::ExistingFunction { function } => {
                    let q = session.query();
                    q.functions()
                        .get(function)
                        .and_then(|f| f.device)
                        .map(|d| d.as_uuid())
                        .into_iter()
                        .collect()
                }
                ew_api::commands::PlaceTarget::JoinDevice { device, .. } => vec![device.as_uuid()],
                _ => Vec::new(),
            }
        } else if let Ok(Some(paste)) = command.parse::<PasteFragment>() {
            return self.pasted_tags(&paste.fragment.records);
        } else if let Ok(Some(moved)) = command.parse::<MoveReps>() {
            // A move onto another page, a cut's paste: the devices it moves, and the strips of the terminals among them.
            let q = session.query();
            let reps = moved.reps.iter().filter(|_| moved.page.is_some());
            let devices: BTreeSet<Uuid> = reps
                .filter_map(|r| q.reps().get(*r))
                .flat_map(|r| r.functions.iter())
                .filter_map(|f| q.functions().get(*f).and_then(|f| f.device))
                .map(|d| {
                    let terminal = q.devices().get(d).and_then(|d| d.aspects.terminal.as_ref());
                    terminal.map_or(d.as_uuid(), |t| t.strip.as_uuid())
                })
                .collect();
            devices.into_iter().collect()
        } else {
            Vec::new()
        };
        devices
            .into_iter()
            .filter_map(|d| Some((d, session.device_tag(d)?)))
            .collect()
    }

    /// The devices of the fragment `records` the project holds, each with its tag now, but a terminal, whose tag is its
    /// strip's with its number: a paste can draw one first on the page it lands on, as a strip whose terminals go on.
    /// The records are the fragment's own document, not a command's parameters.
    fn pasted_tags(&self, records: &[Value]) -> Vec<(Uuid, String)> {
        let Some(session) = self.project_session() else {
            return Vec::new();
        };
        let q = session.query();
        let id = |v: &Value| v.as_str().and_then(|s| s.parse::<Uuid>().ok());
        records
            .iter()
            .filter(|r| r["$k"] == "device")
            .filter_map(|r| id(&r["id"]))
            .filter(|d| {
                d.to_string()
                    .parse()
                    .ok()
                    .and_then(|id| q.devices().get(id))
                    .is_some_and(|dev| dev.aspects.terminal.is_none())
            })
            .filter_map(|d| Some((d, session.device_tag(d)?)))
            .collect()
    }

    /// The toast of a placement or a move `name` that changed the tags `before` ([`Self::redrawn_tags`]): of devices
    /// placed first on a bus page (a device's tag names the page that draws its main function, so its box on a
    /// schematic page takes that page's tag), or of devices a paste or a cut's move put on a page their tags follow;
    /// `None` where no tag changed.
    pub(in crate::shell) fn retagged_words(&self, name: &str, before: &[(Uuid, String)]) -> Option<String> {
        let pairs: Vec<String> = self
            .retagged(before)
            .into_iter()
            .map(|(_, was, now)| strings::format(key!("retag-pair"), &[&was, &now]))
            .collect();
        let why = if [PasteFragment::NAME, PlaceSymbol::NAME, MoveReps::NAME].contains(&name) {
            key!("toast-place-retagged")
        } else {
            key!("toast-retagged")
        };
        (!pairs.is_empty()).then(|| strings::format(why, &[&pairs.join(", ")]))
    }

    /// What the move of `cut` onto the page on show moved, in words for its toast: "Moved 12 terminals of -X1 to page
    /// 101." when they are the terminals of one strip, else "Moved 3 symbols to page 101." or, with texts, drawings or
    /// boxes, "Moved 3 symbols and 1 other item to page 101."; `None` with no page on show.
    pub(in crate::shell) fn moved_words(&self, cut: &Cut) -> Option<String> {
        let session = self.project_session()?;
        let page = strings::format(key!("refusal-words-page"), &[&self.canvas()?.page().folio]);
        if cut.symbols < cut.things.len() {
            return Some(strings::format(key!("toast-cut-moved"), &[&cut.words(), &page]));
        }
        let reps = &cut.things;
        let q = session.query();
        let mut strips = BTreeSet::new();
        // Every function every symbol draws a terminal's (of a block of two levels too).
        let only_terminals = reps.iter().all(|(r, _)| {
            q.reps().get(Id::from_uuid(*r)).is_some_and(|rep| {
                rep.functions.iter().all(|f| {
                    let device = q.functions().get(*f).and_then(|f| f.device);
                    let terminal = device.and_then(|d| q.devices().get(d)?.aspects.terminal.as_ref());
                    terminal.map(|t| strips.insert(t.strip)).is_some()
                })
            })
        });
        let n = reps.len().to_string();
        Some(match strips.first() {
            Some(strip) if only_terminals && strips.len() == 1 => {
                let tag = session.device_tag(strip.as_uuid()).unwrap_or_default();
                let key = if reps.len() == 1 {
                    key!("toast-paste-moved-terminal")
                } else {
                    key!("toast-paste-moved-terminals")
                };
                strings::format(key, &[&n, &tag, &page])
            }
            _ => {
                let key = if reps.len() == 1 {
                    key!("toast-paste-moved-symbol")
                } else {
                    key!("toast-paste-moved")
                };
                strings::format(key, &[&n, "", &page])
            }
        })
    }

    /// Of the tags `before` ([`Self::redrawn_tags`]), those that changed: each device with its tag before and now. A
    /// tag that was none yet (a "?" where a value could not be derived: a device not numbered or not drawn, "-?A?", or
    /// the child of one, "-?A?-A1") did not change: the device takes its first tag, which the page shows.
    pub(in crate::shell) fn retagged(&self, before: &[(Uuid, String)]) -> Vec<(Uuid, String, String)> {
        let Some(session) = self.project_session() else {
            return Vec::new();
        };
        before
            .iter()
            .filter(|(_, was)| !was.contains('?'))
            .filter_map(|(d, was)| {
                let now = session.device_tag(*d)?;
                (now != *was).then(|| (*d, was.clone(), now))
            })
            .collect()
    }

    /// `bus.put_station {station?, x_mm?, y_mm?, group?}` (Put a station on this page…): on a bus-topology page,
    /// every interface of the station or bus device `station` (its tag or ID) that the page does not draw yet, a box
    /// each, as the rack's Put it on a bus page puts it: on the pointer, or at the sheet point `x_mm`, `y_mm` (a row
    /// dropped on the page). `new` places what the asking placement waited with (a part from the device browser), else
    /// opens the black-box picker. Without `station` the window asks which. On an electrical page it answers the device
    /// browser's question only: the station or module chosen is placed as Place here places it, `new` places the part.
    pub(crate) fn act_bus_put_station(&mut self, p: &Map<String, Value>) -> Outcome {
        let station = match text_param(p, "station") {
            Ok(t) => t,
            Err(e) => return e,
        };
        let kind = self.page_rows().get(self.page_index()).map(|r| r.kind.clone());
        if kind.as_ref().is_some_and(ew_api::PageType::is_schematic) && self.tools.put_station_part.is_some()
        {
            return self.put_on_electrical_page(&station);
        }
        // In words, as a failure: a row dropped on another page says why (the window shows a failure in its banner).
        if kind != Some(ew_api::PageType::BusTopology) {
            // Every device's row in Devices drops so: one with no bus is drawn by its functions' own rows.
            if let Some(tag) = (self.join_device_ref(&station).ok())
                .zip(self.project_session())
                .filter(|(d, s)| !s.has_bus_interfaces(*d))
                .and_then(|(d, s)| s.device_tag(d))
            {
                return failed(key!("reason-drop-its-function"), &[&tag]);
            }
            return Outcome::Failed {
                message: strings::text(key!("reason-put-station-bus-page")).to_owned(),
            };
        }
        if station.is_empty() {
            if self.stations_off_page(None).is_empty() {
                return Outcome::refused(key!("reason-no-station-off-page"));
            }
            if self.mode == Mode::Headless {
                return failed(key!("error-missing-param"), &["station"]);
            }
            return self.ask_put_station(None);
        }
        let _ = self.form_done(PUT_STATION.action, Outcome::Done);
        let pending = self.tools.put_station_part.take();
        if station == "new" {
            let Some((choice, letter, _)) = pending else {
                return self.act_open_picker(crate::tools::PickerMode::BlackBox);
            };
            let Some(cat) = self.catalogue() else {
                return Outcome::refused(key!("reason-no-catalogue"));
            };
            return self.arm_part_ports(&cat, choice, letter);
        }
        let device = match self.join_device_ref(&station) {
            Ok(id) => id,
            Err(reason) => return failed(key!("error-join-device"), &[&station, &reason]),
        };
        let out = self.put_station_here(device);
        // A drop: the boxes' first corner at the drop point and the opposite one a little below to the right (the boxes
        // grow to hold their sockets).
        let (Some(x), Some(y)) = (
            p.get("x_mm").and_then(Value::as_f64),
            p.get("y_mm").and_then(Value::as_f64),
        ) else {
            return out;
        };
        if out != Outcome::Done {
            return out;
        }
        for (dx, dy) in [(0.0, 0.0), (40.0, 24.0)] {
            let mut corner = p.clone();
            corner.remove("station");
            corner.insert("x_mm".into(), json!(x + dx));
            corner.insert("y_mm".into(), json!(y + dy));
            for release in [false, true] {
                let out = self.act_press(&corner, release);
                if out != Outcome::Done {
                    return out;
                }
            }
        }
        Outcome::Done
    }

    /// Arms the black box tool with `device` drawn with its bus symbol on the bus-topology page in front, one click; a
    /// device without a bus interface, or drawn there already, is refused in words.
    pub(in crate::shell) fn put_station_here(&mut self, device: ew_api::output::Uuid) -> Outcome {
        let Some(folio) = self.current_folio().map(str::to_owned) else {
            return Outcome::refused(key!("reason-no-page"));
        };
        let Some((tag, bus, interfaces, shape)) = self.project_session().map(|s| {
            (
                s.device_tag(device).unwrap_or_default(),
                s.has_bus_interfaces(device),
                s.undrawn_interfaces(device, &folio),
                s.device_bus_symbol(device, &folio),
            )
        }) else {
            return Outcome::refused(key!("reason-no-project"));
        };
        if !bus {
            return Outcome::Failed {
                message: strings::format(key!("rack-no-bus-interface"), &[&tag]),
            };
        }
        let Some(shape) = shape.filter(|_| !interfaces.is_empty()) else {
            return Outcome::Failed {
                message: strings::format(key!("rack-bus-drawn"), &[&tag, &folio]),
            };
        };
        let Some(cat) = self.catalogue() else {
            return Outcome::refused(key!("reason-no-catalogue"));
        };
        let of = PortsOf::Device {
            device: device.to_string(),
            tag,
        };
        self.arm_ports(&cat, of, &interfaces, shape)
    }

    /// The device browser's question answered on an electrical page: the station or module `station` (its tag or ID)
    /// placed as its Place here places it, its box on the pointer; `new` the part the browser was placing, as a new
    /// device, with the variant chosen there.
    fn put_on_electrical_page(&mut self, station: &str) -> Outcome {
        let _ = self.form_done(PUT_STATION.action, Outcome::Done);
        let Some((choice, letter, template)) = self.tools.put_station_part.take() else {
            return Outcome::refused(key!("reason-no-station-off-page"));
        };
        if station == "new" {
            return self.arm_part(choice, template, letter);
        }
        let device = match self.join_device_ref(station) {
            Ok(id) => id,
            Err(reason) => return failed(key!("error-join-device"), &[station, &reason]),
        };
        self.dispatch("plc.module_place", &json!({ "device": device.to_string() }))
    }
}
