// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The tool host's duties: arming the IP tool and its keys and fields, the Wire tool's end in
//! an interruption point (P while routing), continue and arrange, the black box tool, and the grips of a selected
//! black box with their keyboard forms.
//!
//! **Reads.** The IP symbol and the external arrow are rows of the place catalogue (fetched once per (session,
//! revision, folio)) and their shapes come through the per-revision shape cache; a starter symbol the project
//! lacks travels in the command's `copies`, as the picker's placements do (one undo step). The external
//! references are read from the session's query when the IP tool's
//! field is set. Pointer and cursor moves of the IP and black box tools read nothing.
//!
//! **Commits** go through the tool's commit path (`execute_with` in the window, `run_script` headless).

use std::cmp::Ordering;
use std::sync::Arc;

use ew_api::commands::{DrawToIp, ReshapeBox};
use ew_api::output::{Id, SymbolShape, TableRep, Uuid};
use ew_api::symbols::schema::IpDirection;
use serde_json::{Map, Value};

use super::State;
use crate::canvas::{CanvasModel, CanvasPage};
use crate::key;
use crate::shell::canvas_actions::point_mm;
use crate::shell::natural::natural_cmp;
use crate::shell::selected::selected_ips;
use crate::shell::tools::IpPoint;
use crate::shell::whole::Area;
use crate::shell::{Outcome, failed, flag, string_param};
use crate::strings;
use crate::strings::Key;
use crate::tools::WireTarget;
use crate::tools::area::drawing_area;
use crate::tools::black_box::{reshape_by_grip, reshape_command, selected_black_box};
use crate::tools::ip::{proposal_base, propose, quarter_direction, taken_words};
use crate::tools::pt2;
use crate::tools::wire::PageGridMap;
use crate::tools::{
    CanvasEvent, IpDir, IpExternal, IpMemory, IpTool, PickerMode, ProjectIps, ToolKey, ToolOutput, WireTool,
    black_box,
};
use ew_api::commands::ArrangeIps;
use ew_api::commands::ContinueIp;

/// EW's interruption-point forms: the source form, the target form, and the documents to embed.
pub(in crate::shell) type IpForms = (Arc<SymbolShape>, Option<Arc<SymbolShape>>, Vec<Value>);

/// The sort key of an arranged IP: its potential name, its name, its function ID and its position (y, x).
type ArrangeKey = (Option<String>, String, Uuid, (i64, i64));

impl Area<State> {
    // -----------------------------------------------------------------------------------------------------------
    // Getters

    /// The project's external references as the IP tool's field offers them: (ID text, printed text
    /// `<device>:<connection>`, each part the reference holds; empty for one without both, which only its ID names), in
    /// printed-text order.
    pub fn external_choices(&self) -> Vec<(String, String)> {
        let Some(p) = &self.project else {
            return Vec::new();
        };
        let q = p.session.query();
        let mut out: Vec<(String, String)> = q
            .external_refs()
            .iter()
            .map(|(id, x)| {
                let device = x.device.as_ref().map_or("", |d| d.as_str());
                let label = match &x.connection {
                    Some(c) if !device.is_empty() => format!("{device}:{}", c.as_str()),
                    _ => device.to_owned(),
                };
                (id.to_string(), label)
            })
            .collect();
        out.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
        out
    }

    // -----------------------------------------------------------------------------------------------------------
    // Reads

    /// The shape of the catalogue symbol whose key is `base` in the page's grid family (`ew.gen.ip`,
    /// `ew.gen.ip@qet10`), and the library documents a command drawing it carries (a starter symbol the project lacks,
    /// with its FnDef).
    fn family_shape(&mut self, base: &str) -> Result<(Arc<SymbolShape>, Vec<Value>), Outcome> {
        let none = Outcome::refused(key!("reason-no-ip-symbol"));
        let cat = self
            .catalogue()
            .ok_or(Outcome::refused(key!("reason-no-catalogue")))?;
        let key = cat
            .symbols
            .iter()
            .find(|s| s.key.split('@').next() == Some(base))
            .map(|s| s.key.clone())
            .ok_or(none.clone())?;
        let (row, copies) = self.starter_row(&key)?;
        let shape = self.row_shape(&row).ok_or(none)?;
        Ok((shape, copies))
    }

    /// EW's interruption-point forms in the page's grid family: the source form, the target form when
    /// the catalogue holds it, and the library documents a command drawing either carries, each once. On a fluid page
    /// they are the fluid line's (`ew.iso.ip`, of `ew.fn.ip-fluid`), elsewhere the wire's (`ew.gen.ip`).
    pub(in crate::shell) fn ip_forms(&mut self) -> Result<IpForms, Outcome> {
        let family = if self.wire_kind() == Ok(Some(crate::tools::WireKind::Fluid)) {
            "ew.iso"
        } else {
            "ew.gen"
        };
        let (source, mut copies) = self.family_shape(&format!("{family}.ip"))?;
        let target = match self.family_shape(&format!("{family}.ip-target")) {
            Ok((target, more)) => {
                for c in more {
                    if !copies.contains(&c) {
                        copies.push(c);
                    }
                }
                Some(target)
            }
            Err(_) => None,
        };
        Ok((source, target, copies))
    }

    /// The drawing area of the focused page (page nm), or its sheet.
    fn focused_area(&self) -> Option<[i64; 4]> {
        let page = self.canvas()?.page();
        drawing_area(page).or_else(|| {
            let a = page.snapper.sheet_to_page((0, 0));
            let b = page.snapper.sheet_to_page(page.sheet);
            Some([a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1)])
        })
    }

    /// The project's interruption points: the name of every one, and its source points: every
    /// interruption point of direction `source` that a representation draws, with its page; external connection points
    /// are left out of the sources (they never pair).
    fn project_ips(&self) -> ProjectIps {
        let mut out = ProjectIps::default();
        let Some(p) = &self.project else {
            return out;
        };
        let q = p.session.query();
        let idx = q.idx();
        for (id, f) in q.functions().iter() {
            // The function kind is read through its JSON form (`{"ip": {"name", "direction", …}}`): the shell names no
            // schema type of its own.
            let Ok(kind) = serde_json::to_value(&f.kind) else {
                continue;
            };
            let Some(ip) = kind.get("ip") else {
                continue;
            };
            let Some(name) = ip.get("name").and_then(Value::as_str) else {
                continue;
            };
            // Every interruption point's name is taken for an automatic name, an external one's too.
            out.add_name(name);
            if ip.get("direction").and_then(Value::as_str) == Some("target") && ip.get("external").is_none() {
                out.add_target(name);
            }
            if ip.get("direction").and_then(Value::as_str) != Some("source") || ip.get("external").is_some() {
                continue;
            }
            for r in idx.reps_of_function(id) {
                if let Some(rep) = q.reps().get(r) {
                    out.add_source(name, rep.page.as_uuid());
                }
            }
        }
        out
    }

    /// Gives the armed IP tool the project's source points again when the model changed since it read them.
    pub(in crate::shell) fn sync_ip_project(&mut self) {
        let rev = self.revision();
        let stale = self.ip_tool().is_some_and(|t| t.project_rev() != rev);
        if stale {
            let ips = self.project_ips();
            if let Some(t) = self.ip_tool() {
                t.set_project(ips, rev);
            }
        }
    }

    /// The IP tool, when it is the active tool.
    fn ip_tool(&mut self) -> Option<&mut IpTool> {
        self.tools
            .tool
            .as_any_mut()
            .and_then(|a| a.downcast_mut::<IpTool>())
    }

    // -----------------------------------------------------------------------------------------------------------
    // The IP tool and P while routing

    /// `tool.ip` (P): while the Wire tool routes, the wire ends in an interruption point; otherwise the IP tool
    /// is armed with the IP symbol of the page's grid family.
    pub(crate) fn act_tool_ip(&mut self) -> Outcome {
        if self.tools.tool.name() == "wire" && self.tools.tool.state() == "routing" {
            return self.wire_end_in_ip();
        }
        let (shape, target, copies) = or_return!(self.ip_forms());
        let tool = IpTool::new(
            shape,
            self.tools.ip_memory.clone(),
            self.project_ips(),
            self.revision(),
        )
        .with_target(target)
        .with_copies(copies)
        .with_autoconnect(self.page_autoconnects());
        self.activate_tool(Box::new(tool));
        // The ghost's name is computed at once, so the HUD leads with it before the pointer is over the
        // canvas (a cursor already there has refreshed it; the overlay stays the one that move drew).
        let _ = self.with_tool(|t, cx| {
            t.as_any_mut()
                .and_then(|a| a.downcast_mut::<IpTool>())
                .map(|ip| ip.refresh(cx))
        });
        Outcome::Done
    }

    /// The armed IP tool goes on on the page that shows now, with its name, direction, star and external reference, and
    /// the symbols and the autoconnect of this page; false where it is not armed or the page has no symbol for it.
    pub(in crate::shell) fn ip_goes_on(&mut self) -> bool {
        let Some(external) = self.ip_tool().map(|t| t.external().is_some()) else {
            return false;
        };
        let forms = self.ip_forms().and_then(|(shape, target, copies)| {
            Ok(if external {
                let (arrow, copies) = self.family_shape("ew.gen.external-arrow")?;
                (arrow, target, copies)
            } else {
                (shape, target, copies)
            })
        });
        let Ok((shape, target, copies)) = forms else {
            return false;
        };
        let autoconnect = self.page_autoconnects();
        let _ = self.with_tool(|t, cx| {
            t.as_any_mut()
                .and_then(|a| a.downcast_mut::<IpTool>())
                .map(|ip| ip.go_on((shape, target), copies, autoconnect, cx))
        });
        self.announce_tool();
        true
    }

    /// P while the Wire tool routes: `connection.draw_to_ip` at the routed end (one transaction, one undo step).
    fn wire_end_in_ip(&mut self) -> Outcome {
        let (shape, target, copies) = or_return!(self.ip_forms());
        let memory = self.tools.ip_memory.clone();
        let area = self.focused_area();
        let project = self.project_ips();
        // A name typed in Tool options is the user's: the end takes it unchanged (the series rule never changes it).
        let typed = memory.typed.clone();
        let result = self
            .with_tool(|t, cx| {
                let w = t.as_any_mut()?.downcast_mut::<WireTool>()?;
                let mut taken = None;
                let ended = w.end_in_ip(cx, (&shape, target.as_deref()), |start, pos| {
                    let tables = &cx.page.tables;
                    let direction = area
                        .and_then(|a| quarter_direction(pos, a))
                        .unwrap_or(memory.last_direction);
                    if let Some(typed) = &typed {
                        let (name, direction) = propose(typed, true, direction, &project, tables);
                        return (name, direction.word());
                    }
                    // A given potential name, else the last name placed, else the fallback, as the IP tool's.
                    let at_junction = |w: &Uuid, j| {
                        let at = ew_api::output::TableEnd::Junction { id: j };
                        (tables.connections.iter()).any(|c| c.id == *w && (c.a == at || c.b == at))
                    };
                    let mut there = tables.cps.iter().filter(|c| match start {
                        WireTarget::Cp { function, idx, .. } => c.function == function.0 && c.idx == *idx,
                        WireTarget::Segment { connection, .. } => c.connections.contains(&connection.0),
                        WireTarget::Junction { id, .. } => c.connections.iter().any(|w| at_junction(w, id.0)),
                        WireTarget::Grid { .. } => false,
                    });
                    let potential = there.find_map(|c| c.potential.clone());
                    let base = proposal_base(potential, memory.last_name.as_deref());
                    // The first name of the series that no point of the project has, as the IP tool's.
                    let (name, direction) = propose(&base, false, direction, &project, tables);
                    taken = (name != base).then(|| taken_words(&base, &name));
                    (name, direction.word())
                });
                w.ip_taken = taken;
                Some(ended)
            })
            .flatten();
        match result {
            Some(Ok((out, name, direction))) => {
                // The IP symbol the project lacks travels in the wire's command (one undo step).
                let out = match out {
                    ToolOutput::Commit(cmd) if !copies.is_empty() => {
                        // The wire's command carries them. One the reader refuses or that has no JSON form goes on as
                        // it was built (the commit refuses it in words); one that cannot be written with them is
                        // refused.
                        let draw = ew_api::AnyCommand::of(&*cmd)
                            .ok()
                            .and_then(|any| any.parse::<DrawToIp>().ok().flatten());
                        match draw {
                            Some(draw) => match ew_api::AnyCommand::of(&DrawToIp { copies, ..draw }) {
                                Ok(any) => ToolOutput::Commit(Box::new(any)),
                                Err(e) => ToolOutput::CommandFailed(e),
                            },
                            None => ToolOutput::Commit(cmd),
                        }
                    }
                    other => other,
                };
                let outcome = self.apply_tool_output(out);
                if outcome == Outcome::Done {
                    self.tools.ip_memory = IpMemory {
                        last_name: Some(name),
                        last_direction: IpDir::from_word(direction).unwrap_or_default(),
                        typed: None,
                    };
                }
                outcome
            }
            Some(Err(reason_key)) => Outcome::Refused {
                reason: reason_key.into(),
            },
            None => Outcome::refused(key!("reason-ip-end-grid")),
        }
    }

    /// `tool.ip_direction` (D) and `tool.star_source`: the IP tool's direction and star toggles; the star of an
    /// external connection point is refused (it never pairs).
    pub(crate) fn act_ip_key(&mut self, key: ToolKey) -> Outcome {
        let external = match self.ip_tool() {
            Some(t) => t.external().is_some(),
            None => {
                return Outcome::refused(key!("reason-ip-tool-only"));
            }
        };
        if key == ToolKey::ToggleStar && external {
            self.tools.notice = Some(strings::keyed(key!("reason-external-never-pairs"), Vec::new()).into());
            self.tools.notice_sticky = false;
            return Outcome::refused(key!("reason-external-never-pairs"));
        }
        self.send_tool(&CanvasEvent::Key(key))
    }

    /// `tool.ip_direction {direction?}`: D cycles the direction; the headless `direction` (`source`, `target`,
    /// `undirected`) sets it, so a script needs no knowledge of the default. While the Graphic tool draws an arc, D
    /// toggles the arc's sweep direction and a `direction` is refused.
    pub(crate) fn act_ip_direction(&mut self, p: &Map<String, Value>) -> Outcome {
        if self.tools.tool.name() == "graphic" {
            if p.contains_key("direction") {
                return failed(key!("error-bad-param"), &["direction"]);
            }
            return self.send_tool(&CanvasEvent::Key(ToolKey::ToggleDirection));
        }
        let direction = match string_param(p, "direction") {
            Ok(None) => return self.act_ip_key(ToolKey::ToggleDirection),
            Ok(Some("source")) => IpDir::Source,
            Ok(Some("target")) => IpDir::Target,
            Ok(Some("undirected")) => IpDir::Undirected,
            Ok(Some(_)) => return failed(key!("error-bad-param"), &["direction"]),
            Err(e) => return e,
        };
        if self.ip_tool().is_none() {
            return Outcome::refused(key!("reason-ip-tool-only"));
        }
        let overlay = self
            .with_tool(|t, cx| {
                t.as_any_mut()
                    .and_then(|a| a.downcast_mut::<IpTool>())
                    .map(|ip| ip.choose_direction(direction, cx))
            })
            .flatten();
        if let Some(o) = overlay {
            self.tools.overlay = o;
        }
        Outcome::Done
    }

    /// The name typed in the IP tool's name field (`ip.name`) that is still to be used, which the field shows: it
    /// stays after a point placed without its partner, for the partner, and is taken by any other point. `None` when none is
    /// typed or a point took it.
    pub fn ip_typed_name(&self) -> Option<&str> {
        self.tools.ip_memory.typed.as_deref()
    }

    /// `ip.name {text}`: the IP tool's name field. An empty or blank `text` (the field erased) cancels the typed name,
    /// so the next point takes its automatic name; a missing `text` is `error-missing-param`.
    pub(crate) fn act_ip_name(&mut self, p: &Map<String, Value>) -> Outcome {
        if self.ip_tool().is_none() {
            return Outcome::refused(key!("reason-ip-tool-only"));
        }
        match string_param(p, "text") {
            Ok(Some(t)) => {
                // The host keeps the typed name across tools (the Wire tool's P takes it too).
                let t = t.trim();
                self.tools.ip_memory.typed = (!t.is_empty()).then(|| t.to_owned());
                self.send_tool(&CanvasEvent::Text(t.to_owned()))
            }
            Ok(None) => failed(key!("error-missing-param"), &["text"]),
            Err(e) => e,
        }
    }

    /// Resolves an external reference by its ID (or alias, `id:<uuid>`), its label (`JE-N1000-03:L`, the device and
    /// the connection) or its label after the location the page prints (`+J-E-206 / JE-N1000-03:L`, the cross-reference
    /// text of the external point followed by the connection): by ID first; by label only when exactly
    /// one reference (at that location, when one is named) has it. `Err` carries the outcome: a
    /// text no reference has fails with a message that lists the labels the project has; a label two
    /// references share is refused with `reason-external-ambiguous`.
    pub(super) fn resolve_external(&self, s: &str) -> Result<IpExternal, Outcome> {
        let s = s.strip_prefix("id:").unwrap_or(s).trim();
        let choices = self.external_choices();
        if let Some((id, label)) = choices.iter().find(|(id, _)| id.eq_ignore_ascii_case(s)) {
            return Ok(IpExternal {
                id: id.clone(),
                label: label.clone(),
            });
        }
        // `<location> / <label>`: the location narrows the references to those at its node.
        let (node, label) = match s.rsplit_once(" / ") {
            Some((location, label)) => (
                Some(
                    self.structure_node("location", location.trim())
                        .ok()
                        .map(|id| id.to_string()),
                ),
                label.trim(),
            ),
            None => (None, s),
        };
        let locations = self.external_locations();
        let by_text: Vec<&(String, String)> = choices
            .iter()
            .filter(|(id, l)| {
                l == label
                    && match &node {
                        None => true,
                        Some(None) => false,
                        Some(Some(n)) => locations.get(id).is_some_and(|at| at.eq_ignore_ascii_case(n)),
                    }
            })
            .collect();
        match by_text.as_slice() {
            [(id, label)] => Ok(IpExternal {
                id: id.clone(),
                label: label.clone(),
            }),
            [] => {
                let mut labels: Vec<&str> = choices.iter().map(|(_, l)| l.as_str()).collect();
                labels.dedup();
                let known = if labels.is_empty() {
                    // The command by its menu path, and its key only when one is bound.
                    let key = crate::command_bar::key_of(self, "external_ref.new");
                    if key.is_empty() {
                        strings::text(key!("external-none")).to_owned()
                    } else {
                        strings::format(key!("external-none-key"), &[&key])
                    }
                } else {
                    labels.join(", ")
                };
                Err(failed(key!("error-no-external"), &[s, &known]))
            }
            _ => Err(Outcome::refused(key!("reason-external-ambiguous"))),
        }
    }

    /// The location node (its ID text) of each external reference, by the reference's ID text.
    fn external_locations(&self) -> std::collections::BTreeMap<String, String> {
        let Some(p) = &self.project else {
            return std::collections::BTreeMap::new();
        };
        let q = p.session.query();
        q.external_refs()
            .iter()
            .filter_map(|(id, x)| Some((id.to_string(), x.location?.as_uuid().to_string())))
            .collect()
    }

    /// `ip.external {external}`: the IP tool's external-reference field: an external reference by its ID (or alias,
    /// `id:<uuid>`) or its printed text (`JE-N1000-03:L`); an empty text clears it (the parameter is `external:text`;
    /// `null` is accepted too). While set, the ghost and the commit use the external arrow of the page's grid family.
    pub(crate) fn act_ip_external(&mut self, p: &Map<String, Value>) -> Outcome {
        if self.ip_tool().is_none() {
            return Outcome::refused(key!("reason-ip-tool-only"));
        }
        let external = match p.get("external") {
            None => return failed(key!("error-missing-param"), &["external"]),
            Some(Value::Null) => None,
            Some(Value::String(s)) if s.is_empty() => None,
            Some(Value::String(s)) => match self.resolve_external(s) {
                Ok(e) => Some(e),
                Err(outcome) => return outcome,
            },
            Some(_) => return failed(key!("error-bad-param"), &["external"]),
        };
        // Back to EW's forms: the copies of both, as the tool was armed with.
        let found = if external.is_some() {
            self.family_shape("ew.gen.external-arrow")
        } else {
            self.ip_forms().map(|(shape, _, copies)| (shape, copies))
        };
        let (shape, copies) = or_return!(found);
        let overlay = self
            .with_tool(|t, cx| {
                t.as_any_mut().and_then(|a| a.downcast_mut::<IpTool>()).map(|ip| {
                    ip.set_copies(copies);
                    ip.set_external(external, shape, cx)
                })
            })
            .flatten();
        if let Some(o) = overlay {
            self.tools.overlay = o;
        }
        self.announce_tool();
        Outcome::Done
    }

    /// The toast's sentence for a point `ip.place` put down free (or the point of a `connection.draw_to_ip`): what was
    /// made and where its partner is, "IP-1: source here at 101-B2, target on /102.3", or that it has none yet (the toast
    /// said how D would have made the opposite); `None` for an external connection point or an undirected one. With
    /// `cell` false it leaves out the point's cell, which the sentence before it says (a point dropped on a pin).
    #[inline(never)]
    pub(in crate::shell) fn ip_placed_text(&self, ip: &IpPoint<'_>, cell: bool) -> Option<String> {
        if ip.external {
            return None;
        }
        let name = ip.name;
        let direction = match ip.direction {
            IpDirection::Source => IpDir::Source,
            IpDirection::Target => IpDir::Target,
            IpDirection::Undirected => IpDir::Undirected,
            _ => return None,
        };
        let pos = (ip.pos.x.0, ip.pos.y.0);
        // The point as the model holds it now: its printed cross-reference names where its partners are.
        let partner = self
            .current_folio()
            .and_then(|f| self.project_session()?.page_tables(f))
            .and_then(|t| {
                t.reps.iter().filter(|r| r.pos == pos).find_map(|r| {
                    r.ip.as_ref()
                        .filter(|ip| ip.name == name)
                        .map(|ip| ip.continuation.clone())
                })
            })
            .filter(|c| !c.is_empty());
        let keys = match (direction, partner.is_some()) {
            (IpDir::Source, true) => (
                key!("toast-ip-placed-source"),
                key!("toast-ip-placed-source-no-cell"),
            ),
            (IpDir::Source, false) => (
                key!("toast-ip-placed-source-lone"),
                key!("toast-ip-placed-source-lone-no-cell"),
            ),
            (IpDir::Target, true) => (
                key!("toast-ip-placed-target"),
                key!("toast-ip-placed-target-no-cell"),
            ),
            (IpDir::Target, false) => (
                key!("toast-ip-placed-target-lone"),
                key!("toast-ip-placed-target-lone-no-cell"),
            ),
            (IpDir::Undirected, _) => return None,
        };
        let cell = self.canvas().filter(|_| cell).and_then(|c| {
            let page = c.page();
            page.cell_text(page.snapper.page_to_sheet(pos))
        });
        let partner = partner.unwrap_or_default();
        Some(match cell {
            Some(cell) => strings::format(keys.0, &[name, &cell, &partner]),
            None => strings::format(keys.1, &[name, "", &partner]),
        })
    }

    /// After a commit of the IP tool: the host remembers its name and direction, and the ghost proposes the next name
    /// on the new revision.
    pub(in crate::shell) fn after_ip_commit(&mut self) {
        if self.tools.tool.name() != "ip" {
            return;
        }
        // The next name is free among the project's points as the commit left them.
        self.sync_ip_project();
        let refreshed = self
            .with_tool(|t, cx| {
                t.as_any_mut()
                    .and_then(|a| a.downcast_mut::<IpTool>())
                    .map(|ip| (ip.memory().clone(), ip.refresh(cx)))
            })
            .flatten();
        if let Some((memory, overlay)) = refreshed {
            self.tools.ip_memory = memory;
            if !overlay.items.is_empty() {
                self.tools.overlay = overlay;
            }
        }
    }

    /// The IP tool's click (a primary press or Enter) whose point's CP would lie on another interruption
    /// point, or an external connection point's on a pin, is refused, and so is the Supply tool's where a mark's would
    /// (the IP tool's rule, `drop_on_cp`): nothing is
    /// committed, the ghost stays where the click put it, the words stand in the HUD until the next canvas input and
    /// in a warning toast. `None` for every other event, tool or drop.
    pub(in crate::shell) fn ip_drop_refused(&mut self, ev: &CanvasEvent) -> Option<Outcome> {
        let at = match ev {
            CanvasEvent::Press {
                at,
                button: crate::tools::Button::Primary,
                mods,
            } => Some((*at, mods.alt)),
            CanvasEvent::Activate => None,
            _ => return None,
        };
        if !matches!(self.tools.tool.name(), "ip" | "supply") {
            return None;
        }
        let (text, overlay) = self
            .with_tool(|t, cx| {
                let any = t.as_any_mut()?;
                if let Some(ip) = any.downcast_mut::<IpTool>() {
                    return ip.refusal(at, cx);
                }
                any.downcast_mut::<crate::tools::supply_place::SupplyTool>()?
                    .refusal(at, cx)
            })
            .flatten()
            .or_else(|| self.supply_click_refused())?;
        self.tools.overlay = overlay;
        self.tools.notice = Some(crate::strings::Kept::said(text.clone()));
        self.tools.notice_sticky = true;
        // As a refused tool output's: the press's point, or (Enter) kept until the pointer or the cursor moves.
        self.tools.notice_at = Some(at.map_or((i64::MIN, i64::MIN), |(at, _)| at));
        self.notify_toned(text, crate::notifications::NoteTone::Warning);
        Some(Outcome::refused(key!("reason-ip-not-placed")))
    }

    /// The IP tool's commit that the model refused (a prevent rule: EW-CORE-052 for a second source of a name)
    /// is a refusal of the tool's click, not a failure: the tool stays armed with its ghost where it was (the second
    /// member: keep the overlay), the reason stands in words in the HUD until the next canvas input and in a warning
    /// toast, and the window shows no banner (a banner is for a state of the whole project, doc 16a §6.11). Every
    /// other outcome passes unchanged.
    pub(in crate::shell) fn ip_commit_refused(&mut self, out: Outcome) -> (Outcome, bool) {
        let Outcome::Failed { message } = &out else {
            return (out, false);
        };
        if self.tools.tool.name() != "ip" {
            return (out, false);
        }
        // A second source says what is in the way and the way out, not the rule's ID tie-break.
        let text = self
            .second_source_words()
            .unwrap_or_else(|| strings::format(key!("notice-ip-not-placed"), &[message]));
        self.tools.notice = Some(crate::strings::Kept::said(text.clone()));
        self.tools.notice_sticky = true;
        self.notify_toned(text, crate::notifications::NoteTone::Warning);
        (Outcome::refused(key!("reason-ip-not-placed")), true)
    }

    /// The words of an EW-CORE-052 refusal of the IP tool's point (H40 item 6): "Not placed: 0V already has a source
    /// on page 101. Press D for a target, or mark one source as the star.", with the key of `tool.ip_direction` as the
    /// window names it ([`second_source_text`]) and the first page in page order that
    /// holds a source of the ghost's name, by its folio as the Pages navigator shows it; `None` for another refusal.
    fn second_source_words(&self) -> Option<String> {
        if self.tools.refused_by.as_deref() != Some("EW-CORE-052") {
            return None;
        }
        let Some(crate::tools::Ghost::Ip { name, .. }) = self.tools.tool.ghost() else {
            return None;
        };
        let pages = self.project_ips().source_pages(&name);
        let folio = self
            .page_rows()
            .iter()
            .find(|r| pages.contains(&r.id))
            .map(|r| r.folio.clone())?;
        let key = crate::command_bar::key_of(self, "tool.ip_direction");
        Some(second_source_text(&name, &folio, &key))
    }

    /// Whether the kept preview failed with the refusal the HUD already carries (H40 item 6): the canvas shows no
    /// "Preview of … failed" chip for it, the HUD line and the toast say it once.
    pub fn preview_refusal_in_hud(&self) -> bool {
        self.tools.notice_sticky
            && self.tools.notice.is_some()
            && self.tools.preview.as_ref().is_some_and(|p| p.result.is_err())
    }

    // -----------------------------------------------------------------------------------------------------------
    // Continue and arrange

    /// `ip.continue_on {folio, x_mm?, y_mm?}` (Edit ▸ Continue on page…): `ip.continue` of exactly one selected
    /// interruption point onto the page `folio`. Without a point: the same y (on the target's grid), and x the leftmost
    /// grid point inside the target's drawing area when the original lies in the right half of its page's drawing
    /// area, else the rightmost. With `x_mm`, `y_mm` (sheet mm of the target page): that point, snapped to its grid.
    pub(crate) fn act_ip_continue_on(&mut self, p: &Map<String, Value>) -> Outcome {
        let folio = match string_param(p, "folio") {
            Ok(Some(f)) => f.to_owned(),
            // Without a folio (the menu entry in the window): the next drawn page in page order.
            Ok(None) => {
                let rows = self.page_rows();
                match rows
                    .iter()
                    .skip(self.page_index() + 1)
                    .find(|r| !r.generated)
                    .map(|r| r.folio.clone())
                {
                    Some(f) => f,
                    None => {
                        return Outcome::refused(key!("reason-no-next-page"));
                    }
                }
            }
            Err(e) => return e,
        };
        let point = or_return!(point_mm(p));
        let Some(c) = self.canvas() else {
            return Outcome::refused(key!("reason-no-page"));
        };
        let tables = Arc::clone(&c.page().tables);
        let [ip] = selected_ips(self, &tables)[..] else {
            return Outcome::refused(key!("reason-select-one-ip"));
        };
        let (function, original) = (ip.functions.first().copied(), ip.pos);
        let Some(function) = function else {
            return Outcome::refused(key!("reason-select-one-ip"));
        };
        let here = self.focused_area();
        let target: Arc<CanvasPage> = match self.page_for(&folio) {
            Ok(page) => page,
            Err(_) => return failed(key!("error-bad-param"), &["folio"]),
        };
        if target.tables.page.is_nil() {
            return Outcome::refused(key!("reason-not-editable"));
        }
        let grid = PageGridMap::new(target.tables.grid);
        let pos = match point {
            Some(at) => target.snapper.snap_grid(at).page_nm,
            None => {
                let area = drawing_area(&target).unwrap_or_else(|| {
                    let a = target.snapper.sheet_to_page((0, 0));
                    let b = target.snapper.sheet_to_page(target.sheet);
                    [a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1)]
                });
                let right = here.is_some_and(|h| {
                    2 * (i128::from(original.0) - i128::from(h[0])) > i128::from(h[2]) - i128::from(h[0])
                });
                let x = if right {
                    let k = grid.index(area[0]);
                    if grid.coord(k) < area[0] {
                        grid.coord(k + 1)
                    } else {
                        grid.coord(k)
                    }
                } else {
                    let k = grid.index(area[2]);
                    if grid.coord(k) > area[2] {
                        grid.coord(k - 1)
                    } else {
                        grid.coord(k)
                    }
                };
                (x, grid.coord(grid.index(original.1)))
            }
        };
        self.commit_from_host(&ContinueIp {
            ip: Id::from_uuid(function),
            page: Id::from_uuid(target.tables.page),
            pos: Some(pt2(pos)),
        })
    }

    /// `ip.arrange_selected {by?, chain_order?}` (Edit ▸ Arrange interruption points): the selected interruption points
    /// of the page (at least two) sorted by the natural order of their names (`by: name`, the default) or of their
    /// derived potential names, then their names (`by: potential`; one without a potential last), ties by position (y, x), then ID,
    /// committed as `ip.arrange {ips, set_sort: chain_order}`.
    pub(crate) fn act_ip_arrange(&mut self, p: &Map<String, Value>) -> Outcome {
        let by_potential = match string_param(p, "by") {
            Ok(None | Some("name")) => false,
            Ok(Some("potential")) => true,
            Ok(Some(_)) => return failed(key!("error-bad-param"), &["by"]),
            Err(e) => return e,
        };
        let Some(c) = self.canvas() else {
            return Outcome::refused(key!("reason-no-page"));
        };
        let tables = Arc::clone(&c.page().tables);
        let ips = selected_ips(self, &tables);
        if ips.len() < 2 {
            return Outcome::refused(key!("reason-select-ips"));
        }
        let mut keyed: Vec<ArrangeKey> = ips
            .iter()
            .filter_map(|r| {
                let f = r.functions.first()?;
                let name = r.ip.as_ref()?.name.clone();
                let potential = if by_potential {
                    let own = tables.cps.iter().find(|c| c.rep == r.id);
                    own.and_then(|c| c.potential.as_ref().map(|p| p.name.clone()))
                } else {
                    None
                };
                Some((potential, name, *f, (r.pos.1, r.pos.0)))
            })
            .collect();
        keyed.sort_by(|a, b| {
            let pot = match (&a.0, &b.0) {
                (Some(x), Some(y)) => natural_cmp(x, y),
                (Some(_), None) => Ordering::Less,
                (None, Some(_)) => Ordering::Greater,
                (None, None) => Ordering::Equal,
            };
            pot.then_with(|| natural_cmp(&a.1, &b.1))
                // Ties by the current position (y, x), then by ID (no UUID-keyed order first).
                .then_with(|| a.3.cmp(&b.3))
                .then_with(|| a.2.cmp(&b.2))
        });
        self.commit_from_host(&ArrangeIps {
            ips: keyed.iter().map(|k| Id::from_uuid(k.2)).collect(),
            set_sort: flag(p, "chain_order"),
        })
    }

    // -----------------------------------------------------------------------------------------------------------
    // The black box tool

    /// `tool.black_box` (B): without parameters the picker on the black-box rows; on a bus-topology page where a
    /// station or a bus device of the project is not drawn yet, first the choice of Put a station on this page (the tool must not
    /// keep taking the station placed last); with `place.pick`'s parameters the black box tool is
    /// armed at once (a row that is no black box is refused).
    pub(crate) fn act_tool_black_box(&mut self, p: &Map<String, Value>) -> Outcome {
        if !p.contains_key("symbol") && !p.contains_key("part") {
            if self.mode == crate::shell::Mode::Gui && !self.stations_off_page(None).is_empty() {
                return self.ask_put_station(None);
            }
            return self.act_open_picker(PickerMode::BlackBox);
        }
        self.tools.black_box_pick = true;
        let out = self.act_place_pick(p);
        self.tools.black_box_pick = false;
        out
    }

    /// The one selected black box, its box and the grid cursor's page point.
    fn box_and_cursor(&self) -> Result<(TableRep, ew_api::output::TableBox, (i64, i64)), Outcome> {
        let c = self.canvas().ok_or(Outcome::refused(key!("reason-no-page")))?;
        let (rep, b) = self.selected_box().map_err(Outcome::refused)?;
        let cursor = c.cursor().ok_or(Outcome::refused(key!("reason-no-cursor")))?;
        Ok((rep, b, c.page().snapper.snap_grid(cursor).page_nm))
    }

    /// `box.grip {grip}`: the keyboard form of a grip drag: grip `grip` of the one selected black box goes to the grid
    /// cursor, committed as `box.reshape` without `cps` (the CPs re-projected).
    pub(crate) fn act_box_grip(&mut self, p: &Map<String, Value>) -> Outcome {
        let Some(grip) = p
            .get("grip")
            .and_then(Value::as_u64)
            .and_then(|g| usize::try_from(g).ok())
        else {
            return failed(key!("error-missing-param"), &["grip"]);
        };
        let (rep, b, to) = or_return!(self.box_and_cursor());
        match reshape_by_grip(&b.outline, grip, to) {
            Ok(outline) => {
                if outline == b.outline {
                    return Outcome::Done;
                }
                let cmd = reshape_command(&rep, &outline, None);
                self.commit_from_host(cmd.as_ref())
            }
            Err(reason_key) => Outcome::Refused {
                reason: reason_key.into(),
            },
        }
    }

    /// `box.centre_pins` (a black box's right-click, Centre the pins): the pins of each side of the one selected
    /// black box centred on it as a group, its size kept, committed as `box.reshape` with `centre`. A box stored with a
    /// pin on its corner is put right without a resize.
    pub(crate) fn act_box_centre_pins(&mut self) -> Outcome {
        if self.canvas().is_none() {
            return Outcome::refused(key!("reason-no-page"));
        }
        let (rep, b) = match self.selected_box() {
            Ok(one) => one,
            Err(reason) => return Outcome::refused(reason),
        };
        let cmd = reshape_command(&rep, &b.outline, None);
        // A command that cannot be written with `centre` is refused, never committed without it.
        match cmd.parse::<ReshapeBox>() {
            Ok(Some(reshape)) => match ew_api::AnyCommand::of(&ReshapeBox {
                centre: true,
                ..reshape
            }) {
                Ok(centred) => self.commit_from_host(&centred),
                Err(e) => crate::shell::tools::command_failed(&e, &cmd.params),
            },
            Ok(None) => self.commit_from_host(cmd.as_ref()),
            Err(e) => crate::shell::tools::command_failed(&e, &cmd.params),
        }
    }

    /// The grips of a selected black box and the handles of a selected connection's line: while Select is idle
    /// and exactly one black box or one connection is selected, the overlay shows the box's grips and CPs, or a
    /// handle on every segment and bend of the wire (where a drag edits its route); with terminals selected, the clamp
    /// letter at each of their ends; once that no longer holds, a grips overlay the host set is cleared (the end of
    /// every dispatch).
    pub(in crate::shell) fn sync_box_grips(&mut self) {
        let idle = self.tools.tool.name() == "select" && self.tools.tool.state() == "idle";
        let pointer = self.canvas().and_then(CanvasModel::pointer);
        // The keyboard's handle belongs to the wire selected with Select at rest.
        if self.wire_handles().map(|(c, _)| c) != self.tools.handle.map(|(c, _)| c) {
            self.tools.handle = None;
        }
        let focus = self.tools.handle.map(|(_, k)| k);
        let want = if idle {
            self.with_tool(|_, cx| {
                selected_black_box(cx)
                    .map(|r| black_box::grips_overlay(cx, r, pointer))
                    .or_else(|| {
                        crate::tools::route_edit::selected_connection(cx)
                            .map(|c| crate::tools::route_edit::handles_overlay(cx, c, pointer, focus))
                    })
                    .or_else(|| crate::tools::block_grips(cx))
                    .or_else(|| crate::tools::label_grip(cx))
                    .or_else(|| crate::tools::terminal_clamps(cx))
                    .filter(|o| !o.items.is_empty())
            })
            .flatten()
        } else {
            None
        };
        match want {
            Some(o) => {
                if self.tools.overlay.items.is_empty()
                    || self.tools.grips.as_ref() == Some(&self.tools.overlay)
                {
                    self.tools.overlay = o.clone();
                    self.tools.grips = Some(o);
                }
            }
            None => {
                if let Some(g) = self.tools.grips.take()
                    && self.tools.overlay == g
                {
                    self.tools.overlay = crate::tools::Overlay::default();
                }
            }
        }
    }
}

/// The EW-CORE-052 notice of the IP tool for the point `name` whose existing source is on page `folio`: the way out
/// names `key`, the first binding of `tool.ip_direction` (the user may rebind it), or the action by its title when it
/// has none.
fn second_source_text(name: &str, folio: &str, key: &str) -> String {
    if key.is_empty() {
        let title = crate::actions::find("tool.ip_direction").map_or("tool.ip_direction", |m| {
            strings::text(Key::run_time(&m.label_key()))
        });
        strings::format(key!("notice-ip-second-source-unbound"), &[name, folio, title])
    } else {
        strings::format(key!("notice-ip-second-source"), &[name, folio, key])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The EW-CORE-052 notice names the key the user has for `tool.ip_direction`, or the action by its
    /// title when it has none.
    #[test]
    fn the_second_source_notice_names_the_key_or_the_title() {
        assert_eq!(
            second_source_text("0V", "101", "D"),
            "Not placed: 0V already has a source on page 101; press D for a target, or mark one source as the star"
        );
        assert_eq!(
            second_source_text("0V", "101", ""),
            "Not placed: 0V already has a source on page 101; use Interruption point direction for a target, or mark \
             one source as the star"
        );
    }
}
