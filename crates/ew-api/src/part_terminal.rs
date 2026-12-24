// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A valve terminal's **Kind** and **Solenoids per position** in Parts (doc 11, valve terminals, "What Parts shows"; doc
//! 07 §5.14): what the terminal is driven through, a bus node or a plug, and how many solenoids the valve at each of its
//! positions has, which write one of the two usual patterns: a bus node's positions map (`plc.positions`, its outputs
//! that many per position) or a multipin's plug pins (`fluid.pins`, its common on a pin no entry names). A part whose
//! map is neither pattern shows no Solenoids per position, and its map stays as it was until one is chosen. What they
//! make of the part's PLC data and pins is one function's, [`PartSheet::terminal_follows`].

use std::collections::BTreeSet;

use ew_mltext::Ident;
use ew_schema::{
    ChannelState, CpData, MapSpec, Part, PlcRole, PositionMap, PotentialType, SolenoidChannel, SolenoidPin,
};

use crate::part_editor::{DraftMessage, PartSheet, message, stored_word};
use crate::part_plc::{MAX_CHANNELS, PlcRows, cp_data};

/// A terminal's count of positions.
const POSITIONS: &str = "sections.fluid.positions";
/// The most positions a terminal made in a range has.
const MOST: &str = "sections.fluid.position_range.max";
/// The common of the solenoids as a plug gets it, the person's to name as its data sheet does.
const COMMON: &str = "COM";
/// Where the starter's terminals are listed, by kind.
const LISTED: [(&str, [&str; 3]); 2] = [
    (NODE, ["ValveTerminalNode", "Station", "Generic"]),
    (MULTIPIN, ["ValveTerminalNode", "Multipin", "Generic"]),
];

/// Whether `field` is one of the fields a terminal's PLC data and pins follow ([`PartSheet::terminal_follows`]).
pub(crate) fn follows(field: &str) -> bool {
    matches!(field, POSITIONS | MOST)
}

impl PartSheet {
    /// Kind of a valve terminal's sheet becomes `kind` ([`PartSheet::terminal_follows`]): the pins the kind before gave
    /// go, each with its row of Connection points set aside, and a bus node's PLC data and network ports with them,
    /// which come back as they were with the bus node.
    pub(crate) fn set_terminal_kind(&mut self, kind: &str) {
        if self.terminal.kind == NODE {
            // A supply pin the person renamed is set aside, and comes back, under the name it was given.
            self.plc.pin_of.clear();
            "L+".clone_into(&mut self.plc.l_plus);
            "M".clone_into(&mut self.plc.m);
            self.plc_changed();
            let plc = std::mem::replace(&mut self.plc, PlcRows::new_part());
            self.node_aside = Some((plc, std::mem::take(&mut self.bus)));
            self.plc_changed();
        }
        self.drop_formed();
        kind.clone_into(&mut self.terminal.kind);
        if kind == NODE {
            let (plc, bus) = self.node_aside.take().unwrap_or_else(|| {
                let plc = PlcRows {
                    role: "station".to_owned(),
                    kind: "do".to_owned(),
                    pin_of: String::new(),
                    l_plus: "L+".to_owned(),
                    m: "M".to_owned(),
                    ..PlcRows::new_part()
                };
                (plc, Vec::new())
            });
            self.plc = plc;
            if self.bus.is_empty() {
                self.bus = bus;
            }
            if self.bus.is_empty() {
                self.add_bus_row();
            }
        }
        self.recheck_bus();
        self.terminal_follows();
    }

    /// What a valve terminal's Kind, Positions, Most positions and Solenoids per position make of its PLC data and its
    /// pins (doc 11 §3.2, "What Kind makes of the part"), after one of them changed: the shape the starter's terminals
    /// have, so that no reader of a part needs a rule for a terminal made by hand.
    ///
    /// * A bus node's outputs, that many per position over the positions its PLC data is written for (the held map's
    ///   count, which placing scales, rule 6), else over Positions; they have no pins, and its supply L+ and M where
    ///   nothing on it carries L+.
    /// * A multipin's plug pins ([`PartSheet::plug`]).
    pub(crate) fn terminal_follows(&mut self) {
        let Some((_, listed)) = LISTED.iter().find(|(kind, _)| *kind == self.terminal.kind) else {
            return;
        };
        self.followed_terminal = true;
        // Listed where the starter's terminal of the other kind is, it moves along; a place he chose stays.
        let at = self.text("category").trim();
        if LISTED.iter().any(|(_, l)| l.join("/") == at) {
            self.set_text("category", &listed.join("/"));
        }
        if self.terminal.kind == MULTIPIN {
            if let Some(plug) = self.plug() {
                self.pins_follow(&plug);
            }
            return;
        }
        // The pins of outputs first, so that none of them becomes a supply pin in its place.
        self.plc.pin_of.clear();
        let written = (self.original.sections.plc.as_ref())
            .and_then(|s| s.positions.as_ref())
            .map(|m| m.count);
        if let (Some(p), Some(n)) = (
            written.or_else(|| self.count_at(POSITIONS)),
            per_position(&self.terminal),
        ) {
            self.plc.count = (u32::from(p) * u32::from(n)).to_string();
        }
        self.plc_changed();
        let carries = stored_word(&PotentialType::LPlus);
        if self.plc.supply_pins().is_empty() && !self.pins.iter().any(|p| p.role == carries) {
            "L+".clone_into(&mut self.plc.l_plus);
            "M".clone_into(&mut self.plc.m);
            self.plc_changed();
        }
    }

    /// The count above zero the row `field` holds.
    fn count_at(&self, field: &str) -> Option<u16> {
        (self.row_text(field)?.trim().parse().ok()).filter(|n| *n > 0)
    }

    /// The pins of a multipin's plug: those its solenoids take at every position up to the most it is made in, by their
    /// numbers, then the common, given where the part has no pin of the person's that no solenoid takes (a protective
    /// or functional earth is none) and kept until Kind changes. `None` without a count of positions. A count whose
    /// solenoids need more pins than a plug can have gets a message at its field, and the pins stay.
    pub(crate) fn plug(&mut self) -> Option<Vec<CpData>> {
        let most = self
            .count_at(MOST)
            .filter(|m| Some(*m) > self.count_at(POSITIONS));
        let (field, top) = match most {
            Some(most) => (MOST, most),
            None => (POSITIONS, self.count_at(POSITIONS)?),
        };
        let map: Vec<(String, MapSpec)> = match per_position(&self.terminal) {
            Some(n) => (pattern(true, n).iter())
                .map(|(s, e)| ((*s).to_owned(), MapSpec::Expr((*e).to_owned())))
                .collect(),
            None => (self.original.sections.fluid.iter().flat_map(|f| &f.pins))
                .map(|e| (e.solenoid.as_str().to_owned(), e.pin.clone()))
                .collect(),
        };
        let at = |e: &MapSpec, p: u16| ew_derive::plug_pin(e, u32::from(p));
        let beyond = map.iter().find_map(|(s, e)| {
            let pin = at(e, top - 1).filter(|pin| *pin > u32::from(MAX_CHANNELS))?;
            let (top, pin, most) = (top.to_string(), pin.to_string(), MAX_CHANNELS.to_string());
            Some(message(
                field,
                key!("error-part-terminal-plug"),
                &[&top, s, &pin, &most],
            ))
        });
        let too_many = beyond.is_some();
        self.set_message(field, beyond);
        if too_many {
            return None;
        }
        let numbers: BTreeSet<u32> = (0..top)
            .flat_map(|p| map.iter().filter_map(move |(_, e)| at(e, p)))
            .collect();
        let numbers: Vec<String> = numbers.into_iter().map(|n| n.to_string()).collect();
        let earth = [PotentialType::Pe, PotentialType::Fe].map(|t| stored_word(&t));
        let his_common = self.pins.iter().any(|p| {
            !numbers.contains(&p.name) && !self.formed.contains(&p.name) && !earth.contains(&p.role)
        });
        let common = !his_common || self.pins.iter().any(|p| p.name == COMMON);
        let names = numbers.iter().map(String::as_str).chain(common.then_some(COMMON));
        Some(
            (0..)
                .zip(names)
                .map(|(idx, name)| cp_data(idx, name, None))
                .collect(),
        )
    }
}

/// A bus node: the terminal's outputs are a station's ([`TerminalRows::kind`]).
pub const NODE: &str = "node";
/// A multipin: the terminal is wired through its plug.
pub const MULTIPIN: &str = "multipin";

/// A valve terminal's Kind and Solenoids per position as the sheet's texts (`parts.field`'s `terminal.kind`,
/// `terminal.solenoids`).
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct TerminalRows {
    /// [`NODE`] or [`MULTIPIN`]; empty: no valve terminal.
    pub kind: String,
    /// `1` or `2`; empty where the part's map is neither usual pattern.
    pub solenoids: String,
}

/// The usual pattern of `n` solenoids per position (1 or 2): each solenoid with the output (a bus node's) or the plug
/// pin (a multipin's) it takes at position index p.
fn pattern(multipin: bool, n: u8) -> &'static [(&'static str, &'static str)] {
    match (multipin, n) {
        (false, 1) => &[("14", "p")],
        (false, _) => &[("14", "2p"), ("12", "2p+1")],
        (true, 1) => &[("14", "p+1")],
        (true, _) => &[("14", "2p+1"), ("12", "2p+2")],
    }
}

/// Whether a part's map, as (solenoid, expression) in its order, is the usual pattern of `n` solenoids.
fn is_pattern(map: &[(String, Option<String>)], multipin: bool, n: u8) -> bool {
    let want = pattern(multipin, n);
    map.len() == want.len()
        && map
            .iter()
            .zip(want)
            .all(|((s, e), (ws, we))| s == ws && e.as_deref() == Some(*we))
}

/// A map's expression, where it is one.
fn expression(m: &MapSpec) -> Option<String> {
    match m {
        MapSpec::Expr(e) => Some(e.replace(' ', "")),
        _ => None,
    }
}

/// The Kind and Solenoids per position of part `p`: a multipin where its pneumatic section names plug pins, else a bus
/// node where its positions or its PLC station say it is a terminal; the solenoids where its map is a usual pattern.
pub(crate) fn rows_of(p: &Part) -> TerminalRows {
    let fluid = p.sections.fluid.as_ref();
    let pins: Vec<(String, Option<String>)> = (fluid.iter().flat_map(|f| f.pins.iter()))
        .map(|e| (e.solenoid.as_str().to_owned(), expression(&e.pin)))
        .collect();
    let multipin = !pins.is_empty();
    let map: Vec<(String, Option<String>)> = if multipin {
        pins
    } else {
        (p.sections.plc.iter())
            .filter_map(|s| s.positions.as_ref())
            .flat_map(|m| m.map.iter())
            .map(|e| (e.solenoid.as_str().to_owned(), expression(&e.channel)))
            .collect()
    };
    let terminal = multipin || !map.is_empty() || fluid.is_some_and(|f| f.positions.is_some());
    TerminalRows {
        kind: match (terminal, multipin) {
            (false, _) => String::new(),
            (true, true) => MULTIPIN.to_owned(),
            (true, false) => NODE.to_owned(),
        },
        solenoids: [1, 2]
            .into_iter()
            .find(|n| is_pattern(&map, multipin, *n))
            .map(|n| n.to_string())
            .unwrap_or_default(),
    }
}

/// What a valve terminal part offers in the device browser, read in one place from the same fields `rows_of` and
/// `terminal_follows` read.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TerminalFacts {
    /// Whether it is a multipin terminal (`false`: bus node).
    pub multipin: bool,
    /// Its count of positions as `(min, max)` (equal when fixed).
    pub positions: Option<(u16, u16)>,
    /// Its own inputs (digital or analogue input channels on the head itself).
    pub inputs: u16,
    /// Maximum further modules (such as input modules) its station accepts (`plc.limits.max_modules`).
    pub max_modules: Option<u16>,
}

/// The valve-terminal facts of `p` (`None` for a part that is no valve terminal), asking [`rows_of`].
pub(crate) fn facts(p: &Part) -> Option<TerminalFacts> {
    let rows = rows_of(p);
    if rows.kind.is_empty() {
        return None;
    }
    let fluid = p.sections.fluid.as_ref();
    let plc = p.sections.plc.as_ref();
    let positions = fluid
        .and_then(|f| f.position_range.as_ref().map(|r| (r.min, r.max)))
        .or_else(|| fluid.and_then(|f| f.positions.map(|n| (n, n))))
        .or_else(|| plc.and_then(|s| s.positions.as_ref()).map(|m| (m.count, m.count)));
    let inputs = plc
        .map(|s| {
            s.channel_specs()
                .into_iter()
                .filter(|(_, c)| matches!(c.kind, ew_schema::ChannelKind::Di | ew_schema::ChannelKind::Ai))
                .fold(0u16, |sum, (_, c)| sum.saturating_add(c.count))
        })
        .unwrap_or(0);
    let max_modules = plc.and_then(|s| s.limits.as_ref()).and_then(|l| l.max_modules);
    Some(TerminalFacts {
        multipin: rows.kind == MULTIPIN,
        positions,
        inputs,
        max_modules,
    })
}

/// `terminal.<member>` as the member (`kind`, `solenoids`).
pub(crate) fn terminal_field(field: &str) -> Option<&str> {
    field
        .strip_prefix("terminal.")
        .filter(|m| matches!(*m, "kind" | "solenoids"))
}

/// The message of a text typed into `terminal.<member>`: a kind is a bus node or a multipin, the solenoids one or two.
pub(crate) fn check(member: &str, text: &str) -> Option<DraftMessage> {
    let t = text.trim();
    let field = format!("terminal.{member}");
    match member {
        "kind" if !matches!(t, NODE | MULTIPIN | "") => {
            Some(message(&field, key!("error-part-terminal-kind"), &[t]))
        }
        "solenoids" if !matches!(t, "1" | "2" | "") => {
            Some(message(&field, key!("error-part-terminal-solenoids"), &[t]))
        }
        _ => None,
    }
}

/// The solenoids per position the rows give, where they give one.
pub(crate) fn per_position(rows: &TerminalRows) -> Option<u8> {
    rows.solenoids.trim().parse().ok().filter(|n| matches!(n, 1 | 2))
}

/// The sheet's rows written into part `p` where they differ from those it was opened with: the pattern of the
/// solenoids per position into a bus node's positions map, written for the count its map held, else for the part's
/// positions, or into a multipin's plug pins, the other kind's pattern gone. Nothing where the solenoids are not given
/// (a map of another form stays).
pub(crate) fn apply(draft: &PartSheet, p: &mut Part) {
    let (rows, held) = (&draft.terminal, &rows_of(&draft.original));
    // A terminal that followed its Kind and its counts is the starter's in this too: an output no solenoid takes is
    // deactivated, and it is listed with the valve terminals where he names no other place.
    if draft.followed_terminal {
        if let Some(plc) = p.sections.plc.as_mut().filter(|_| rows.kind == NODE) {
            plc.unbound.get_or_insert(ChannelState::Deactivated);
        }
        let listed = LISTED.iter().find(|(kind, _)| *kind == rows.kind);
        if let (None, Some((_, l))) = (&p.category, listed) {
            let [a, b, c] = l.map(|w| Ident::from_input(w).expect("a category's level is a name"));
            p.category = Some((a, b, c));
        }
    }
    let Some(n) = per_position(rows).filter(|_| rows != held) else {
        return;
    };
    let multipin = rows.kind == MULTIPIN;
    let ident = |s: &str| Ident::from_input(s).expect("a solenoid of the usual patterns is a name");
    let entries = pattern(multipin, n);
    let fluid = p.sections.fluid.get_or_insert_default();
    let count = fluid.positions;
    fluid.pins = if multipin {
        (entries.iter())
            .map(|(s, e)| SolenoidPin {
                solenoid: ident(s),
                pin: MapSpec::Expr((*e).to_owned()),
                extra: Default::default(),
            })
            .collect()
    } else {
        Vec::new()
    };
    if let Some(plc) = p.sections.plc.as_mut() {
        plc.positions = (!multipin && plc.role == PlcRole::Station)
            .then(|| {
                let count = plc.positions.as_ref().map(|m| m.count).or(count)?;
                Some(PositionMap {
                    count,
                    map: (entries.iter())
                        .map(|(s, e)| SolenoidChannel {
                            solenoid: ident(s),
                            channel: MapSpec::Expr((*e).to_owned()),
                            extra: Default::default(),
                        })
                        .collect(),
                    extra: Default::default(),
                })
            })
            .flatten();
    }
}
