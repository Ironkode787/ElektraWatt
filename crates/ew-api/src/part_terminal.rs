// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A valve terminal's **Kind** and **Solenoids per position** in Parts (doc 11, valve terminals, "What Parts shows"; doc
//! 07 §5.14): what the terminal is driven through, a bus node or a plug, and how many solenoids the valve at each of its
//! positions has, which write one of the two usual patterns: a bus node's positions map (`plc.positions`, its outputs
//! that many per position) or a multipin's plug pins (`fluid.pins`, its common on a pin no entry names). A part whose
//! map is neither pattern shows no Solenoids per position, and its map stays as it was until one is chosen.

use ew_mltext::Ident;
use ew_schema::{MapSpec, Part, PlcRole, PositionMap, SolenoidChannel, SolenoidPin};

use crate::Session;
use crate::part_editor::{DraftMessage, PartSheet, message};

impl Session {
    /// Kind of a valve terminal's sheet changed: a multipin has no PLC station and no network port of its own (its
    /// plug's pins are the part's), so the PLC form and the port the start gave go; a bus node is a station with
    /// outputs, which its PLC form takes where it is empty.
    pub(crate) fn terminal_kind_changed(&self, draft: &mut PartSheet) {
        if draft.terminal.kind == MULTIPIN {
            draft.plc = crate::part_plc::PlcRows::new_part();
            draft.pins_follow_plc();
            draft
                .messages
                .retain(|x| crate::part_plc::plc_field(&x.field).is_none());
            if draft.port_as_started() {
                draft.remove_bus_row(0);
            }
        } else if draft.plc.role.trim().is_empty() {
            for (field, text) in [("plc.role", "station"), ("plc.kind", "do")] {
                // A message of the PLC form stays at its field.
                let _ = self.set_draft_field(draft, field, text);
            }
        }
    }

    /// A bus node's outputs, that many per position (doc 11, valve terminals, "What Parts shows"): its PLC form's
    /// count follows Solenoids per position over the positions its PLC data is written for (the held map's count,
    /// which placing scales, rule 6), else over Positions, while both are given.
    pub(crate) fn terminal_outputs(&self, draft: &mut PartSheet) {
        let held = (draft.original.sections.plc.as_ref())
            .and_then(|s| s.positions.as_ref())
            .map(|m| m.count);
        let positions = held.or_else(|| {
            (draft.row_text("sections.fluid.positions")).and_then(|t| t.trim().parse::<u16>().ok())
        });
        if draft.terminal.kind == NODE
            && draft.plc.role.trim() == "station"
            && let (Some(p), Some(n)) = (positions, per_position(&draft.terminal))
        {
            let count = (u32::from(p) * u32::from(n)).to_string();
            if draft.plc.count.trim() != count {
                // A message of the PLC form stays at its field.
                let _ = self.set_draft_field(draft, "plc.count", &count);
            }
        }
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

/// The rows written into part `p` where they differ from those it was opened with (`held`): the pattern of the
/// solenoids per position into a bus node's positions map, written for the count its map held, else for the part's
/// positions, or into a multipin's plug pins, the other kind's pattern gone. Nothing where the solenoids are not given
/// (a map of another form stays).
pub(crate) fn apply(rows: &TerminalRows, held: &TerminalRows, p: &mut Part) {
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
