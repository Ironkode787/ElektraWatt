// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The window's entries of the fluid commands (doc 11): a valve terminal's overview, its valves, slots,
//! solenoids, plugs and multi-pin terminal drawn, a cell filled, a line's medium set. Each handler builds one declared
//! command from the selection it is aimed at and commits it as one undo step, saying what it did in words.
//!
//! Not here: the fluid forms (New medium…, the fluid settings) are in `shell/creation.rs`; a valve
//! terminal's rack in the station view in `shell/plc/station.rs`.

use ew_api::commands::{
    Command as _, DrawSlots, FixCommand, ScrewIn, SetPositions, SetValveOccupancy, TurnRound,
};
use ew_api::output::{Id, Uuid};
use ew_api::symbols::MlText;
use serde_json::{Map, Value, json};

use super::State;
use crate::key;
use crate::shell::copies::{draw_valves_params, valve_copies};
use crate::shell::creation::{DRAW_PLUG, DRAW_SENSOR, DRAW_SOLENOID, VALVE_TERMINAL};
use crate::shell::forms::{Spec, text_param};
use crate::shell::whole::{Area, run_handler};
use crate::shell::{Dialog, Mode, Outcome, failed};
use crate::strings;
use crate::strings::Key;
use crate::tools::PartChoice;
use ew_api::AnyCommand;
use ew_api::commands::DefineMedium;
use ew_api::commands::FixAll;

impl Area<State> {
    /// `fluid.generate_overview {station}` (FR-FLU-033, doc 11 §5.5): `valve_terminal.generate_overview` of a valve
    /// terminal as a card in the Preview tab (`Session::overview_params`: the band of the page's frame, the starter
    /// overview module for the members not drawn yet), whose changes list each page's members, the pages it creates
    /// and a page it empties; the derived changes show the tags a new page break changes. Apply commits it as one
    /// undo step.
    pub(crate) fn act_fluid_generate_overview(&mut self, p: &Map<String, Value>) -> Outcome {
        let station = if p.contains_key("station") {
            or_return!(self.record_param(p, "station"))
        } else {
            match self.selected_valve_terminal() {
                Ok(s) => s,
                Err(reason) => return Outcome::refused(reason),
            }
        };
        let Some(mut command) = self.project_session().and_then(|s| s.overview_params(station)) else {
            return Outcome::refused(key!("reason-overview-no-page"));
        };
        // A new overview page names the terminal it shows.
        if let Some(tag) = self.project_session().and_then(|s| s.device_tag(station)) {
            command.title = MlText::neutral(&strings::format(key!("overview-page-title"), &[&tag]));
        }
        self.preview_bulk(&command)
    }

    /// The valve terminal the selection is (one device whose `fluid_menu` says so); else the reason in words: select
    /// one, or the selected device is none.
    pub(crate) fn selected_valve_terminal(&self) -> Result<Uuid, Key<'static>> {
        let session = self.project_session().ok_or(key!("reason-no-project"))?;
        let selected = self.selected_devices();
        let [device] = selected.as_slice() else {
            return Err(key!("reason-overview-select"));
        };
        let device = *device;
        if session.fluid_menu(device).terminal {
            Ok(device)
        } else {
            Err(key!("reason-overview-not-terminal"))
        }
    }

    /// `fluid.valve_add {module, position}` (doc 11 §7): a valve terminal's Add valve at position
    /// n: one `valve.set_occupancy` with the part and variant of its other valves, else the libraries' valve for its positions
    /// (embedded with it), then the new valve's symbol on the pointer when the page shown takes it, so that a click
    /// places it; a toast names the valve and its position, and asks for the click only where the valve is not drawn in
    /// its cell.
    pub(crate) fn act_fluid_valve_add(&mut self, p: &Map<String, Value>) -> Outcome {
        let module = or_return!(self.record_param(p, "module"));
        let Some(position) = p.get("position").and_then(Value::as_u64) else {
            return failed(key!("error-missing-param"), &["position"]);
        };
        let session = &or_return!(crate::shell::gated(&self.project)).session;
        let Some(part) = session.fluid_menu(module).valve_part else {
            return Outcome::refused(key!("reason-valve-no-part"));
        };
        // The position is the script's or the menu's parameter: the engine reads it and refuses one past its range.
        let mut params = json!({
            "module": module.to_string(), "position": position,
            "occupancy": { "valve": { "state": "used", "part": part.copy.to_string() } },
        });
        if let Some(variant) = &part.variant {
            params["occupancy"]["valve"]["part_variant"] = json!(variant);
        }
        let copies = valve_copies(session, module, part.copy.as_uuid());
        if !copies.is_empty() {
            params["copies"] = Value::Array(copies);
        }
        let out = self.run_logged(&AnyCommand::named::<SetValveOccupancy>(params));
        if out != Outcome::Done {
            return out;
        }
        let Some(session) = self.project_session() else {
            return out;
        };
        let valve = session.valve_at(module, position);
        let tag = valve.and_then(|v| session.device_tag(v)).unwrap_or_default();
        let module_tag = session.device_tag(module).unwrap_or_default();
        // On a terminal drawn as its positions the valve stands in its cell already: nothing goes on the pointer. One
        // whose own symbol stands on another grid than the page does not.
        let seated = valve.is_some_and(|v| session.valve_in_cell(v));
        let said = if seated {
            key!("toast-valve-seated")
        } else {
            key!("toast-valve-added")
        };
        self.notify(
            strings::format(said, &[&tag, &position.to_string(), &module_tag]),
            true,
        );
        if let Some(valve) = valve.filter(|_| self.canvas().is_some() && !seated) {
            let mut pick = Map::new();
            pick.insert("function".into(), Value::String(valve.to_string()));
            let _ = run_handler!(self, "place.pick", &pick);
        }
        Outcome::Done
    }

    /// `fluid.go_output {channel?}`: a terminal valve's Go to output: the PLC list shown with the channel
    /// that drives the solenoid marked; refused in words while no output drives it.
    pub(crate) fn act_fluid_go_output(&mut self, p: &Map<String, Value>) -> Outcome {
        if p.get("channel").is_none_or(Value::is_null) {
            return Outcome::refused(key!("reason-solenoid-no-output"));
        }
        let channel = or_return!(self.record_param(p, "channel"));
        let shown = self.dispatch("navigator.show", &json!({ "kind": "plc" }));
        if shown != Outcome::Done {
            return shown;
        }
        self.dispatch(
            "navigator.select",
            &json!({ "kind": "plc", "keys": [format!("channel:{channel}")] }),
        )
    }

    /// `fluid.draw_slots {rep}`: Draw as slots on a valve terminal drawn before as a free box: the preview
    /// of `valve_terminal.draw_slots`, committed from it as one undo step.
    pub(crate) fn act_fluid_draw_slots(&mut self, p: &Map<String, Value>) -> Outcome {
        let rep = or_return!(self.record_param(p, "rep"));
        let mut command = DrawSlots {
            rep: Id::from_uuid(rep),
            copies: Vec::new(),
        };
        // Its valves and its supply drawn on no page are drawn in it, with their symbols.
        if let (Some(session), Some(c)) = (self.project_session(), self.canvas()) {
            let tables = &c.page().tables;
            let terminal = tables.reps.iter().find(|r| r.id == rep).and_then(|r| r.device);
            command.copies = session.cell_copies(terminal, &[], Some(tables.page));
        }
        self.preview_bulk(&command)
    }

    /// `fluid.draw_valves {terminal}`: Draw its valves in the terminal: `valve_terminal.draw_valves` with the
    /// symbols it needs, one undo step: the valves put on its positions without a symbol stand in its cells, and its
    /// supply ports 1, 3 and 5 at its left end; a toast says so.
    pub(crate) fn act_fluid_draw_valves(&mut self, p: &Map<String, Value>) -> Outcome {
        let terminal = or_return!(self.record_param(p, "terminal"));
        let session = &or_return!(crate::shell::gated(&self.project)).session;
        let tag = session.device_tag(terminal).unwrap_or_default();
        let command = draw_valves_params(session, terminal);
        let out = self.run_logged(&command);
        if out == Outcome::Done {
            self.notify(
                strings::format(key!("toast-terminal-valves-drawn"), &[&tag]),
                true,
            );
        }
        out
    }

    /// `fluid.cell_fill {terminal, module, position, part?}`: Fill position n… or Replace… on a cell of a valve
    /// terminal drawn as its positions on the page shown: with `part`, the position takes that valve
    /// ([`Self::fill_cell`]); without, the device browser opens narrowed to valves for a terminal, and its choice does
    /// it. Refused in words when the terminal is not drawn as its positions on the page shown.
    pub(crate) fn act_fluid_cell_fill(&mut self, p: &Map<String, Value>) -> Outcome {
        let terminal = or_return!(self.record_param(p, "terminal"));
        let module = or_return!(self.record_param(p, "module"));
        let Some(position) = p.get("position").and_then(Value::as_u64) else {
            return failed(key!("error-missing-param"), &["position"]);
        };
        let shown = self.canvas().is_some_and(|c| {
            (c.page().tables.reps.iter())
                .filter(|r| r.device == Some(terminal))
                .filter_map(|r| r.black_box.as_ref())
                .flat_map(|b| b.cells.iter())
                .any(|c| c.module == module && u64::from(c.position) == position)
        });
        let (true, Ok(position)) = (shown, u32::try_from(position)) else {
            return Outcome::refused(key!("reason-cell-not-shown"));
        };
        let fill = crate::tools::CellFill {
            terminal,
            module,
            position,
        };
        if p.contains_key("part") {
            let part = or_return!(self.record_param(p, "part"));
            let choice = self.catalogue().and_then(|cat| {
                let row = cat.parts.iter().find(|r| r.copy == part)?;
                Some(PartChoice::of(row))
            });
            let Some(choice) = choice else {
                return failed(key!("error-bad-param"), &["part"]);
            };
            return self.fill_cell(fill, &choice);
        }
        let out = run_handler!(self, "tool.place_part", &Map::new());
        if out == Outcome::Done
            && let Some(picker) = &mut self.tools.picker
        {
            picker.cell = Some(fill);
            picker.refilter();
        }
        out
    }

    /// Where position `position` of `module` holds a valve of the part `copy` in another variant than `variant` (`None`:
    /// the part's own), changes the variant alone, by the edit the Variant row of Properties makes
    /// (`valve.set_positions` without a variant keeps the valve's); `None` where the position holds no such valve.
    pub(in crate::shell) fn revariant_valve(
        &mut self,
        module: Uuid,
        position: u32,
        copy: Uuid,
        variant: Option<&str>,
    ) -> Option<Outcome> {
        let session = self.project_session()?;
        let valve = session.valve_at(module, u64::from(position))?;
        let other = (session.query().devices().get(Id::from_uuid(valve)))
            .and_then(|d| d.own_part())
            .is_some_and(|u| {
                u.part.copy.as_uuid() == copy
                    && u.part.variant.as_ref().map(ew_api::symbols::Ident::as_str) != variant
            });
        if !other {
            return None;
        }
        let edit = session.layout_edit(&ew_api::output::LayoutEdit {
            kind: "device".to_owned(),
            target: valve,
            others: Vec::new(),
            row: "derived.variant".to_owned(),
            text: variant.unwrap_or_default().to_owned(),
        });
        Some(match edit {
            Ok(cmd) => self.run_logged(&cmd),
            Err(e) => Outcome::Failed {
                message: crate::shell::tools::layout_edit_words(&e),
            },
        })
    }

    /// Puts a valve of the part and variant `choice` on the position `fill` names, as the terminal's positions table
    /// fills one: one `valve.set_positions` row, one undo step. A valve made there is named and seated in its cell as
    /// every valve of a terminal is (N-FL-2: `-2K1-Q3`); a blanking plate there goes; a valve of another part takes the
    /// part in place (its tag and tubes stay), one of that part with another variant has its variant changed alone, by
    /// the edit the Variant row of Properties makes. Its notice says what the position held and holds.
    pub(in crate::shell) fn fill_cell(
        &mut self,
        fill: crate::tools::CellFill,
        choice: &PartChoice,
    ) -> Outcome {
        self.tools.picker = None;
        if let Some(out) = self.revariant_valve(fill.module, fill.position, choice.copy(), choice.variant()) {
            return out;
        }
        let Some(session) = self.project_session() else {
            return Outcome::refused(key!("reason-no-project"));
        };
        let copies = valve_copies(session, fill.module, choice.copy());
        let mut params = json!({
            "terminal": fill.terminal.to_string(),
            "rows": [{
                "module": fill.module.to_string(),
                "position": fill.position,
                "holds": { "valve": choice.target(json!({ "state": "used" })) },
            }],
        });
        if !copies.is_empty() {
            params["copies"] = Value::Array(copies);
        }
        let out = self.run_logged(&AnyCommand::named::<SetPositions>(params));
        if out == Outcome::Done && !self.tools.commit_notices.is_empty() {
            let said: Vec<String> = self
                .tools
                .commit_notices
                .iter()
                .map(|n| strings::sentence(n))
                .collect();
            self.notify(said.join(" "), true);
        }
        out
    }

    /// `fluid.draw_solenoid {function, page?}`: a valve's Draw solenoid 14 on this page… or on an
    /// electrical page…: on the electrical page `page` names or the one in front, else the window asks which
    /// ([`Self::electrical_page_for`]), the solenoid's coil symbol on the pointer, so that a click places it as that
    /// solenoid of the valve; a toast says which and where. Refused in words without an electrical page (headless).
    pub(crate) fn act_fluid_draw_solenoid(&mut self, p: &Map<String, Value>) -> Outcome {
        let function = or_return!(self.record_param(p, "function"));
        let session = &or_return!(crate::shell::gated(&self.project)).session;
        let Some((tag, name, _)) = session.solenoid_of(function) else {
            return Outcome::refused(key!("reason-not-solenoid"));
        };
        let what = strings::format(key!("props-solenoid-of"), &[&name, &tag]);
        let out = self.arm_on_electrical_page(
            p,
            &DRAW_SOLENOID,
            (function.to_string(), function),
            what,
            key!("reason-no-electrical-page"),
        );
        if out != Outcome::Done || self.tool().name() != "place" {
            return out;
        }
        let folio = self.current_folio().unwrap_or_default().to_owned();
        self.notify(
            strings::format(key!("toast-solenoid-draw"), &[&name, &tag, &folio]),
            false,
        );
        Outcome::Done
    }

    /// `fluid.draw_plug {terminal?, page?}`: a multipin valve terminal's Draw the plug on an electrical page…,
    /// from any page, as a valve's Draw solenoid: the plug's box on the pointer on the electrical page `page` names or
    /// the one in front, else the window asks which, so that a click places it; a toast says whose and where. Without
    /// `terminal`, of the selected multipin terminal. Refused in words for another device or without an electrical page
    /// (headless).
    pub(crate) fn act_fluid_draw_plug(&mut self, p: &Map<String, Value>) -> Outcome {
        let terminal = if p.contains_key("terminal") {
            or_return!(self.record_param(p, "terminal"))
        } else {
            match self.selected_multipin_terminal() {
                Ok(t) => t,
                Err(reason) => return Outcome::refused(reason),
            }
        };
        let Some(plug) = self.project_session().and_then(|s| s.terminal_plug(terminal)) else {
            return Outcome::refused(key!("reason-not-multipin"));
        };
        let what = strings::format(key!("draw-plug-of"), &[&plug.tag]);
        let out = self.arm_on_electrical_page(
            p,
            &DRAW_PLUG,
            (terminal.to_string(), plug.function),
            what,
            key!("reason-no-electrical-page-plug"),
        );
        if out != Outcome::Done || self.tool().name() != "black_box" {
            return out;
        }
        let folio = self.current_folio().unwrap_or_default().to_owned();
        self.notify(
            strings::format(key!("toast-plug-draw"), &[&plug.tag, &folio]),
            false,
        );
        Outcome::Done
    }

    /// `fluid.plug_ports {valve?, port?, spare?}` (Fluid ▸ Plug ports, a valve's Plug port 2 and Set as spare): the open
    /// working ports of `valve`, else of the selected valves, closed in one step, each with the plug that fits (doc 11
    /// §8.4 rule 7); `port` names one of them; `spare` also sets the valves spare. A toast says what was closed with
    /// what.
    pub(crate) fn act_fluid_plug_ports(&mut self, p: &Map<String, Value>) -> Outcome {
        let valves = if p.get("valve").is_none_or(Value::is_null) {
            self.selected_devices()
        } else {
            vec![or_return!(self.record_param(p, "valve"))]
        };
        let port = or_return!(text_param(p, "port"));
        let spare = p.get("spare").and_then(Value::as_bool).unwrap_or_default();
        let session = &or_return!(crate::shell::gated(&self.project)).session;
        let (mut fixes, mut ports) = (Vec::new(), Vec::new());
        for id in valves {
            let menu = session.fluid_menu(id);
            if spare
                && let Some((module, position, state)) = &menu.own
                && !["spare", "blank"].contains(&state.as_str())
            {
                fixes.push(FixCommand {
                    cmd: SetValveOccupancy::NAME.to_owned(),
                    params: json!({ "module": module.to_string(), "position": position,
                        "occupancy": { "valve": { "state": "spare" } } }),
                });
            }
            ports.extend(
                (menu.open_ports.iter())
                    .filter(|(.., name)| port.is_empty() || port == *name)
                    .map(|(f, idx, _)| (*f, *idx)),
            );
        }
        if fixes.is_empty() && ports.is_empty() {
            return failed(key!("reason-plug-ports-select"), &[]);
        }
        let closes = session.close_ports(&ports);
        fixes.extend(closes.iter().map(ew_api::plugs::as_fix));
        let out = self.run_commit(&FixAll { fixes });
        if out == Outcome::Done {
            self.notify_closed(&closes);
        }
        out
    }

    /// Whether a selected valve has an open working port; else why not, in words.
    pub(crate) fn selected_open_ports(&self) -> Result<(), Key<'static>> {
        let session = self.project_session().ok_or(key!("reason-no-project"))?;
        (self.selected_devices().into_iter())
            .any(|id| !session.fluid_menu(id).open_ports.is_empty())
            .then_some(())
            .ok_or(key!("reason-plug-ports-select"))
    }

    /// The tubes of the selection that Screw it in applies to (doc 11 §2.8 rule 13).
    pub(crate) fn selected_to_screw_in(&self) -> Vec<Uuid> {
        let Some(session) = self.project_session() else {
            return Vec::new();
        };
        let picked = self.tools.selection.items.iter().map(|e| e.0);
        picked.filter(|l| session.screws_in(*l)).collect()
    }

    /// Screw it in, where a selected tube can be: in the menu of a tube and in the head of its Properties.
    pub fn screw_in_link(&self) -> Option<crate::actions::ActionItem> {
        (!self.selected_to_screw_in().is_empty()).then(|| self.menu_item("fluid.screw_in"))?
    }

    /// `fluid.screw_in` (Screw it in, doc 11 §2.8 rule 13): the selected tubes with one end that goes into the port at
    /// the other become joints, in one undo step.
    pub(crate) fn act_fluid_screw_in(&mut self) -> Outcome {
        let lines = self.selected_to_screw_in();
        let [first, ..] = lines[..] else {
            return failed(key!("reason-screw-in-select"), &[]);
        };
        let n = lines.len();
        let out = self.run_commit(&ScrewIn {
            lines: lines.into_iter().map(Id::from_uuid).collect(),
        });
        if out == Outcome::Done {
            let said = self.project_session().and_then(|s| s.joint_said(first));
            let text = match said.filter(|_| n == 1) {
                Some(said) => strings::render(&said),
                None => strings::format(key!("toast-screwed-in"), &[&n.to_string()]),
            };
            let text = self.with_notices(text);
            self.notify(text, true);
        }
        out
    }

    /// The sentence `text` of what an action did with what its command said beside it (a fitting taken off).
    fn with_notices(&self, text: String) -> String {
        match ew_l10n::listed(&self.tools.commit_notices) {
            said if said.is_empty() => text,
            said => format!("{text} {}", strings::sentence(&said)),
        }
    }

    /// The symbol Turn it round applies to: the one selected, or the selected device's, where it draws its two ports.
    pub(crate) fn selected_to_turn_round(&self) -> Option<Uuid> {
        let [one] = self.tools.selection.items.as_slice() else {
            return None;
        };
        self.project_session()?.turns_round(one.0)
    }

    /// `fluid.turn_round` (Turn it round, doc 11 §2.8 rule 15): the selected device turned half round on its place, the
    /// line at each port going over to the other; one undo step.
    pub(crate) fn act_fluid_turn_round(&mut self) -> Outcome {
        let Some(rep) = self.selected_to_turn_round() else {
            return failed(key!("reason-turn-round-select"), &[]);
        };
        let out = self.run_commit(&TurnRound {
            rep: Id::from_uuid(rep),
        });
        if out == Outcome::Done {
            let tag = self.selected_devices().first().copied();
            let tag = tag
                .and_then(|d| self.project_session()?.device_tag(d))
                .unwrap_or_default();
            let text = strings::format(key!("toast-turned-round"), &[&tag]);
            let text = self.with_notices(text);
            self.notify(text, true);
        }
        out
    }

    /// The multipin valve terminal the selection is; else the reason in words: select one, or the selected device is
    /// none.
    pub(crate) fn selected_multipin_terminal(&self) -> Result<Uuid, Key<'static>> {
        let session = self.project_session().ok_or(key!("reason-no-project"))?;
        let selected = self.selected_devices();
        let [device] = selected.as_slice() else {
            return Err(key!("reason-plug-select"));
        };
        let device = *device;
        match session.terminal_kind(device) {
            Some(ew_api::output::TerminalKind::Multipin) => Ok(device),
            _ => Err(key!("reason-not-multipin")),
        }
    }

    /// `fluid.draw_terminal {terminal}`: a valve terminal made as a station (its valves in its rack) drawn on a
    /// fluid page: the fluid page shown, else the nearest one, else one made there and then ([`Self::fluid_page_here`]),
    /// with its box of positions on the pointer, its valves in their cells, so that a click places it; a toast says which
    /// and where. A failure is said in words, also from a button that bypasses the bar's greying (the station's
    /// To do and the Valve terminal dialog's Create did nothing and said nothing).
    pub(crate) fn act_fluid_draw_terminal(&mut self, p: &Map<String, Value>) -> Outcome {
        let terminal = or_return!(self.record_param(p, "terminal"));
        let session = &or_return!(crate::shell::gated(&self.project)).session;
        if session.terminal_kind(terminal).is_none() {
            return failed(key!("reason-not-valve-terminal"), &[]);
        }
        // Its box drawn elsewhere (a schematic page) is drawn again; a terminal made in the New station dialog has no
        // main function yet, and one put on a bus page first has its bus port as that: a new box is drawn then.
        let main = session
            .main_function(terminal)
            .map(|(f, _)| f)
            .filter(|f| session.is_black_box_function(*f));
        let tag = session.device_tag(terminal).unwrap_or_default();
        let out = match self.fluid_page_here() {
            Outcome::Done => match main {
                Some(main) => {
                    let mut pick = Map::new();
                    pick.insert("function".into(), Value::String(main.to_string()));
                    run_handler!(self, "place.pick", &pick)
                }
                None => self.arm_terminal_box(terminal),
            },
            other => other,
        };
        match out {
            Outcome::Done => {}
            Outcome::Refused { reason: reason_key } => {
                return Outcome::Failed {
                    message: strings::render(&reason_key),
                };
            }
            failure @ Outcome::Failed { .. } => return failure,
        }
        let folio = self.current_folio().unwrap_or_default().to_owned();
        self.notify(
            strings::format(key!("toast-terminal-draw"), &[&tag, &folio]),
            false,
        );
        Outcome::Done
    }

    /// `fluid.valve_terminal {terminal?}` (Fluid ▸ Valve terminal…): on a fluid page a valve terminal of the project
    /// that is drawn on no fluid page yet (made as a station first) comes first: the form offers "Draw -104A1 here" for
    /// each, then "A new terminal…". `terminal` a terminal draws it here (`fluid.draw_terminal`); `new`, or no such
    /// terminal, opens the device browser at the valve terminals. From another page it works on the nearest fluid page,
    /// else on one made then ([`Self::fluid_page_here`]).
    pub(crate) fn act_fluid_valve_terminal(&mut self, p: &Map<String, Value>) -> Outcome {
        let terminal = match text_param(p, "terminal") {
            Ok(t) => t,
            Err(e) => return e,
        };
        let here = self.fluid_page_here();
        if here != Outcome::Done {
            return here;
        }
        let undrawn = self
            .project_session()
            .map(ew_api::Session::undrawn_fluid_terminals)
            .unwrap_or_default();
        if terminal.is_empty() && !undrawn.is_empty() && self.mode == Mode::Gui {
            let out = self.form_missing(&VALVE_TERMINAL, p, "terminal");
            if let Some(Dialog::Form(form)) = &mut self.dialog
                && form.action == VALVE_TERMINAL.action
                && let Some(f) = form.fields.iter_mut().find(|f| f.name == "terminal")
            {
                f.options = undrawn
                    .iter()
                    .map(|(id, tag)| {
                        (
                            id.to_string(),
                            strings::format(key!("valve-terminal-draw-here"), &[tag]),
                        )
                    })
                    .chain([(
                        "new".to_owned(),
                        strings::text(key!("valve-terminal-new")).to_owned(),
                    )])
                    .collect();
                f.value = undrawn[0].0.to_string();
            }
            return out;
        }
        // The form, if open, gives way to what was chosen.
        let _ = self.form_done(VALVE_TERMINAL.action, Outcome::Done);
        if terminal.is_empty() || terminal == "new" {
            return self.act_discipline_picker(crate::tools::PickerMode::Parts, "ValveTerminalNode");
        }
        self.dispatch("fluid.draw_terminal", &json!({ "terminal": terminal }))
    }

    /// `fluid.use_part {part}` (Use it now on the toast of a new pneumatic part's Save, doc 07 §5.14 rule 12): Parts
    /// closes as Back closes it, and part `part` (its item ID, as the toast names it, so another maker's part of the
    /// same number is never taken; else its number) is placed as the Fluid tab's Place buttons place a part, on the
    /// fluid page shown, else the nearest, else a new one: a tube as the Tube tool's tube, any other on the pointer as
    /// the device browser gives it (a valve terminal with its Positions field).
    pub(crate) fn act_fluid_use_part(&mut self, p: &Map<String, Value>) -> Outcome {
        let part = match text_param(p, "part") {
            Ok(t) if !t.is_empty() => t,
            Ok(_) => return failed(key!("error-missing-param"), &["part"]),
            Err(e) => return e,
        };
        let found = (self.project_session().map(ew_api::Session::query)).and_then(|q| {
            let by_item = (q.parts().iter()).find(|(_, c)| c.item_id.as_uuid().to_string() == part);
            (by_item.or_else(|| (q.parts().iter()).find(|(_, c)| c.item.part_number.as_str() == part))).map(
                |(_, c)| {
                    use ew_api::part_fields::{Pieces, PneuKind, pneumatic_kind};
                    let tube = pneumatic_kind(&c.item, &Pieces::default()) == Some(PneuKind::Tube);
                    (c.id.as_uuid().to_string(), tube)
                },
            )
        });
        let Some((copy, tube)) = found else {
            return failed(key!("error-part-unknown"), &[&part]);
        };
        if self.parts_place.is_some() {
            let out = self.dispatch("parts.back", &json!({}));
            if out != Outcome::Done {
                return out;
            }
        }
        let here = self.fluid_page_here();
        if here != Outcome::Done {
            return here;
        }
        // Either way by its copy's ID, never its number alone.
        if tube {
            self.dispatch("tool.fluid_line", &json!({ "tube": copy }))
        } else {
            self.dispatch("place.pick", &json!({ "part": copy }))
        }
    }

    /// The fluid page a fluid command works on: the page shown when it is one, else the nearest
    /// ([`Self::show_page_of_kind`]), else a new one made there and then, asking nothing, as the station's Put it on a
    /// bus page makes its page; a toast names the page made.
    pub(in crate::shell) fn fluid_page_here(&mut self) -> Outcome {
        if self.page_rows().iter().any(|r| r.kind == ew_api::PageType::Fluid) {
            return self.show_page_of_kind(&ew_api::PageType::Fluid, key!("reason-no-fluid-page-terminal"));
        }
        let folio = self.new_fluid_page();
        if folio.is_empty() {
            return failed(key!("reason-fluid-page-not-made"), &[]);
        }
        let out = self.dispatch("page.goto", &json!({ "folio": folio }));
        if out == Outcome::Done {
            self.sync_tool_context();
            self.notify(strings::format(key!("toast-fluid-page-made"), &[&folio]), false);
        }
        out
    }

    /// Makes a fluid page with the next free folio, asking nothing; its folio, empty when it could not be made.
    pub(in crate::shell) fn new_fluid_page(&mut self) -> String {
        let folio = self.free_folio("fluid");
        let title = strings::text(key!("fluid-page-title"));
        let made = self.dispatch(
            "page.new",
            &json!({ "folio": folio, "type": "fluid", "title": title }),
        );
        if made == Outcome::Done {
            folio
        } else {
            String::new()
        }
    }

    /// [`Self::electrical_page_for`] with the form `spec` for `target` (a solenoid's coil, a multipin terminal or
    /// cylinder sensors, as the form's parameter names them: what it names in `what`), then `function` (the coil itself,
    /// the terminal's plug, the first sensor's electrical function) on the pointer there; `Done` with no tool armed while
    /// the window asks which page.
    pub(super) fn arm_on_electrical_page(
        &mut self,
        p: &Map<String, Value>,
        spec: &'static Spec,
        (target, function): (String, Uuid),
        what: String,
        none: Key<'static>,
    ) -> Outcome {
        match self.electrical_page_for(spec, p, (target, what), none) {
            Ok(true) => {
                let mut pick = Map::new();
                pick.insert("function".into(), Value::String(function.to_string()));
                run_handler!(self, "place.pick", &pick)
            }
            Ok(false) => Outcome::Done,
            Err(out) => out,
        }
    }

    /// Shows the page shown when it is of kind `kind`, else the nearest such page before it, else after it; refused
    /// with `none` without one.
    fn show_page_of_kind(&mut self, kind: &ew_api::PageType, none: Key<'static>) -> Outcome {
        let of_kind = |i: &usize| self.page_rows().get(*i).is_some_and(|r| r.kind == *kind);
        let here = self.page_index();
        let Some(page) = (here..=here)
            .chain((0..here).rev())
            .chain(here + 1..self.page_count())
            .find(of_kind)
        else {
            return Outcome::refused(none);
        };
        // From a station's view the page is shown in a page tab, also when it is the page the view was opened from.
        if page != here || self.station_tab().is_some() {
            let out = self.walk(page);
            if out != Outcome::Done {
                return out;
            }
            // The page change ends the tool now, not after a tool is armed on the new page.
            self.sync_tool_context();
        }
        Outcome::Done
    }

    /// `fluid.set_medium {line, medium}` (FR-FLU-009): the medium the fluid line's net carries, defined at the line's
    /// end with one `fluid.medium.define`; a toast names the medium and the line.
    pub(crate) fn act_fluid_set_medium(&mut self, p: &Map<String, Value>) -> Outcome {
        let line = or_return!(self.record_param(p, "line"));
        let medium = or_return!(self.record_param(p, "medium"));
        let session = &or_return!(crate::shell::gated(&self.project)).session;
        let Some((function, idx)) = session.line_end_cp(line) else {
            return Outcome::refused(key!("reason-line-no-port"));
        };
        let name = session
            .media()
            .into_iter()
            .find(|(m, _)| *m == medium)
            .map(|(_, n)| n)
            .unwrap_or_default();
        let cmd = DefineMedium {
            function: Id::from_uuid(function),
            idx,
            medium: Some(Id::from_uuid(medium)),
            also: Vec::new(),
        };
        let out = self.run_commit(&cmd);
        if out == Outcome::Done {
            self.notify(strings::format(key!("toast-line-medium"), &[&name]), true);
        }
        out
    }

    /// Brings the electrical page a multipin terminal's plug, a valve's solenoid or a cylinder sensor is drawn on in
    /// front (Draw plug went to page 1 without a word), `spec` the form of the action that asks: the page `page` names
    /// (the folio of a multi-line page, or `new`: a new one); without, the page in front when it is one; else in the
    /// window the form asks which, the electrical pages and New page… (`target`, its parameter's value and its words,
    /// stands in it as what is drawn), the next one after the page in front chosen; headless the nearest one (`none`
    /// without any). `Ok(true)`: that page is in front; `Ok(false)`: the form asks.
    fn electrical_page_for(
        &mut self,
        spec: &'static Spec,
        p: &Map<String, Value>,
        target: (String, String),
        none: Key<'static>,
    ) -> Result<bool, Outcome> {
        let page = text_param(p, "page")?;
        // The form, if open, gives way to what was chosen.
        let _ = self.form_done(spec.action, Outcome::Done);
        let pages: Vec<(usize, String, String)> = self
            .page_rows()
            .iter()
            .enumerate()
            .filter(|(_, r)| r.kind == ew_api::PageType::MultiLine)
            .map(|(i, r)| (i, r.folio.clone(), r.title.clone()))
            .collect();
        let folio = match page.as_str() {
            "new" => {
                let folio = self.free_folio("multi_line");
                let title = strings::text(if spec.action == DRAW_SENSOR.action {
                    key!("draw-page-new-title-sensors")
                } else {
                    key!("draw-page-new-title")
                });
                let made = self.dispatch(
                    "page.new",
                    &json!({ "folio": folio, "type": "multi_line", "title": title }),
                );
                if made != Outcome::Done {
                    return Err(made);
                }
                folio
            }
            "" if pages.iter().any(|(i, _, _)| *i == self.page_index()) => return Ok(true),
            "" if self.mode == Mode::Gui => {
                let here = self.page_index();
                let next = pages.iter().find(|(i, _, _)| *i > here).or(pages.last());
                let mut dialog = spec.dialog(p);
                dialog.ok_key = key!("dialog-draw");
                for f in &mut dialog.fields {
                    if f.name == "page" {
                        f.options = pages
                            .iter()
                            .map(|(_, folio, title)| {
                                let words = strings::format(key!("rack-page-choice"), &[folio, title]);
                                (folio.clone(), words.trim().to_owned())
                            })
                            .chain([(
                                "new".to_owned(),
                                strings::text(key!("rack-draw-new-page")).to_owned(),
                            )])
                            .collect();
                        f.value = next.map_or_else(|| "new".to_owned(), |(_, folio, _)| folio.clone());
                    } else {
                        f.options = vec![(target.0.clone(), target.1.clone())];
                        f.value = target.0.clone();
                    }
                }
                self.open_dialog(Dialog::Form(dialog));
                return Ok(false);
            }
            "" => {
                let out = self.show_page_of_kind(&ew_api::PageType::MultiLine, none);
                return if out == Outcome::Done { Ok(true) } else { Err(out) };
            }
            f if pages.iter().any(|(_, folio, _)| folio == f) => f.to_owned(),
            _ => return Err(failed(key!("error-bad-param"), &["page"])),
        };
        let out = self.dispatch("page.goto", &json!({ "folio": folio }));
        if out != Outcome::Done {
            return Err(out);
        }
        // The page change ends the tool now, not after a tool is armed on the new page.
        self.sync_tool_context();
        Ok(true)
    }
}
