// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The tool host's duty of Edit ▸ Bridge terminals,
//! the host command on the selection that draws page-less bridges between two or more selected terminals of one
//! strip, in the strip's terminal order (BR1 over :1 to :4 is 1-2, 2-3, 3-4; :1 and :3 selected is 1-3, which passes
//! :2, doc 08 §6.5), in one undo step.
//!
//! **Ends.** A terminal's bridge end is its part's bridge shaft, else its lowest side-1 CP, on the level whose symbol is
//! selected, on whatever page it stands, else on the lowest ([`ew_api::Session::bridge_end`]), so a bridge can be drawn
//! before the parts are chosen. With several levels of a block selected each level has its own bridge. A bridge joins terminals at its own level only (a level-1 bridge does not keep a level-2
//! bridge from being drawn).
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
//! part where the connection that carried it went; a group left with one terminal goes. One undo step. Which
//! bridges of a block an act means has one answer, the levels the selection names (`Session::selected_decks`); a
//! bridge's name and its part are asked of the group (`BridgeRow`, `ew_derive::BridgeGroup`), never of the terminal
//! alone.
//!
//! **Reads.** The terminal aspects and the connections come from the project's base tables through the session's query
//! when the action runs (and when its menu item is evaluated), a terminal's bridge end and the bridge groups from the
//! session. A variant the shell cannot name (the connection kind, an endpoint) is inspected through its record's JSON
//! form.
//!
//! **Commit.** The parameters go through the tool's commit path (`execute_with` in the window, `run_script`
//! headless): one bridge is one `connection.draw`, a chain of two or more one `connection.draw_many`; either is one
//! undo step.

use ew_api::DynCommand;
use ew_api::commands::{
    Connect, ConnectMany, DeleteSelection, EndpointParam, KindName, SetFields, TargetRef,
};
use ew_api::output::{Id, Uuid};
use ew_api::symbols::schema::{BridgeKind, BridgeSpec, ConnectionKind, Endpoint, Extra, PartRef};
use serde_json::{Value, json};

use super::Outcome;
use super::natural::natural_cmp;
use crate::key;
use crate::shell::Frame;
use crate::shell::whole::Whole;
use crate::strings;
use crate::strings::Key;
use ew_api::commands::SwapTerminalSides;

/// A connection point: the function and the CP index.
type CpKey = (Uuid, u16);

/// One end of a chain of bridges to draw: the terminal's sequence and designation, its device and its function, the
/// connection point the bridge ends on (the end rule) and that point's level.
struct End {
    seq: u32,
    designation: String,
    strip: String,
    device: Uuid,
    cp: CpKey,
    level: u8,
}

/// A bridge connection as the group rule reads it: its ID, its group, its two CP ends (a junction end is none) and the
/// strip the `a` end belongs to, when that end is a terminal CP.
struct Bridge {
    id: Uuid,
    group: u16,
    /// Its kind as the record holds it, which a join of the group copies.
    kind: ConnectionKind,
    a: Option<CpKey>,
    b: Option<CpKey>,
    strip: Option<String>,
    /// The bridge's part as the record holds it (`overrides.wire_part`): the group's, on its carrier.
    part: Option<PartRef>,
}

impl Bridge {
    /// The function of each end (a bridge joins terminals).
    fn ends(&self) -> (Option<Uuid>, Option<Uuid>) {
        (self.a.map(|(f, _)| f), self.b.map(|(f, _)| f))
    }
}

/// The commands of `strip.unbridge`: the removal of the bridges at the selected terminals, then the joins that
/// bridge the terminals the groups keep.
pub(crate) struct Unbridge {
    delete: DeleteSelection,
    joins: Vec<Connect>,
    /// How many of the selected terminals leave a bridge.
    terminals: usize,
    /// The bridges they leave (`BR1`), as they are called before.
    bridges: Vec<String>,
}

impl Unbridge {
    /// The commands in order: the removal, then the joins (one `connection.draw` or one `connection.draw_many`).
    fn commands(&self) -> Vec<Box<dyn DynCommand>> {
        let mut commands: Vec<Box<dyn DynCommand>> = vec![Box::new(self.delete.clone())];
        match self.joins.as_slice() {
            [] => {}
            [one] => commands.push(Box::new(one.clone())),
            many => commands.push(Box::new(ConnectMany {
                connections: many.to_vec(),
            })),
        }
        commands
    }
}

impl Frame {
    /// The records of the window selection.
    fn selected_ids(&self) -> impl Iterator<Item = Uuid> + '_ {
        self.tools.selection.items.iter().map(|e| e.0)
    }

    /// The chains of bridges over the selected terminals, each its ends in the strip's order, or the reason there is none.
    /// Where the selection names several levels of a block, each level has a chain of its own over the terminals with
    /// that level; else there is one, every terminal at the level it is selected by, a block selected whole at its lowest.
    fn bridge_chains(&self) -> Result<Vec<Vec<End>>, ew_api::Text> {
        let selection = key!("reason-bridge-selection");
        // 1. The selection's terminals: each item a representation with one function, a function or a device,
        // resolving to a terminal device's function; one terminal counts once.
        let session = self.project_session().ok_or(selection)?;
        let q = session.query();
        let found = self.selected_terminals().ok_or(selection)?;
        if found.len() < 2 {
            return Err(selection.into());
        }
        let mut terminals = Vec::with_capacity(found.len());
        for (function, device) in &found {
            let record = q.devices().get(Id::from_uuid(*device)).ok_or(selection)?;
            let terminal = record.aspects.terminal.clone().ok_or(selection)?;
            terminals.push((*function, *device, terminal));
        }
        // 2. Every terminal belongs to the same strip.
        if terminals.iter().any(|(.., t)| t.strip != terminals[0].2.strip) {
            return Err(key!("reason-bridge-strips").into());
        }
        // 3. Each terminal's bridge end, as its own part names it on each level selected.
        let decks = session.selected_decks(self.selected_ids(), &self.tools.selection.decks);
        let mut ends: Vec<End> = Vec::with_capacity(found.len());
        for (function, device, terminal) in &terminals {
            let named: Vec<Option<u8>> = match decks.get(device) {
                Some(levels) if !levels.is_empty() => levels.iter().map(|l| Some(*l)).collect(),
                _ => vec![None],
            };
            for level in named {
                let idx = (session.bridge_end(*function, level)).ok_or(key!("reason-bridge-no-shaft"))?;
                ends.push(End {
                    seq: terminal.seq,
                    designation: terminal.designation.as_str().to_owned(),
                    strip: terminal.strip.as_uuid().to_string(),
                    device: *device,
                    cp: (*function, idx),
                    level: session.cp_level(*function, idx),
                });
            }
        }
        // The terminals in the strip's order: lower sequence first, then the natural order of the designation,
        // then the function ID. Consecutive terminals of that order are the chain's pairs.
        ends.sort_by(|x, y| {
            x.seq
                .cmp(&y.seq)
                .then_with(|| natural_cmp(&x.designation, &y.designation))
                .then_with(|| x.cp.cmp(&y.cp))
        });
        if ends.len() == found.len() {
            return Ok(vec![ends]);
        }
        let mut chains: std::collections::BTreeMap<u8, Vec<End>> = std::collections::BTreeMap::new();
        for end in ends {
            chains.entry(end.level).or_default().push(end);
        }
        chains.retain(|_, ends| ends.len() >= 2);
        if chains.is_empty() {
            return Err(selection.into());
        }
        Ok(chains.into_values().collect())
    }

    /// Whether `strip.bridge` can act on the selection: `Ok(the connections it draws)` or `Err(reason key)`; a chain
    /// whose terminals are all bridged already is refused where it is the only one, and kept beside others.
    ///
    /// `pub(crate)` because the action's enabled predicate in `actions.rs` calls it: the Draw menu evaluates it. Its
    /// cost is linear in the project's connections plus the selected terminals' keyed lookups.
    pub(crate) fn bridge_connections(&self) -> Result<Vec<Connect>, ew_api::Text> {
        let bridges = self.project_bridges();
        let mut drawn: Vec<Connect> = Vec::new();
        let mut refused = None;
        for chain in self.bridge_chains()? {
            match self.chain_connections(&chain, &bridges, &drawn) {
                Ok(connections) => drawn.extend(connections),
                Err(reason) => refused = refused.or(Some(reason)),
            }
        }
        match refused {
            Some(reason) if drawn.is_empty() => Err(reason),
            _ => Ok(drawn),
        }
    }

    /// The connections of one chain over `ends`, beside the project's `bridges` and those `drawn` with it.
    fn chain_connections(
        &self,
        ends: &[End],
        bridges: &[Bridge],
        drawn: &[Connect],
    ) -> Result<Vec<Connect>, ew_api::Text> {
        let session = (self.project_session()).ok_or(key!("reason-bridge-selection"))?;
        // 4. A pair of terminals the bridges at the chain's level join already (any CP of one to any CP of the other),
        // directly or through other terminals (BR1 over :1 to :4 joins :2 and :4), is kept; when every pair is, the
        // command is refused, naming the group that joins the first pair.
        let level = ends[0].level;
        let at_level = |bridge: &Bridge| bridge.a.is_some_and(|(f, i)| session.cp_level(f, i) == level);
        let links: Vec<(Uuid, Uuid)> = bridges
            .iter()
            .filter(|bridge| at_level(bridge))
            .filter_map(|bridge| match bridge.ends() {
                (Some(a), Some(b)) => Some((a, b)),
                _ => None,
            })
            .collect();
        let pairs: Vec<(&End, &End)> = ends
            .windows(2)
            .map(|w| (&w[0], &w[1]))
            .filter(|(a, b)| !joined(&links, a.cp.0, b.cp.0))
            .collect();
        if pairs.is_empty() {
            // The group as the strip editor and the terminal diagrams name it (BR1), and the two terminals by theirs.
            let named = session.bridges().into_iter().find_map(|row| {
                let name = |end: &End| {
                    row.terminals
                        .iter()
                        .find(|(t, l, _)| *t == end.device && *l == level)
                        .map(|(.., n)| n.clone())
                };
                Some((name(&ends[0])?, name(&ends[1])?, row.label))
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
        // largest group of the strip's bridges, those drawn with it among them, plus one, else 1.
        let strip = ends[0].strip.as_str();
        let strip_bridges: Vec<&Bridge> = bridges
            .iter()
            .filter(|bridge| bridge.strip.as_deref() == Some(strip))
            .collect();
        // A bridge touches the chain when it ends on one of the chain's terminals (any CP of it) at its level.
        let functions: Vec<Uuid> = ends.iter().map(|end| end.cp.0).collect();
        let touches = |bridge: &Bridge| {
            let (a, b) = bridge.ends();
            at_level(bridge)
                && (a.is_some_and(|f| functions.contains(&f)) || b.is_some_and(|f| functions.contains(&f)))
        };
        let taken = strip_bridges.iter().map(|bridge| bridge.group);
        let group: u16 = if let Some(group) = strip_bridges
            .iter()
            .filter(|bridge| touches(bridge))
            .map(|bridge| bridge.group)
            .min()
        {
            group
        } else if let Some(group) = taken.chain(drawn.iter().filter_map(group_of)).max() {
            // The greatest group number a bridge can have is taken: no group can start, and none is joined by chance.
            group.checked_add(1).ok_or(key!("reason-bridge-group-none"))?
        } else {
            1
        };

        // 6. The connections: no page and no route (page-less bridges).
        let connection = |(a, b): &(&End, &End)| Connect {
            a: cp_end(a.cp),
            b: cp_end(b.cp),
            page: None,
            route: Vec::new(),
            // Each level of a block has its own bridge shaft, numbered as the level.
            kind: ConnectionKind::Bridge(BridgeSpec {
                kind: BridgeKind::PlugIn,
                group,
                shaft: level,
                extra: Extra::default(),
            }),
            computed: false,
            dot: false,
            copies: Vec::new(),
        };
        Ok(pairs.iter().map(connection).collect())
    }
}

impl Whole {
    /// `strip.bridge` (Edit ▸ Bridge terminals): the page-less bridges between the selected
    /// terminals, consecutive in the strip's order, one undo step.
    pub(crate) fn act_strip_bridge(&mut self) -> Outcome {
        match self.bridge_connections() {
            Ok(connections) => {
                // Each new bridge by its group, its first terminal and the level it is at.
                let mut made: Vec<(u16, Uuid, u8)> = Vec::new();
                for c in &connections {
                    if let (Some(group), EndpointParam::Cp { function, idx }) = (group_of(c), &c.a)
                        && !made.iter().any(|(g, ..)| *g == group)
                        && let Some(session) = self.project_session()
                    {
                        let function = function.as_uuid();
                        made.push((group, function, session.cp_level(function, *idx)));
                    }
                }
                let outcome = match connections.as_slice() {
                    [one] => self.commit_from_host(one),
                    _ => self.commit_from_host(&ConnectMany {
                        connections: connections.clone(),
                    }),
                };
                if matches!(outcome, Outcome::Done) {
                    let rows: Vec<(u16, ew_api::output::BridgeRow)> = (made.iter())
                        .filter_map(|(group, f, level)| Some((*group, self.bridge_row_of(*f, *level)?)))
                        .collect();
                    // A bridge that passes a terminal says what it joins and what it passes (doc 08 §6.5); the others
                    // are counted with the terminals they join.
                    let over: Vec<&(u16, ew_api::output::BridgeRow)> = (rows.iter())
                        .filter(|(_, r)| !r.designations.2.is_empty())
                        .collect();
                    let counted: Vec<&Connect> = (connections.iter())
                        .filter(|c| !over.iter().any(|(g, _)| Some(*g) == group_of(c)))
                        .collect();
                    let mut said: Vec<String> = Vec::new();
                    if !counted.is_empty() {
                        let terminals: std::collections::BTreeSet<Uuid> = (counted.iter())
                            .flat_map(|c| [&c.a, &c.b])
                            .filter_map(|end| match end {
                                EndpointParam::Cp { function, .. } => Some(function.as_uuid()),
                                _ => None,
                            })
                            .collect();
                        said.push(strings::format_counted(
                            crate::count_key!("toast-bridged"),
                            counted.len(),
                            &[&terminals.len().to_string()],
                        ));
                    }
                    said.extend(over.iter().map(|(_, r)| {
                        let (head, last, passed) = &r.designations;
                        strings::format(key!("toast-bridged-over"), &[head, last, &r.strip_tag, passed])
                    }));
                    let text = said.join(" ");
                    // A group without its part offers it where the bridge is made, as a bus line offers its cable: the
                    // strip editor's Bridge part cell alone chose it, and a bridge went to the workshop as TBD.
                    let choose = self.bridge_part_offer(rows.iter().map(|(_, r)| r));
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

/// The connection endpoint of the CP `idx` of `function`.
fn cp_end((function, idx): CpKey) -> EndpointParam {
    EndpointParam::Cp {
        function: Id::from_uuid(function),
        idx,
    }
}

/// The bridge group of a connection to draw.
fn group_of(connection: &Connect) -> Option<u16> {
    match &connection.kind {
        ConnectionKind::Bridge(spec) => Some(spec.group),
        _ => None,
    }
}

/// Whether the bridges `links` (each its two terminals' functions) join the terminals of functions `a` and `b`,
/// directly or through other terminals.
fn joined(links: &[(Uuid, Uuid)], a: Uuid, b: Uuid) -> bool {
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

impl Frame {
    /// Whether the selection holds terminals.
    pub(crate) fn has_selected_terminals(&self) -> bool {
        self.selected_terminals().is_some_and(|t| !t.is_empty())
    }

    /// The bridge group the terminal of function `function` belongs to at `level`, as the papers list it.
    fn bridge_row_of(&self, function: Uuid, level: u8) -> Option<ew_api::output::BridgeRow> {
        let session = self.project_session()?;
        let device = {
            let q = session.query();
            q.functions().get(Id::from_uuid(function))?.device?.as_uuid()
        };
        session.bridges().into_iter().find(|g| g.joins(device, level))
    }

    /// The menu's label of Bridge terminals where a bridge over the selected terminals would pass one: "Bridge terminals 1
    /// and 3 (passes 2)", and with bridges to make on several levels what they pass on all of them; `None` for neighbours.
    pub(crate) fn bridge_selection_label(&self) -> Option<String> {
        let mut chains = self.bridge_chains().ok()?;
        if chains.len() > 1 {
            // A level that is bridged already is kept as it is.
            let bridges = self.project_bridges();
            chains.retain(|chain| self.chain_connections(chain, &bridges, &[]).is_ok());
        }
        let session = self.project_session()?;
        let over: Vec<(String, String, String)> = (chains.iter())
            .filter_map(|chain| {
                let at: Vec<(Uuid, u8)> = chain.iter().map(|end| (end.device, end.level)).collect();
                session.bridge_over(&at)
            })
            .collect();
        let passed: Vec<&str> = (over.iter().map(|(.., passed)| passed.as_str()))
            .filter(|p| !p.is_empty())
            .collect();
        if passed.is_empty() {
            return None;
        }
        Some(match over.as_slice() {
            [(head, last, passed)] => strings::format(key!("canvas-bridge-over"), &[head, last, passed]),
            _ => strings::format(key!("canvas-bridge-levels"), &[&passed.join(", ")]),
        })
    }

    /// Choose bridge part…: the part dialog for those of the bridge groups `rows` that have no part, offered while the
    /// project session lasts; `None` when each has its part.
    fn bridge_part_offer<'a>(
        &self,
        rows: impl Iterator<Item = &'a ew_api::output::BridgeRow>,
    ) -> Option<crate::notifications::Offer> {
        let without: Vec<String> = rows
            .filter(|r| !r.has_part)
            .filter_map(|r| r.terminals.first())
            .map(|(device, level, _)| format!("{device}:{level}"))
            .collect();
        if without.is_empty() {
            return None;
        }
        self.session_offer(
            "choose_bridge_part",
            key!("note-action-choose-bridge-part"),
            vec![("part.choose", json!({ "bridge": without.join(",") }))],
        )
    }
}

impl Frame {
    /// `strip.unbridge` (Take out of the bridge, doc 08 §6.5): each selected terminal leaves its bridge, a block those of
    /// the levels the selection names (doc 08 §6.3; `Session::selected_decks`); the terminals the group keeps are joined
    /// again in the strip's order, one bridge between neighbours of the group, passing the terminals taken out; a group
    /// left with one terminal goes. The commands in order: one `edit.delete` of every
    /// bridge at a selected terminal, then the joins (`connection.draw` or `connection.draw_many`), which the action
    /// folds into one undo step. Refused when no bridge reaches a selected terminal (`reason-unbridge-none`).
    pub(crate) fn unbridge_commands(&self) -> Result<Unbridge, Key<'static>> {
        let terminals = self.selected_terminals().ok_or(key!("reason-bridge-selection"))?;
        let bridges = self.project_bridges();
        let seq = |function: Uuid| -> u32 {
            let Some(project) = self.project.as_ref() else {
                return u32::MAX;
            };
            let q = project.session.query();
            q.functions()
                .get(Id::from_uuid(function))
                .and_then(|f| f.device)
                .and_then(|d| {
                    q.devices()
                        .get(d)
                        .and_then(|d| d.aspects.terminal.as_ref().map(|t| t.seq))
                })
                .unwrap_or(u32::MAX)
        };
        let mut joins: Vec<Connect> = Vec::new();
        let mut removed: Vec<&Bridge> = Vec::new();
        let mut left: (std::collections::BTreeSet<Uuid>, Vec<String>) = Default::default();
        let (groups, decks) = (self.project_session())
            .map(|s| {
                (
                    s.bridges(),
                    s.selected_decks(self.selected_ids(), &self.tools.selection.decks),
                )
            })
            .unwrap_or_default();
        for group in &groups {
            // The selected terminals this bridge joins, at a level selected.
            let out: Vec<Uuid> = (terminals.iter())
                .filter(|(_, d)| decks.get(d).is_some_and(|levels| group.joins_any(*d, levels)))
                .map(|(f, _)| *f)
                .collect();
            let at = |b: &Bridge| {
                let (a, z) = b.ends();
                a.is_some_and(|a| out.contains(&a)) || z.is_some_and(|z| out.contains(&z))
            };
            let members: Vec<&Bridge> = (bridges.iter())
                .filter(|b| group.connections.contains(&b.id))
                .collect();
            if !members.iter().any(|b| at(b)) {
                continue;
            }
            removed.extend(members.iter().filter(|b| at(b)));
            left.0.extend(&out);
            left.1.push(group.label.clone());
            let kept: Vec<(Uuid, Uuid)> = members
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
                for end in [b.a, b.b].into_iter().flatten() {
                    if !out.contains(&end.0) && !stay.iter().any(|s| s.0 == end.0) {
                        stay.push(end);
                    }
                }
            }
            stay.sort_by_key(|(f, _)| (seq(*f), *f));
            let Some(kind) = members.first().map(|b| b.kind.clone()) else {
                continue;
            };
            let mut links = kept.clone();
            for w in stay.windows(2) {
                if joined(&links, w[0].0, w[1].0) {
                    continue;
                }
                links.push((w[0].0, w[1].0));
                joins.push(Connect {
                    a: cp_end(w[0]),
                    b: cp_end(w[1]),
                    page: None,
                    route: Vec::new(),
                    kind: kind.clone(),
                    computed: false,
                    dot: false,
                    copies: Vec::new(),
                });
            }
        }
        if removed.is_empty() {
            return Err(key!("reason-unbridge-none"));
        }
        let targets: Vec<TargetRef> = removed
            .iter()
            .map(|b| TargetRef {
                kind: KindName::Connection,
                id: Id::from_uuid(b.id),
            })
            .collect();
        Ok(Unbridge {
            delete: DeleteSelection { targets },
            joins,
            terminals: left.0.len(),
            bridges: left.1,
        })
    }
}

impl Whole {
    /// `terminal.swap_sides` (Swap sides, doc 08 §6.3): the selected terminals' sides change places, their wires
    /// changing clamp and their symbols drawing each clamp at the other pin, nothing on the page moving; one undo step.
    pub(crate) fn act_terminal_swap_sides(&mut self) -> Outcome {
        let Some(found) = self.selected_terminals() else {
            return Outcome::refused(key!("reason-bridge-selection"));
        };
        let terminals = found.iter().map(|(_, d)| Id::from_uuid(*d)).collect();
        let cmd = SwapTerminalSides { terminals };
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
        let unbridge = match self.unbridge_commands() {
            Ok(c) => c,
            Err(reason_key) => {
                return Outcome::Refused {
                    reason: reason_key.into(),
                };
            }
        };
        // The parts of the bridges the removal takes (the group's part is on its carrier, doc 08 §6.5).
        let gone: Vec<Uuid> = unbridge.delete.targets.iter().map(|t| t.id.as_uuid()).collect();
        let parts: Vec<((Option<String>, u16), PartRef)> = self
            .project_bridges()
            .into_iter()
            .filter(|b| gone.contains(&b.id))
            .filter_map(|b| Some(((b.strip, b.group), b.part?)))
            .collect();
        let mut outcome = Outcome::Done;
        let mut first = None;
        for cmd in &unbridge.commands() {
            outcome = self.commit_from_host(cmd.as_ref());
            if outcome != Outcome::Done {
                break;
            }
            first.get_or_insert_with(|| self.step_mark());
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
            outcome = match SetFields::of(
                KindName::Connection,
                vec![Id::from_uuid(first.id)],
                "overrides.wire_part",
                &part,
            ) {
                Ok(set) => self.commit_from_host(&set),
                Err(e) => crate::shell::tools::command_failed(&e, &Value::Null),
            };
        }
        if outcome == Outcome::Done {
            // The joins and the part belong to the removal: one undo takes them all back.
            if let Some(first) = &first {
                self.fold_since(first);
            }
            let text = strings::format_counted(
                crate::count_key!("toast-unbridged"),
                unbridge.terminals,
                &[&strings::and_list(&unbridge.bridges)],
            );
            self.notify(text, true);
        }
        outcome
    }
}

impl Frame {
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
            let ConnectionKind::Bridge(spec) = &connection.kind else {
                continue;
            };
            let end = |endpoint: &Endpoint| match endpoint {
                Endpoint::Cp(function, idx) => Some((function.as_uuid(), *idx)),
                _ => None,
            };
            let (a, b) = (end(&connection.a), end(&connection.b));
            let strip = connection.a.function().and_then(|function| {
                let function = q.functions().get(function)?;
                let device = q.devices().get(function.device?)?;
                Some(device.aspects.terminal.as_ref()?.strip.as_uuid().to_string())
            });
            bridges.push(Bridge {
                id: id.as_uuid(),
                group: spec.group,
                kind: connection.kind.clone(),
                a,
                b,
                strip,
                part: connection.overrides.wire_part.clone(),
            });
        }
        bridges
    }
}
