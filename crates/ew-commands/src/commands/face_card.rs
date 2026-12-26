// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `terminal.face_card` (`FaceCard`, docs/design/06a-drafting.md §4.8, doc 10 §3.6): the wire to a PLC card on
//! the terminal's pin that faces the card.

use std::collections::{BTreeMap, BTreeSet};

use ew_ids::Id;
use ew_model::EndpointKey;
use ew_schema::{Channel, Connection, Device, Endpoint, Function, Kind, Page, Representation};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::swap_sides::draw_partners;
use crate::command::{Command, Outcome};
use crate::error::CmdError;
use crate::geometry::{RepCp, drawn_cp, rep_cps};
use crate::meta::CommandMeta;
use crate::proxy::UuidS;
use crate::tx::TxBuilder;

/// `terminal.face_card` (`FaceCard`): puts each wire between a PLC card's channel pin and a terminal on the terminal's
/// pin that faces the card (docs/design/06a-drafting.md §4.8), in one undo step: of a terminal drawn with two pins on
/// the page the wire is drawn on, the pin that leaves the opposite way to the channel pin (a terminal over a card whose
/// pins face up takes the card's wire on its lower pin). Where the wire is on the other pin, everything at the
/// terminal's two pins changes places, a bond or a potential's definition there with the wires, and the wires on that
/// page lose their routes, to be routed anew (Arrange and route draws them); another page that draws the terminal looks
/// as before; the terminal stays in the circuit between the card and the field as before. Exactly one of `card` and
/// `strip`. Rejected: neither or both; a device that does not exist; a `card` without channels, a `strip` that is no
/// strip; no wire on a far pin. Interactive. Outcome: the card or the strip.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FaceCard {
    /// The card: the terminals wired to the pins of its channels.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<UuidS>")]
    pub card: Option<Id<Device>>,
    /// The strip: its terminals wired to the pin of a card's channel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<UuidS>")]
    pub strip: Option<Id<Device>>,
}

/// A wire between a card's channel pin and a terminal's pin, on its page.
struct CardWire {
    card: (Id<Function>, u16),
    terminal: (Id<Function>, u16),
    page: Id<Page>,
}

impl FaceCard {
    /// The wires between a channel pin and a terminal that the command weighs.
    fn wires(&self, tx: &TxBuilder<'_>, device: Id<Device>) -> Vec<CardWire> {
        let terminal_of = |f: Id<Function>| {
            let d = tx.get::<Function>(f)?.device?;
            tx.get::<Device>(d)?.aspects.terminal.as_ref().map(|t| t.strip)
        };
        let ends = |c: &Connection| match (&c.a, &c.b) {
            (Endpoint::Cp(f, i), Endpoint::Cp(g, j)) => Some([(*f, *i), (*g, *j)]),
            _ => None,
        };
        let mut out = Vec::new();
        let mut push = |c: &Connection, card: (Id<Function>, u16), terminal: (Id<Function>, u16)| {
            if let Some(page) = c.page {
                out.push(CardWire { card, terminal, page });
            }
        };
        if self.card.is_some() {
            for ch in tx.channels_of_module(device) {
                let Some(Endpoint::Cp(f, i)) = tx.get::<Channel>(ch).and_then(|c| c.binding.clone()) else {
                    continue;
                };
                for id in tx.connections_at(EndpointKey::Cp(f, i)) {
                    let Some(c) = tx.get::<Connection>(id) else {
                        continue;
                    };
                    for [mine, other] in ends(&c).into_iter().flat_map(|[a, b]| [[a, b], [b, a]]) {
                        if mine == (f, i) && terminal_of(other.0).is_some() {
                            push(&c, mine, other);
                        }
                    }
                }
            }
        } else {
            for t in tx.terminals_of_strip(device) {
                for f in tx.functions_of_device(t) {
                    for id in tx.connections_of_function(f) {
                        let Some(c) = tx.get::<Connection>(id) else {
                            continue;
                        };
                        for [mine, other] in ends(&c).into_iter().flat_map(|[a, b]| [[a, b], [b, a]]) {
                            if mine.0 == f && !tx.channels_at_cp(other.0, other.1).is_empty() {
                                push(&c, other, mine);
                            }
                        }
                    }
                }
            }
        }
        out
    }
}

impl Command for FaceCard {
    const NAME: &'static str = "terminal.face_card";

    fn meta() -> CommandMeta {
        CommandMeta::edit(Self::NAME)
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        let device = match (self.card, self.strip) {
            (Some(d), None) | (None, Some(d)) => d,
            _ => return tx.reject(text!("refusal-face-card-target")),
        };
        let d = tx.require::<Device>(device)?;
        let what = crate::words::device(tx, device);
        if self.card.is_some() && tx.channels_of_module(device).is_empty() {
            return tx.reject(text!("refusal-face-card-no-card", what));
        }
        if self.strip.is_some() && d.aspects.strip.is_none() {
            return tx.reject(text!("refusal-face-card-no-strip", what));
        }
        // Each terminal's two pins, swapped once, with the pages where a card's wire is on the far one.
        let mut swaps: BTreeMap<(Id<Function>, u16, u16), BTreeSet<Id<Page>>> = BTreeMap::new();
        for w in self.wires(tx, device) {
            let Some(card_out) = drawn_cp(tx, w.card.0, w.card.1, w.page).and_then(|c| c.out) else {
                continue;
            };
            let (f, idx) = w.terminal;
            // The terminal's pins as its representation on the page draws them: two, the one at the wire and the other.
            let pins: Option<Vec<RepCp>> = tx
                .reps_of_function(f)
                .into_iter()
                .filter_map(|r| tx.get::<Representation>(r))
                .filter(|r| r.page == w.page)
                .map(|r| {
                    rep_cps(tx, &r)
                        .into_iter()
                        .filter(|p| p.function == f)
                        .collect::<Vec<_>>()
                })
                .find(|pins| pins.iter().any(|p| p.idx == idx));
            let Some([a, b]) = pins
                .as_deref()
                .and_then(|p| <&[RepCp; 2]>::try_from(p).ok())
                .copied()
            else {
                continue;
            };
            let (here, other) = if a.idx == idx { (a, b) } else { (b, a) };
            let faces = |p: &RepCp| {
                p.out
                    .is_some_and(|o| o.x.0 == -card_out.x.0 && o.y.0 == -card_out.y.0)
            };
            if !faces(&here) && faces(&other) {
                let pins = (f, here.idx.min(other.idx), here.idx.max(other.idx));
                swaps.entry(pins).or_default().insert(w.page);
            }
        }
        if swaps.is_empty() {
            return tx.reject(text!("refusal-face-card-nothing", what));
        }
        for ((f, i, j), pages) in swaps {
            let other = |k: u16| (k == i).then_some(j).or((k == j).then_some(i));
            // On a page where nothing was the wrong way round the symbol draws each clamp at its partner's pin, so that
            // nothing there moves; the terminals of a strip segment do not turn, and their wires are routed anew too.
            let mut anew = pages;
            for r in tx.reps_of_function(f) {
                let rep = tx.require::<Representation>(r)?;
                if anew.contains(&rep.page) {
                    continue;
                }
                if rep.functions.len() == 1 {
                    draw_partners(tx, &rep, f, &other)?;
                } else {
                    anew.insert(rep.page);
                }
            }
            let mut ids = tx.connections_at(EndpointKey::Cp(f, i));
            ids.extend(tx.connections_at(EndpointKey::Cp(f, j)));
            ids.sort_unstable();
            ids.dedup();
            let wires: Vec<_> = ids
                .into_iter()
                .filter_map(|id| tx.get::<Connection>(id))
                .collect();
            // A wire between the two pins themselves stays as it is.
            let between: BTreeSet<_> = (wires.iter())
                .filter(|w| {
                    [&w.a, &w.b]
                        .iter()
                        .all(|e| matches!(e, Endpoint::Cp(g, k) if *g == f && other(*k).is_some()))
                })
                .map(|w| w.id)
                .collect();
            // Everything else at the two clamps changes places: the wires, and with them what says what they are, a bond
            // or a potential's definition at the clamp.
            tx.move_cps(&BTreeSet::from([f]), &between, &|f, k| (f, other(k).unwrap_or(k)))?;
            for was in wires.iter().filter(|w| !between.contains(&w.id)) {
                if was.page.is_some_and(|p| anew.contains(&p)) {
                    tx.update::<Connection>(was.id, |c| c.route.clear())?;
                }
            }
        }
        Ok(Outcome::primary((Kind::Device, device.cast())))
    }
}
