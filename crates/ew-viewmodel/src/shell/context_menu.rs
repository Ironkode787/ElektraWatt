// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The first entries of the canvas context menu (doc 16a §6.13): what fits the thing under the pointer, by
//! what it is. The right-click selected the thing first, so the entries read the selection; each calls an action
//! that exists, with the parameters that aim it at the thing, and an entry that cannot run now carries its reason.
//!
//! - **One wire:** Route, Wire marker, Potential…, Cable… (its cable where it is a core), Print wire
//!   numbers. **Several wires:** Make cable from the selection….
//! - **A junction:** Potential….
//! - **An interruption point:** Mark incoming supply… (Remove the supply mark on a marked point; several points
//!   selected offer it alone, for them all), Go to its partner, Direction: Source and Direction: Target, Continue on page….
//! - **A terminal:** Add terminal (its strip's next free number, of its own kind and part, floating at the pointer),
//!   Choose part…, Edit strip, Potential…. **Several terminals:** Choose part… for them all.
//! - **A symbol of a device:** on a coil Add contact per free contact of its device (each floats its symbol), on a
//!   contact Go to coil; Join device… where another device can take it; Choose part…; Arrange box… on a box of a
//!   part, else Draw a symbol like this one…; Potential… on a symbol of one electrical connection point; then its device's fluid actions (a source's
//!   Medium: entries and New medium…, the medium another fluid device's ports carry, Add valve, Generate overview…, Plug
//!   port).
//!
//! [`crate::command_bar::canvas_menu`] puts them first, then the bar's selection commands and the general ones. What a
//! thing (a device, a configuration project, a PLC channel) offers is built in one place, [`Whole::thing_fits`],
//! wherever a person meets it: on its symbol here, on its navigator row ([`Whole::row_fits`], which adds the row's own
//! Go to, Place here and Properties) and in the palette for the selection's thing ([`Whole::selection_fits`]).

use ew_api::output::{
    Drawable, NavKind, NavNode, NavRole, PageRow, SensorConnection, SensorFacts, TableRep, Uuid,
};
use serde_json::{Value, json};

use super::{Frame, Outcome};
use crate::actions::{self, ActionItem};
use crate::shell::fluid;
use crate::shell::plc;
use crate::shell::properties;
use crate::shell::schematic;
use crate::shell::sensor_menu::{SensorEntry, plug_all, sensor_entries};
use crate::shell::whole::Whole;
use crate::strings;
use crate::strings::Key;
use crate::tools::{EntityKind, selection_kinds};
use crate::{count_key, key};
use ew_api::commands::{ClosePort, Command as _, SetValveOccupancy, Unlock};

/// How far beyond a symbol's body a cross-reference of its own prints (nm): a contact's reference to its coil and an
/// interruption point's to its partner stand beside it.
const LINK_REACH: i64 = 6_000_000;

/// A thing whose entries the menus and the palette offer ([`Whole::thing_fits`]), wherever a person meets it.
enum Thing<'a> {
    /// A device; on the page, with the point under the pointer.
    Device(DeviceThing<'a>, Option<(i64, i64)>),
    /// A PLC configuration project.
    ConfigProject(Uuid),
    /// A PLC channel.
    Channel(Uuid),
}

/// A device as the menu meets it: on the page, the symbol under the pointer; on a navigator's row or selected by its
/// record, the device with its first placement.
struct DeviceThing<'a> {
    device: Uuid,
    /// The function the symbol draws: a coil offers its device's free contacts, a contact its coil.
    function: Option<Uuid>,
    /// The symbol copy Draw a symbol like this one… starts from; none for a device not placed.
    symbol: Option<Uuid>,
    /// The symbol on the page shown, in the page's menu: Go to coil, Join device… and Potential… read it.
    here: Option<&'a TableRep>,
}

impl Whole {
    /// The entries that fit the selection on the page shown (the module documentation); empty for anything else.
    pub(crate) fn menu_fits(&self, at: Option<(i64, i64)>) -> Vec<ActionItem> {
        let Some(c) = self.canvas() else {
            return Vec::new();
        };
        let tables = &c.page().tables;
        let kinds = selection_kinds(&self.tools.selection, tables);
        let mut out = Vec::new();
        if !kinds.is_empty() && kinds.iter().all(|(_, k)| *k == EntityKind::Connection) {
            // A fluid line: its medium, one entry per medium of the project (doc 11 §7), then New medium….
            let fluid = |e: &ew_dl::EntityRef| {
                tables
                    .connections
                    .iter()
                    .any(|c| c.id == e.0 && c.kind == "fluid")
            };
            out.extend(self.screw_in_link());
            if let [(e, _)] = kinds.as_slice()
                && fluid(e)
            {
                let line_kind = tables
                    .connections
                    .iter()
                    .find(|c| c.id == e.0)
                    .and_then(|c| c.line_kind.clone());
                self.lens::<properties::State>()
                    .line_kind_entries(line_kind.as_deref(), &mut out);
                self.medium_entries(e.0, &mut out);
                return out;
            }
            // A bus line: Cable… first, the line's cable and plugs.
            let bus = kinds
                .iter()
                .all(|(e, _)| tables.connections.iter().any(|c| c.id == e.0 && c.kind == "bus"));
            if bus {
                out.extend(self.menu_item("cable.from_wires"));
                if let Some(cable) = self.lens::<schematic::State>().selected_cable() {
                    let label = strings::text(key!("action-cable-delete")).to_owned();
                    out.extend(self.aimed("cable.delete", json!({ "cable": cable.to_string() }), label));
                }
                for id in ["layout.route", "tool.marker"] {
                    out.extend(self.menu_item(id));
                }
                return out;
            }
            if kinds.len() == 1 {
                for id in [
                    "layout.route",
                    "tool.marker",
                    "potential.show",
                    "cable.from_wires",
                    "project.wire_numbers",
                ] {
                    out.extend(self.menu_item(id));
                }
                if let Some(cable) = self.lens::<schematic::State>().selected_cable() {
                    let label = strings::text(key!("action-cable-delete")).to_owned();
                    out.extend(self.aimed("cable.delete", json!({ "cable": cable.to_string() }), label));
                }
            } else {
                out.extend(self.menu_item("cable.from_wires").map(|mut i| {
                    i.label = strings::text(key!("canvas-make-cable")).to_owned();
                    i
                }));
                if let Some(cable) = self.lens::<schematic::State>().selected_cable() {
                    let label = strings::text(key!("action-cable-delete")).to_owned();
                    out.extend(self.aimed("cable.delete", json!({ "cable": cable.to_string() }), label));
                }
                out.extend(self.menu_item("layout.route"));
                // Renumber these wires… (doc 08 §5.4).
                out.extend(self.menu_item("wires.renumber").map(|mut i| {
                    i.label = strings::text(key!("canvas-renumber-these-wires")).to_owned();
                    i.params = serde_json::json!({ "scope": "selection" });
                    i
                }));
            }
            return out;
        }
        // Several terminals: Choose part… for them all, Bridge terminals and Spacing…
        // for a row of them.
        let terminal = |e: &ew_dl::EntityRef| tables.reps.iter().any(|r| r.id == e.0 && r.terminal);
        if kinds.len() > 1 && kinds.iter().all(|(e, k)| *k == EntityKind::Rep && terminal(e)) {
            out.extend(self.menu_item("part.choose"));
            // A bridge that would pass a terminal says so in its label (doc 08 §6.5).
            let label = self.bridge_selection_label();
            out.extend(self.menu_item("strip.bridge").map(|mut i| {
                i.label = label.unwrap_or(i.label);
                i
            }));
            out.extend(self.menu_item("strip.unbridge"));
            out.extend(self.menu_item("terminal.swap_sides"));
            out.extend(self.menu_item("terminals.spacing"));
            out.extend(self.lens::<schematic::State>().supply_in_item());
            return out;
        }
        let [(e, kind)] = kinds.as_slice() else {
            // Several interruption points: Mark incoming supply… for them all.
            out.extend(self.lens::<schematic::State>().supply_in_item());
            out.extend(self.lens::<schematic::State>().supply_remove_item());
            out.extend(self.lens::<schematic::State>().supply_group_item());
            // Arrange and route the symbols selected (docs/design/06a-drafting.md §7.1).
            if kinds.iter().any(|(_, k)| *k == EntityKind::Rep) {
                out.extend(self.menu_item("layout.arrange"));
            }
            // The boxes of bus devices, drawn by an earlier version: Draw as one symbol.
            if !self.selected_bus_devices().is_empty() {
                out.extend(self.menu_item("bus.one_symbol"));
            }
            return out;
        };
        match kind {
            EntityKind::Junction => {
                out.extend(self.menu_item("junction.open"));
                out.extend(self.menu_item("potential.show"));
            }
            EntityKind::Rep => {
                if let Some(rep) = tables.reps.iter().find(|r| r.id == e.0) {
                    if rep.ip.is_some() {
                        self.ip_fits(rep, &mut out);
                    } else if rep.terminal {
                        self.terminal_fits(rep, &mut out);
                    } else if rep.device.is_some() {
                        let device = DeviceThing {
                            device: rep.device.unwrap_or_default(),
                            function: rep.functions.first().copied(),
                            symbol: Some(rep.symbol),
                            here: Some(rep),
                        };
                        self.thing_fits(&Thing::Device(device, at), &mut out);
                        out.extend(self.element_link());
                        if self.lens::<fluid::State>().selected_to_turn_round().is_some() {
                            out.extend(self.menu_item("fluid.turn_round"));
                        }
                        // Route its wires, or arrange it and route (docs/design/06a-drafting.md §7.1).
                        out.extend(self.menu_item("layout.route"));
                        out.extend(self.menu_item("layout.arrange"));
                    }
                    // A drawn box: Add pin or Remove pin, and Centre the pins.
                    if rep.black_box.is_some() {
                        // A box of a bus device, drawn by an earlier version: Draw as one symbol.
                        if !self.selected_bus_devices().is_empty() {
                            out.extend(self.menu_item("bus.one_symbol"));
                        }
                        self.lens::<schematic::State>().box_pin_entries(rep, at, &mut out);
                        out.extend(self.menu_item("box.centre_pins"));
                        // A card of the older two-row form: Draw the card in one row.
                        if self.lens::<plc::State>().older_card().is_ok() {
                            out.extend(self.menu_item("plc.card_redraw"));
                        }
                        // A card's terminals: the wire to the card on the pin that faces it.
                        if self
                            .lens::<plc::State>()
                            .card_box(key!("reason-not-card-box"))
                            .is_ok()
                        {
                            out.extend(self.menu_item("plc.card_terminals_face"));
                        }
                    }
                }
            }
            _ => {}
        }
        out
    }
}

impl Whole {
    /// A fluid line's medium entries: Medium `<name>` for each medium of the project, checked for the medium its net
    /// carries (`fluid.set_medium` on the line), then New medium….
    fn medium_entries(&self, line: Uuid, out: &mut Vec<ActionItem>) {
        let Some(session) = self.project_session() else {
            return;
        };
        let carried = session.line_medium(line);
        for (medium, _) in session.media() {
            let words = session.medium_text(medium).map(|t| strings::render(&t));
            let words = words.unwrap_or_default();
            let label = strings::format(key!("canvas-line-medium"), &[&words]);
            let params = json!({ "line": line.to_string(), "medium": medium.to_string() });
            out.extend(self.aimed("fluid.set_medium", params, label).map(|mut i| {
                i.checked = carried == Some(medium);
                i
            }));
        }
        self.lens::<properties::State>()
            .usual_medium_entries("connection/derived.medium", session, out);
        out.extend(self.medium_off_entry("connection/derived.medium", session.medium_defined_at(line)));
        out.extend(self.menu_item("fluid.medium_new"));
    }
}

impl Whole {
    /// Medium: None, which takes the medium off the thing under the pointer through its Properties row `row`; offered
    /// where one is `defined` there.
    fn medium_off_entry(&self, row: &str, defined: bool) -> Option<ActionItem> {
        let label = strings::format(key!("canvas-line-medium"), &[strings::text(key!("choice-none"))]);
        defined.then(|| self.aimed("props.set", json!({ "row": row, "value": "" }), label))?
    }

    /// The item of action `id` in the present state, with no parameters.
    pub(crate) fn menu_item(&self, id: &str) -> Option<ActionItem> {
        actions::find(id).map(|m| actions::item_of(m, self))
    }

    /// A line of the menu that only says something (`actions::heading`): greyed, without a key.
    fn heading(&self, label: String) -> Option<ActionItem> {
        actions::find("props.focus").map(|m| actions::heading(m, self, label))
    }
}

impl Whole {
    /// The item of action `id` aimed by `params`, labelled `label`, enabled as the action is with them.
    /// What a finding asks the person to do, where the window can take him there: a cable without a part,
    /// Choose a cable type… (its part dialog); a cable without a length, Enter the length… (its Length row); a title page
    /// with empty cells, Fill in the title page… (its Title block fields…). The
    /// finding row's right-click menu and its detail offer it; `None` for any other row.
    pub fn finding_offer(&self, key: &str) -> Option<ActionItem> {
        let node = self
            .nav(NavKind::Messages)?
            .table()?
            .nodes
            .iter()
            .find(|n| n.key == key)?;
        let rule = crate::navigators::messages::rule_of(node)?;
        let record = node.records.first()?.to_string();
        let cable = self
            .project_session()?
            .cables()
            .iter()
            .any(|(c, _, _)| c.to_string() == record);
        match rule.as_str() {
            "EW-CORE-041" if cable => self.aimed(
                "part.choose",
                json!({ "cable": record }),
                strings::text(key!("messages-offer-cable-type")).to_owned(),
            ),
            "EW-CORE-033" => self.aimed(
                "props.edit",
                json!({ "row": "device/cable.length", "record": record }),
                strings::text(key!("messages-offer-length")).to_owned(),
            ),
            "EW-CORE-028" => self.aimed(
                "page.title_block",
                json!({ "page": record }),
                strings::text(key!("messages-offer-title-page")).to_owned(),
            ),
            // A binding or an address that differs from the part's map: the module's part in the part
            // editor, whose PLC section holds the map (the finding's command fix rebinds instead).
            "EW-PLC-012" => {
                let session = self.project_session()?;
                let module = session.channel_module(record.parse().ok()?)?;
                let part = session.device_part(module)?;
                self.aimed(
                    "parts.open",
                    json!({ "part": format!("id:{part}") }),
                    strings::text(key!("messages-offer-plc-section")).to_owned(),
                )
            }
            _ => None,
        }
    }
}

impl Whole {
    /// Move layout to another location… of the layout space `space`, its form opened with the space filled in: on a
    /// location's row and its layout's, a layout page's row and its background.
    pub(crate) fn move_layout_entry(&self, space: Uuid) -> Option<ActionItem> {
        let label = strings::text(key!("action-structure-move-layout")).to_owned();
        self.aimed(
            "structure.move_layout",
            json!({ "space": space.to_string() }),
            label,
        )
    }

    pub(crate) fn aimed(&self, id: &str, params: Value, label: String) -> Option<ActionItem> {
        let meta = actions::find(id)?;
        let mut i = actions::item_of(meta, self);
        if let Some(p) = params.as_object().filter(|p| !p.is_empty()) {
            let state = actions::enabled_with(meta, self, p);
            i.enabled = state.is_ok();
            i.reason = state.err().map(|k| strings::render(&k));
        }
        i.params = params;
        i.label = label;
        Some(i)
    }
}

impl Whole {
    /// Mark incoming supply…, Go to its partner, the two directions, Continue on page….
    fn ip_fits(&self, rep: &TableRep, out: &mut Vec<ActionItem>) {
        out.extend(self.lens::<schematic::State>().supply_in_item());
        out.extend(self.lens::<schematic::State>().supply_remove_item());
        out.extend(self.lens::<schematic::State>().supply_group_item());
        let external = rep.ip.as_ref().is_some_and(|ip| ip.external);
        match self.rep_link(rep).filter(|_| !external) {
            Some((params, cell)) => out.extend(self.aimed(
                "nav.follow",
                params,
                strings::format(key!("canvas-go-partner"), &[&cell]),
            )),
            None => out.extend(self.menu_item("nav.follow").map(|mut i| {
                i.label = strings::text(key!("canvas-go-partner-none")).to_owned();
                i.enabled = false;
                // An external point (the supply coming in) continues in another drawing set.
                let reason = if external {
                    key!("reason-ip-external")
                } else {
                    key!("reason-ip-no-partner")
                };
                i.reason = Some(strings::text(reason).to_owned());
                i
            })),
        }
        let direction = rep
            .ip
            .as_ref()
            .map(|ip| ew_api::output::ip_direction_word(&ip.direction));
        for (word, choice) in [
            ("source", key!("choice-source")),
            ("target", key!("choice-target")),
        ] {
            let label = strings::format(key!("canvas-ip-direction"), &[strings::text(choice)]);
            let params = json!({"row": "function/kind.ip.direction", "value": word});
            out.extend(self.aimed("props.set", params, label).map(|mut i| {
                i.checked = direction.as_deref() == Some(word);
                i
            }));
        }
        out.extend(self.menu_item("ip.continue_on"));
    }

    /// Add terminal to its strip (of its kind and its part), Choose part…, Bridge terminals…, Edit strip, Define
    /// potential….
    fn terminal_fits(&self, rep: &TableRep, out: &mut Vec<ActionItem>) {
        if let Some(strip) = rep
            .device
            .and_then(|d| self.lens::<schematic::State>().strip_of_device(d))
        {
            let mut params = json!({ "strip": strip.to_string() });
            if !rep.symbol_key.is_empty() {
                params["kind"] = Value::String(rep.symbol_key.clone());
            }
            // Its part and variant; without a part, Terminal…'s proposal.
            let part = self.project.as_ref().zip(rep.device).and_then(|(p, d)| {
                let q = p.session.query();
                let device = q.devices().get(d.to_string().parse().ok()?)?;
                let part = &device.own_part()?.part;
                Some(schematic::terminals::part_value(
                    part.copy.as_uuid(),
                    part.variant.as_ref().map(ew_api::symbols::Ident::as_str),
                ))
            });
            if let Some(part) = part {
                params["part"] = Value::String(part);
            }
            let label = strings::text(key!("canvas-place-terminals")).to_owned();
            out.extend(self.aimed("tool.place_terminal", params, label));
        }
        out.extend(self.menu_item("part.choose"));
        // Bridge terminals… where a person looks for it, greyed with how a bridge is made (two or more terminals).
        out.extend(self.menu_item("strip.bridge"));
        out.extend(self.menu_item("strip.unbridge"));
        out.extend(self.menu_item("terminal.swap_sides"));
        out.extend(self.menu_item("terminal.to_strip"));
        let label = strings::text(key!("canvas-edit-strip")).to_owned();
        out.extend(self.aimed("strip.edit", json!({}), label));
        out.extend(self.lens::<schematic::State>().supply_in_item());
        if self.lens::<schematic::State>().potential_point().is_ok() {
            out.extend(self.menu_item("potential.show"));
        }
    }
}

impl Whole {
    /// The pin of `rep` nearest the sheet point `at`, within 2 mm, as the page prints it (`-1A1:L+`); `None` elsewhere.
    fn pin_at(&self, rep: &TableRep, at: (i64, i64)) -> Option<String> {
        let c = self.canvas()?;
        let page = c.page();
        page.tables
            .cps
            .iter()
            .filter(|x| x.rep == rep.id && !x.fluid)
            .map(|x| {
                let s = page.snapper.page_to_sheet(x.at);
                ((s.0 - at.0).abs().max((s.1 - at.1).abs()), x)
            })
            .filter(|(d, _)| *d <= 2_000_000)
            .min_by_key(|(d, x)| (*d, x.idx))
            .map(|(_, x)| x.label.clone())
    }
}

impl Whole {
    /// What fits `thing`: the one builder of a thing's entries, wherever it is met (the module documentation).
    ///
    /// - **A device:** [`Self::device_entries`]; on its symbol, Potential at the pin under the pointer; its PLC
    ///   entries (Rack… on a station that is no network switch, its PLC or Add to PLC); a station's own and a module's
    ///   ([`Self::plc_role_entries`]); on a valve terminal's box its positions; its fluid actions.
    /// - **A configuration project:** its addressing commands, Symbol policy…, Unlock `<group>`, Import instrument
    ///   list….
    /// - **A PLC channel:** Channel settings….
    fn thing_fits(&self, thing: &Thing<'_>, out: &mut Vec<ActionItem>) {
        match thing {
            Thing::Device(device, at) => self.device_fits(device, *at, out),
            Thing::ConfigProject(cfg) => {
                self.lens::<plc::State>()
                    .addressing_entries(json!({ "config_project": cfg.to_string() }), out);
                self.config_entries(*cfg, out);
            }
            Thing::Channel(channel) => {
                let label = strings::text(key!("action-plc-channel-settings")).to_owned();
                out.extend(self.aimed(
                    "plc.channel_settings",
                    json!({ "channel": channel.to_string() }),
                    label,
                ));
            }
        }
    }

    /// What fits the selection's thing, the palette's way to the target an action needs: on the page shown, what the
    /// page's menu offers ([`Self::menu_fits`]); else, for one record selected (a device from a navigator's row, the
    /// palette's object entry or a row while another page shows; a configuration project; a PLC channel), what
    /// [`Self::thing_fits`] offers of it. Empty for anything else.
    pub(crate) fn selection_fits(&self) -> Vec<ActionItem> {
        let on_page = self
            .canvas()
            .is_some_and(|c| !selection_kinds(&self.tools.selection, &c.page().tables).is_empty());
        if on_page {
            return self.menu_fits(None);
        }
        let (Some(session), [one]) = (self.project_session(), self.tools.selection.items.as_slice()) else {
            return Vec::new();
        };
        let id = one.0;
        let thing = if session.device_natures(id).is_some() {
            Thing::Device(self.row_device(id, None), None)
        } else if session.plc_config_projects().iter().any(|(c, _)| *c == id) {
            Thing::ConfigProject(id)
        } else if session.channel_row(id).is_some() {
            Thing::Channel(id)
        } else {
            return Vec::new();
        };
        let mut out = Vec::new();
        self.thing_fits(&thing, &mut out);
        out
    }

    /// A device's entries ([`Self::thing_fits`]): on its symbol (`thing.here`) with the pin under the pointer `at`
    /// and the positions of a valve terminal's box as well.
    fn device_fits(&self, thing: &DeviceThing<'_>, at: Option<(i64, i64)>, out: &mut Vec<ActionItem>) {
        self.device_entries(thing, out);
        // The pin under the pointer, where no wire is there to select (pins that touch a terminal directly): the
        // potential at it.
        if let Some(rep) = thing.here
            && let Some(pin) = at.and_then(|at| self.pin_at(rep, at))
        {
            let label = strings::format(key!("canvas-potential-pin"), &[&pin]);
            out.extend(self.aimed("potential.show", json!({ "at": pin }), label));
        }
        self.lens::<plc::State>().plc_entries(thing.device, out);
        self.plc_role_entries(thing.device, out);
        // On its symbol, a valve terminal's box offers Add valve and Generate overview….
        let coil = thing.here.and_then(|rep| match rep.functions.as_slice() {
            [f] => Some(*f),
            _ => None,
        });
        let slotted = thing.here.is_some_and(|rep| {
            // A valve terminal's box: the cell under the pointer when it is drawn as its positions, else Draw as
            // slots. The terminal's own supply in its supply end is the box's body.
            let own_box = rep
                .black_box
                .is_none()
                .then(|| self.canvas())
                .flatten()
                .and_then(|c| {
                    c.page()
                        .tables
                        .reps
                        .iter()
                        .find(|r| {
                            r.device.is_some()
                                && r.device == rep.device
                                && r.black_box
                                    .as_ref()
                                    .is_some_and(|b| b.valve_terminal && !b.cells.is_empty())
                        })
                        .cloned()
                });
            match &own_box {
                Some(b) => self.terminal_box_entries(b, None, out),
                None => self.terminal_box_entries(rep, at, out),
            }
        });
        self.fluid_entries(thing.device, coil, !slotted, out);
    }

    /// A valve terminal's box: drawn as its positions, the cell at `at` (the sheet point the menu was opened
    /// at), or on its body each position, under a heading "Position 2: empty", with [`Whole::position_entries`]; a free box
    /// on a fluid page offers Draw as slots. Whether the box is drawn as its positions (its menu then lists no position
    /// of the device's own).
    fn terminal_box_entries(
        &self,
        rep: &TableRep,
        at: Option<(i64, i64)>,
        out: &mut Vec<ActionItem>,
    ) -> bool {
        let Some(b) = rep.black_box.as_ref().filter(|b| b.valve_terminal) else {
            return false;
        };
        if b.cells.is_empty() {
            // A free box on a fluid page is redrawn as its positions; a multipin terminal's plug elsewhere is no such box.
            let fluid = self
                .page_rows()
                .get(self.page_index())
                .is_some_and(|r| r.kind == ew_api::PageType::Fluid);
            if fluid {
                let label = strings::text(key!("action-fluid-draw-slots")).to_owned();
                out.extend(self.aimed("fluid.draw_slots", json!({ "rep": rep.id.to_string() }), label));
            }
            return false;
        }
        // The cell under the pointer; on the box's body every position (a right click on the body offered none),
        // each under a heading that says what holds it.
        let (cells, on_cell) = match at.and_then(|at| self.cell_at(rep.id, at)) {
            Some((_, cell)) => (vec![cell], true),
            None => (b.cells.clone(), false),
        };
        let Some(terminal) = rep.device else {
            return true;
        };
        for cell in &cells {
            let holds = match (cell.holder, cell.blank) {
                (None, _) => strings::text(key!("canvas-position-empty")).to_owned(),
                (Some(_), true) => strings::text(key!("canvas-position-blank")).to_owned(),
                (Some(h), false) => self
                    .project_session()
                    .and_then(|s| s.device_tag(h))
                    .unwrap_or_default(),
            };
            let label = strings::format(key!("canvas-position"), &[&cell.position.to_string(), &holds]);
            out.extend(self.heading(label));
            self.position_entries(terminal, cell, on_cell, out);
            // A cut cell moves the cut (doc 11 §3.2, *A terminal over several pages*, rule 12).
            out.extend(self.cut_entries(terminal, cell.cut, &(cell.cell..cell.cell + 1)));
        }
        // A terminal drawn over several pages is drawn in one box again by Join the drawing.
        if b.cells.first().is_some_and(|c| c.cut.0) || b.cells.last().is_some_and(|c| c.cut.1) {
            let label = strings::text(key!("rack-parts-join")).to_owned();
            out.extend(self.parts_entry(terminal, ew_api::output::PartsChange::Join, label));
        }
        true
    }

    /// A PLC station's own entries ([`Self::station_entries`]), or a module's: Attach to `<station>` while it waits for
    /// one, its addressing commands and Module safety….
    fn plc_role_entries(&self, device: Uuid, out: &mut Vec<ActionItem>) {
        let Some(natures) = self.project_session().and_then(|s| s.device_natures(device)) else {
            return;
        };
        if natures.station.is_some() {
            self.station_entries(device, out);
        } else if natures.module {
            self.lens::<plc::State>().attach_entries(device, out);
            self.lens::<plc::State>()
                .addressing_entries(json!({ "modules": [device.to_string()] }), out);
            let label = strings::text(key!("action-plc-module-safety")).to_owned();
            out.extend(self.aimed(
                "plc.module_safety",
                json!({ "module": device.to_string() }),
                label,
            ));
        }
    }
}

impl Whole {
    /// The entries of one position of a valve terminal drawn as its positions: Fill position n… (empty), Replace… (a
    /// valve or a blanking plate), Empty and Blanking plate; with `drive` (the cell under the pointer, not the body's
    /// list of every position) Drive a cylinder….
    fn position_entries(
        &self,
        terminal: Uuid,
        cell: &ew_api::output::SlotCell,
        drive: bool,
        out: &mut Vec<ActionItem>,
    ) {
        let position = cell.position.to_string();
        let fill = json!({ "terminal": terminal.to_string(), "module": cell.module.to_string(),
            "position": cell.position });
        let occupancy = |occupancy: Value| {
            json!({ "cmd": SetValveOccupancy::NAME, "params": {
                "module": cell.module.to_string(), "position": cell.position, "occupancy": occupancy } })
        };
        // Drive a cylinder… (doc 11 §7.1 rule 14), Fill and drive a cylinder… on an empty position.
        let drive = |label: Key<'static>| {
            let params = json!({ "terminal": terminal.to_string(), "module": cell.module.to_string(),
                "position": cell.position });
            drive
                .then(|| self.aimed("fluid.drive", params, strings::text(label).to_owned()))
                .flatten()
        };
        match (cell.holder, cell.blank) {
            (None, _) => {
                let label = strings::format(key!("canvas-cell-fill"), &[&position]);
                out.extend(self.aimed("fluid.cell_fill", fill, label));
                out.extend(drive(key!("canvas-cell-fill-drive")));
            }
            (Some(_), blank) => {
                let label = strings::format(key!("canvas-cell-replace"), &[&position]);
                out.extend(self.aimed("fluid.cell_fill", fill, label));
                if !blank {
                    out.extend(drive(key!("action-fluid-drive")));
                }
                let label = strings::format(key!("canvas-cell-empty"), &[&position]);
                out.extend(
                    self.aimed("command.run", occupancy(json!("empty")), label)
                        .map(|mut i| {
                            i.icon = Some("x");
                            i
                        }),
                );
                if blank {
                    return;
                }
            }
        }
        let label = strings::format(key!("canvas-cell-blank"), &[&position]);
        out.extend(
            self.aimed("command.run", occupancy(json!({ "blank": {} })), label)
                .map(|mut i| {
                    i.icon = Some("circle-x");
                    i
                }),
        );
    }
}

impl Whole {
    /// What a device offers, on the page and on a navigator's row alike: on a coil Add contact per free
    /// contact; on the page's contact Go to coil; on the page's symbol Join device… where another device can take it;
    /// Choose part…; on the page's box of a part Arrange box…, on another of its symbols Draw a symbol like this one…; on the
    /// page's symbol of one connection point Potential….
    fn device_entries(&self, thing: &DeviceThing<'_>, out: &mut Vec<ActionItem>) {
        let session = self.project.as_ref().map(|p| &p.session);
        let role = session
            .zip(thing.function)
            .and_then(|(s, f)| s.coil_or_contact(f));
        match role {
            Some(true) => {
                let device = thing.device;
                let free = session.map(|s| s.unplaced_contacts(device)).unwrap_or_default();
                for (function, slot) in &free {
                    let label = strings::format(key!("canvas-add-contact"), &[slot]);
                    out.extend(self.aimed("place.pick", json!({ "function": function.to_string() }), label));
                }
                if free.is_empty() {
                    out.extend(self.menu_item("place.pick").map(|mut i| {
                        let tag = session.and_then(|s| s.device_tag(device)).unwrap_or_default();
                        i.label = strings::text(key!("canvas-add-contact-none")).to_owned();
                        i.enabled = false;
                        i.reason = Some(strings::format(key!("reason-no-free-contact"), &[&tag]));
                        i
                    }));
                }
            }
            Some(false) => {
                if let Some((params, cell)) = thing.here.and_then(|rep| self.rep_link(rep)) {
                    let label = strings::format(key!("canvas-go-coil"), &[&cell]);
                    out.extend(self.aimed("nav.follow", params, label));
                }
            }
            None => {}
        }
        let joinable = thing.here.is_some()
            && self
                .lens::<schematic::State>()
                .join_rep()
                .is_some_and(|(rep, own, fndef)| {
                    !self
                        .lens::<schematic::State>()
                        .rep_join_rows(rep, own, fndef)
                        .is_empty()
                });
        if joinable {
            out.extend(self.menu_item("place.join"));
        }
        // Replace part… on the symbol of an added part's function (an auxiliary block's contact) replaces that part;
        // else Choose part… or Replace part… is the device's own part (doc 07 §5.11). Replace part… shows the icon of
        // `part.replace` and Add part… that of `part.add_to`, the same acts elsewhere; Choose part… keeps its own.
        let replacing = |mut i: ActionItem| {
            i.label = strings::text(key!("action-part-replace")).to_owned();
            i.icon = actions::find("part.replace").and_then(|m| m.icon);
            i
        };
        let added = session.zip(thing.function).and_then(|(s, f)| s.added_use_of(f));
        match added {
            Some((index, _)) => out.extend(
                self.aimed("part.choose", json!({ "use": index }), String::new())
                    .map(replacing),
            ),
            None => {
                let has_part = session.and_then(|s| s.device_part(thing.device)).is_some();
                out.extend(
                    self.menu_item("part.choose")
                        .map(|i| if has_part { replacing(i) } else { i }),
                );
            }
        }
        // Add sensors… after Replace part… on a cylinder, a gripper or a drive (doc 11 §3.4).
        if session.is_some_and(|s| s.is_actuator(thing.device)) {
            out.extend(self.aimed(
                "fluid.add_sensors",
                json!({ "actuators": [thing.device.to_string()] }),
                strings::text(key!("action-fluid-add-sensors")).to_owned(),
            ));
        }
        // Add part… (doc 07 §5.11): a part added to the device, its own part kept; never on a terminal, a strip or a
        // cable, which take no further function.
        if session.is_some_and(|s| s.takes_added_part(thing.device)) {
            out.extend(
                self.aimed(
                    "part.choose",
                    json!({ "add": true }),
                    strings::text(key!("action-part-add")).to_owned(),
                )
                .map(|mut i| {
                    i.icon = actions::find("part.add_to").and_then(|m| m.icon);
                    i
                }),
            );
        }
        // A device drawn as a box: its part's pins and where they stand on the box, arranged in Parts; a box drawn
        // without a part has pins of its own, added with Add pin beside it (the entry answered with a toast there).
        if thing
            .here
            .is_some_and(|rep| rep.black_box.as_ref().is_some_and(|b| !b.own_pins))
        {
            out.extend(self.aimed(
                "parts.draw",
                json!({"what": "box"}),
                strings::text(key!("context-edit-box")).to_owned(),
            ));
        } else if thing.here.is_some() && thing.symbol.is_some() {
            // Draw a symbol like this one…: a new symbol of his own like this one, which Save then puts in its place.
            out.extend(self.aimed(
                "parts.new_symbol",
                json!({"like": "selected"}),
                strings::text(key!("context-draw-like-it")).to_owned(),
            ));
        }
        if thing.here.is_some() && self.lens::<schematic::State>().potential_point().is_ok() {
            out.extend(self.menu_item("potential.show"));
        }
    }
}

impl Whole {
    /// A navigator row's entries: what the same thing offers on the page, from the same functions; empty for
    /// a row that offers nothing. The right-click selected the row first (a page row: opened its page), so Choose
    /// part…, Properties of selection and the page's entries act on it.
    ///
    /// - **A device** (a Devices row, a PLC station or module): Go to its first placement, [`Self::device_entries`] of
    ///   its first placement's function and symbol, Properties of selection.
    /// - **A PLC channel:** Go to its place, Properties of selection.
    /// - **A cable:** Cable… on its wires, Go to its first wire.
    /// - **A page** (the Pages table's row; the tree's in `command_bar::pages_tree_menu`): [`Whole::page_row_fits`].
    pub(crate) fn row_fits(&self, kind: NavKind, node: &NavNode) -> Vec<ActionItem> {
        let mut out = Vec::new();
        match (kind, node.role, node.records.first().copied()) {
            (NavKind::Devices, NavRole::Device, Some(device))
            | (NavKind::Plc | NavKind::PlcGrid, NavRole::Station | NavRole::Module, Some(device)) => {
                if kind != NavKind::Devices {
                    self.lens::<plc::State>().place_here_entry(device, &mut out);
                    self.lens::<plc::State>().card_rest_entry(device, &mut out);
                }
                self.go_to(kind, Some(node), &mut out);
                self.thing_fits(
                    &Thing::Device(self.row_device(device, Some(node)), None),
                    &mut out,
                );
                out.extend(self.menu_item("props.focus"));
                if kind == NavKind::Devices {
                    out.extend(self.menu_item("devices.set_location"));
                    self.device_delete_entry(device, &mut out);
                }
            }
            // An actuator's row of the Actuator table (doc 11 §3.4): its sensors' entries, Go to symbol,
            // Properties.
            (NavKind::Actuators, NavRole::Device, Some(device)) => {
                self.actuator_row_entries(device, &mut out);
                self.go_to(kind, Some(node), &mut out);
                out.extend(self.menu_item("props.focus"));
            }
            // A fluid navigator's device: what it offers, its fluid actions among them (doc 11 §7).
            (NavKind::Fluid, NavRole::Device, Some(device)) => {
                self.go_to(kind, Some(node), &mut out);
                self.thing_fits(
                    &Thing::Device(self.row_device(device, Some(node)), None),
                    &mut out,
                );
                out.extend(self.menu_item("props.focus"));
            }
            // A medium row in the Fluid navigator or Medium table: Delete medium, Properties.
            (NavKind::Fluid | NavKind::Media, NavRole::Medium, Some(_)) => {
                let label = strings::text(key!("canvas-medium-delete")).to_owned();
                let params = json!({ "kind": kind.word() });
                out.extend(self.aimed("navigator.delete", params, label));
                out.extend(self.menu_item("props.focus"));
            }
            // A configuration project's addressing commands (FR-PLC-014, FR-PLC-015), each previewed, and its own.
            (NavKind::Plc | NavKind::PlcGrid, NavRole::ConfigProject, Some(cfg)) => {
                self.thing_fits(&Thing::ConfigProject(cfg), &mut out);
                out.extend(self.menu_item("props.focus"));
            }
            (NavKind::Plc | NavKind::PlcGrid, NavRole::Channel, channel) => {
                // A channel's card, not drawn yet; a channel no page draws whose card is drawn says why in its menu.
                if let Some(card) = node.records.get(1).copied()
                    && !self.lens::<plc::State>().place_here_entry(card, &mut out)
                    && !self.lens::<plc::State>().card_rest_entry(card, &mut out)
                    && node.badges.iter().any(|b| b == "unplaced")
                {
                    let why = if self.lens::<plc::State>().is_valve_terminal(card) {
                        key!("reason-place-channel-valve")
                    } else {
                        key!("reason-place-channel-pin")
                    };
                    self.lens::<plc::State>().place_entry(card, Err(why), &mut out);
                }
                self.go_to(kind, Some(node), &mut out);
                if let Some(channel) = channel {
                    self.thing_fits(&Thing::Channel(channel), &mut out);
                }
                out.extend(self.menu_item("props.focus"));
            }
            // A bus port no page draws: its station's bus ports, on a bus page.
            (NavKind::Plc | NavKind::PlcGrid, NavRole::BusPort, Some(function)) => {
                self.lens::<plc::State>().port_place_entry(function, &mut out);
                self.go_to(kind, Some(node), &mut out);
            }
            (NavKind::Cables, NavRole::Cable, Some(cable)) => {
                let label = strings::text(key!("action-cable-from-wires")).to_owned();
                let params = json!({ "cable": cable.to_string() });
                out.extend(self.aimed("cable.from_wires", params.clone(), label));
                let del_label = strings::text(key!("action-cable-delete")).to_owned();
                out.extend(self.aimed("cable.delete", params, del_label));
                // Its first wire: the first core row under it that draws one.
                let table = self.nav(kind).and_then(|n| n.table());
                let wire = table.and_then(|t| {
                    let at = t.nodes.iter().position(|n| n.key == node.key)?;
                    t.nodes
                        .iter()
                        .find(|n| n.parent == u32::try_from(at).ok() && n.open.is_some())
                });
                self.go_to(kind, wire, &mut out);
            }
            (NavKind::Pages, NavRole::Page, _) => self.page_row_fits(&node.key, &mut out),
            // A terminal's row of the Terminal strips table (it selected the terminal, and a marked selection its
            // terminals): the bridge entries the page's terminals offer, Swap sides, Properties.
            // Insert terminal before and Add terminal at the end (`strip.insert`, as Insert) first.
            (NavKind::Strips, NavRole::Terminal, Some(_)) => {
                let label = |k: Key<'static>| strings::text(k).to_owned();
                out.extend(self.aimed(
                    "strip.insert",
                    json!({}),
                    label(key!("canvas-strip-insert-before")),
                ));
                // Insert inserts before: the entry at the end names no key.
                out.extend(
                    self.aimed(
                        "strip.insert",
                        json!({ "end": true }),
                        label(key!("canvas-strip-add-at-end")),
                    )
                    .map(|mut i| {
                        i.shortcut.clear();
                        i
                    }),
                );
                self.go_to(kind, Some(node), &mut out);
                let bridge_label = self.bridge_selection_label();
                out.extend(self.menu_item("strip.bridge").map(|mut i| {
                    i.label = bridge_label.unwrap_or(i.label);
                    i
                }));
                out.extend(self.menu_item("strip.unbridge"));
                out.extend(self.menu_item("terminal.swap_sides"));
                out.extend(self.menu_item("terminal.to_strip"));
                out.extend(self.aimed("strip.take_off", json!({}), label(key!("canvas-device-delete"))));
                out.extend(self.menu_item("props.focus"));
            }
            // An accessory's row of the strips table (doc 16 §5.2): Replace part…, then for one of its own Move up, Move
            // down and Take off, for one its terminals' parts bring (an End bracket row too) Leave off or Take again,
            // and Add accessory after…; each one undo step.
            (NavKind::Strips, NavRole::Accessory, _) => {
                let label = |k: Key<'static>| strings::text(k).to_owned();
                let derived = crate::navigators::table::derived_of(node).is_some();
                out.extend(self.aimed(
                    "part.choose",
                    json!({ "target": "accessory_part" }),
                    label(key!("action-part-replace")),
                ));
                if derived {
                    if node.badges.iter().any(|b| b == "left off") {
                        out.extend(self.aimed(
                            "strip.take_again",
                            json!({}),
                            label(key!("action-strip-take-again")),
                        ));
                    } else {
                        out.extend(self.aimed(
                            "strip.take_off",
                            json!({}),
                            label(key!("canvas-accessory-leave-off")),
                        ));
                    }
                } else {
                    out.extend(self.aimed(
                        "strip.move_up",
                        json!({}),
                        label(key!("canvas-accessory-move-up")),
                    ));
                    out.extend(self.aimed(
                        "strip.move_down",
                        json!({}),
                        label(key!("canvas-accessory-move-down")),
                    ));
                    out.extend(self.aimed("strip.take_off", json!({}), label(key!("action-strip-take-off"))));
                }
                out.extend(self.aimed(
                    "strip.add_accessory",
                    json!({}),
                    label(key!("canvas-accessory-add-after")),
                ));
            }
            // A group of the Devices list ("(none)" too): Location… for every device in it.
            // A valve's coil: its solenoid's entry and Go to the valve.
            (NavKind::Devices, NavRole::Function | NavRole::Location, record) => {
                if node.role == NavRole::Function
                    && let Some(function) = record
                {
                    self.coil_row_entries(function, &mut out);
                    if let Some(function) = self.placed_by_row(kind, node) {
                        out.extend(
                            self.aimed(
                                "place.pick",
                                json!({ "function": function.to_string() }),
                                strings::text(key!("canvas-place-on-canvas")).to_owned(),
                            )
                            .map(|mut i| {
                                // The key that places it here (`shortcut_action`).
                                i.shortcut = (self.menu_item("strip.insert"))
                                    .map_or_else(Default::default, |k| k.shortcut);
                                i
                            }),
                        );
                    }
                }
                out.extend(self.menu_item("devices.set_location"));
                // A contact its part does not have has nothing to wait for: Delete, as a device's row has it.
                if node.role == NavRole::Function
                    && record.is_some_and(|f| self.project_session().is_some_and(|s| s.part_lacks_contact(f)))
                {
                    let label = strings::text(key!("canvas-device-delete")).to_owned();
                    let params = json!({ "kind": NavKind::Devices.word() });
                    out.extend(self.aimed("navigator.delete", params, label));
                }
            }
            // A finding's row: its quick fix, where it has one, and Waive… or Unwaive, as the detail under the list
            // offers them.
            // A group whose findings' fixes are of one kind: Fix all (n)….
            (NavKind::Messages, NavRole::Rule, _) => {
                if let Some((group, n)) = self.fix_all_offer(&node.key) {
                    let label = strings::format(key!("messages-fix-all"), &[&n.to_string()]);
                    out.extend(self.aimed("messages.fix_all", json!({ "key": group }), label));
                }
            }
            (NavKind::Messages, NavRole::Finding, _) => {
                let key = json!({ "key": node.key });
                let has = |badge: &str| node.badges.iter().any(|b| b == badge);
                out.extend(self.finding_offer(&node.key));
                if has("fix") {
                    let label = strings::text(key!("messages-fix-button")).to_owned();
                    out.extend(self.aimed("messages.fix", key.clone(), label));
                }
                if let Some((group, n)) = self.fix_all_offer(&node.key) {
                    let label = strings::format(key!("messages-fix-all-like"), &[&n.to_string()]);
                    out.extend(self.aimed("messages.fix_all", json!({ "key": group }), label));
                }
                let (action, label) = if has("waived") {
                    ("messages.unwaive", key!("messages-unwaive-button"))
                } else {
                    ("messages.waive", key!("messages-waive-button"))
                };
                out.extend(self.aimed(action, key, strings::text(label).to_owned()));
            }
            // A port's row in the Bus navigator: its device's PLC entries.
            (NavKind::Bus, NavRole::BusPort, Some(function)) => {
                let device = self.project_session().and_then(|s| {
                    let q = s.query();
                    let f = q.functions().get(function.to_string().parse().ok()?)?;
                    f.device.map(|d| d.as_uuid())
                });
                if let Some(device) = device {
                    self.lens::<plc::State>().plc_entries(device, &mut out);
                }
            }
            // A port not drawn yet (the Bus navigator): Place port, its box on a bus-topology page; its device's PLC
            // entries.
            (NavKind::Bus, NavRole::Device, Some(device)) => {
                self.lens::<plc::State>().plc_entries(device, &mut out);
                if let Some((device, port)) = super::navigators::undrawn_port(&node.key) {
                    let label = strings::format(key!("canvas-place-port"), &[port]);
                    let params = json!({ "device": device, "port": port });
                    out.extend(self.aimed("place.pick", params, label));
                }
            }
            (NavKind::Structure, _, _) => self.structure_row_fits(node, &mut out),
            _ => {}
        }
        out
    }
}

impl Frame {
    /// The place of node `id` among its siblings under `parent` (`None`: the roots) of the aspect `aspect` (its word), in
    /// the one order of the structure (`Session::structure_nodes`, the panel's), and their number, itself included.
    fn sibling_place(&self, aspect: &str, id: Uuid, parent: Option<Uuid>) -> (usize, usize) {
        let Some(session) = self.project_session() else {
            return (0, 0);
        };
        let Ok(of) = aspect.parse::<ew_api::Aspect>() else {
            return (0, 0);
        };
        let q = session.query();
        let parent_of = |n: Uuid| {
            q.structure_nodes()
                .iter()
                .find(|(i, _)| i.as_uuid() == n)
                .and_then(|(_, node)| node.parent.map(|p| p.as_uuid()))
        };
        let siblings: Vec<Uuid> = session
            .structure_nodes(of)
            .into_iter()
            .map(|n| n.id)
            .filter(|n| parent_of(*n) == parent)
            .collect();
        (
            siblings.iter().position(|n| *n == id).unwrap_or(0),
            siblings.len(),
        )
    }
}

impl Whole {
    /// Context menu entries for a row in the Project Structure navigator (`aspect:*`, `StructureNode`,
    /// `LayoutSpace`, `Section`, `Page`).
    fn structure_row_fits(&self, node: &NavNode, out: &mut Vec<ActionItem>) {
        let place = structure_row_place(node);
        let aspect = place.aspect.as_deref();
        let unassigned = place.under_unassigned;

        if place.root {
            if let Some(a) = aspect {
                let label = strings::text(key!("action-structure-new")).to_owned();
                out.extend(self.aimed("structure.new", json!({ "kind": a }), label));
            }
            return;
        }
        if place.bucket {
            return;
        }

        match (node.role, node.records.first().copied()) {
            (NavRole::StructureNode, Some(id)) => {
                if let Some(a) = aspect {
                    let label = strings::text(key!("action-structure-new-child")).to_owned();
                    out.extend(self.aimed(
                        "structure.new",
                        json!({ "kind": a, "parent": id.to_string() }),
                        label,
                    ));
                }
                let ren_label = strings::text(key!("action-field-rename")).to_owned();
                out.extend(self.aimed(
                    "navigator.rename",
                    json!({ "kind": "structure", "row": node.key }),
                    ren_label,
                ));
                let parent = self.project_session().and_then(|s| {
                    let q = s.query();
                    id.to_string()
                        .parse()
                        .ok()
                        .and_then(|tid| q.structure_nodes().get(tid))
                        .map(|n| n.parent.map(|p| p.as_uuid()))
                });
                let has_parent = parent.flatten().is_some();
                // Move up and Move down among its siblings, in the one order of the structure; the parent is sent, as
                // `structure.move_node` without one moves the node to the root.
                if let (Some(a), Some(parent)) = (aspect, parent) {
                    let (index, count) = self.sibling_place(a, id, parent);
                    let parent = parent.map(|p| p.to_string()).unwrap_or_default();
                    for (label, to) in [
                        (key!("action-structure-move-up"), index.checked_sub(1)),
                        (
                            key!("action-structure-move-down"),
                            Some(index + 1).filter(|i| *i < count),
                        ),
                    ] {
                        if let Some(to) = to {
                            out.extend(self.aimed(
                                "structure.move_node",
                                json!({ "node": id.to_string(), "parent": parent, "order": to }),
                                strings::text(label).to_owned(),
                            ));
                        }
                    }
                }
                // A section that gives this function or location, its form opened with the node filled in.
                if let Some(a @ ("function" | "location")) = aspect {
                    let label = strings::text(key!("action-structure-new-section-here")).to_owned();
                    let mut params = serde_json::Map::new();
                    params.insert(a.to_owned(), Value::String(id.to_string()));
                    out.extend(self.aimed("section.new", Value::Object(params), label));
                }
                if has_parent {
                    let root_label = strings::text(key!("action-structure-move-root")).to_owned();
                    out.extend(self.aimed(
                        "structure.move_node",
                        json!({ "node": id.to_string(), "parent": "" }),
                        root_label,
                    ));
                }
                // A location with a layout moves it to another location, its form opened with the layout filled in.
                if aspect == Some("location")
                    && let Some(space) = self
                        .project_session()
                        .and_then(|s| super::pages::layout_space_at(s, id))
                {
                    out.extend(self.move_layout_entry(space));
                }
                let merge_label = strings::text(key!("action-structure-merge")).to_owned();
                out.extend(self.aimed("structure.merge", json!({ "from": id.to_string() }), merge_label));
                let del_label = strings::text(key!("action-structure-delete")).to_owned();
                out.extend(self.aimed("structure.delete", json!({ "node": id.to_string() }), del_label));
                out.extend(self.menu_item("props.focus"));
            }
            (NavRole::LayoutSpace, Some(space)) => {
                self.go_to(NavKind::Structure, Some(node), out);
                out.extend(self.move_layout_entry(space));
                out.extend(self.menu_item("props.focus"));
            }
            (NavRole::Section, Some(sec_id)) => {
                if let Some(number) = self.project_session().and_then(|s| {
                    let q = s.query();
                    sec_id
                        .to_string()
                        .parse()
                        .ok()
                        .and_then(|tid| q.sections().get(tid))
                        .map(|sec| sec.number)
                }) {
                    let edit_label = strings::text(key!("action-section-edit")).to_owned();
                    out.extend(self.aimed("section.edit", json!({ "number": number }), edit_label));
                }
                if !unassigned && let Some(a) = aspect {
                    let unassign_label = strings::text(key!("action-structure-unassign")).to_owned();
                    out.extend(self.aimed(
                        "structure.assign",
                        json!({
                            "target_kind": "section",
                            "target_id": sec_id.to_string(),
                            "aspect": a,
                            "node": "",
                        }),
                        unassign_label,
                    ));
                }
                out.extend(self.menu_item("props.focus"));
            }
            (NavRole::Page, Some(page_id)) => {
                let open = json!({ "kind": NavKind::Structure.word(), "key": node.key, "new_tab": true });
                out.extend(self.aimed(
                    "navigator.open",
                    open,
                    strings::text(key!("action-tab-open")).to_owned(),
                ));
                if !unassigned && let Some(a) = aspect {
                    if node.badges.iter().any(|b| b == "inherited") {
                        let lbl = strings::text(key!("action-structure-block-inherit")).to_owned();
                        out.extend(self.aimed(
                            "structure.assign",
                            json!({
                                "target_kind": "page",
                                "target_id": page_id.to_string(),
                                "aspect": a,
                                "node": "__none__",
                            }),
                            lbl,
                        ));
                    } else {
                        let has_sec_slot = self.project_session().is_some_and(|s| {
                            let q = s.query();
                            page_id
                                .to_string()
                                .parse()
                                .ok()
                                .and_then(|pid| q.pages().get(pid))
                                .and_then(|pg| pg.folio.section)
                                .and_then(|sid| q.sections().get(sid))
                                .is_some_and(|sec| {
                                    sec.structure
                                        .slots()
                                        .iter()
                                        .any(|(_, w, sl)| *w == a && sl.is_some())
                                })
                        });
                        let key_id = if has_sec_slot {
                            key!("action-structure-reset")
                        } else {
                            key!("action-structure-unassign")
                        };
                        out.extend(self.aimed(
                            "structure.assign",
                            json!({
                                "target_kind": "page",
                                "target_id": page_id.to_string(),
                                "aspect": a,
                                "node": "",
                            }),
                            strings::text(key_id).to_owned(),
                        ));
                    }
                }
                out.extend(self.menu_item("props.focus"));
            }
            _ => {}
        }
    }

    /// A station's own entries: Place port `<interface>` for each port of its part not drawn yet (the Place tool armed
    /// with the bus port symbol, joined to the station), Draw on a fluid page… for a valve terminal no fluid page draws,
    /// Attach cards without a CPU, disabled with its reason while no card waits for one. Rack… is among its PLC entries
    /// (`plc_entries`).
    fn station_entries(&self, station: Uuid, out: &mut Vec<ActionItem>) {
        if let Some(session) = self.project_session() {
            // On a bus-topology page each interface not drawn there yet is a box with its sockets (doc 10 §2.7);
            // elsewhere each port no function carries yet is its bus's port symbol.
            let folio = self.current_folio().unwrap_or_default();
            if self.page_rows().get(self.page_index()).map(|r| &r.kind)
                == Some(&ew_api::PageType::BusTopology)
            {
                for i in session.undrawn_interfaces(station, folio) {
                    let label = strings::format(key!("canvas-place-port"), &[&i.label]);
                    let params = json!({ "device": station.to_string(), "port": i.label });
                    out.extend(self.aimed("place.pick", params, label));
                }
            } else {
                let tag = session.device_tag(station).unwrap_or_default();
                for (port, symbol) in session.uncarried_bus_ports(station) {
                    let label = strings::format(key!("canvas-place-port"), &[&port]);
                    out.extend(self.aimed("place.pick", json!({ "symbol": symbol, "device": tag }), label));
                }
            }
            // A valve terminal drawn on no fluid page yet: Draw on a fluid page….
            if session
                .undrawn_fluid_terminals()
                .iter()
                .any(|(t, _)| *t == station)
            {
                let label = strings::text(key!("rack-next-fluid")).to_owned();
                let params = json!({ "terminal": station.to_string() });
                out.extend(self.aimed("fluid.draw_terminal", params, label));
            }
        }
        let label = strings::text(key!("action-plc-attach-cards")).to_owned();
        out.extend(self.aimed(
            "plc.attach_cards",
            json!({ "station": station.to_string() }),
            label,
        ));
    }

    /// A configuration project row's own entries: Symbol policy… (FR-PLC-047), Unlock `<group>` for each field group a
    /// PLC import protects (`plc.unlock`, doc 10 §3.9) and Import instrument list… (FR-PLC-050).
    fn config_entries(&self, cfg: Uuid, out: &mut Vec<ActionItem>) {
        let label = strings::text(key!("action-plc-symbol-policy")).to_owned();
        out.extend(self.aimed("plc.symbol_policy", json!({ "config": cfg.to_string() }), label));
        let groups = self
            .project_session()
            .map(|s| s.plc_protected_groups(cfg))
            .unwrap_or_default();
        for group in groups {
            let label = strings::text(match group {
                "module_starts" => key!("canvas-plc-unlock-module-starts"),
                "symbols" => key!("canvas-plc-unlock-symbols"),
                _ => key!("canvas-plc-unlock-plc-data"),
            })
            .to_owned();
            let params = json!({ "cmd": Unlock::NAME, "params": {
                "config_project": cfg.to_string(), "group": group } });
            out.extend(self.aimed("command.run", params, label).map(|mut i| {
                i.icon = Some("lock");
                i
            }));
        }
        let label = strings::text(key!("action-plc-instrument-list")).to_owned();
        out.extend(self.aimed("plc.instrument_list", json!({ "config": cfg.to_string() }), label));
    }
}

impl Whole {
    /// A device's fluid actions, on its row and on its symbol alike (doc 11 §7,; `Session::fluid_menu`): on a
    /// valve terminal Generate overview… (FR-FLU-033); on a valve module Add valve at each blank or empty position (the
    /// part of its other valves, else the libraries' valve; `fluid.valve_add` puts its symbol on the pointer) and Blank
    /// position at each empty one; on a valve Set as used or Set as spare and Blank position, on a blanking plate Add valve;
    /// Plug port for each open working
    /// port (EW-FL-001's). Each is one `valve.set_occupancy` or `fluid.port.close`, one undo step. A stand-alone
    /// valve's solenoids: Go to solenoid 14 where its coil is drawn, else Draw solenoid 14 on an electrical
    /// page… (`fluid.draw_solenoid`); on the symbol of the coil itself (`symbol_of`, the function it draws) Solenoid 14
    /// of -201Q1, which goes to the valve. Without `positions` (a box drawn as its positions, whose cells have their own
    /// entries), no position's entries.
    fn fluid_entries(
        &self,
        device: Uuid,
        symbol_of: Option<Uuid>,
        positions: bool,
        out: &mut Vec<ActionItem>,
    ) {
        let Some(session) = self.project_session() else {
            return;
        };
        match symbol_of.and_then(|f| session.solenoid_of(f)) {
            Some((tag, name, _)) => {
                let label = strings::format(key!("props-solenoid-of"), &[&name, &tag]);
                let words = strings::format(key!("nav-show-solenoid"), &[&tag, &name]);
                let params = json!({ "record": device.to_string(), "words": words });
                out.extend(self.aimed("nav.show", params, label));
            }
            None => {
                for s in session.valve_solenoids(device) {
                    out.extend(self.solenoid_entry(session, device, &s));
                }
                // Drive a cylinder… after Go to the output (doc 11 §7.1 rule 14).
                if session.is_drive_valve(device) {
                    let label = strings::text(key!("action-fluid-drive")).to_owned();
                    out.extend(self.aimed("fluid.drive", json!({ "valve": device.to_string() }), label));
                }
            }
        }
        // What kind of valve terminal it is, in words (F15: a PLC station or a multipin terminal), as a heading (a
        // line with a key that did nothing).
        if let Some(words) = self.lens::<plc::State>().terminal_kind_words(device) {
            out.extend(self.heading(words));
        }
        // Valves put on their positions without a symbol (from the rack, the PLC list, an older project).
        if session.valves_to_draw(device) {
            let label = strings::text(key!("action-fluid-draw-valves")).to_owned();
            out.extend(self.aimed(
                "fluid.draw_valves",
                json!({ "terminal": device.to_string() }),
                label,
            ));
        }
        self.device_medium_entries(session, device, out);
        // A multipin terminal's plug, from any page: Go to the plug where it is drawn, else Draw the plug on an
        // electrical page… (`fluid.draw_plug`), a box with a pin each; and Positions…, the view of its positions.
        if let Some(plug) = session.terminal_plug(device) {
            let label = strings::text(key!("action-plc-positions")).to_owned();
            out.extend(self.aimed("plc.rack_editor", json!({ "station": device.to_string() }), label));
            out.extend(match &plug.drawn {
                Some(place) => self.aimed(
                    "nav.goto",
                    json!({ "text": place }),
                    strings::format(key!("canvas-plug-go"), &[&plug.tag, place]),
                ),
                None => self.aimed(
                    "fluid.draw_plug",
                    json!({ "terminal": device.to_string() }),
                    strings::format(self.plug_draw_key(), &[&plug.tag]),
                ),
            });
        }
        let menu = session.fluid_menu(device);
        if menu.terminal {
            let label = strings::text(key!("action-fluid-generate-overview")).to_owned();
            out.extend(self.aimed(
                "fluid.generate_overview",
                json!({ "station": device.to_string() }),
                label,
            ));
        }
        let occupancy = |module: Uuid, position: u32, occupancy: &Value| {
            json!({ "cmd": SetValveOccupancy::NAME, "params": {
                "module": module.to_string(), "position": position, "occupancy": occupancy } })
        };
        // Add valve: the valve child, then its symbol on the pointer (`fluid.valve_add`).
        let add = |out: &mut Vec<ActionItem>, module: Uuid, position: u32| {
            let label = strings::format(key!("canvas-valve-add"), &[&position.to_string()]);
            let params = json!({ "module": module.to_string(), "position": position });
            out.extend(self.aimed("fluid.valve_add", params, label));
        };
        // An empty position is blanked from the module too.
        let blank = |out: &mut Vec<ActionItem>, module: Uuid, position: u32| {
            let label = strings::format(key!("canvas-valve-blank"), &[&position.to_string()]);
            out.extend(
                self.aimed(
                    "command.run",
                    occupancy(module, position, &json!({ "blank": {} })),
                    label,
                )
                .map(|mut i| {
                    i.icon = Some("circle-x");
                    i
                }),
            );
        };
        for (position, holds) in menu.positions.iter().filter(|_| positions) {
            if *holds != "valve" {
                add(out, device, *position);
            }
            if *holds == "empty" {
                blank(out, device, *position);
            }
        }
        if let Some((module, position, state)) = &menu.own {
            if state == "blank" {
                add(out, *module, *position);
            } else {
                // A valve set spare has its open working ports plugged in the same step, so it asks for nothing.
                let (word, action, run, icon) = if state == "spare" {
                    let used = occupancy(*module, *position, &json!({ "valve": { "state": "used" } }));
                    (key!("canvas-valve-used"), "command.run", used, "circle-check")
                } else {
                    let spare = json!({ "valve": device.to_string(), "spare": true });
                    (
                        key!("canvas-valve-spare"),
                        "fluid.plug_ports",
                        spare,
                        "circle-dot",
                    )
                };
                out.extend(
                    self.aimed(action, run, strings::text(word).to_owned())
                        .map(|mut i| {
                            i.icon = Some(icon);
                            i
                        }),
                );
                let label = strings::format(key!("canvas-valve-blank"), &[&position.to_string()]);
                out.extend(
                    self.aimed(
                        "command.run",
                        occupancy(*module, *position, &json!({ "blank": {} })),
                        label,
                    )
                    .map(|mut i| {
                        i.icon = Some("circle-x");
                        i
                    }),
                );
            }
        }
        for (.., port) in &menu.open_ports {
            let label = strings::format(key!("canvas-port-plug"), &[port]);
            let plug = json!({ "valve": device.to_string(), "port": port });
            out.extend(self.aimed("fluid.plug_ports", plug, label).map(|mut i| {
                i.icon = Some("plug");
                i
            }));
        }
        for (function, idx, port) in &menu.closed_ports {
            let label = strings::format(key!("canvas-port-open"), &[port]);
            let open =
                json!({ "cmd": ClosePort::NAME, "params": { "function": function.to_string(), "idx": idx } });
            out.extend(self.aimed("command.run", open, label).map(|mut i| {
                i.icon = Some("circle-dot");
                i
            }));
        }
        // A cylinder sensor's input entries by its way, on its mark, its electrical symbol and its rows (doc 11 §3.4).
        if let Some(facts) = session.sensor_facts(device) {
            for e in sensor_entries(&facts) {
                out.extend(self.sensor_item(e));
            }
        }
    }

    /// The menu entry of a cylinder sensor's entry `e`, greyed with why where it says.
    fn sensor_item(&self, e: SensorEntry) -> Option<ActionItem> {
        let item = self.aimed(e.action, e.params, strings::text(e.label).to_owned())?;
        Some(match e.greyed {
            Some(why) => ActionItem {
                enabled: false,
                reason: Some(why),
                ..item
            },
            None => item,
        })
    }

    /// The entries of an actuator's row of the Actuator table, for the actuators selected there (the row's own when it
    /// is not among them, doc 11 §3.4): Add sensors…; for their sensors not connected, in table order, Plug into inputs
    /// of each station with free inputs (the driving station first) and Draw on an electrical page…; Unplug for the
    /// plugged ones.
    fn actuator_row_entries(&self, device: Uuid, out: &mut Vec<ActionItem>) {
        let Some(session) = self.project_session() else {
            return;
        };
        let mut actuators = self.lens::<fluid::State>().selected_actuators();
        if !actuators.contains(&device) {
            actuators = vec![device];
        }
        let label = |k: Key<'static>| strings::text(k).to_owned();
        let ids: Vec<String> = actuators.iter().map(Uuid::to_string).collect();
        out.extend(self.aimed(
            "fluid.add_sensors",
            json!({ "actuators": ids }),
            label(key!("action-fluid-add-sensors")),
        ));
        let facts: Vec<SensorFacts> = actuators
            .iter()
            .flat_map(|a| session.actuator_sensors(*a).unwrap_or_default())
            .collect();
        let waiting: Vec<&SensorFacts> = facts
            .iter()
            .filter(|f| f.connection == SensorConnection::None)
            .collect();
        if let Some(first) = waiting.first() {
            let sensors: Vec<String> = waiting.iter().map(|f| f.sensor.to_string()).collect();
            let mut stations: Vec<(Uuid, String, usize)> = Vec::new();
            for c in session.sensor_inputs(first.sensor) {
                match stations.iter_mut().find(|s| s.0 == c.station) {
                    Some(s) => s.2 += 1,
                    None => stations.push((c.station, c.station_tag, 1)),
                }
            }
            for (station, tag, free) in stations {
                out.extend(self.aimed(
                    "fluid.plug_sensor",
                    json!({ "sensors": sensors, "station": station.to_string() }),
                    strings::format(key!("sensor-entry-plug-station"), &[&tag, &free.to_string()]),
                ));
            }
            out.extend(plug_all(first).and_then(|e| self.sensor_item(e)));
            let drawable: Vec<String> = waiting
                .iter()
                .filter(|f| f.electrical.is_some() && f.drawn.is_none())
                .map(|f| f.sensor.to_string())
                .collect();
            if !drawable.is_empty() {
                out.extend(self.aimed(
                    "fluid.draw_sensor",
                    json!({ "sensors": drawable }),
                    label(key!("sensor-entry-draw")),
                ));
            }
        }
        let plugged: Vec<String> = facts
            .iter()
            .filter(|f| matches!(f.connection, SensorConnection::Plugged { .. }))
            .map(|f| f.sensor.to_string())
            .collect();
        if !plugged.is_empty() {
            out.extend(self.aimed(
                "fluid.unplug_sensor",
                json!({ "sensors": plugged }),
                label(key!("sensor-entry-unplug")),
            ));
        }
    }
}

impl Whole {
    /// The entry of solenoid `s` of valve `device`, on the valve's symbol, its rows and its coil's row alike: a terminal
    /// valve's Go to output or its plug pin (never Draw solenoid); a stand-alone valve's Go to solenoid 14
    /// where its coil is drawn, else Draw solenoid 14 on this page… while an electrical page is in front,
    /// on an electrical page… otherwise.
    fn solenoid_entry(
        &self,
        session: &ew_api::Session,
        device: Uuid,
        s: &ew_api::output::ValveSolenoid,
    ) -> Option<ActionItem> {
        match &s.seat {
            Some(ew_api::output::SolenoidSeat::Terminal { channel, .. }) => {
                let output = s.output.clone().unwrap_or_default();
                let label = strings::format(key!("canvas-solenoid-output"), &[&s.name, &output]);
                let params = json!({ "channel": channel.map(|c| c.to_string()) });
                return self.aimed("fluid.go_output", params, label);
            }
            Some(ew_api::output::SolenoidSeat::Multipin {
                terminal,
                terminal_device,
                pin,
                plug,
            }) => {
                return match plug {
                    Some(place) => self.aimed(
                        "nav.goto",
                        json!({ "text": place }),
                        strings::format(key!("canvas-solenoid-pin"), &[&s.name, pin, terminal]),
                    ),
                    None => self.aimed(
                        "fluid.draw_plug",
                        json!({ "terminal": terminal_device.to_string() }),
                        strings::format(self.plug_draw_key(), &[terminal]),
                    ),
                };
            }
            None => {}
        }
        match &s.drawn {
            Some(place) => {
                let tag = session.device_tag(device).unwrap_or_default();
                let words = strings::format(key!("nav-show-solenoid"), &[&tag, &s.name]);
                self.aimed(
                    "nav.show",
                    json!({ "record": s.function.to_string(), "words": words }),
                    strings::format(key!("canvas-solenoid-go"), &[&s.name, place]),
                )
            }
            None => {
                let label = if self.electrical_in_front() {
                    key!("canvas-solenoid-draw-here")
                } else {
                    key!("canvas-solenoid-draw")
                };
                self.aimed(
                    "fluid.draw_solenoid",
                    json!({ "function": s.function.to_string() }),
                    strings::format(label, &[&s.name]),
                )
            }
        }
    }
}

impl Frame {
    /// Whether an electrical (multi-line) page is in front: Draw solenoid and Draw the plug draw there,
    /// and say "on this page…".
    fn electrical_in_front(&self) -> bool {
        self.page_rows()
            .get(self.page_index())
            .is_some_and(|r| r.kind == ew_api::PageType::MultiLine)
    }

    /// The label of Draw the plug of `<terminal>`: on this page…, or on an electrical page… (which asks which).
    fn plug_draw_key(&self) -> Key<'static> {
        if self.electrical_in_front() {
            key!("canvas-plug-draw-here")
        } else {
            key!("canvas-plug-draw")
        }
    }
}

impl Whole {
    /// The function that Place on canvas… of a Devices row places: one no page draws yet. A valve's coil has its own entry
    /// (Draw solenoid…), which draws it as the coil it is.
    pub(crate) fn placed_by_row(&self, kind: NavKind, node: &NavNode) -> Option<Uuid> {
        let function = crate::navigators::undrawn_function(node).filter(|_| kind == NavKind::Devices)?;
        self.project_session()?
            .solenoid_of(function)
            .is_none()
            .then_some(function)
    }

    /// The row of a valve's coil in the Devices list (it offered Location… only): its solenoid's entry
    /// ([`Self::solenoid_entry`]) and Go to the valve, as the coil's own symbol offers; nothing for another function.
    fn coil_row_entries(&self, function: Uuid, out: &mut Vec<ActionItem>) {
        let Some(session) = self.project_session() else {
            return;
        };
        let Some((tag, name, _)) = session.solenoid_of(function) else {
            return;
        };
        let q = session.query();
        let functions = q.functions();
        let Some(device) = function
            .to_string()
            .parse()
            .ok()
            .and_then(|f| functions.get(f))
            .and_then(|f| f.device)
            .map(|d| d.as_uuid())
        else {
            return;
        };
        if let Some(s) = session
            .valve_solenoids(device)
            .into_iter()
            .find(|s| s.function == function)
        {
            out.extend(self.solenoid_entry(session, device, &s));
        }
        let words = strings::format(key!("nav-show-solenoid"), &[&tag, &name]);
        let params = json!({ "record": device.to_string(), "words": words });
        let label = strings::format(key!("canvas-valve-go"), &[&tag]);
        out.extend(self.aimed("nav.show", params, label));
    }
}

impl Whole {
    /// A fluid device's medium: a source chooses it, Medium: `<medium>` for each medium of the project (its
    /// own checked, through its Properties row `device/derived.medium`), then New medium…; any other fluid device names
    /// each medium its ports carry, or that one carries none, each opening its Properties, where the port rows say from
    /// where and what to do.
    fn device_medium_entries(&self, session: &ew_api::Session, device: Uuid, out: &mut Vec<ActionItem>) {
        let Some(media) = session.device_media(device) else {
            return;
        };
        if media.source {
            for (medium, _) in session.media() {
                let words = session.medium_text(medium).map(|t| strings::render(&t));
                let words = words.unwrap_or_default();
                let label = strings::format(key!("canvas-line-medium"), &[&words]);
                let params = json!({ "row": "device/derived.medium", "value": medium.to_string() });
                out.extend(self.aimed("props.set", params, label).map(|mut i| {
                    i.checked = media.defined == Some(medium);
                    i
                }));
            }
            self.lens::<properties::State>()
                .usual_medium_entries("device/derived.medium", session, out);
            out.extend(self.medium_off_entry("device/derived.medium", session.medium_defined_at(device)));
            out.extend(self.menu_item("fluid.medium_new"));
            return;
        }
        // What it carries is a heading; no medium leads to the air supply, where one is chosen (a line with a key
        // that did nothing).
        for carried in &media.carried {
            match carried {
                Some(words) => {
                    let words = strings::render(words);
                    out.extend(self.heading(strings::format(key!("canvas-line-medium"), &[&words])));
                }
                None => match session.fluid_sources().into_iter().next() {
                    Some((tag, place)) => out.extend(self.aimed(
                        "nav.goto",
                        json!({ "text": place }),
                        strings::format(key!("canvas-medium-none-go"), &[&tag]),
                    )),
                    None => out.extend(self.heading(strings::text(key!("canvas-medium-none")).to_owned())),
                },
            }
        }
    }
}

impl Whole {
    /// Delete on a Devices row: `navigator.delete`, greyed
    /// with `edit.delete`'s words where it refuses the device: a strip whose terminal is still drawn, the first in strip
    /// order, and its page.
    fn device_delete_entry(&self, device: Uuid, out: &mut Vec<ActionItem>) {
        let why = self.project.as_ref().and_then(|p| {
            let q = p.session.query();
            let idx = q.idx();
            let strip = device.to_string().parse().ok()?;
            q.devices().get(strip)?.aspects.strip.as_ref()?;
            let mut terminals: Vec<_> = idx
                .terminals_of_strip(strip)
                .filter_map(|t| Some((q.devices().get(t)?.aspects.terminal.as_ref()?.seq, t)))
                .collect();
            terminals.sort_unstable();
            terminals.into_iter().find_map(|(_, t)| {
                let page = idx
                    .functions_of_device(t)
                    .find_map(|f| idx.reps_of_function(f).next())
                    .and_then(|r| q.reps().get(r).map(|r| r.page))?;
                let folio = self
                    .page_rows()
                    .iter()
                    .find(|row| row.id == page.as_uuid())
                    .map(|row| row.folio.clone())
                    .unwrap_or_default();
                Some(strings::format(
                    key!("refusal-edit-delete-strip-drawn"),
                    &[
                        &p.session.device_tag(device).unwrap_or_default(),
                        &p.session.device_tag(t.as_uuid()).unwrap_or_default(),
                        &strings::format(key!("refusal-words-page"), &[&folio]),
                    ],
                ))
            })
        });
        let label = strings::text(key!("canvas-device-delete")).to_owned();
        let params = json!({ "kind": NavKind::Devices.word() });
        out.extend(self.aimed("navigator.delete", params, label).map(|mut i| {
            if let Some(why) = why {
                i.enabled = false;
                i.reason = Some(why);
            }
            i
        }));
    }

    /// A page row's entries, as the Page tab offers them: Open page in a new tab, Title block fields…, Page
    /// properties, New page…, then by the row: on a drawn page Copy pages… and Delete page; on a generated page Delete
    /// report block “<name>” (<folios>), which deletes the block its page is of; on a section's divider page Delete
    /// greyed with the reason (it goes with its section). On a row of a marking of several rows, the marking's entries
    /// instead ([`Whole::marking_fits`]).
    pub(crate) fn page_row_fits(&self, key: &str, out: &mut Vec<ActionItem>) {
        let rows = self.page_rows();
        let row = crate::navigator::PageNavigator::page_of(key, rows).map(|i| &rows[i]);
        let open = json!({ "kind": NavKind::Pages.word(), "key": key, "new_tab": true });
        out.extend(self.aimed(
            "navigator.open",
            open,
            strings::text(key!("action-tab-open")).to_owned(),
        ));
        out.extend(self.menu_item("page.title_block"));
        out.extend(self.aimed(
            "props.focus",
            json!({}),
            strings::text(key!("canvas-page-properties")).to_owned(),
        ));
        // New page… after this page.
        out.extend(self.menu_item("page.new").map(|mut i| {
            i.params = json!({ "at": key });
            i
        }));
        // A layout page moves its layout to another location.
        if let Some(space) = row.and_then(|r| self.lens::<super::pages::State>().page_layout_space(r.id)) {
            out.extend(self.move_layout_entry(space));
        }
        let delete = json!({ "kind": NavKind::Pages.word() });
        // A row of a marking of several rows: Copy pages… and Delete act on the whole marking.
        let mut marked: Vec<usize> = self
            .marks(NavKind::Pages)
            .iter()
            .filter_map(|k| crate::navigator::PageNavigator::page_of(k, rows))
            .collect();
        marked.sort_unstable();
        marked.dedup();
        let marked: Vec<PageRow> = marked.into_iter().map(|i| rows[i].clone()).collect();
        if marked.len() > 1 && row.is_some_and(|r| marked.iter().any(|m| m.id == r.id)) {
            self.marking_fits(&marked, delete, out);
            return;
        }
        match row {
            Some(r) if r.kind == ew_api::PageType::SectionDivider => {
                let label = strings::text(key!("command-page-delete")).to_owned();
                out.extend(self.aimed("navigator.delete", delete, label).map(|mut i| {
                    i.enabled = false;
                    i.reason = Some(strings::text(key!("reason-divider-delete")).to_owned());
                    i
                }));
            }
            Some(r) if let Some(block) = r.block => {
                let folios: Vec<&str> = rows
                    .iter()
                    .filter(|x| x.block == Some(block))
                    .map(|x| x.folio.as_str())
                    .collect();
                let span = match (folios.first(), folios.last()) {
                    (Some(a), Some(b)) if a != b => format!("{a}–{b}"),
                    _ => r.folio.clone(),
                };
                let name = self
                    .project_session()
                    .and_then(|s| s.report_block_name(block, strings::rule_language()))
                    .unwrap_or_default();
                let label = strings::format(key!("canvas-report-block-delete"), &[&name, &span]);
                out.extend(self.aimed("navigator.delete", delete, label));
            }
            _ => {
                // Copy pages… of the marked pages (the right-click marks or selects the row first).
                out.extend(self.menu_item("pages.copy"));
                let label = strings::text(key!("command-page-delete")).to_owned();
                out.extend(self.aimed("navigator.delete", delete, label));
            }
        }
    }

    /// The entries of a row of the Pages list's marking `marked` (several rows): Copy pages… while every marked row is a
    /// page record, and Delete named by how many pages and report blocks go ("Delete 1 page and 1 report block"),
    /// greyed with the reason where a section's divider page is marked.
    fn marking_fits(&self, marked: &[PageRow], delete: Value, out: &mut Vec<ActionItem>) {
        if marked.iter().all(super::navigators::is_record) {
            out.extend(self.menu_item("pages.copy"));
        }
        let goes = super::row_ops::page_delete_targets(marked);
        let label = match &goes {
            Ok(targets) => {
                let count =
                    |kind: ew_api::commands::KindName| targets.iter().filter(|t| t.kind == kind).count();
                let (pages, blocks) = (
                    count(ew_api::commands::KindName::Page),
                    count(ew_api::commands::KindName::ReportBlock),
                );
                let mut parts = Vec::new();
                if pages > 0 {
                    parts.push(strings::format_count(count_key!("canvas-marking-pages"), pages));
                }
                if blocks > 0 {
                    parts.push(strings::format_count(count_key!("canvas-marking-blocks"), blocks));
                }
                strings::format(key!("canvas-marking-delete"), &[&strings::and_list(&parts)])
            }
            Err(_) => strings::text(key!("command-page-delete")).to_owned(),
        };
        out.extend(self.aimed("navigator.delete", delete, label).map(|mut i| {
            if let Err(Outcome::Refused { reason }) = goes {
                i.enabled = false;
                i.reason = Some(strings::render(&reason));
            }
            i
        }));
    }

    /// Go to `<place>`: `navigator.open` on the row `target` of `kind`, labelled with where its first drawable sits (or
    /// the page it opens); disabled with the reason where the row draws nothing.
    fn go_to(&self, kind: NavKind, target: Option<&NavNode>, out: &mut Vec<ActionItem>) {
        let place = target.and_then(|n| {
            let open = n.open.as_ref()?;
            Some(n.drawables.first().map_or_else(
                || {
                    self.page_rows()
                        .iter()
                        .find(|r| r.id == open.page)
                        .map(|r| r.folio.clone())
                        .unwrap_or_default()
                },
                Drawable::place,
            ))
        });
        let item = match (target, place) {
            (Some(n), Some(place)) => self.aimed(
                "navigator.open",
                json!({ "kind": kind.word(), "key": n.key }),
                strings::format(key!("canvas-go-to"), &[&place]),
            ),
            _ => self.menu_item("navigator.open").map(|mut i| {
                i.label = strings::text(key!("canvas-go-to-none")).to_owned();
                i.enabled = false;
                i.reason = Some(strings::text(key!("reason-nav-not-placed")).to_owned());
                i
            }),
        };
        out.extend(item);
    }
}

impl Frame {
    /// The device of a navigator row (`None`: the device selected by its record): its row's first placement's function
    /// and symbol (the main function's first), else its main function.
    fn row_device<'a>(&self, device: Uuid, node: Option<&NavNode>) -> DeviceThing<'a> {
        let session = self.project.as_ref().map(|p| &p.session);
        let first = session
            .zip(node.and_then(|n| n.drawables.first()))
            .and_then(|(s, d)| {
                let q = s.query();
                let rep = q.reps().get(d.record.to_string().parse().ok()?)?;
                Some((rep.functions.first().map(|f| f.as_uuid()), rep.symbol.as_uuid()))
            });
        let (function, symbol) = match first {
            Some((function, symbol)) => (function, Some(symbol)),
            None => (
                session.and_then(|s| s.main_function(device)).map(|(f, _)| f),
                None,
            ),
        };
        DeviceThing {
            device,
            function,
            symbol,
            here: None,
        }
    }
}

impl Whole {
    /// The cross-reference printed beside `rep` (its own, nearest to its body's middle within [`LINK_REACH`]) as
    /// `nav.follow`'s parameters at its middle, and the cell or folio it leads to; `None` when none prints there.
    fn rep_link(&self, rep: &TableRep) -> Option<(Value, String)> {
        let page = self.canvas()?.page();
        let a = page.snapper.page_to_sheet((rep.body[0], rep.body[1]));
        let b = page.snapper.page_to_sheet((rep.body[2], rep.body[3]));
        let (x0, x1) = (a.0.min(b.0) - LINK_REACH, a.0.max(b.0) + LINK_REACH);
        let (y0, y1) = (a.1.min(b.1) - LINK_REACH, a.1.max(b.1) + LINK_REACH);
        let mid = ((a.0 + b.0) / 2, (a.1 + b.1) / 2);
        let (at, label) = page
            .links
            .iter()
            .filter_map(|l| Some((crate::canvas::rect_centre(l.rect), l.label()?)))
            .filter(|((x, y), _)| (x0..=x1).contains(x) && (y0..=y1).contains(y))
            .min_by_key(|(p, _)| crate::tools::dist2(*p, mid))?;
        let mm = |v: i64| v as f64 / 1e6;
        Some((json!({"x_mm": mm(at.0), "y_mm": mm(at.1)}), label))
    }
}

/// Where a row of the Project structure navigator sits, read from its hierarchical key (`aspect:function`,
/// `aspect:function/unassigned:function/page:<uuid>`, `aspect:location/structure_node:<uuid>/layout:<uuid>`).
#[derive(Debug, Default, PartialEq, Eq)]
struct StructurePlace {
    /// The aspect word of the root the row is under (`function`, `location`, ...).
    aspect: Option<String>,
    /// The row is an aspect root itself (`aspect:<word>`, no parent).
    root: bool,
    /// The row is an `Unassigned` bucket itself.
    bucket: bool,
    /// The row is inside an `Unassigned` bucket.
    under_unassigned: bool,
}

/// A segment of a navigator key without its `#n` de-duplication suffix.
fn bare_segment(s: &str) -> &str {
    s.split('#').next().unwrap_or(s)
}

fn structure_row_place(node: &NavNode) -> StructurePlace {
    let segments: Vec<&str> = node.key.split('/').map(bare_segment).collect();
    let facet = |name: &str| {
        node.facets
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.clone())
    };
    let aspect = segments
        .first()
        .and_then(|s| s.strip_prefix("aspect:"))
        .map(str::to_owned)
        .or_else(|| facet("aspect"));
    let last = segments.last().copied().unwrap_or_default();
    let n = segments.len();
    StructurePlace {
        aspect,
        root: n == 1 && last.starts_with("aspect:"),
        bucket: last.starts_with("unassigned:"),
        under_unassigned: segments[..n.saturating_sub(1)]
            .iter()
            .any(|s| s.starts_with("unassigned:")),
    }
}
