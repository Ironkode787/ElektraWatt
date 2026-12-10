// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! cabinet's cards (ADR-0035 amendment 5, decision 4): the cards cabinet alone opens, held by `CardOrigin::Cabinet`, with
//! what the frame's and the whole's matches read of each: its transcript word, the button its title names, the lead its
//! summary line says and its Apply.

use super::CabinetCard;
use super::State;
use crate::key;
use crate::properties::{ArrangeCard, Card, PartCard};
use crate::shell::whole::Area;
use crate::shell::{CardOrigin, Outcome};
use crate::strings;

/// The cards that cabinet alone opens, held by `CardOrigin::Cabinet`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum CabinetOrigin {
    /// Route on a panel page (`layout.route`, doc 12 §12.5): the card of a cabinet's plan in the Preview tab; Apply
    /// commits its one `layout.route`.
    Route(Box<CabinetCard>),
    /// Arrange and route (`layout.arrange`, docs/design/06a-drafting.md §7.3): the card in the Preview tab with the plan's
    /// rows; Apply commits the plan's `layout.apply`.
    Arrange(Box<ArrangeCard>),
    /// Another cabinet for an enclosure's device (`layout.enclosure.set_part`): the card in the Preview tab with
    /// each surface whose size changes, what then lies outside its surface, where the datum stays and whether the
    /// plate stays. (The sheet's Save and Save of his parts ask in `PartsDialog::SavePart`, not in a card.)
    Part(Box<PartCard>),
}

impl CabinetOrigin {
    /// What the card's title names: the button that opened it, Route or Arrange and route; `None` for the part card,
    /// whose title is its command's.
    pub(crate) fn command(&self) -> Option<&str> {
        match self {
            CabinetOrigin::Route(_) => Some(strings::text(key!("action-layout-route"))),
            CabinetOrigin::Arrange(_) => Some(strings::text(key!("action-layout-arrange"))),
            CabinetOrigin::Part(_) => None,
        }
    }

    /// The transcript's word (`cabinet`, `arrange`, `part`).
    pub(in crate::shell) fn word(&self) -> &'static str {
        match self {
            CabinetOrigin::Route(_) => "cabinet",
            CabinetOrigin::Arrange(_) => "arrange",
            CabinetOrigin::Part(_) => "part",
        }
    }
}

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
