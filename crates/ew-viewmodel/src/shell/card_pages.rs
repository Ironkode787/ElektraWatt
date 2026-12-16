// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A PLC card continued on pages of its own (doc 10 §3.6): a card's row wider than a page's drawing area is cut into
//! shares (`CardPins::pages`), and every share after the first stands on a new page made straight after the page
//! before by New page's rule, at the first share's place, its page titled from the card and the share's channels. One
//! rule for every path that draws a card: the Place tool, the Device browser, the Black box tool and Place here, Draw
//! on a page, each card on a page of its own, and the rest of a card drawn in part.
//!
//! Not here: where a path puts a card's first share (`tools::black_box`, `shell/plc/station/draw.rs`).

use ew_api::AnyCommand;
use ew_api::commands::{
    DeleteSelection, DrawStation, KindName, PlaceBlackBox, PlaceTarget, SetFields, StationBox, TargetRef,
};
use ew_api::output::{Id, Uuid};
use ew_units::{Nm, Pt2};
use serde_json::{Value, json};

use crate::key;
use crate::shell::{Frame, Outcome, Whole};
use crate::strings;
use crate::tools::black_box::{BoxLayout, SharePage, card_on_grid};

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
    /// A further drawing of the card's black-box function (`box.black` of `existing_function`), as `first`, the box the
    /// person placed, draws it: a card placed from its part, which no station holds yet.
    Function {
        /// The card's black-box function.
        function: Uuid,
        /// The `box.black` that placed the card's first share.
        first: Box<PlaceBlackBox>,
    },
}

/// The folios `folios` as one run where each follows the one before by one number (`108–111`), else listed.
pub(in crate::shell) fn folio_run(folios: &[String]) -> String {
    let numbers: Vec<Option<u32>> = folios.iter().map(|f| f.parse().ok()).collect();
    let run = numbers
        .windows(2)
        .all(|w| matches!(w, [Some(a), Some(b)] if *b == a + 1));
    match folios {
        [first, .., last] if run => format!("{first}\u{2013}{last}"),
        _ => folios.join(", "),
    }
}

impl Whole {
    /// The folios of `count` new pages for a card, each the first free number after the one before inside the section's
    /// range by the commands' rule ([`ew_api::folio_in_section`], doc 10 §3.6), found before anything is made: after
    /// page `after`, else from the page New page proposes for a wiring page, which is the first of them. A number before
    /// the page, or past the section's range, is never taken. Else the refusal, which names `what` and the page the next
    /// one would follow.
    pub(in crate::shell) fn card_folios(
        &self,
        after: Option<Uuid>,
        count: usize,
        what: &str,
    ) -> Result<Vec<String>, String> {
        let number = |folio: &str| folio.split('.').next().and_then(|k| k.parse::<u32>().ok());
        let (start, section) = match after {
            Some(page) => {
                let rows = self.page_rows();
                let row = rows.iter().find(|r| r.id == page);
                let row = row.ok_or_else(|| strings::text(key!("reason-no-page")).to_owned())?;
                (row.folio.clone(), row.section.as_ref().map(|(n, _)| *n))
            }
            None => {
                let (first, section) = self.new_page_proposal(None, Some("multi_line"));
                (first, section.trim().parse::<u32>().ok())
            }
        };
        let range = section
            .and_then(|n| {
                let query = self.project_session()?.query();
                let found = (query.sections().iter()).find(|(_, s)| u32::from(s.number) == n);
                found.map(|(_, s)| s.folio_range)
            })
            .unwrap_or((0, u32::MAX));
        let labels = self.page_labels();
        let mut out: Vec<String> = Vec::new();
        let mut before = start.clone();
        if after.is_none() && count > 0 {
            if start.is_empty() {
                return Err(strings::format(key!("reason-card-page-no-number"), &[what, ""]));
            }
            out.push(start);
        }
        while out.len() < count {
            let next = number(&before).and_then(|k| {
                ew_api::folio_in_section(range, Some(k), |n| {
                    let n = n.to_string();
                    !labels.contains(&n) && !out.contains(&n)
                })
            });
            let Some(next) = next else {
                return Err(strings::format(
                    key!("reason-card-page-no-number"),
                    &[what, &before],
                ));
            };
            before = next.to_string();
            out.push(before.clone());
        }
        Ok(out)
    }

    /// The hint of a card placed by one click on the page shown (doc 10 §3.6): its plan, else, where the page's section
    /// has no free number for each of the `pages_after` new pages its shares take, that it has no room and a click draws
    /// nothing ("part WIDE-32: no room for 3 new pages after 104 in section 1, …").
    pub(crate) fn card_hint(
        &self,
        plan: Option<String>,
        pages_after: Option<&(String, usize)>,
    ) -> Option<String> {
        let rows = self.page_rows();
        let (Some((label, count)), Some(page)) = (pages_after, rows.get(self.page_index())) else {
            return plan;
        };
        if self.card_folios(Some(page.id), *count, label).is_ok() {
            return plan;
        }
        let section = page
            .section
            .as_ref()
            .map(|(n, _)| n.to_string())
            .unwrap_or_default();
        Some(strings::format_counted(
            crate::count_key!("hint-card-no-room"),
            *count,
            &[label, &page.folio, &section],
        ))
    }

    /// Continues card `device` on new pages after page `after` (doc 10 §3.6): for each page of `pages` the page
    /// `folios` names in turn ([`Self::card_folios`], found before anything was made), a multi-line page titled from
    /// the card and its share's channels ("PLC 32 DI I3.0–I3.7"), in the location of the page before; its boxes drawn
    /// there by `draw` at their places, moved inside the drawing area by whole grid steps where it is narrower
    /// (`fit_on_page`). Every step goes into the undo step before. The folios made, in order, and the last page
    /// (`after` without pages); else why a page could not be made or drawn, the steps made so far left for the caller
    /// to take back.
    pub(in crate::shell) fn continue_card(
        &mut self,
        device: Uuid,
        draw: &ShareDraw,
        after: Uuid,
        (pages, folios): (&[SharePage], &[String]),
    ) -> Result<(Vec<String>, Uuid), String> {
        let tag = self
            .project_session()
            .and_then(|s| s.device_tag(device))
            .unwrap_or_default();
        let mut after = after;
        let mut made = Vec::new();
        for (k, page) in pages.iter().enumerate() {
            let at = format!("p:{after}");
            let Some(folio) = folios.get(k).cloned() else {
                let before = (self.page_rows().iter())
                    .find(|r| r.id == after)
                    .map(|r| r.folio.clone())
                    .unwrap_or_default();
                return Err(strings::format(
                    key!("reason-card-page-no-number"),
                    &[&tag, &before],
                ));
            };
            let pins: Vec<u16> = page
                .iter()
                .flat_map(|(s, _)| s.pins.iter().map(|p| p.0))
                .collect();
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
                ShareDraw::Function { function, first } => {
                    let Some(laid) = boxes.into_iter().next() else {
                        return Err(strings::text(key!("reason-card-box-changed-nothing")).to_owned());
                    };
                    let (laid, _) = laid_box(device, laid);
                    AnyCommand::of(&PlaceBlackBox {
                        page: Id::from_uuid(made_page),
                        pos: laid.pos,
                        box_: Some(laid.box_),
                        target: PlaceTarget::ExistingFunction {
                            function: Id::from_uuid(*function),
                        },
                        copies: Vec::new(),
                        positions: None,
                        ..(**first).clone()
                    })
                    .map_err(|e| crate::shell::tools::command_error_message(&e, &Value::Null))?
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
        self.keep_cards_inside(&made, &[device])?;
        Ok((made, after))
    }

    /// Titles page `page`, made for card `device` before the shares it draws were known, by the pins `pins` of the card
    /// it draws ([`Self::card_page_title`]), in the undo step before.
    pub(in crate::shell) fn title_card_page(
        &mut self,
        page: Uuid,
        device: Uuid,
        pins: &[u16],
    ) -> Result<(), String> {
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

    /// What Apply of the delete `delete` ([`Self::card_delete`]) does after it, read before it runs: the pages of a
    /// card it takes whole that stay and still carry the title the card gave them, which take the station's title
    /// ("PLC") in the same step; and, when the page shown goes with the card, the folio of the page before it, which is
    /// shown then.
    pub(in crate::shell) fn card_delete_after(
        &self,
        delete: &DeleteSelection,
    ) -> (Vec<Uuid>, Option<String>) {
        let gone: Vec<Uuid> = (delete.targets.iter())
            .filter(|t| t.kind == KindName::Page)
            .map(|t| t.id.as_uuid())
            .collect();
        let mut retitle = Vec::new();
        let mut card_pages = Vec::new();
        for t in delete.targets.iter().filter(|t| t.kind == KindName::Device) {
            let shares = self.card_shares(t.id.as_uuid());
            if shares.len() < 2 {
                continue;
            }
            card_pages.extend(shares.iter().map(|(p, _)| *p));
            retitle.extend(
                self.program_titled(t.id.as_uuid(), &shares)
                    .into_iter()
                    .filter(|p| !gone.contains(p)),
            );
        }
        let rows = self.page_rows();
        let shown = rows.get(self.page_index()).map(|r| r.id);
        let back = shown
            .filter(|s| gone.contains(s) && card_pages.contains(s))
            .and_then(|_| {
                (rows[..self.page_index()].iter().rev())
                    .find(|r| !gone.contains(&r.id))
                    .map(|r| r.folio.clone())
            });
        (retitle, back)
    }

    /// Gives the pages `pages` the station's title ("PLC"), in the undo step before (Apply of [`Self::card_delete`]).
    pub(in crate::shell) fn retitle_left_pages(&mut self, pages: Vec<Uuid>) {
        let pages: Vec<Id<_>> = (pages.into_iter())
            .filter(|p| self.page_rows().iter().any(|r| r.id == *p))
            .map(Id::from_uuid)
            .collect();
        if pages.is_empty() {
            return;
        }
        let title = ew_api::symbols::MlText::neutral(strings::text(key!("rack-draw-page-title")));
        if let Ok(set) = SetFields::of(KindName::Page, pages, "title", &title) {
            let _ = self.folded(|s| s.run_commit(&set));
        }
    }

    /// The cards `devices` on the pages `folios`, pages the program made for them (doc 10 §3.6), each moved right by whole
    /// grid steps until the leftmost thing it draws there (its boxes, their pins and the texts left of them, read from
    /// the page's scene once every share of it is drawn) stands a card gap inside the drawing area's left edge, where
    /// that keeps its rightmost inside the area; a card that stands so already does not move. The page is read again
    /// after each move, as a text that names a place (a cross-reference) changes with it. In the undo step before; the
    /// last of `folios` is left shown.
    pub(in crate::shell) fn keep_cards_inside(
        &mut self,
        folios: &[String],
        devices: &[Uuid],
    ) -> Result<(), String> {
        for folio in folios {
            said(self.dispatch("page.goto", &json!({ "folio": folio })))?;
            for device in devices {
                let mut moves = 0;
                while moves < 4 && self.keep_card_inside(*device)? {
                    moves += 1;
                }
            }
        }
        Ok(())
    }

    /// Card `device` on the page shown moved once as [`Self::keep_cards_inside`] says: whether it moved.
    fn keep_card_inside(&mut self, device: Uuid) -> Result<bool, String> {
        let Some(canvas) = self.canvas() else {
            return Ok(false);
        };
        let page = canvas.page();
        let Some(area) = crate::tools::area::drawing_area(page) else {
            return Ok(false);
        };
        let reps: Vec<(Uuid, (i64, i64))> = (page.tables.reps.iter())
            .filter(|r| r.device == Some(device))
            .map(|r| (r.id, r.pos))
            .collect();
        let Some(&(_, at)) = reps.first() else {
            return Ok(false);
        };
        // What the card draws, in page nm, across.
        let drawn = (page.entities.iter())
            .filter(|(e, _)| reps.iter().any(|(id, _)| *id == e.0))
            .flat_map(|(_, r)| {
                let (a, b) = (r.min(), r.max());
                [
                    page.snapper.sheet_to_page((a.x.0, a.y.0)).0,
                    page.snapper.sheet_to_page((b.x.0, b.y.0)).0,
                ]
            });
        let Some((left, right)) = drawn.fold(None, |lr: Option<(i64, i64)>, x| {
            Some(lr.map_or((x, x), |(l, r)| (l.min(x), r.max(x))))
        }) else {
            return Ok(false);
        };
        let want = area[0] + crate::tools::black_box::CARD_GAP;
        if left >= want {
            return Ok(false);
        }
        let grid = crate::tools::wire::PageGridMap::new(page.tables.grid);
        let base = grid.index(at.0);
        let mut k = 1;
        while grid.coord(base + k) - at.0 + left < want && k < 1_000 {
            k += 1;
        }
        let delta = grid.coord(base + k) - at.0;
        if right + delta > area[2] {
            return Ok(false);
        }
        let command = ew_api::commands::MoveReps {
            reps: reps.iter().map(|(id, _)| Id::from_uuid(*id)).collect(),
            delta: Pt2::new(Nm(delta), Nm(0)),
            page: None,
            steps: None,
            items: Vec::new(),
            routes: Vec::new(),
            connect: Vec::new(),
            into: None,
            keep: None,
        };
        self.folded(|s| s.run_commit(&command)).map(|()| true)
    }

    /// Runs `step` and folds what it did into the undo step before; why it did not run.
    pub(in crate::shell) fn folded(&mut self, step: impl FnOnce(&mut Self) -> Outcome) -> Result<(), String> {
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

impl Frame {
    /// The delete of the records `targets` as its card shows it (doc 10 §3.6): with each page that held a share of a
    /// card the delete takes whole (a card drawn over several pages) and holds nothing at all after it, which goes in
    /// the same step; and the card's lines that count those pages ("Pages 107–109, made for -106A1-A1, go with it").
    pub(in crate::shell) fn card_delete(
        &mut self,
        mut targets: Vec<TargetRef>,
    ) -> (DeleteSelection, Vec<crate::preview::PreviewNotice>) {
        let shares: Vec<(Uuid, Vec<Uuid>)> = (targets.iter())
            .filter(|t| t.kind == KindName::Device)
            .filter_map(|t| {
                let pages: Vec<Uuid> = self
                    .card_shares(t.id.as_uuid())
                    .into_iter()
                    .map(|(p, _)| p)
                    .collect();
                (pages.len() > 1).then_some((t.id.as_uuid(), pages))
            })
            .collect();
        if shares.is_empty() {
            return (DeleteSelection { targets }, Vec::new());
        }
        let preview = (self.project.as_mut()).and_then(|p| {
            p.session
                .preview(&DeleteSelection {
                    targets: targets.clone(),
                })
                .ok()
        });
        let Some((preview, session)) = preview.zip(self.project_session()) else {
            return (DeleteSelection { targets }, Vec::new());
        };
        let rows = self.page_rows();
        let mut notices = Vec::new();
        for (device, pages) in shares {
            let going: Vec<&ew_api::output::PageRow> = (rows.iter())
                .filter(|r| pages.contains(&r.id) && session.preview_holds_nothing(&preview, r.id))
                .collect();
            if going.is_empty() {
                continue;
            }
            let folios: Vec<String> = going.iter().map(|r| r.folio.clone()).collect();
            for r in going {
                let page = TargetRef {
                    kind: KindName::Page,
                    id: Id::from_uuid(r.id),
                };
                if !targets.contains(&page) {
                    targets.push(page);
                }
            }
            let tag = session.device_tag(device).unwrap_or_default();
            notices.push(crate::preview::PreviewNotice::line(strings::counted(
                crate::count_key!("preview-card-pages-go"),
                folios.len(),
                vec![folio_run(&folios).into(), tag.into()],
            )));
        }
        (DeleteSelection { targets }, notices)
    }

    /// The title of a page made for card `device` that draws the pins `pins` of it: "PLC", what the card gives and
    /// the channels of those pins ("PLC 32 DI I3.0–I3.7", doc 10 §3.6).
    pub(in crate::shell) fn card_page_title(&self, device: Uuid, pins: &[u16]) -> String {
        let (gives, range) = self.project_session().map_or_else(Default::default, |s| {
            let range = s
                .device_card_pins(device)
                .map(|c| c.range(pins))
                .unwrap_or_default();
            (s.card_gives(device), range)
        });
        let words = [gives, range]
            .into_iter()
            .filter(|w| !w.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        strings::format(key!("rack-card-page-title"), &[&words])
    }

    /// The shares of card `device` (doc 10 §3.6): each page a box of it stands on, in page order, with the pins its
    /// boxes there draw.
    pub(in crate::shell) fn card_shares(&self, device: Uuid) -> Vec<(Uuid, Vec<u16>)> {
        let Some(session) = self.project_session() else {
            return Vec::new();
        };
        if !session.device_card_pins(device).is_some_and(|c| c.is_card()) {
            return Vec::new();
        }
        let q = session.query();
        let reps = q.reps();
        let mut drawn: std::collections::BTreeMap<Uuid, Vec<u16>> = std::collections::BTreeMap::new();
        for (rep, page) in session.electrical_drawings(device) {
            if let Some(b) = reps.get(Id::from_uuid(rep)).and_then(|r| r.box_.clone()) {
                drawn.entry(page).or_default().extend(b.cps.iter().map(|c| c.idx));
            }
        }
        (self.page_rows().iter())
            .filter_map(|r| drawn.remove(&r.id).map(|pins| (r.id, pins)))
            .collect()
    }

    /// The pages of the shares `shares` of card `device` that still carry the title the card gave them
    /// ([`Self::card_page_title`] of the pins they draw); a title a person typed is not among them.
    pub(in crate::shell) fn program_titled(&self, device: Uuid, shares: &[(Uuid, Vec<u16>)]) -> Vec<Uuid> {
        let rows = self.page_rows();
        (shares.iter())
            .filter(|(page, pins)| {
                (rows.iter()).any(|r| r.id == *page && r.title == self.card_page_title(device, pins))
            })
            .map(|(page, _)| *page)
            .collect()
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
