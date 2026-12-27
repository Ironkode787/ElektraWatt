// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A valve terminal's positions in its station view (doc 10 §3.7, doc 10 "the station's view", doc 11 §3.2): the
//! header's Positions and Order code fields, a range of positions and what the view's bar does on it (Fill…,
//! Blanking plate, Empty, State, Fill down, Paste of part numbers), and the Part and State cells of the positions
//! table. Each range command is one `valve.set_positions`, previewed in the Preview tab; a cell is a one-row call
//! committed at once, as a table cell is; with a valve set spare its open ports are plugged in the same step.

use ew_api::AnyCommand;
use ew_api::commands::{
    FixAll, FixCommand, NewPartPage, OccupancyParam, PositionRow, SetCount, SetPositions, ValveStateParam,
};
use ew_api::output::{CataloguePart, Id, RackView, Uuid};
use ew_api::symbols::Ident;
use ew_api::symbols::schema::PartRef;
use serde_json::{Map, Value};

use crate::area::{RackFact, StationCursor, rack_range};
use crate::key;
use crate::shell::copies::valve_copies;
use crate::shell::plc::State;
use crate::shell::tools::command_failed;
use crate::shell::whole::Area;
use crate::shell::{CardOrigin, Outcome, failed, flag, string_param};
use crate::strings;

/// What one pasted or typed line names for a valve position (doc 10 §3.7, paste rules 2 to 4).
#[derive(Clone, PartialEq, Eq, Debug)]
enum Line {
    /// An empty line: the position stays as it is.
    Keep,
    /// What the position holds after.
    Holds(OccupancyParam),
    /// Left out, with its reason.
    Out(String),
}

/// The words a blanking plate is pasted or typed as, in either language and any case (paste rule 2).
const BLANK_WORDS: [&str; 2] = ["blanking plate", "blindplaat"];

/// A state of the State cell and the bar's State list by its word in the parameters (`used`, `spare`, `reserved`,
/// `not_fitted`).
fn state_param(word: &str) -> Option<ValveStateParam> {
    match word {
        "used" => Some(ValveStateParam::Used),
        "spare" => Some(ValveStateParam::Spare),
        "reserved" => Some(ValveStateParam::Reserved),
        "not_fitted" => Some(ValveStateParam::NotFitted),
        _ => None,
    }
}

/// What `line` names (paste rules 2 to 4): a blanking plate (the words, or the number of a part a blanking plate of the
/// project carries), a valve part matched exactly (case and the spaces around it ignored) with the part numbers, then
/// the order numbers, then the variants' numbers (which give that variant), of the project's parts, then of the
/// libraries' parts the device browser lists; nothing guessed.
fn match_line(line: &str, parts: &[CataloguePart], plates: &[Uuid]) -> Line {
    let line = line.split('\t').next().unwrap_or_default().trim();
    if line.is_empty() {
        return Line::Keep;
    }
    let lower = line.to_lowercase();
    if BLANK_WORDS.contains(&lower.as_str()) {
        return Line::Holds(OccupancyParam::Blank { part: None });
    }
    let same = |s: &str| !s.is_empty() && s.to_lowercase() == lower;
    // Each hit: the part, the variant whose number the line is, and the number it prints.
    fn whole(p: &CataloguePart) -> (&CataloguePart, Option<Ident>, &str) {
        (p, None, &p.part_number)
    }
    let hits = [false, true]
        .into_iter()
        .find_map(|library| {
            let of = || parts.iter().filter(move |p| p.library.is_some() == library);
            [
                of().filter(|p| same(&p.part_number))
                    .map(whole)
                    .collect::<Vec<_>>(),
                of().filter(|p| same(&p.order_number)).map(whole).collect(),
                of().filter_map(|p| {
                    let (key, _, number) = p.variants.iter().find(|v| same(&v.2))?;
                    Some((p, key.parse::<Ident>().ok(), number.as_str()))
                })
                .collect(),
            ]
            .into_iter()
            .find(|h| !h.is_empty())
        })
        .unwrap_or_default();
    match hits.as_slice() {
        [] => Line::Out(strings::format(key!("rack-paste-unknown"), &[line])),
        [(p, ..)] if plates.contains(&p.copy) => Line::Holds(OccupancyParam::Blank {
            part: Some(Id::from_uuid(p.copy)),
        }),
        [(p, variant, _)] if p.terminal_valve => Line::Holds(OccupancyParam::Valve {
            state: ValveStateParam::Used,
            part: Some(Id::from_uuid(p.copy)),
            part_variant: variant.clone(),
        }),
        [(.., number)] => Line::Out(strings::format(key!("rack-paste-not-valve"), &[*number])),
        _ => Line::Out(strings::format(key!("rack-paste-two"), &[line])),
    }
}

impl Area<State> {
    /// The range of positions of the view on show, in the rack's order ([`rack_range`]); empty where the cursor stands
    /// on no position.
    fn shown_range(&self, view: &RackView) -> Vec<(Uuid, u32)> {
        let tab = self.station_tab();
        rack_range(view, tab.and_then(|t| t.cursor), tab.and_then(|t| t.to))
    }

    /// Makes `place` the far end of the range from the cursor (`plc.rack_select {to}`): the valves of the range are
    /// the window's selection, so Properties shows them.
    pub(super) fn extend_range(&mut self, place: StationCursor) -> Outcome {
        let Some(view) = self.shown_rack() else {
            return Outcome::refused(key!("reason-rack-closed"));
        };
        if let Some(tab) = self.station_tab_mut() {
            tab.to = Some(place);
            tab.part_cell = None;
        }
        let range = self.shown_range(&view);
        let items = view
            .cells
            .iter()
            .filter(|c| range.contains(&(c.module, c.position)))
            .filter_map(|c| c.at.holder)
            .map(ew_dl::EntityRef)
            .collect();
        if self
            .tools
            .selection
            .apply(&crate::tools::SelectionChange::Replace(items))
        {
            self.announce_selection();
        }
        Outcome::Done
    }

    /// The `valve.set_positions` of `rows` (`(module, position, holds)`) on the terminal on show, with the copies its
    /// library valve parts need and the symbols that draw them in their cells. A valve it sets spare has its open working
    /// ports plugged in the same step, as its menu's Set as spare plugs them (doc 11 §8.4 rule 7).
    fn positions_command(
        &self,
        view: &RackView,
        terminal: Uuid,
        rows: Vec<(Uuid, u32, OccupancyParam)>,
    ) -> Result<AnyCommand, Outcome> {
        let mut copies: Vec<Value> = Vec::new();
        let mut closes = Vec::new();
        if let Some(session) = self.project_session() {
            let spare = OccupancyParam::Valve {
                state: ValveStateParam::Spare,
                part: None,
                part_variant: None,
            };
            let set_spare = |m: Uuid, n: u32| rows.iter().any(|r| *r == (m, n, spare.clone()));
            let ports: Vec<(Uuid, u16)> = (view.cells.iter())
                .filter(|c| set_spare(c.module, c.position))
                .filter_map(|c| c.at.holder)
                .flat_map(|valve| session.fluid_menu(valve).open_ports)
                .map(|(function, idx, _)| (function, idx))
                .collect();
            closes = session.close_ports(&ports);
            for (module, _, holds) in &rows {
                if let OccupancyParam::Valve { part: Some(part), .. } = holds {
                    for doc in valve_copies(session, *module, part.as_uuid()) {
                        if !copies.contains(&doc) {
                            copies.push(doc);
                        }
                    }
                }
            }
        }
        let set = AnyCommand::of(&SetPositions {
            terminal: Id::from_uuid(terminal),
            rows: rows
                .into_iter()
                .map(|(module, position, holds)| PositionRow {
                    module: (module != terminal).then(|| Id::from_uuid(module)),
                    position,
                    holds,
                })
                .collect(),
            copies,
        });
        let step = set.and_then(|set| {
            if closes.is_empty() {
                return Ok(set);
            }
            let mut fixes = vec![FixCommand {
                cmd: set.name,
                params: set.params,
            }];
            fixes.extend(closes.iter().map(ew_api::plugs::as_fix));
            AnyCommand::of(&FixAll { fixes })
        });
        step.map_err(|e| command_failed(&e, &Value::Null))
    }

    /// `plc.rack_positions {op, part?, state?, column?, text?}`: what the view's bar and the table's menu do on the
    /// range of positions (else the cursor's position), each one `valve.set_positions` previewed in the Preview tab
    /// (doc 10 §3.7): `fill` puts valve part `part` on every position (a held valve takes it in place), `blank` a
    /// blanking plate, `empty` empties them, `state` sets every valve's state (`used`, `spare`, `reserved`,
    /// `not_fitted`), `fill_down` puts the first row's part and variant (with `column` `state`, its state) on the other rows, and
    /// `paste` puts the lines of `text` (the clipboard's) one a position from the cursor's (paste rules 1 to 5).
    pub(crate) fn act_plc_rack_positions(&mut self, p: &Map<String, Value>) -> Outcome {
        let op = match string_param(p, "op") {
            Ok(Some(op)) => op.to_owned(),
            Ok(None) => return failed(key!("error-missing-param"), &["op"]),
            Err(e) => return e,
        };
        let terminal = or_return!(self.rack_station());
        let Some(view) = self.shown_rack() else {
            return Outcome::refused(key!("reason-rack-closed"));
        };
        let cursor = self.station_tab().and_then(|t| t.cursor);
        let range = self.shown_range(&view);
        if op == "paste" {
            let text = match string_param(p, "text") {
                Ok(t) => t.unwrap_or_default().to_owned(),
                Err(e) => return e,
            };
            return self.paste_positions(terminal, &view, &range, &text);
        }
        if range.is_empty() {
            return self.rack_refuse(cursor, strings::text(key!("rack-choose-position")).to_owned());
        }
        let cell = |m: Uuid, n: u32| view.cells.iter().find(|c| c.module == m && c.position == n);
        let rows: Vec<(Uuid, u32, OccupancyParam)> = match op.as_str() {
            "fill" => {
                let part = or_return!(self.record_param(p, "part"));
                range
                    .iter()
                    .map(|(m, n)| {
                        let state = cell(*m, *n)
                            .and_then(|c| c.at.state)
                            .unwrap_or(ValveStateParam::Used);
                        let holds = OccupancyParam::Valve {
                            state,
                            part: Some(Id::from_uuid(part)),
                            part_variant: None,
                        };
                        (*m, *n, holds)
                    })
                    .collect()
            }
            "blank" => range
                .iter()
                .map(|(m, n)| (*m, *n, OccupancyParam::Blank { part: None }))
                .collect(),
            "empty" => range
                .iter()
                .map(|(m, n)| (*m, *n, OccupancyParam::Empty))
                .collect(),
            "state" => {
                let word = string_param(p, "state").ok().flatten().unwrap_or_default();
                let Some(state) = state_param(word) else {
                    return failed(key!("error-bad-param"), &["state"]);
                };
                // Every valve of the range; a plate or an empty position has no state.
                range
                    .iter()
                    .filter(|(m, n)| cell(*m, *n).is_some_and(|c| c.at.state.is_some()))
                    .map(|(m, n)| {
                        (
                            *m,
                            *n,
                            OccupancyParam::Valve {
                                state,
                                part: None,
                                part_variant: None,
                            },
                        )
                    })
                    .collect()
            }
            "fill_down" => {
                let Some(((m0, n0), rest)) = range.split_first() else {
                    return Outcome::Done;
                };
                let first = cell(*m0, *n0).map(|c| c.at.clone());
                let by_state = string_param(p, "column").ok().flatten() == Some("state");
                let holds = match first {
                    Some(at) if by_state && at.state.is_some() => {
                        at.state.map(|state| OccupancyParam::Valve {
                            state,
                            part: None,
                            part_variant: None,
                        })
                    }
                    // A plate's part goes down with it.
                    Some(at) if !by_state && at.blank => Some(OccupancyParam::Blank {
                        part: self.holder_part(at.holder).map(|p| p.copy),
                    }),
                    Some(at) if !by_state => self.holder_part(at.holder).map(|part| OccupancyParam::Valve {
                        state: ValveStateParam::Used,
                        part: Some(part.copy),
                        part_variant: part.variant,
                    }),
                    _ => None,
                };
                let Some(holds) = holds else {
                    return self.rack_refuse(
                        cursor,
                        strings::format(key!("rack-fill-down-nothing"), &[&n0.to_string()]),
                    );
                };
                rest.iter()
                    .map(|(m, n)| {
                        let holds = match &holds {
                            OccupancyParam::Valve {
                                part: Some(part),
                                part_variant,
                                ..
                            } => OccupancyParam::Valve {
                                state: cell(*m, *n)
                                    .and_then(|c| c.at.state)
                                    .unwrap_or(ValveStateParam::Used),
                                part: Some(*part),
                                part_variant: part_variant.clone(),
                            },
                            other => other.clone(),
                        };
                        (*m, *n, holds)
                    })
                    .filter(|(m, n, holds)| {
                        !matches!(holds, OccupancyParam::Valve { part: None, .. })
                            || cell(*m, *n).is_some_and(|c| c.at.state.is_some())
                    })
                    .collect()
            }
            _ => return failed(key!("error-bad-param"), &["op"]),
        };
        if rows.is_empty() {
            return self.rack_refuse(cursor, strings::text(key!("rack-range-no-valve")).to_owned());
        }
        let command = or_return!(self.positions_command(&view, terminal, rows));
        let origin = CardOrigin::Bulk {
            rows: Vec::new(),
            lead: None,
            made: None,
            title: Some(key!("command-valve-set_positions")),
        };
        let out = self.preview_host_card_as(&command, key!("reason-bulk"), origin);
        self.range_refused(cursor, out)
    }

    /// The part of the valve or blanking plate `holder`, with its variant; `None` for an empty position or a holder
    /// without a part.
    fn holder_part(&self, holder: Option<Uuid>) -> Option<PartRef> {
        let q = self.project_session()?.query();
        let device = q.devices().get(Id::from_uuid(holder?))?;
        Some(device.own_part()?.part.clone())
    }

    /// Whether `holds` leaves a position holding `at` as it is: the same valve part in the same state (and in the variant
    /// named; a command that names none keeps the valve's), a blanking plate
    /// (of the same part where one is named), or nothing where nothing is.
    fn holds_already(&self, at: &ew_api::output::RackPosition, holds: &OccupancyParam) -> bool {
        let same_part = |part: Option<Uuid>| {
            part.is_none_or(|p| self.holder_part(at.holder).is_some_and(|h| h.copy.as_uuid() == p))
        };
        match holds {
            OccupancyParam::Valve {
                state,
                part,
                part_variant,
            } => {
                at.state == Some(*state)
                    && same_part(part.map(|p| p.as_uuid()))
                    && (part_variant.is_none()
                        || self
                            .holder_part(at.holder)
                            .is_some_and(|h| h.variant == *part_variant))
            }
            OccupancyParam::Blank { part } => at.blank && same_part(part.map(|p| p.as_uuid())),
            OccupancyParam::Empty => at.holder.is_none(),
        }
    }

    /// A range command's preview that was refused stays at the cursor in the view, in the command's words; one that is
    /// shown takes the refusal before it away.
    fn range_refused(&mut self, cursor: Option<StationCursor>, out: Outcome) -> Outcome {
        match out {
            Outcome::Failed { message } => self.rack_refuse(cursor, message),
            other => {
                if other == Outcome::Done
                    && let Some(tab) = self.station_tab_mut()
                {
                    tab.error = None;
                }
                other
            }
        }
    }

    /// Paste of part numbers onto the positions (paste rules 1 to 5): line 1 to the cursor's position (else the
    /// range's first) and each next line to the next position in the table's order, one line onto a range to every
    /// position of it; the lines that name nothing known are left out with their reasons, listed on the card.
    fn paste_positions(
        &mut self,
        terminal: Uuid,
        view: &RackView,
        range: &[(Uuid, u32)],
        text: &str,
    ) -> Outcome {
        let cursor = self.station_tab().and_then(|t| t.cursor);
        if range.is_empty() {
            return self.rack_refuse(cursor, strings::text(key!("rack-paste-on-position")).to_owned());
        }
        let parts = self
            .tools
            .catalogue
            .as_ref()
            .map(|(_, c)| c.parts.clone())
            .unwrap_or_default();
        let plates = self
            .project_session()
            .map(ew_api::Session::plate_parts)
            .unwrap_or_default();
        let lines: Vec<&str> = text.lines().collect();
        let lines: &[&str] = match lines.iter().rposition(|l| !l.trim().is_empty()) {
            Some(last) => &lines[..=last],
            None => &[],
        };
        let start = view
            .cells
            .iter()
            .position(|c| (c.module, c.position) == range[0])
            .unwrap_or(0);
        let tag = view.tag.clone();
        let count = view.cells.len();
        // One line onto a range goes to every position of it.
        let targets: Vec<(usize, (Uuid, u32))> = if lines.len() == 1 && range.len() > 1 {
            range.iter().map(|r| (0, *r)).collect()
        } else {
            (0..lines.len()).map(|i| (i, (Uuid::nil(), 0))).collect()
        };
        let mut rows: Vec<(Uuid, u32, OccupancyParam)> = Vec::new();
        let mut out: Vec<String> = Vec::new();
        for (i, at) in targets {
            let place = if at.1 == 0 {
                view.cells.get(start + i).map(|c| (c.module, c.position))
            } else {
                Some(at)
            };
            match (match_line(lines[i], &parts, &plates), place) {
                (Line::Keep, _) => {}
                (_, None) => out.push(strings::format(
                    key!("rack-paste-past-end"),
                    &[
                        &(i + 1).to_string(),
                        &(start + i + 1).to_string(),
                        &tag,
                        &count.to_string(),
                    ],
                )),
                (Line::Holds(holds), Some((m, n))) => {
                    let holds = match holds {
                        OccupancyParam::Valve {
                            part, part_variant, ..
                        } => OccupancyParam::Valve {
                            state: view
                                .cells
                                .iter()
                                .find(|c| c.module == m && c.position == n)
                                .and_then(|c| c.at.state)
                                .unwrap_or(ValveStateParam::Used),
                            part,
                            part_variant,
                        },
                        other => other,
                    };
                    rows.push((m, n, holds));
                }
                (Line::Out(why), Some(_)) => out.push(why),
            }
        }
        if rows.is_empty() {
            let why = out
                .first()
                .cloned()
                .unwrap_or_else(|| strings::text(key!("rack-paste-nothing")).to_owned());
            return self.rack_refuse(cursor, why);
        }
        // The positions that change, not the lines: a line naming what its position holds already changes nothing.
        let changed = rows
            .iter()
            .filter(|(m, n, holds)| {
                let at = view.cells.iter().find(|c| c.module == *m && c.position == *n);
                !at.is_some_and(|c| self.holds_already(&c.at, holds))
            })
            .count();
        let command = or_return!(self.positions_command(view, terminal, rows));
        let lead = (!out.is_empty()).then(|| {
            ew_api::Text::bare(strings::format_counts(
                crate::count_key!("rack-paste-lead"),
                &[changed, out.len()],
                &[],
            ))
        });
        let origin = CardOrigin::Bulk {
            rows: out
                .into_iter()
                .map(|why| crate::preview::PreviewNotice::line(ew_api::Text::bare(why)))
                .collect(),
            lead,
            made: None,
            title: Some(key!("command-valve-set_positions")),
        };
        let out = self.preview_host_card_as(&command, key!("reason-bulk"), origin);
        self.range_refused(cursor, out)
    }

    /// `plc.rack_cell {module?, position?, column?, text?, state?, down?, cancel?}`: the Part cell of the position named, else
    /// under the cursor (F2 or a
    /// click opens it with `text` absent; `text` commits it, and with `down` (Enter) the cursor goes to the next
    /// position; `cancel` closes it) and its State list (`column` `state` with `state`). Each is a one-row
    /// `valve.set_positions` committed at once, as a table cell is, or the variant's edit alone
    /// ([`Self::revariant_valve`]); a number the Part cell does not know is refused under the row in the paste's words.
    pub(crate) fn act_plc_rack_cell(&mut self, p: &Map<String, Value>) -> Outcome {
        let terminal = or_return!(self.rack_station());
        let Some(view) = self.shown_rack() else {
            return Outcome::refused(key!("reason-rack-closed"));
        };
        // The position named, which a text was typed for, else the one under the cursor.
        let position = p.get("position").and_then(Value::as_u64);
        let cursor = match position.and_then(|n| u32::try_from(n).ok()) {
            Some(position) => Some(StationCursor::Position {
                module: or_return!(self.record_param(p, "module")),
                position,
            }),
            None => self.station_tab().and_then(|t| t.cursor),
        };
        let Some(StationCursor::Position { module, position }) = cursor else {
            return self.rack_refuse(cursor, strings::text(key!("rack-choose-position")).to_owned());
        };
        let at = view
            .cells
            .iter()
            .find(|c| c.module == module && c.position == position)
            .map(|c| c.at.clone());
        if flag(p, "cancel") {
            if let Some(tab) = self.station_tab_mut() {
                tab.part_cell = None;
            }
            return Outcome::Done;
        }
        // What the Part cell opens with: the position's part number, a plate's words.
        let shown = at.as_ref().map(|a| {
            if a.blank {
                strings::text(key!("rack-blank-plate")).to_owned()
            } else {
                a.part_number.clone()
            }
        });
        let holds = if string_param(p, "column").ok().flatten() == Some("state") {
            let word = string_param(p, "state").ok().flatten().unwrap_or_default();
            let Some(state) = state_param(word) else {
                return failed(key!("error-bad-param"), &["state"]);
            };
            if at.as_ref().and_then(|a| a.state).is_none() {
                return self.rack_refuse(cursor, strings::text(key!("rack-state-no-valve")).to_owned());
            }
            Some(OccupancyParam::Valve {
                state,
                part: None,
                part_variant: None,
            })
        } else {
            let text = match string_param(p, "text") {
                Ok(Some(t)) => t.to_owned(),
                Ok(None) => {
                    if let Some(tab) = self.station_tab_mut() {
                        tab.part_cell = Some(shown.unwrap_or_default());
                    }
                    return Outcome::Done;
                }
                Err(e) => return e,
            };
            let parts = self
                .tools
                .catalogue
                .as_ref()
                .map(|(_, c)| c.parts.clone())
                .unwrap_or_default();
            let plates = self
                .project_session()
                .map(ew_api::Session::plate_parts)
                .unwrap_or_default();
            // Unchanged but for its case, the text writes nothing (it may be a number no paste would know, or one
            // that a variant without a number of its own shares with its part).
            let unchanged = at.as_ref().is_some_and(|a| a.holder.is_some())
                && shown
                    .as_deref()
                    .is_some_and(|s| s.eq_ignore_ascii_case(text.trim()));
            match match_line(&text, &parts, &plates) {
                _ if unchanged => None,
                Line::Keep => {
                    if let Some(tab) = self.station_tab_mut() {
                        tab.part_cell = None;
                    }
                    return Outcome::Done;
                }
                Line::Out(why) => return self.rack_refuse(cursor, why),
                Line::Holds(OccupancyParam::Valve {
                    part, part_variant, ..
                }) => {
                    // A valve of that part in another variant has its variant changed alone, as a filled cell has.
                    let variant = part_variant.as_ref().map(Ident::as_str);
                    match part.and_then(|p| self.revariant_valve(module, position, p.as_uuid(), variant)) {
                        Some(Outcome::Done) => None,
                        Some(Outcome::Failed { message }) => return self.rack_refuse(cursor, message),
                        Some(other) => return other,
                        None => Some(OccupancyParam::Valve {
                            state: at.and_then(|a| a.state).unwrap_or(ValveStateParam::Used),
                            part,
                            part_variant,
                        }),
                    }
                }
                Line::Holds(other) => Some(other),
            }
        };
        let mut out = Outcome::Done;
        if let Some(holds) = holds {
            let command =
                or_return!(self.positions_command(&view, terminal, vec![(module, position, holds)]));
            let before = self.history_cursor();
            out = self.rack_commit(cursor, &command);
            if out != Outcome::Done {
                return out;
            }
            self.name_step(before, Some(key!("command-valve-set_positions")));
            self.notify_closed(&ew_api::plugs::closes_of(&command));
        }
        if let Some(tab) = self.station_tab_mut() {
            tab.part_cell = None;
            tab.error = None;
        }
        if flag(p, "down") {
            let step = Map::from_iter([("step".to_owned(), Value::from(1))]);
            return self.act_plc_rack_select(&step);
        }
        out
    }

    /// `plc.rack_fact {fact, text?, cancel?}`: a field of a valve terminal's header typed in place (`fact`
    /// `positions`, `order_code_1` or `order_code_2`): without `text` it opens with the value, `cancel` closes it, and
    /// `text` sets it. A new count is `valve_terminal.set_count`, previewed in the Preview tab (for a station not made
    /// yet it is the count Create gives it); an order code is one `fields.set` of the terminal's order codes. A value
    /// refused leaves the field open, the sentence under the rack.
    pub(crate) fn act_plc_rack_fact(&mut self, p: &Map<String, Value>) -> Outcome {
        let fact = match string_param(p, "fact").ok().flatten() {
            Some("positions") => RackFact::Positions,
            Some("order_code_1") => RackFact::OrderCode(1),
            Some("order_code_2") => RackFact::OrderCode(2),
            _ => return failed(key!("error-bad-param"), &["fact"]),
        };
        let Some(view) = self.shown_rack() else {
            return Outcome::refused(key!("reason-rack-closed"));
        };
        if flag(p, "cancel") {
            if let Some(tab) = self.station_tab_mut() {
                tab.fact.take_if(|(open, _)| *open == fact);
            }
            return Outcome::Done;
        }
        let draft = self.station_tab().and_then(|t| t.draft.clone());
        let text = match string_param(p, "text") {
            Ok(Some(t)) => t.trim().to_owned(),
            Ok(None) => {
                let shown = match fact {
                    RackFact::Positions => {
                        let typed = draft.as_ref().and_then(|d| d.positions);
                        typed
                            .or(view.count.as_ref().map(|c| c.count))
                            .map(|n| n.to_string())
                            .unwrap_or_default()
                    }
                    RackFact::OrderCode(n) => view
                        .header_codes
                        .get(usize::from(n) - 1)
                        .cloned()
                        .unwrap_or_default(),
                };
                if let Some(tab) = self.station_tab_mut() {
                    tab.fact = Some((fact, shown));
                }
                return Outcome::Done;
            }
            Err(e) => return e,
        };
        let head = Some(StationCursor::Head);
        let keep = |s: &mut Self, why: String| s.rack_refuse(head, why);
        let out = match fact {
            RackFact::Positions => {
                let Some(count) = view.count.clone() else {
                    return failed(key!("error-bad-param"), &["fact"]);
                };
                let Some((min, max)) = count.range else {
                    let n = count.count.to_string();
                    return keep(
                        self,
                        strings::format(key!("rack-count-one-size"), &[&view.tag, &n]),
                    );
                };
                let typed = text.parse::<u16>().ok().filter(|n| (min..=max).contains(n));
                let Some(n) = typed else {
                    let words = [view.part_number.as_str(), &min.to_string(), &max.to_string()];
                    return keep(self, strings::format(key!("rack-count-range"), &words));
                };
                if draft.is_some() {
                    if let Some(tab) = self.station_tab_mut()
                        && let Some(d) = tab.draft.as_mut()
                    {
                        d.positions = Some(n);
                        tab.fact = None;
                        tab.error = None;
                    }
                    return Outcome::Done;
                }
                let terminal = or_return!(self.rack_station());
                if n == count.count {
                    Outcome::Done
                } else {
                    // Positions that no longer fit where the last part stands flow onto new pages after it, numbered
                    // as a card's further pages are (doc 11 §3.2, *A terminal over several pages*, rule 11).
                    let need = self
                        .project_session()
                        .map_or(0, |s| s.count_new_pages(terminal, n));
                    let after = view.parts.last().map(|p| p.page);
                    let new_pages = match (need, after) {
                        (0, _) | (_, None) => Vec::new(),
                        (need, after) => match self.card_folios(after, need, &view.tag) {
                            Ok(folios) => folios
                                .iter()
                                .map(|f| NewPartPage {
                                    number: f.parse().ok(),
                                    title: Default::default(),
                                })
                                .collect(),
                            Err(why) => return keep(self, why),
                        },
                    };
                    let out = self.preview_bulk(&SetCount {
                        terminal: Id::from_uuid(terminal),
                        count: n,
                        copies: Vec::new(),
                        new_pages,
                    });
                    if let Outcome::Failed { message } = out {
                        return keep(self, message);
                    }
                    out
                }
            }
            RackFact::OrderCode(n) => {
                let terminal = or_return!(self.rack_station());
                let Some(session) = self.project_session() else {
                    return Outcome::refused(key!("reason-no-project"));
                };
                match session.order_code_edit(terminal, usize::from(n), &text) {
                    Ok(None) => Outcome::Done,
                    Ok(Some(set)) => {
                        let out = self.rack_commit(head, &set);
                        if let Outcome::Failed { message } = out {
                            return keep(self, message);
                        }
                        out
                    }
                    Err(why) => {
                        let why = strings::render(&why);
                        return keep(self, why);
                    }
                }
            }
        };
        if let Some(tab) = self.station_tab_mut() {
            tab.fact = None;
        }
        out
    }
}
