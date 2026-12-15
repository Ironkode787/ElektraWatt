// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A PLC card continued on pages of its own (doc 10 §3.6): a card's row wider than a page's drawing area is cut into
//! shares (`CardPins::pages`), and every share after the first stands on a new page made straight after the page
//! before by New page's rule, at the first share's place, its page titled from the card and the share's channels. One
//! rule for every path that draws a card: the Place tool, the Device browser, the Black box tool and Place here, Draw
//! on a page, each card on a page of its own, and the rest of a card drawn in part.
//!
//! Not here: where a path puts a card's first share (`tools::black_box`, `shell/plc/station/draw.rs`).

use ew_api::commands::{DrawStation, KindName, PlaceBlackBox, SetFields, StationBox};
use ew_api::output::{Id, Uuid};
use ew_api::part_box::BoxSteps;
use ew_api::AnyCommand;
use ew_units::{Nm, Pt2};
use serde_json::{Value, json};

use crate::shell::{Outcome, Whole};
use crate::strings;
use crate::key;
use crate::tools::black_box::{BoxLayout, card_on_grid};

/// A laid-out box of `device` as `plc.draw_station` takes it, and its bounds `[x0, y0, x1, y1]` (page nm).
pub(in crate::shell) fn laid_box(device: Uuid, (pos, outline, cps): BoxLayout) -> (StationBox, [i64; 4]) {
    use ew_api::geometry::Dir;
    use ew_api::symbols::schema::{BoxCp, BoxSpec, Dir4, Extra};
    let point = |p: (i64, i64)| Pt2::new(Nm(p.0), Nm(p.1));
    let (w, h) = outline.iter().fold((0, 0), |(w, h), p| (w.max(p.0), h.max(p.1)));
    let station_box = StationBox {
        device: Id::from_uuid(device),
        pos: point(pos),
        box_: BoxSpec {
            outline: outline.iter().copied().map(point).collect(),
            cps: cps
                .iter()
                .map(|&(idx, at, dir)| BoxCp {
                    idx,
                    pos: point(at),
                    dir: match dir {
                        Dir::Up => Dir4::Up,
                        Dir::Down => Dir4::Down,
                        Dir::Left => Dir4::Left,
                        Dir::Right => Dir4::Right,
                    },
                    name: None,
                    extra: Extra::new(),
                })
                .collect(),
            inner: Vec::new(),
            slots: None,
            extra: Extra::new(),
        },
    };
    (station_box, [pos.0, pos.1, pos.0 + w, pos.1 + h])
}

/// What draws the boxes of a card's share on the page made for it.
pub(in crate::shell) enum ShareDraw {
    /// `plc.draw_station` of the card in its station `0`: a station's card.
    Station(Uuid),
    /// A further drawing of the card's black-box function (`box.black` of `existing_function`) with the black-box
    /// symbol `symbol`, of representation type `rep_type`: a card placed from its part, which no station holds yet.
    Function {
        /// The card's black-box function.
        function: Uuid,
        /// The black-box symbol copy's ID text.
        symbol: String,
        /// The representation type of the box the person placed.
        rep_type: Option<String>,
    },
}

/// One page of a card's continuation: each box of its shares with the top-left corner it stands at (page nm).
pub(in crate::shell) type SharePage = Vec<(BoxSteps, (i64, i64))>;

/// The folios `folios` as one run where each follows the one before by one number (`108–111`), else listed.
pub(in crate::shell) fn folio_run(folios: &[String]) -> String {
    let numbers: Vec<Option<u32>> = folios.iter().map(|f| f.parse().ok()).collect();
    let run = numbers.windows(2).all(|w| matches!(w, [Some(a), Some(b)] if *b == a + 1));
    match folios {
        [first, .., last] if run => format!("{first}\u{2013}{last}"),
        _ => folios.join(", "),
    }
}

impl Whole {
    /// Continues card `device` on new pages after page `after` (doc 10 §3.6): for each page of `pages` a page made by New
    /// page's rule after the one before (`new_page_proposal`: its section, a multi-line page, the next free number
    /// after it inside the section's range), titled from the card and its share's channels ("PLC 32 DI I3.0–I3.7"),
    /// in the location of the page before; its boxes drawn there by `draw` at their places, moved inside the drawing
    /// area by whole grid steps where it is narrower (`fit_on_page`). Every step goes into the undo step before. The
    /// folios made, in order, and the last page (`after` without pages); else why a page could not be made or drawn,
    /// the steps made so far left for the caller to take back.
    pub(in crate::shell) fn continue_card(
        &mut self,
        device: Uuid,
        draw: &ShareDraw,
        after: Uuid,
        pages: &[SharePage],
    ) -> Result<(Vec<String>, Uuid), String> {
        let tag = self
            .project_session()
            .and_then(|s| s.device_tag(device))
            .unwrap_or_default();
        let mut after = after;
        let mut made = Vec::new();
        for page in pages {
            let before = self
                .page_rows()
                .iter()
                .find(|r| r.id == after)
                .map(|r| r.folio.clone())
                .unwrap_or_default();
            let at = format!("p:{after}");
            let folio = self.new_page_proposal(Some(&at), Some("multi_line")).0;
            if folio.is_empty() {
                return Err(strings::format(key!("reason-card-page-no-number"), &[&tag, &before]));
            }
            let pins: Vec<u16> = page.iter().flat_map(|(s, _)| s.pins.iter().map(|p| p.0)).collect();
            let title = self.card_page_title(device, &pins);
            let new_page = json!({ "folio": folio, "type": "multi_line", "title": title, "at": at });
            self.folded(|s| s.dispatch("page.new", &new_page))?;
            let shown = self.dispatch("page.goto", &json!({ "folio": folio }));
            said(shown)?;
            let made_page = self.page_rows().get(self.page_index()).map(|r| r.id);
            let (Some(made_page), Some(canvas)) = (made_page, self.canvas()) else {
                return Err(strings::text(key!("reason-no-page")).to_owned());
            };
            // Each box at its place, moved inside the page's drawing area where it is narrower.
            let canvas = canvas.page();
            let mut boxes: Vec<BoxLayout> = Vec::new();
            for (steps, at) in page {
                let Some(laid) = card_on_grid(steps, canvas.tables.grid, *at) else {
                    continue;
                };
                let inside = match crate::tools::area::fit_on_page(canvas, laid.0, &laid.1) {
                    Ok(inside) => inside,
                    Err(crate::tools::ToolOutput::RefusedWith(_, words)) => return Err(words),
                    Err(_) => laid.0,
                };
                boxes.extend(if inside == laid.0 {
                    Some(laid)
                } else {
                    card_on_grid(steps, canvas.tables.grid, inside)
                });
            }
            let command = match draw {
                ShareDraw::Station(station) => {
                    let Some(params) = self
                        .project_session()
                        .and_then(|s| s.station_draw_params(*station, made_page))
                    else {
                        return Err(strings::text(key!("reason-rack-no-frame")).to_owned());
                    };
                    AnyCommand::of(&DrawStation {
                        station: Id::from_uuid(*station),
                        page: Id::from_uuid(made_page),
                        symbol: Id::from_uuid(params.symbol),
                        boxes: boxes.into_iter().map(|b| laid_box(device, b).0).collect(),
                        copies: params.copies,
                        replace: Vec::new(),
                    })
                    .map_err(|e| crate::shell::tools::command_error_message(&e, &Value::Null))?
                }
                ShareDraw::Function {
                    function,
                    symbol,
                    rep_type,
                } => {
                    let Some((pos, outline, cps)) = boxes.into_iter().next() else {
                        return Err(strings::text(key!("reason-card-box-changed-nothing")).to_owned());
                    };
                    let cps: Vec<Value> = cps
                        .iter()
                        .map(|(i, p, d)| json!({"idx": i, "pos": [p.0, p.1], "dir": d.word()}))
                        .collect();
                    let outline: Vec<Vec<i64>> = outline.iter().map(|p| vec![p.0, p.1]).collect();
                    let mut params = json!({
                        "page": made_page.to_string(), "symbol": symbol, "pos": [pos.0, pos.1],
                        "box": {"outline": outline, "cps": cps},
                        "target": {"existing_function": {"function": function.to_string()}},
                    });
                    if let Some(t) = rep_type {
                        params["rep_type"] = json!(t);
                    }
                    AnyCommand::named::<PlaceBlackBox>(params)
                }
            };
            let rev = self.revision();
            self.folded(|s| s.run_commit(&command))?;
            if self.revision() == rev {
                return Err(strings::text(key!("reason-card-box-changed-nothing")).to_owned());
            }
            made.push(folio);
            after = made_page;
        }
        Ok((made, after))
    }

    /// The title of a page made for card `device` that draws the pins `pins` of it: "PLC", what the card gives and
    /// the channels of those pins ("PLC 32 DI I3.0–I3.7", doc 10 §3.6).
    pub(in crate::shell) fn card_page_title(&self, device: Uuid, pins: &[u16]) -> String {
        let (gives, range) = self.project_session().map_or_else(Default::default, |s| {
            let range = s.device_card_pins(device).map(|c| c.range(pins)).unwrap_or_default();
            (s.card_gives(device), range)
        });
        let words = [gives, range]
            .into_iter()
            .filter(|w| !w.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        strings::format(key!("rack-card-page-title"), &[&words])
    }

    /// Titles page `page`, made for card `device` before the shares it draws were known, by the pins `pins` of the card
    /// it draws ([`Self::card_page_title`]), in the undo step before.
    pub(in crate::shell) fn title_card_page(&mut self, page: Uuid, device: Uuid, pins: &[u16]) -> Result<(), String> {
        let title = ew_api::symbols::MlText::neutral(&self.card_page_title(device, pins));
        let set = SetFields::of(KindName::Page, vec![Id::from_uuid(page)], "title", &title)
            .map_err(|e| crate::shell::tools::command_error_message(&e, &Value::Null))?;
        self.folded(|s| s.run_commit(&set))
    }

    /// The toast's sentence of card `device` drawn on the pages `folios` (`-104A1 is drawn on 108–111.`).
    pub(in crate::shell) fn card_drawn_on(&self, device: Uuid, folios: &[String]) -> String {
        let tag = self
            .project_session()
            .and_then(|s| s.device_tag(device))
            .unwrap_or_default();
        strings::format(key!("toast-card-pages"), &[&tag, &folio_run(folios)])
    }

    /// Runs `step` and folds what it did into the undo step before; why it did not run.
    fn folded(&mut self, step: impl FnOnce(&mut Self) -> Outcome) -> Result<(), String> {
        let rev = self.revision();
        let out = step(self);
        if self.revision() != rev
            && let Some(p) = &mut self.project
        {
            p.session.fold_last_step();
        }
        said(out)
    }

    /// Takes back silently what a placement made since revision `start` (a card whose share could not be drawn is
    /// refused whole: nothing of it stays).
    pub(in crate::shell) fn take_back_since(&mut self, start: Option<u64>) {
        if self.revision() != start {
            self.history.unsaid = true;
            let _ = self.dispatch("edit.undo", &Value::Null);
            self.history.unsaid = false;
        }
    }
}

/// `out` as a result: done, else its words.
fn said(out: Outcome) -> Result<(), String> {
    match out {
        Outcome::Done => Ok(()),
        Outcome::Failed { message } => Err(message),
        Outcome::Refused { reason } => Err(strings::render(&reason)),
    }
}
