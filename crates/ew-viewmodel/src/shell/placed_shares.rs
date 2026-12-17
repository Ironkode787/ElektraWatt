// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a placing draws after its first box, in the placing's step (the tool's commit, `commit_tool`): a card placed
//! from its part or by Draw on a page continued in shares on pages of its own (doc 10 §3.6), and a valve terminal too
//! wide for its page continued in parts on new pages (doc 11 §3.2, *A terminal over several pages*, rule 10).

use std::sync::Arc;

use ew_api::AnyCommand;
use ew_api::commands::{DrawStation, PlaceBlackBox};
use ew_api::output::Id;

use crate::key;
use crate::shell::whole::Whole;
use crate::strings;

impl Whole {
    /// The card whose first share the command `placed` just drew (a station's card by `plc.draw_station`, a card
    /// placed from its part by `box.black`) continued on the pages `pages` after the page it was placed on
    /// ([`Whole::continue_card`], doc 10 §3.6), on the pages `folios` found free before the command ran, in the
    /// command's step; that page is shown again. The toast's sentence of the card's pages, else why it could not go on
    /// (the caller takes the card back).
    pub(super) fn continue_placed_card(
        &mut self,
        placed: Option<&AnyCommand>,
        (pages, folios): (&[crate::tools::black_box::SharePage], &[String]),
    ) -> Result<String, String> {
        use crate::shell::card_pages::ShareDraw;
        let lost = || strings::text(key!("reason-card-first-box-not-found")).to_owned();
        let placed = placed.ok_or_else(lost)?;
        let (page, device, draw) = if let Ok(Some(station)) = placed.parse::<DrawStation>() {
            let device = station
                .boxes
                .first()
                .map(|b| b.device.as_uuid())
                .ok_or_else(lost)?;
            (
                station.page.as_uuid(),
                device,
                ShareDraw::Station(station.station.as_uuid()),
            )
        } else if let Ok(Some(first)) = placed.parse::<PlaceBlackBox>() {
            let (function, device) = self.placed_box().ok_or_else(lost)?;
            let draw = ShareDraw::Function {
                function,
                first: Box::new(first.clone()),
            };
            (first.page.as_uuid(), device, draw)
        } else {
            return Err(lost());
        };
        let folio = (self.page_rows().iter())
            .find(|r| r.id == page)
            .map(|r| r.folio.clone())
            .ok_or_else(lost)?;
        let (made, _) = self.continue_card(device, &draw, page, (pages, folios))?;
        let _ = self.dispatch("page.goto", &serde_json::json!({ "folio": folio }));
        self.sync_views();
        let mut on = vec![folio];
        on.extend(made);
        Ok(self.card_drawn_on(device, &on))
    }

    /// The black box the commit just placed on the page shown (new there since `before_commit`): its first function
    /// and that function's device.
    pub(super) fn placed_box(&mut self) -> Option<(ew_api::output::Uuid, ew_api::output::Uuid)> {
        let before = self.tools.before_commit.clone();
        self.sync_views();
        let now = self.canvas().map(|c| Arc::clone(&c.page().tables))?;
        let function = now
            .reps
            .iter()
            .find(|r| {
                r.black_box.is_some()
                    && !before
                        .as_ref()
                        .is_some_and(|b| b.reps.iter().any(|b| b.id == r.id))
            })
            .and_then(|r| r.functions.first().copied())?;
        let device = self
            .project_session()?
            .query()
            .functions()
            .get(Id::from_uuid(function))?
            .device?;
        Some((function, device.as_uuid()))
    }

    /// The valve terminal whose first part the command `placed` (`box.black`) just drew, its other parts drawn beginning
    /// at `firsts` on new pages after the page it was placed on (doc 11 §3.2, *A terminal over several pages*, rule 10:
    /// one `valve_terminal.draw_parts`), on the pages `folios` found free before the command ran, in the command's step;
    /// that page is shown again. The toast's sentence of the terminal's pages, as a card's, else why it could not go on
    /// (the caller takes the terminal back).
    pub(super) fn continue_placed_terminal(
        &mut self,
        placed: Option<&AnyCommand>,
        (firsts, folios): (&[u32], &[String]),
    ) -> Result<String, String> {
        let lost = || strings::text(key!("reason-card-first-box-not-found")).to_owned();
        let first = placed
            .and_then(|p| p.parse::<PlaceBlackBox>().ok().flatten())
            .ok_or_else(lost)?;
        let (_, device) = self.placed_box().ok_or_else(lost)?;
        let page = first.page.as_uuid();
        let folio = (self.page_rows().iter())
            .find(|r| r.id == page)
            .map(|r| r.folio.clone())
            .ok_or_else(lost)?;
        let mut parts = vec![ew_api::commands::PartAt {
            first: 1,
            page: Some(first.page),
            number: None,
            title: Default::default(),
        }];
        parts.extend(
            firsts
                .iter()
                .zip(folios)
                .map(|(f, folio)| ew_api::commands::PartAt {
                    first: *f,
                    page: None,
                    number: folio.parse().ok(),
                    title: Default::default(),
                }),
        );
        let draw = ew_api::commands::DrawParts {
            terminal: Id::from_uuid(device),
            parts,
            keep: None,
        };
        self.folded(|s| s.run_commit(&draw))?;
        let _ = self.dispatch("page.goto", &serde_json::json!({ "folio": folio }));
        self.sync_views();
        let mut on = vec![folio];
        on.extend(folios.iter().cloned());
        Ok(self.card_drawn_on(device, &on))
    }
}
