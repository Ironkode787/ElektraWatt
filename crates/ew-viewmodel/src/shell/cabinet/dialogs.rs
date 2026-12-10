// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! cabinet's cards (ADR-0035 amendment 5, decision 4): the cards cabinet alone opens, held by `CardOrigin::Cabinet`, with
//! what the frame's and the whole's matches read of each: the lead its summary line says and its Apply.

use super::State;
use crate::properties::{CabinetOrigin, Card};
use crate::shell::whole::Area;
use crate::shell::{CardOrigin, Outcome};

impl Area<State> {
    /// The lead of the card `origin` that the Preview tab's summary line says: the plan's lead of a cabinet's Route card
    /// and of an Arrange and route card; none for another card.
    pub(in crate::shell) fn cabinet_card_lead<'a>(&self, origin: &'a CardOrigin) -> Option<&'a ew_api::Text> {
        match origin {
            CardOrigin::Cabinet(CabinetOrigin::Arrange(a)) => Some(&a.lead),
            CardOrigin::Cabinet(CabinetOrigin::Route(c)) => Some(&c.lead),
            _ => None,
        }
    }

    /// Apply on a cabinet's card `card` (`preview.apply`): a Route card stores its ways and says how many, an Arrange and
    /// route card commits its plan and says what moved and what it routed, and a part card is a bulk card.
    pub(in crate::shell) fn apply_cabinet_origin(&mut self, card: Card) -> Outcome {
        match &card.origin {
            CardOrigin::Cabinet(CabinetOrigin::Route(_)) => self.apply_cabinet_card(card),
            CardOrigin::Cabinet(CabinetOrigin::Arrange(_)) => self.apply_arrange_card(card),
            _ => self.apply_bulk_card(card),
        }
    }
}
