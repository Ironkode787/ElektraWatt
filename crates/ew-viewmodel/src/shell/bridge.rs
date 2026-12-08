// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The tool host's duty of Edit ▸ Bridge terminals,
//! the host command on the selection that draws page-less bridges between two or more selected terminals of one
//! strip, in the strip's terminal order (BR1 over :1 to :4 is 1-2, 2-3, 3-4; :1 and :3 selected is 1-3, which passes
//! :2, doc 08 §6.5), in one undo step.
//!
//! **Ends.** A terminal's bridge end is its part's bridge shaft (the lowest CP of the first part use whose copy has
//! a shaft-1 entry); a terminal without one (no part chosen yet, or a part without a shaft) bridges at the lowest
//! side-1 CP of its function definition, so a bridge can be drawn before the parts are chosen. A block's level from 2,
//! chosen by selecting that level's symbol, bridges at the CP of that level with the same side, and a bridge joins
//! terminals at its own level only (a level-1 bridge does not keep a level-2 bridge from being drawn).
//!
//! **Selection by records.** The window selection's items of any kind count: a representation
//! with one function, a function, or a device; each resolves to the terminal function of a terminal device (a device:
//! its function). No canvas and no page is needed.
//!
//! **Terminals, not CPs.** Two terminals are bridged when bridge connections join any CP of one to any CP of the
//! other, directly or through other terminals (BR1 over :1 to :4 joins :2 and :4); such a pair is kept, and the
//! command is refused when every pair is, naming the group that joins them; the group rule's "touches" reads
//! terminals. The stored CPs stay what was drawn.
//!
//! **Take out of the bridge.** `strip.unbridge` takes the selected terminals out of their bridges: the group's other
//! terminals are joined again in the strip's order and pass the ones taken out (doc 08 §6.5), and keep the group's
//! part where the connection that carried it went; a group left with one terminal goes. One undo step.
//!
//! **Reads.** The terminal aspects, the part copies, the function definitions and the connections come from the
//! project's base tables through the session's query when the action runs (and when its menu item is evaluated). No
//! memoised query is read, and a variant the shell cannot name (the connection kind, an endpoint, a clamp key, a CP
//! side) is inspected through its record's JSON form.
//!
//! **Commit.** The parameters go through the tool's commit path (`execute_with` in the window, `run_script`
//! headless): one bridge is one `connection.draw`, a chain of two or more one `connection.draw_many`; either is one
//! undo step.

use ew_api::AnyCommand;
use ew_api::commands::{Connect, ConnectMany, DeleteSelection, EndpointParam};
use ew_api::output::Uuid;
use serde_json::{Value, json};

use super::schematic::interruption::natural_cmp;
use super::{Outcome, ShellModel};
use crate::key;
use crate::strings;
use crate::strings::Key;

/// A connection point: the function's ID text and the CP index.
type CpKey = (String, u16);

/// One selected terminal as the bridge rule needs it: its function, its strip, its sequence and designation, and
/// (after the end rule) its bridge end's CP index.
struct Terminal {
    function: String,
    seq: u32,
    designation: String,
    strip: String,
    end: u16,
}

/// A bridge connection as the group rule reads it: its ID, its group, its two CP ends (a junction end is none) and the
/// strip the `a` end belongs to, when that end is a terminal CP.
struct Bridge {
    id: String,
    group: u16,
    /// Its kind as the record holds it (`{"bridge": {…}}`), which a join of the group copies.
    kind: Value,
    a: Option<CpKey>,
    b: Option<CpKey>,
    strip: Option<String>,
    /// The bridge's part as the record holds it (`overrides.wire_part`): the group's, on its carrier.
    part: Option<Value>,
}

impl Bridge {
    /// The function of each end (a bridge joins terminals).
    fn ends(&self) -> (Option<&str>, Option<&str>) {
        (
            self.a.as_ref().map(|(f, _)| f.as_str()),
            self.b.as_ref().map(|(f, _)| f.as_str()),
        )
    }
}

impl ShellModel {
    /// Whether `strip.bridge` can act on the selection: `Ok(the command)` or `Err(reason key)`.
    ///
    /// `pub(crate)` because the action's enabled predicate in `actions.rs` calls it: the Draw menu evaluates it. Its
    /// cost is linear in the project's connections plus the selected terminals' keyed lookups.
    pub(crate) fn bridge_command(&self) -> Result<AnyCommand, ew_api::Text> {
        let selection = key!("reason-bridge-selection");
        // 1. The selection's terminals: each item a representation with one function, a function or a device,
        // resolving to a terminal device's function; one terminal counts once.
        let project = self.project.as_ref().ok_or(selection)?;
        let q = project.session.query();
        let found = self.selected_terminals().ok_or(selection)?;
        let mut terminals: Vec<Terminal> = Vec::with_capacity(found.len());
        let mut devices = Vec::with_capacity(found.len());
        for (function, device) in found {
            let (Ok(function_id), Ok(device_id)) = (function.to_string().parse(), device.to_string().parse())
            else {
                return Err(selection.into());
            };
            let Some(device) = q.devices().get(device_id) else {
                return Err(selection.into());
            };
            let Some(terminal) = device.aspects.terminal.as_ref() else {
                return Err(selection.into());
            };
            let def = q.functions().get(function_id).map(|f| f.def).ok_or(selection)?;
            terminals.push(Terminal {
                function: function.to_string(),
                seq: terminal.seq,
                designation: terminal.designation.as_str().to_owned(),
                strip: terminal.strip.as_uuid().to_string(),
                end: 0,
            });
            devices.push((device_id, def));
        }
        if terminals.len() < 2 {
            return Err(selection.into());
        }

        // 2. Every terminal belongs to the same strip.
        if terminals.iter().any(|t| t.strip != terminals[0].strip) {
            return Err(key!("reason-bridge-strips").into());
        }

        // 3. Each terminal's bridge end: the lowest CP of the first part use whose copy has a shaft-1 entry, else
        // the lowest side-1 CP of the function's definition.
        for (terminal, (device_id, def)) in terminals.iter_mut().zip(&devices) {
            let Some(device) = q.devices().get(*device_id) else {
                return Err(key!("reason-bridge-no-shaft").into());
            };
            let mut shaft = None;
            for use_ in &device.parts {
                // A part use whose copy the project does not hold fails closed: the terminal has no usable shaft.
                let Some(part) = q.parts().get(use_.part.copy) else {
                    return Err(key!("reason-bridge-no-shaft").into());
                };
                let lowest = part
                    .item
                    .cp_pattern
                    .iter()
                    .filter(|cp| {
                        serde_json::to_value(&cp.clamp)
                            .is_ok_and(|clamp| clamp.get("shaft").and_then(Value::as_u64) == Some(1))
                    })
                    .map(|cp| cp.idx)
                    .min();
                if lowest.is_some() {
                    shaft = lowest;
                    break;
                }
            }
            let end = shaft.or_else(|| {
                let fndef = q.fndefs().get(*def)?;
                fndef
                    .item
                    .cps
                    .iter()
                    .filter(|cp| serde_json::to_value(&cp.side).is_ok_and(|side| side == "side1"))
                    .map(|cp| cp.idx)
                    .min()
            });
            terminal.end = end.ok_or(key!("reason-bridge-no-shaft"))?;
            // A block's level from 2, chosen by selecting its symbol, bridges at that level's CP of the same side.
            if let Ok(f) = terminal.function.parse::<Uuid>() {
                terminal.end = self.end_on_level(f, terminal.end, self.selected_level(f));
            }
        }

        let bridges = self.project_bridges();

        // The terminals in the strip's order: lower sequence first, then the natural order of the designation,
        // then the function ID. Consecutive terminals of that order are the chain's pairs.
        terminals.sort_by(|x, y| {
            x.seq
                .cmp(&y.seq)
                .then_with(|| natural_cmp(&x.designation, &y.designation))
                .then_with(|| x.function.cmp(&y.function))
        });
        let ends: Vec<CpKey> = terminals.iter().map(|t| (t.function.clone(), t.end)).collect();

        // 4. A pair of terminals the bridges at the chain's level join already (any CP of one to any CP of the other),
        // directly or through other terminals (BR1 over :1 to :4 joins :2 and :4), is kept; when every pair is, the
        // command is refused, naming the group that joins the first pair.
        let level = self.cp_level(&ends[0].0, ends[0].1);
        let at_level = |bridge: &Bridge| {
            bridge
                .a
                .as_ref()
                .is_some_and(|(f, i)| self.cp_level(f, *i) == level)
        };
        let links: Vec<(&str, &str)> = bridges
            .iter()
            .filter(|bridge| at_level(bridge))
            .filter_map(|bridge| match bridge.ends() {
                (Some(a), Some(b)) => Some((a, b)),
                _ => None,
            })
            .collect();
        let pairs: Vec<(&CpKey, &CpKey)> = ends
            .windows(2)
            .map(|w| (&w[0], &w[1]))
            .filter(|(a, b)| !joined(&links, &a.0, &b.0))
            .collect();
        if pairs.is_empty() {
            // The group as the strip editor and the terminal diagrams name it (BR1), and the two terminals by theirs.
            let device = |f: &str| q.functions().get(f.parse().ok()?)?.device.map(|d| d.as_uuid());
            let (a, b) = (device(&ends[0].0), device(&ends[1].0));
            let named = project.session.bridges().into_iter().find_map(|row| {
                let name = |d: Option<Uuid>| {
                    row.terminals
                        .iter()
                        .find(|(t, _)| Some(*t) == d)
                        .map(|(_, n)| n.clone())
                };
                Some((name(a)?, name(b)?, row.label))
            });
            return Err(match named {
                Some((a, b, label)) => strings::keyed(
                    key!("reason-bridge-joined"),
                    vec![
                        ew_api::TextArg::Plain(a),
                        ew_api::TextArg::Plain(b),
                        ew_api::TextArg::Plain(label),
                    ],
                ),
                None => key!("reason-bridge-exists").into(),
            });
        }

        // 5. The group: the smallest group of the strip's bridges that ends at one of the chain's ends, else the
        // largest group of the strip's bridges plus one, else 1.
        let strip = terminals[0].strip.as_str();
        let strip_bridges: Vec<&Bridge> = bridges
            .iter()
            .filter(|bridge| bridge.strip.as_deref() == Some(strip))
            .collect();
        // A bridge touches the chain when it ends on one of the chain's terminals (any CP of it) at its level.
        let functions: Vec<&str> = ends.iter().map(|(f, _)| f.as_str()).collect();
        let touches = |bridge: &Bridge| {
            let (a, b) = bridge.ends();
            at_level(bridge)
                && (a.is_some_and(|f| functions.contains(&f)) || b.is_some_and(|f| functions.contains(&f)))
        };
        let group: u64 = if let Some(group) = strip_bridges
            .iter()
            .filter(|bridge| touches(bridge))
            .map(|bridge| bridge.group)
            .min()
        {
            u64::from(group)
        } else if let Some(group) = strip_bridges.iter().map(|bridge| bridge.group).max() {
            u64::from(group) + 1
        } else {
            1
        };

        // 6. The command: no page and no route (page-less bridges).
        let connection = |(a, b): &(&CpKey, &CpKey)| {
            json!({
                "a": {"cp": {"function": a.0, "idx": a.1}},
                "b": {"cp": {"function": b.0, "idx": b.1}},
                // Each level of a block has its own bridge shaft, numbered as the level.
                "kind": {"bridge": {"kind": "plug_in", "group": group, "shaft": level}},
            })
        };
        Ok(match pairs.as_slice() {
            [one] => AnyCommand {
                name: "connection.draw".into(),
                params: connection(one),
            },
            many => AnyCommand {
                name: "connection.draw_many".into(),
                params: json!({"connections": many.iter().map(connection).collect::<Vec<_>>()}),
            },
        })
    }

    /// `strip.bridge` (Edit ▸ Bridge terminals): the page-less bridges between the selected
    /// terminals, consecutive in the strip's order, one undo step.
    pub(crate) fn act_strip_bridge(&mut self) -> Outcome {
        match self.bridge_command() {
            Ok(cmd) => {
                // The bridges and the terminals they join, counted from the command.
                // Parameters the reader refuses leave none: the commit below refuses them in words.
                let connections: Vec<Connect> = match (cmd.parse::<ConnectMany>(), cmd.parse::<Connect>()) {
                    (Ok(Some(many)), _) => many.connections,
                    (_, Ok(Some(one))) => vec![one],
                    _ => Vec::new(),
                };
                let function_of = |end: &EndpointParam| match end {
                    EndpointParam::Cp { function, .. } => Some(function.as_uuid()),
                    _ => None,
                };
                let terminals: std::collections::BTreeSet<Uuid> = connections
                    .iter()
                    .flat_map(|c| [&c.a, &c.b])
                    .filter_map(function_of)
                    .collect();
                let first = connections.first().and_then(|c| function_of(&c.a));
                let outcome = self.commit_from_host(&cmd);
                if matches!(outcome, Outcome::Done) {
                    let bridges = connections.len();
                    // A bridge that passes a terminal says what it joins and what it passes (doc 08 §6.5).
                    let over = first
                        .and_then(|f| self.bridge_row_of(f))
                        .filter(|r| !r.designations.2.is_empty());
                    let text = match over {
                        Some(r) => strings::format(
                            key!("toast-bridged-over"),
                            &[
                                &r.designations.0,
                                &r.designations.1,
                                &r.strip_tag,
                                &r.designations.2,
                            ],
                        ),
                        None => strings::format_counted(
                            crate::count_key!("toast-bridged"),
                            bridges,
                            &[&terminals.len().to_string()],
                        ),
                    };
                    // A group without its part offers it where the bridge is made, as a bus line offers its cable: the
                    // strip editor's Bridge part cell alone chose it, and a bridge went to the workshop as TBD.
                    let choose = first.and_then(|f| self.bridge_part_offer(f));
                    let undo = self.undo_offer();
                    self.notes
                        .push(crate::notifications::Note::new("edit", text).offering([undo, choose]));
                }
                outcome
            }
            Err(reason) => Outcome::Refused { reason },
        }
    }
}

/// Whether the bridges `links` (each its two terminals' functions) join the terminals of functions `a` and `b`,
/// directly or through other terminals.
fn joined(links: &[(&str, &str)], a: &str, b: &str) -> bool {
    let mut reached = vec![a];
    let mut i = 0;
    while let Some(&at) = reached.get(i) {
        for &(x, y) in links {
            let next = match (x == at, y == at) {
                (true, _) => y,
                (_, true) => x,
                _ => continue,
            };
            if next == b {
                return true;
            }
            if !reached.contains(&next) {
                reached.push(next);
            }
        }
        i += 1;
    }
    false
}

impl ShellModel {
    /// Whether the selection holds terminals.
    pub(crate) fn has_selected_terminals(&self) -> bool {
        self.selected_terminals().is_some_and(|t| !t.is_empty())
    }

    /// The bridge group the terminal of function `function` belongs to, as the papers list it.
    fn bridge_row_of(&self, function: Uuid) -> Option<ew_api::output::BridgeRow> {
        let session = self.project_session()?;
        let device = {
            let q = session.query();
            q.functions()
                .get(function.to_string().parse().ok()?)?
                .device?
                .as_uuid()
        };
        session
            .bridges()
            .into_iter()
            .find(|g| g.terminals.iter().any(|(d, _)| *d == device))
    }

    /// What a bridge over the selected terminals would join and pass, when it passes one (the menu's label, "Bridge
    /// terminals 1 and 3 (passes 2)"): the designations it joins but the last, the last, those it passes; `None` for
    /// neighbours.
    pub(crate) fn bridge_selection_passes(&self) -> Option<(String, String, String)> {
        let project = self.project.as_ref()?;
        let q = project.session.query();
        let found = self.selected_terminals()?;
        let terminal = |d: Uuid| {
            let d = q.devices().get(d.to_string().parse().ok()?)?;
            let t = d.aspects.terminal.as_ref()?;
            Some((t.seq, t.designation.as_str().to_owned(), t.strip))
        };
        let mut picked: Vec<(u32, String)> = Vec::new();
        let mut strip = None;
        for (_, d) in &found {
            let (seq, name, s) = terminal(*d)?;
            if strip.is_some_and(|x| x != s) {
                return None;
            }
            strip = Some(s);
            picked.push((seq, name));
        }
        picked.sort();
        let (lo, hi) = (picked.first()?.0, picked.last()?.0);
        let mut passed: Vec<(u32, String)> = q
            .devices()
            .iter()
            .filter_map(|(_, d)| {
                let t = d.aspects.terminal.as_ref()?;
                (Some(t.strip) == strip
                    && lo < t.seq
                    && t.seq < hi
                    && !picked.iter().any(|(s, _)| *s == t.seq))
                .then(|| (t.seq, t.designation.as_str().to_owned()))
            })
            .collect();
        if passed.is_empty() {
            return None;
        }
        passed.sort();
        let (last, head) = picked.split_last()?;
        let join = |v: &[(u32, String)]| v.iter().map(|(_, n)| n.as_str()).collect::<Vec<_>>().join(", ");
        Some((join(head), last.1.clone(), join(&passed)))
    }

    /// Choose bridge part…: the part dialog for the bridge group of the terminal of function `function`, offered while
    /// the project session lasts; `None` when the group has its part.
    fn bridge_part_offer(&self, function: Uuid) -> Option<crate::notifications::Offer> {
        let session = self.project_session()?;
        let device = {
            let q = session.query();
            q.functions()
                .get(function.to_string().parse().ok()?)?
                .device?
                .as_uuid()
        };
        let group = session
            .bridges()
            .into_iter()
            .find(|g| g.terminals.iter().any(|(d, _)| *d == device))?;
        if group.has_part {
            return None;
        }
        self.session_offer(
            "choose_bridge_part",
            key!("note-action-choose-bridge-part"),
            vec![("part.choose", json!({ "bridge": device.to_string() }))],
        )
    }

    /// The level (doc 08 §6.3) of the terminal CP `idx` of function `function` as the page shown draws it; 1 for a CP
    /// without a level or one the page does not draw.
    fn cp_level(&self, function: &str, idx: u16) -> u8 {
        self.canvas()
            .and_then(|c| {
                c.page()
                    .tables
                    .cps
                    .iter()
                    .find(|c| c.idx == idx && c.function.to_string() == function)
                    .and_then(|c| c.level)
            })
            .unwrap_or(1)
    }

    /// The level of terminal function `function` that the selection names: the level of the CPs of a selected symbol
    /// of it on the page shown (a table row of a block's level selects that level's symbol); 1 otherwise.
    fn selected_level(&self, function: Uuid) -> u8 {
        let Some(c) = self.canvas() else { return 1 };
        let cps = &c.page().tables.cps;
        self.tools
            .selection
            .items
            .iter()
            .find_map(|e| {
                cps.iter()
                    .find(|c| c.rep == e.0 && c.function == function && c.level.is_some())
                    .and_then(|c| c.level)
            })
            .unwrap_or(1)
    }

    /// The bridge end `end` (a CP of level 1 of `function`) on level `level`: the CP of that level with the same side,
    /// as the page shown draws them; `end` on level 1, or where the page draws no such CP.
    fn end_on_level(&self, function: Uuid, end: u16, level: u8) -> u16 {
        if level <= 1 {
            return end;
        }
        let Some(c) = self.canvas() else { return end };
        let cps = &c.page().tables.cps;
        let Some(side) = cps
            .iter()
            .find(|c| c.function == function && c.idx == end)
            .and_then(|c| c.side)
        else {
            return end;
        };
        cps.iter()
            .filter(|c| c.function == function && c.level == Some(level) && c.side == Some(side))
            .map(|c| c.idx)
            .min()
            .unwrap_or(end)
    }

    /// `strip.unbridge` (Take out of the bridge, doc 08 §6.5): each selected terminal leaves its bridge; the terminals
    /// the group keeps are joined again in the strip's order, one bridge between neighbours of the group, passing the
    /// terminals taken out; a group left with one terminal goes. The commands in order: one `edit.delete` of every
    /// bridge at a selected terminal, then the joins (`connection.draw` or `connection.draw_many`), which the action
    /// folds into one undo step. Refused when no bridge reaches a selected terminal (`reason-unbridge-none`).
    pub(crate) fn unbridge_commands(&self) -> Result<Vec<AnyCommand>, Key<'static>> {
        let terminals = self.selected_terminals().ok_or(key!("reason-bridge-selection"))?;
        let out: Vec<String> = terminals.iter().map(|(f, _)| f.to_string()).collect();
        let bridges = self.project_bridges();
        let at = |b: &Bridge| {
            let (a, z) = b.ends();
            a.is_some_and(|a| out.iter().any(|f| f == a)) || z.is_some_and(|z| out.iter().any(|f| f == z))
        };
        let removed: Vec<&Bridge> = bridges.iter().filter(|b| at(b)).collect();
        if removed.is_empty() {
            return Err(key!("reason-unbridge-none"));
        }
        let seq = |function: &str| -> u32 {
            let Some(project) = self.project.as_ref() else {
                return u32::MAX;
            };
            let q = project.session.query();
            function
                .parse()
                .ok()
                .and_then(|f| q.functions().get(f).and_then(|f| f.device))
                .and_then(|d| {
                    q.devices()
                        .get(d)
                        .and_then(|d| d.aspects.terminal.as_ref().map(|t| t.seq))
                })
                .unwrap_or(u32::MAX)
        };
        let mut joins: Vec<Value> = Vec::new();
        let groups: std::collections::BTreeSet<(Option<&str>, u16)> =
            removed.iter().map(|b| (b.strip.as_deref(), b.group)).collect();
        for (strip, group) in groups {
            let members: Vec<&Bridge> = bridges
                .iter()
                .filter(|b| b.strip.as_deref() == strip && b.group == group)
                .collect();
            let kept: Vec<(&str, &str)> = members
                .iter()
                .filter(|b| !at(b))
                .filter_map(|b| match b.ends() {
                    (Some(a), Some(z)) => Some((a, z)),
                    _ => None,
                })
                .collect();
            // The group's terminals that stay, each with the CP its bridges end at, in the strip's order.
            let mut stay: Vec<CpKey> = Vec::new();
            for b in &members {
                for end in [&b.a, &b.b].into_iter().flatten() {
                    if !out.contains(&end.0) && !stay.iter().any(|s| s.0 == end.0) {
                        stay.push(end.clone());
                    }
                }
            }
            stay.sort_by_key(|(f, _)| (seq(f), f.clone()));
            let Some(kind) = members.first().map(|b| b.kind.clone()) else {
                continue;
            };
            let mut links = kept.clone();
            for w in stay.windows(2) {
                if joined(&links, &w[0].0, &w[1].0) {
                    continue;
                }
                links.push((&w[0].0, &w[1].0));
                joins.push(json!({
                    "a": {"cp": {"function": w[0].0, "idx": w[0].1}},
                    "b": {"cp": {"function": w[1].0, "idx": w[1].1}},
                    "kind": kind,
                }));
            }
        }
        let targets: Vec<Value> = removed
            .iter()
            .map(|b| json!({"kind": "connection", "id": b.id}))
            .collect();
        let mut commands = vec![AnyCommand {
            name: "edit.delete".into(),
            params: json!({ "targets": targets }),
        }];
        match joins.as_slice() {
            [] => {}
            [one] => commands.push(AnyCommand {
                name: "connection.draw".into(),
                params: one.clone(),
            }),
            many => commands.push(AnyCommand {
                name: "connection.draw_many".into(),
                params: json!({ "connections": many }),
            }),
        }
        Ok(commands)
    }

    /// `terminal.swap_sides` (Swap sides, doc 08 §6.3): the selected terminals' sides change places, their wires
    /// changing clamp and their symbols drawing each clamp at the other pin, nothing on the page moving; one undo step.
    pub(crate) fn act_terminal_swap_sides(&mut self) -> Outcome {
        let Some(found) = self.selected_terminals() else {
            return Outcome::refused(key!("reason-bridge-selection"));
        };
        let terminals: Vec<String> = found.iter().map(|(_, d)| d.to_string()).collect();
        let cmd = AnyCommand {
            name: "terminal.swap_sides".into(),
            params: json!({ "terminals": terminals }),
        };
        let outcome = self.commit_from_host(&cmd);
        if outcome == Outcome::Done {
            let text = strings::format_count(crate::count_key!("toast-sides-swapped"), found.len());
            self.notify(text, true);
        }
        outcome
    }

    /// `strip.unbridge` (Take out of the bridge): the removal, the joins and the group's part kept in one undo step, and
    /// the toast.
    pub(crate) fn act_strip_unbridge(&mut self) -> Outcome {
        let commands = match self.unbridge_commands() {
            Ok(c) => c,
            Err(reason_key) => {
                return Outcome::Refused {
                    reason: reason_key.into(),
                };
            }
        };
        let n = self.selected_terminals().map_or(0, |t| t.len());
        // The parts of the bridges the removal takes (the group's part is on its carrier, doc 08 §6.5).
        let gone: Vec<String> = match commands[0].parse::<DeleteSelection>() {
            Ok(Some(delete)) => delete.targets.iter().map(|t| t.id.to_string()).collect(),
            // Parameters the reader refuses take no part: the commit below refuses them in words.
            _ => Vec::new(),
        };
        let parts: Vec<((Option<String>, u16), Value)> = self
            .project_bridges()
            .into_iter()
            .filter(|b| gone.contains(&b.id))
            .filter_map(|b| Some(((b.strip, b.group), b.part?)))
            .collect();
        let rev = self.revision();
        let mut outcome = Outcome::Done;
        let mut steps = 0;
        for cmd in &commands {
            outcome = self.commit_from_host(cmd);
            if outcome != Outcome::Done {
                break;
            }
            steps += 1;
        }
        // A group that stays and lost the connection that carried its part takes it on a connection it keeps or was
        // joined by again, so the parts list and the assembly list still name it.
        for ((strip, group), part) in parts {
            if outcome != Outcome::Done {
                break;
            }
            let members: Vec<Bridge> = self
                .project_bridges()
                .into_iter()
                .filter(|b| b.strip == strip && b.group == group)
                .collect();
            let Some(first) = members
                .first()
                .filter(|_| members.iter().all(|b| b.part.is_none()))
            else {
                continue;
            };
            let cmd = AnyCommand {
                name: "fields.set".into(),
                params: json!({"kind": "connection", "targets": [first.id], "path": "overrides.wire_part", "value": part}),
            };
            outcome = self.commit_from_host(&cmd);
            steps += 1;
        }
        // The joins and the part belong to the removal: one undo takes them all back.
        if outcome == Outcome::Done
            && self.revision() != rev
            && let Some(p) = &mut self.project
        {
            for _ in 1..steps {
                p.session.fold_last_step();
            }
        }
        if outcome == Outcome::Done {
            let text = strings::format_count(crate::count_key!("toast-unbridged"), n);
            self.notify(text, true);
        }
        outcome
    }

    /// Every bridge connection of the project with its ID, group, two CP ends and the strip of its `a` end (the
    /// strip's bridges are those whose `a` end is a CP of one of its terminal functions). Only the `a` end's function,
    /// device and terminal aspect are read, through the keyed tables, so the menu's enabled predicate stays linear in
    /// the bridges.
    fn project_bridges(&self) -> Vec<Bridge> {
        let Some(project) = self.project.as_ref() else {
            return Vec::new();
        };
        let q = project.session.query();
        let mut bridges: Vec<Bridge> = Vec::new();
        for (id, connection) in q.connections().iter() {
            let Ok(kind) = serde_json::to_value(&connection.kind) else {
                continue;
            };
            let Some(spec) = kind.get("bridge") else {
                continue;
            };
            let Some(group) = spec
                .get("group")
                .and_then(Value::as_u64)
                .and_then(|g| u16::try_from(g).ok())
            else {
                continue;
            };
            let end = |endpoint: &Value| -> Option<CpKey> {
                let cp = endpoint.get("cp")?;
                let function = cp.get(0)?.as_str()?.to_owned();
                let idx = u16::try_from(cp.get(1)?.as_u64()?).ok()?;
                Some((function, idx))
            };
            let a = serde_json::to_value(&connection.a).ok().and_then(|e| end(&e));
            let b = serde_json::to_value(&connection.b).ok().and_then(|e| end(&e));
            let strip = connection.a.function().and_then(|function| {
                let function = q.functions().get(function)?;
                let device = q.devices().get(function.device?)?;
                Some(device.aspects.terminal.as_ref()?.strip.as_uuid().to_string())
            });
            bridges.push(Bridge {
                id: id.as_uuid().to_string(),
                group,
                kind: kind.clone(),
                a,
                b,
                strip,
                part: connection
                    .overrides
                    .wire_part
                    .as_ref()
                    .and_then(|p| serde_json::to_value(p).ok()),
            });
        }
        bridges
    }
}
