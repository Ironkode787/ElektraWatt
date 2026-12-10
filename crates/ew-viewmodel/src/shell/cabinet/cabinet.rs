// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Route on a panel page (doc 12 §8.5, §12.5): the card of the cabinet's plan in the Preview tab, its tick Route every
//! wire again, a row picked to show its way alone, its Apply with the toast, and the marks the canvas draws while the
//! card is open: every planned way side by side in its duct, the picked one in the accent, a chip with each duct's
//! fill.

use ew_api::output::Uuid;
use serde_json::{Map, Value};

use super::State;
use crate::properties::{CabinetCard, CabinetOrigin, Card, chip_words};

use crate::shell::CardOrigin;
use crate::shell::Outcome;
use crate::shell::whole::Area;
use crate::strings;
use crate::{count_key, key};

/// The marks of an open cabinet card on its page: each way in page nm and whether it is the picked one; each duct's
/// chip at its page point with its words, and the note of the wires that leave for the door where they leave the plate.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct CabinetMarks {
    /// The ways: their points (page nm) and whether the row is picked.
    pub ways: Vec<(Vec<(i64, i64)>, bool)>,
    /// The ducts' chips: where (page nm) and their words ("9 %", "72 % · over 60 %").
    pub chips: Vec<((i64, i64), String)>,
    /// The notes beside the ways: where (page nm) and their words ("9 wires to the door").
    pub notes: Vec<((i64, i64), String)>,
}

/// What a selection's marks were worked out for: the revision, the page's folio and the selected IDs.
pub(in crate::shell) type MarksKey = (u64, String, Vec<Uuid>);

/// What the selection shows on a panel page: the ways of its wires and the fullest pieces of its ducts.
#[derive(Debug)]
pub(in crate::shell) struct SelectionMarks {
    ways: Vec<ew_api::cabinet_route::ShownWay>,
    ducts: Vec<DuctPieceMark>,
}

/// The fullest piece of a duct selected on its panel page (doc 12-3d §12.5): its corners (page nm), hatched, and its fill
/// chip where (page nm) and with its words.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DuctPieceMark {
    /// The piece's two corners.
    pub piece: [(i64, i64); 2],
    /// The chip's place.
    pub chip: (i64, i64),
    /// The chip's words.
    pub words: String,
}

impl Area<State> {
    /// Route on the panel page labelled `folio` that shows a cabinet (doc 12 §12.5): its card in the Preview tab, `all`
    /// planning every wire again; a cabinet with nothing to route says so in a toast.
    pub(in crate::shell) fn cabinet_route_card(&mut self, folio: &str, all: bool) -> Outcome {
        let project = or_return!(crate::shell::gated_mut(&mut self.project));
        let route = match project.session.cabinet_route(folio, all) {
            Some(Ok((route, _))) => route,
            Some(Err(e)) => return crate::shell::tools::command_failed(&e, &Value::Null),
            None => return Outcome::refused(key!("reason-route-page")),
        };
        // Nothing is due: the toast says so and the card opens with its tick set, every wire planned again. Ways of wires
        // the cabinet no longer lays are a change of their own: the card removes them.
        let lays = route.laid().count();
        if !all && lays == 0 && route.without.is_empty() && route.gone == 0 {
            let text = strings::format(key!("toast-cabinet-all-hold"), &[&route.cabinet]);
            self.notify(text, false);
            return self.cabinet_route_card(folio, true);
        }
        let lead = if lays == 0 && route.gone > 0 {
            strings::counted(
                count_key!("cabinet-route-lead-gone"),
                route.gone,
                vec![route.cabinet.as_str().into()],
            )
        } else {
            // One text: the wires that get a way, and a clause for those made on site where there are any.
            strings::counts(
                count_key!("cabinet-route-lead"),
                &[lays, route.site.len()],
                vec![route.cabinet.as_str().into()],
            )
        };
        let command = route.command.clone();
        self.preview_host_card_as(
            &command,
            key!("reason-route"),
            CardOrigin::Cabinet(CabinetOrigin::Route(Box::new(CabinetCard {
                route,
                folio: folio.to_owned(),
                lead,
                picked: None,
            }))),
        )
    }

    /// The card's tick and its rows (`layout.route_card {all?, wire?}`): `all` plans every wire again or the due ones
    /// only; `wire` picks a row to show its way alone (the picked one again shows them all).
    pub(crate) fn act_layout_route_card(&mut self, p: &Map<String, Value>) -> Outcome {
        let Some(card) = self
            .property_grid
            .card
            .as_mut()
            .and_then(|c| match &mut c.origin {
                CardOrigin::Cabinet(CabinetOrigin::Route(c)) => Some(c),
                _ => None,
            })
        else {
            return Outcome::refused(key!("reason-route-card"));
        };
        if let Some(wire) = p
            .get("wire")
            .and_then(Value::as_str)
            .and_then(|w| Uuid::parse_str(w).ok())
        {
            card.picked = (card.picked != Some(wire)).then_some(wire);
            return Outcome::Done;
        }
        let all = p.get("all").and_then(Value::as_bool).unwrap_or(!card.route.all);
        let folio = card.folio.clone();
        self.cabinet_route_card(&folio, all)
    }

    /// Apply on a cabinet card: the plan is stored in one step, and the toast says what it routed, or the ways it
    /// removed when it routed nothing.
    pub(in crate::shell) fn apply_cabinet_card(&mut self, card: Card) -> Outcome {
        let CardOrigin::Cabinet(CabinetOrigin::Route(c)) = &card.origin else {
            return Outcome::Done;
        };
        let routed = c.route.laid().count();
        let gone = c.route.gone;
        let cabinet = c.route.cabinet.clone();
        let out = self.apply_bulk_card(card);
        if out == Outcome::Done {
            // What it routed, then the ways it removed: also when it routed wires beside them.
            let routed = (routed > 0 || gone == 0)
                .then(|| strings::format_counted(count_key!("toast-cabinet-routed"), routed, &[&cabinet]));
            let removed = (gone > 0)
                .then(|| strings::format_counted(count_key!("toast-cabinet-gone"), gone, &[&cabinet]));
            let undo = self.undo_offer();
            let sentences = routed.into_iter().chain(removed).collect();
            self.notes
                .push(crate::notifications::Note::of("edit", sentences).offering([undo]));
        }
        out
    }

    /// The stored ways of the wires at the placements selected on the panel page of canvas `group`, and of the wires
    /// selected (in the Connections table, by a Way row's Show on), each with whether it no longer holds (doc 12
    /// §12.5); none while a cabinet card is open.
    pub fn selected_ways(&self, group: usize) -> Vec<(Vec<(i64, i64)>, bool)> {
        self.shown_ways(group)
            .into_iter()
            .map(|w| (w.points, w.stale))
            .collect()
    }

    /// The labels of the ways of the wires selected themselves on the panel page of canvas `group` (doc 12 §12.5): the
    /// chip "104.3 · 1175 mm" on the way, and "to -104E1 in the door" where it leaves for a door; page nm and words.
    pub fn selected_way_labels(&self, group: usize) -> Vec<((i64, i64), String)> {
        let mm = |n: ew_units::Nm| ew_api::output::mm_with_unit(i128::from(n.0), false);
        let mut out = Vec::new();
        for w in self.shown_ways(group) {
            if let Some((at, number, length)) = w.chip {
                let length = length.map_or_else(|| strings::text(key!("props-empty-value")).to_owned(), mm);
                out.push((at, strings::format(key!("way-chip"), &[&number, &length])));
            }
            if let Some((at, tag)) = w.door {
                out.push((at, strings::format(key!("way-to-door"), &[&tag])));
            }
        }
        out
    }

    /// The ways the panel page of canvas `group` draws for the selection; none while a cabinet card is open.
    pub(in crate::shell) fn shown_ways(&self, group: usize) -> Vec<ew_api::cabinet_route::ShownWay> {
        if self
            .property_grid
            .card
            .as_ref()
            .is_some_and(|c| matches!(c.origin, CardOrigin::Cabinet(CabinetOrigin::Route(_))))
        {
            return Vec::new();
        }
        self.selection_marks(group)
            .map(|m| m.ways.clone())
            .unwrap_or_default()
    }

    /// The fullest pieces of the ducts selected on the panel page of canvas `group`, hatched, with their fill chips
    /// (doc 12-3d §12.5).
    pub fn selected_duct_marks(&self, group: usize) -> Vec<DuctPieceMark> {
        self.selection_marks(group)
            .map(|m| m.ducts.clone())
            .unwrap_or_default()
    }

    /// What the selection shows on the panel page of canvas `group`, worked out once per revision, page and selection
    /// (the window asks for it on every frame).
    fn selection_marks(&self, group: usize) -> Option<std::sync::Arc<SelectionMarks>> {
        let (Some(_), Some(folio), Some(rev)) =
            (self.canvas_of(group), self.current_folio(), self.revision())
        else {
            return None;
        };
        let ids: Vec<Uuid> = self.tools.selection.items.iter().map(|e| e.0).collect();
        if ids.is_empty() {
            return None;
        }
        let key: MarksKey = (rev, folio.to_owned(), ids);
        if let Some((k, marks)) = &*self.state().marks_cache.borrow()
            && *k == key
        {
            return Some(marks.clone());
        }
        let session = self.project_session()?;
        let marks = std::sync::Arc::new(SelectionMarks {
            ways: session.ways_at(&key.1, &key.2),
            ducts: session
                .duct_marks(&key.1, &key.2)
                .into_iter()
                .map(|m| DuctPieceMark {
                    piece: m.piece,
                    chip: m.chip,
                    words: chip_words(m.percent, m.limit, m.over),
                })
                .collect(),
        });
        *self.state().marks_cache.borrow_mut() = Some((key, marks.clone()));
        Some(marks)
    }

    /// The wire of the `i`-th way of an open cabinet card (the order of [`CabinetMarks::ways`]).
    pub fn cabinet_way_wire(&self, group: usize, i: usize) -> Option<Uuid> {
        let _ = group;
        match &self.property_grid.card.as_ref()?.origin {
            CardOrigin::Cabinet(CabinetOrigin::Route(c)) => c.route.ways.get(i).map(|w| w.wire),
            _ => None,
        }
    }

    /// The marks an open cabinet card draws on the canvas of `group` while it shows the card's page and the card is
    /// current.
    pub fn cabinet_marks(&self, group: usize) -> CabinetMarks {
        let Some((card, c)) = self
            .property_grid
            .card
            .as_ref()
            .filter(|c| self.revision() == Some(c.preview.base_rev))
            .and_then(|card| match &card.origin {
                CardOrigin::Cabinet(CabinetOrigin::Route(c)) => Some((card, c)),
                _ => None,
            })
        else {
            return CabinetMarks::default();
        };
        let _ = card;
        if self.canvas_of(group).is_none() || self.current_folio() != Some(c.folio.as_str()) {
            return CabinetMarks::default();
        }
        CabinetMarks {
            ways: c
                .route
                .ways
                .iter()
                .map(|w| (w.page.clone(), c.picked == Some(w.wire)))
                .collect(),
            chips: c
                .route
                .ducts
                .iter()
                .map(|d| (d.chip, chip_words(d.percent, d.limit, d.over)))
                .collect(),
            notes: door_note(&c.route.ways).into_iter().collect(),
        }
    }
}

/// The note of the wires a plan lays into the doors, where the first of them leaves the plate: "9 wires to the door".
fn door_note(ways: &[ew_api::cabinet_route::CardWay]) -> Option<((i64, i64), String)> {
    let at: Vec<(i64, i64)> = ways.iter().filter_map(|w| w.door_at).collect();
    let first = *at.first()?;
    Some((
        first,
        strings::format_count(count_key!("cabinet-route-to-door"), at.len()),
    ))
}
