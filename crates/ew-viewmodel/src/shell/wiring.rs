// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The tool host's duties: arming the Wire tool and the keyboard route editor, the junction
//! sequence editor popup and its commits, the crossings and wire-number settings (Show wire numbers on the pages also as a row of
//! the project's Properties), and the Wire tool's live region.
//!
//! **Reads.** The junction editor reads the page tables the canvas already holds and `Session::junction_wires` once
//! per (session, revision, junction) while it is open; the Wire tool and the proposals read nothing.
//!
//! **Commits** go through the tool's commit path (`execute_with` in the window, `run_script` headless), one
//! `junction.edit` per change.

use std::sync::Arc;

use ew_api::commands::{ApplyLayout, EndpointParam, WiringChoice};
use ew_api::output::{Id, PageRow};
use ew_api::symbols::schema::{BevelSpec, Connection, Extra, JunctionStyle};
use ew_api::window::OffCardBind;
use ew_dl::EntityRef;
use serde_json::{Map, Value, json};

use super::{Outcome, failed, flag, string_param};
use crate::key;
use crate::properties::{PropRow, PropertySheet, RowAction, RowValue};
use crate::shell::Frame;
use crate::shell::whole::Whole;
use crate::strings;
use crate::strings::Key;
use crate::tools::{
    CanvasEvent, EntityKind, JunctionEditor, Tool, WireKind, WireTool, orient2, selection_kinds,
};
use ew_api::commands::BindChannel;
use ew_api::commands::Command as _;
use ew_api::commands::EditJunction;
use ew_api::commands::SetProjectSettings;

/// The routes of a Route card's `layout.apply`, by connection, as points in page nm (the card's ghost).
fn route_ghost(plan: &ApplyLayout) -> Vec<(ew_api::output::Uuid, Vec<(i64, i64)>)> {
    (plan.routes.iter())
        .map(|r| {
            (
                r.connection.as_uuid(),
                r.route.iter().map(|p| (p.x.0, p.y.0)).collect(),
            )
        })
        .collect()
}

impl Frame {
    // -----------------------------------------------------------------------------------------------------------
    // Getters

    /// The junction sequence editor, while open.
    pub fn junction_editor(&self) -> Option<&JunctionEditor> {
        self.tools.junction_editor.as_ref()
    }

    /// The text of a canvas key the host refused, shown in place of the tool's hint until the next canvas input.
    pub fn tool_notice(&self) -> Option<String> {
        self.tools.notice.as_ref().and_then(crate::strings::Kept::words)
    }
}

impl Whole {
    /// Which way the handle under the pointer moves, while Select is idle and a press there would drag a segment or a
    /// bend of the selected line (the window's pointer shape over it); `None` elsewhere.
    pub fn grip_under_pointer(&self) -> Option<crate::tools::route_edit::GripMove> {
        if self.tools.tool.name() != "select" || self.tools.tool.state() != "idle" {
            return None;
        }
        let c = self.canvas()?;
        let at = c.pointer()?;
        let page = c.page();
        let cx = crate::tools::ToolCx {
            page,
            points_per_nm: c.points_per_nm(),
            pane: c.pane(),
            snapper: &page.snapper,
            selection: &self.tools.selection,
            layout: self.tools.layout_options,
            connect_on_move: self.tools.connect_on_move,
        };
        crate::tools::route_edit::part_at(&cx, at)
            .map(|(_, line, part)| crate::tools::route_edit::grip_move(&line, part))
    }

    /// Which way the grip of the selected box under the pointer resizes it, while Select is idle (the window's pointer
    /// shape over it before the press); `None` elsewhere.
    pub fn box_grip_under_pointer(&self) -> Option<crate::tools::black_box::GripResize> {
        if self.tools.tool.name() != "select" || self.tools.tool.state() != "idle" {
            return None;
        }
        let c = self.canvas()?;
        let at = c.pointer()?;
        let page = c.page();
        let cx = crate::tools::ToolCx {
            page,
            points_per_nm: c.points_per_nm(),
            pane: c.pane(),
            snapper: &page.snapper,
            selection: &self.tools.selection,
            layout: self.tools.layout_options,
            connect_on_move: self.tools.connect_on_move,
        };
        let rep = crate::tools::black_box::selected_black_box(&cx)?;
        match crate::tools::black_box::handle_at(&cx, rep, at)? {
            crate::tools::black_box::BoxHandle::Grip(k) => {
                crate::tools::black_box::grip_resize(&rep.black_box.as_ref()?.outline, k)
            }
            crate::tools::black_box::BoxHandle::Pin(_) => None,
        }
    }

    /// Whether a fluid line is selected on the page shown.
    pub fn fluid_line_selected(&self) -> bool {
        self.canvas().is_some_and(|c| {
            let t = &c.page().tables;
            selection_kinds(&self.tools.selection, t)
                .iter()
                .any(|(e, _)| t.connections.iter().any(|c| c.id == e.0 && c.kind == "fluid"))
        })
    }
}

impl Frame {
    /// Whether the project prints every wire's number on the page (`settings.extra.drawing.wire_numbers`).
    pub fn wire_numbers_on(&self) -> bool {
        self.project.as_ref().is_some_and(|p| {
            p.session
                .query()
                .project()
                .settings
                .extra
                .get("drawing")
                .and_then(|d| d.get("wire_numbers"))
                .and_then(Value::as_bool)
                == Some(true)
        })
    }

    /// Whether the project numbers its wires by potential (`settings.extra.drawing.wire_numbering`, doc 08 §5.2).
    pub fn wire_numbering_per_potential(&self) -> bool {
        self.project.as_ref().is_some_and(|p| {
            p.session
                .query()
                .project()
                .settings
                .extra
                .get("drawing")
                .and_then(|d| d.get("wire_numbering"))
                .and_then(Value::as_str)
                == Some("per_potential")
        })
    }

    /// Whether the project draws crossings as hops (`settings.extra.drawing.crossings`).
    pub fn crossings_hops(&self) -> bool {
        self.crossings_word() == Some("hops")
    }

    /// The project's `crossings` setting when it is set: `hops` or `plain` (absent: `None`, drawn plain).
    pub fn crossings_word(&self) -> Option<&'static str> {
        let p = self.project.as_ref()?;
        let q = p.session.query();
        match q
            .project()
            .settings
            .extra
            .get("drawing")
            .and_then(|d| d.get("crossings"))
            .and_then(Value::as_str)
        {
            Some("hops") => Some("hops"),
            Some("plain") => Some("plain"),
            _ => None,
        }
    }

    /// The project's `marker_mode` setting when it is set: `all`, `deviations`,
    /// `explicit` or `none`; `per_wire` for an absent or unknown one.
    pub fn marker_mode_word(&self) -> &'static str {
        let Some(p) = &self.project else {
            return "per_wire";
        };
        let q = p.session.query();
        match q
            .project()
            .settings
            .extra
            .get("drawing")
            .and_then(|d| d.get("marker_mode"))
            .and_then(Value::as_str)
        {
            Some("all") => "all",
            Some("deviations") => "deviations",
            Some("explicit") => "explicit",
            Some("none") => "none",
            _ => "per_wire",
        }
    }

    /// The ghost route of the active Wire tool while it routes (page nm); `None` for another tool.
    pub fn wire_ghost_route(&mut self) -> Option<Vec<(i64, i64)>> {
        self.tools
            .tool
            .as_any_mut()
            .and_then(|a| a.downcast_mut::<WireTool>())
            .and_then(|w| w.ghost_route().map(<[(i64, i64)]>::to_vec))
    }

    /// How many times the active Wire tool ran the router (the exact-count tests); `None` for another
    /// tool.
    pub fn wire_route_calls(&mut self) -> Option<u64> {
        self.tools
            .tool
            .as_any_mut()
            .and_then(|a| a.downcast_mut::<WireTool>())
            .map(|w| w.route_calls())
    }

    /// Whether the focused page's type autoconnects (doc 06 §2.2: multi-line and single-line pages; fluid pages, whose
    /// fluid ports autoconnect with fluid lines).
    pub(super) fn page_autoconnects(&self) -> bool {
        matches!(
            self.page_rows().get(self.page_index()).map(|r| &r.kind),
            Some(ew_api::PageType::MultiLine | ew_api::PageType::SingleLine | ew_api::PageType::Fluid)
        )
    }

    // -----------------------------------------------------------------------------------------------------------
    // The Wire tool and the route editor

    /// The connection kind the Wire tool draws on the focused page (doc 06 §2.2): `Ok(None)` a wire on a multi-line
    /// page, `Ok(Some("overview"))` on a single-line (the MVP kind), overview or assembly-overview page,
    /// `Ok(Some("fluid"))` (a working line, `{"fluid": {}}`) on a fluid page, `Ok(Some("bus"))` (`{"bus": {}}`) on a
    /// bus-topology page; refused on every page type whose Wire tool creates nothing.
    pub fn wire_kind(&self) -> Result<Option<WireKind>, Key<'static>> {
        match self.page_rows().get(self.page_index()).map(|r| &r.kind) {
            Some(ew_api::PageType::MultiLine) => Ok(None),
            Some(
                ew_api::PageType::SingleLine
                | ew_api::PageType::Overview
                | ew_api::PageType::AssemblyOverview,
            ) => Ok(Some(WireKind::Overview)),
            Some(ew_api::PageType::Fluid) => Ok(Some(WireKind::Fluid)),
            Some(ew_api::PageType::BusTopology) => Ok(Some(WireKind::Bus)),
            _ => Err(key!("reason-no-wire-kind")),
        }
    }
}

impl Whole {
    /// `tool.wire` (W): arms the Wire tool with the page type's connection kind; on a fluid page the Tube tool drawing
    /// working lines with the tube its card chose last (`tool.fluid_line`).
    pub(crate) fn act_tool_wire(&mut self) -> Outcome {
        match self.wire_kind() {
            Ok(Some(WireKind::Fluid)) => {
                let mut p = serde_json::Map::new();
                p.insert("line_kind".into(), serde_json::json!("working"));
                self.act_tool_fluid_line(&p)
            }
            Ok(kind) => {
                self.activate_tool(Box::new(WireTool::new().with_kind(kind)));
                Outcome::Done
            }
            Err(reason_key) => Outcome::Refused {
                reason: reason_key.into(),
            },
        }
    }
}

impl Whole {
    /// The live region of the Wire tool while it routes: `Wire: routing from <label>. …`.
    pub(super) fn announce_wire(&mut self) {
        let label = self
            .with_tool_cx(|t, _| {
                t.as_any_mut()
                    .and_then(|a| a.downcast_mut::<WireTool>())
                    .and_then(|w| w.start_label().map(str::to_owned))
            })
            .flatten();
        if let Some(label) = label {
            // The keys from the keymap, as the routing hint names them.
            let back = crate::command_bar::key_name(self, crate::tools::BACK);
            let escape = crate::command_bar::key_name(self, crate::tools::ESCAPE);
            self.tools.announcement = Some(strings::format(
                key!("announce-wire-routing"),
                &[&label, &back, &escape],
            ));
        }
    }
}

// -----------------------------------------------------------------------------------------------------------
// The junction sequence editor

impl Whole {
    /// The cell text of a page point of the focused page (`?` outside the frame grid).
    fn cell_of_page_point(&self, p: (i64, i64)) -> String {
        self.canvas()
            .and_then(|c| {
                let page = c.page();
                page.cell_text(page.snapper.page_to_sheet(p))
            })
            .unwrap_or_else(|| "?".to_owned())
    }

    /// Reads the editor of junction `j` from the focused page's tables (the physical wires once per revision).
    fn read_junction_editor(&mut self, j: EntityRef, row: usize) -> Option<JunctionEditor> {
        let rev = (self.project_epoch()?, self.revision()?);
        let tables = Arc::clone(&self.canvas()?.page().tables);
        let wires = match &self.tools.junction_editor {
            Some(e) if e.junction == j && e.rev == rev => e.wires.clone(),
            _ => {
                let w = self.project.as_ref()?.session.junction_wires(j.0);
                self.count(|c| c.junction_wires += 1);
                w
            }
        };
        let cells: Vec<((i64, i64), String)> = tables
            .junctions
            .iter()
            .map(|x| (x.at, self.cell_of_page_point(x.at)))
            .collect();
        let cell_of = |p: (i64, i64)| {
            cells
                .iter()
                .find(|(at, _)| *at == p)
                .map_or_else(|| "?".to_owned(), |(_, c)| c.clone())
        };
        JunctionEditor::read(&tables, j, &cell_of, wires, rev, row)
    }

    /// `junction.open`: the editor of exactly one selected junction (the registry disables it otherwise, naming
    /// what to select). A script selects the junction first (`select.set` with its ID). With `junction` (a finding's fix)
    /// the page of that junction shows and it is selected first.
    pub(crate) fn act_junction_open(&mut self, p: &Map<String, Value>) -> Outcome {
        if let Some(id) = or_return!(string_param(p, "junction")) {
            let found = id.parse::<ew_api::output::Uuid>().ok().and_then(|u| {
                let q = self.project.as_ref()?.session.query();
                let page = q.junctions().get(id.parse().ok()?)?.page.as_uuid();
                Some((u, crate::canvas::PageId(ew_dl::Destination::Page(page))))
            });
            let Some(((junction, page), g)) = found.zip(self.area.as_ref().map(|a| a.focused)) else {
                return Outcome::refused(key!("reason-one-junction"));
            };
            self.land(g, page, &[junction], None);
        }
        let Some(c) = self.canvas() else {
            return Outcome::refused(key!("reason-no-page"));
        };
        let tables = Arc::clone(&c.page().tables);
        let js: Vec<EntityRef> = selection_kinds(&self.tools.selection, &tables)
            .into_iter()
            .filter(|(_, k)| *k == EntityKind::Junction)
            .map(|(e, _)| e)
            .collect();
        let [j] = js.as_slice() else {
            return Outcome::refused(key!("reason-one-junction"));
        };
        match self.read_junction_editor(*j, 0) {
            Some(e) => {
                self.palette = None;
                self.tools.picker = None;
                self.tools.junction_editor = Some(e);
                Outcome::Done
            }
            None => Outcome::refused(key!("reason-one-junction")),
        }
    }
}

impl Whole {
    /// Commits `junction.edit` of the open editor with `members`, then reads the editor again with `row` focused.
    fn junction_commit(&mut self, change: impl FnOnce(&mut EditJunction), row: usize) -> Outcome {
        let Some(editor) = self.tools.junction_editor.clone() else {
            return Outcome::refused(key!("reason-no-junction-editor"));
        };
        let mut cmd = EditJunction {
            junction: Id::from_uuid(editor.junction.0),
            style: None,
            wiring: None,
            sequence: None,
        };
        change(&mut cmd);
        let out = self.run_commit(&cmd);
        self.sync_views();
        match self.read_junction_editor(editor.junction, row) {
            Some(e) => self.tools.junction_editor = Some(e),
            None => self.tools.junction_editor = None,
        }
        out
    }

    /// `junction.member {from, to}` (Alt+Up, Alt+Down in the popup): moves a member of the sequence.
    pub(crate) fn act_junction_member(&mut self, p: &Map<String, Value>) -> Outcome {
        let Some(editor) = &self.tools.junction_editor else {
            return Outcome::refused(key!("reason-no-junction-editor"));
        };
        let index = |name: &str| {
            p.get(name)
                .and_then(Value::as_u64)
                .and_then(|v| usize::try_from(v).ok())
        };
        let (Some(from), Some(to)) = (index("from"), index("to")) else {
            return failed(key!("error-missing-param"), &["from"]);
        };
        let Some(seq) = editor.reordered(from, to) else {
            return Outcome::refused(key!("reason-junction-member"));
        };
        let ids: Vec<Id<Connection>> = seq.iter().map(|c| Id::from_uuid(c.0)).collect();
        self.junction_commit(|edit| edit.sequence = Some(ids), to)
    }

    /// `junction.style {style, orient?}`: `dot` or `bevel` with its orientation (0 to 7).
    pub(crate) fn act_junction_style(&mut self, p: &Map<String, Value>) -> Outcome {
        let Some(editor) = &self.tools.junction_editor else {
            return Outcome::refused(key!("reason-no-junction-editor"));
        };
        let style = match string_param(p, "style") {
            Ok(Some(s)) => s.to_owned(),
            Ok(None) => return failed(key!("error-missing-param"), &["style"]),
            Err(e) => return e,
        };
        let orient = match p.get("orient") {
            None => editor.bevel_orient,
            Some(v) => match v.as_u64().and_then(|o| u8::try_from(o).ok()).filter(|o| *o < 8) {
                Some(o) => o,
                None => return failed(key!("error-bad-param"), &["orient"]),
            },
        };
        let style = match style.as_str() {
            "dot" => JunctionStyle::Dot,
            "bevel" => JunctionStyle::Bevel(BevelSpec {
                orient: orient2(orient),
                extra: Extra::default(),
            }),
            _ => return failed(key!("error-bad-param"), &["style"]),
        };
        let row = editor.row;
        self.junction_commit(|edit| edit.style = Some(style), row)
    }

    /// `junction.wiring {wiring}`: `star`, `chain` or `style_default`.
    pub(crate) fn act_junction_wiring(&mut self, p: &Map<String, Value>) -> Outcome {
        let Some(editor) = &self.tools.junction_editor else {
            return Outcome::refused(key!("reason-no-junction-editor"));
        };
        let wiring = match string_param(p, "wiring") {
            Ok(Some("star")) => WiringChoice::Star,
            Ok(Some("chain")) => WiringChoice::Chain,
            Ok(Some("style_default")) => WiringChoice::StyleDefault,
            Ok(Some(_)) => return failed(key!("error-bad-param"), &["wiring"]),
            Ok(None) => return failed(key!("error-missing-param"), &["wiring"]),
            Err(e) => return e,
        };
        let row = editor.row;
        self.junction_commit(|edit| edit.wiring = Some(wiring), row)
    }
}

impl Frame {
    /// The focused row of the editor (the popup's Up and Down; no command).
    pub fn set_junction_row(&mut self, row: usize) {
        if let Some(e) = &mut self.tools.junction_editor {
            e.row = row.min(e.members.len().saturating_sub(1));
        }
    }
}

impl Whole {
    /// Keeps the open editor on its page: closed when the page changed or the junction is gone, read again after a
    /// new revision (the end of a dispatch).
    pub(super) fn sync_junction_editor(&mut self) {
        let Some(editor) = self.tools.junction_editor.clone() else {
            return;
        };
        let now = self.project_epoch().zip(self.revision());
        if now == Some(editor.rev) {
            return;
        }
        self.tools.junction_editor = self.read_junction_editor(editor.junction, editor.row);
    }
}

// -----------------------------------------------------------------------------------------------------------
// Crossings

impl Whole {
    /// `project.crossings {on?}`: commits the drawing setting (`project.settings.set`) with `crossings: hops`, or with `null` (the
    /// member removed: plain, as a project without the setting) to turn it off; without `on` it toggles.
    pub(crate) fn act_crossings(&mut self, p: &Map<String, Value>) -> Outcome {
        let on = if p.contains_key("on") {
            flag(p, "on")
        } else {
            !self.crossings_hops()
        };
        let crossings = if on { json!("hops") } else { Value::Null };
        let cmd = SetProjectSettings {
            member: "drawing".to_owned(),
            value: json!({ "crossings": crossings }),
            copies: Vec::new(),
        };
        self.run_commit(&cmd)
    }

    /// `project.wire_numbers {on?}` (Draw ▸ Connect ▸ Show wire numbers on the pages): commits the drawing setting (`project.settings.set`)
    /// with `wire_numbers: true`, or with `null` (the member removed: no numbers, as a project without the setting) to
    /// turn it off; without `on` it toggles. The pages, the PDF and print follow the setting; a toast says what it now
    /// is, for the whole project.
    pub(crate) fn act_wire_numbers(&mut self, p: &Map<String, Value>) -> Outcome {
        let on = if p.contains_key("on") {
            flag(p, "on")
        } else {
            !self.wire_numbers_on()
        };
        let cmd = SetProjectSettings {
            member: "drawing".to_owned(),
            value: json!({ "wire_numbers": if on { json!(true) } else { Value::Null } }),
            copies: Vec::new(),
        };
        let out = self.run_commit(&cmd);
        if out == Outcome::Done {
            let said = if on {
                key!("toast-wire-numbers-on")
            } else {
                key!("toast-wire-numbers-off")
            };
            self.notify(strings::text(said).to_owned(), true);
        }
        out
    }

    /// `project.wire_numbering {on?}` (Draw ▸ Connect ▸ Number wires by potential, doc 08 §5.2): commits
    /// the drawing setting (`project.settings.set`) with `wire_numbering: per_potential` (every wire of a potential prints its potential's
    /// code), or with `null` (each wire its own number) to turn it off; without `on` it toggles. A toast says what the
    /// wires now get, and while Show wire numbers on the pages is off that the numbers show once it is on.
    pub(crate) fn act_wire_numbering(&mut self, p: &Map<String, Value>) -> Outcome {
        let on = if p.contains_key("on") {
            flag(p, "on")
        } else {
            !self.wire_numbering_per_potential()
        };
        let cmd = SetProjectSettings {
            member: "drawing".to_owned(),
            value: json!({ "wire_numbering": if on { json!("per_potential") } else { Value::Null } }),
            copies: Vec::new(),
        };
        let out = self.run_commit(&cmd);
        if out == Outcome::Done {
            let said = if on {
                key!("toast-wire-numbering-potential")
            } else {
                key!("toast-wire-numbering-own")
            };
            // While the pages print no numbers: said, with Show wire numbers.
            if self.wire_numbers_on() {
                self.notify(strings::text(said).to_owned(), true);
            } else {
                let show = self.session_offer(
                    "show_wire_numbers",
                    key!("note-action-show-wire-numbers"),
                    vec![("project.wire_numbers", json!({ "on": true }))],
                );
                let sentences = vec![
                    strings::text(said).to_owned(),
                    strings::text(key!("note-wire-number-hidden")).to_owned(),
                ];
                self.notes
                    .push(crate::notifications::Note::of("wire_numbers", sentences).offering([show]));
            }
        }
        out
    }
}

impl Frame {
    /// The row key of Show wire numbers on the pages in the project's Properties ([`Frame::wire_numbers_in_row`]).
    pub(super) const WIRE_NUMBERS_ROW: &'static str = "project/settings.drawing.wire_numbers";

    /// The project's sheet gets Show wire numbers on the pages as a checkbox, which the project's face puts under
    /// Drawing, open (the switch looked for there and under the filter "wire"); ticking it runs `project.wire_numbers`
    /// (properties' `commit_text`).
    pub(super) fn wire_numbers_in_row(&self, sheet: &mut PropertySheet) {
        let on = self.wire_numbers_on();
        for section in sheet.sections.iter_mut().filter(|s| s.kind == "project") {
            let Some(model) = section.rows.first().cloned() else {
                continue;
            };
            section.rows.push(PropRow {
                key: Self::WIRE_NUMBERS_ROW.to_owned(),
                path: "settings.drawing.wire_numbers".to_owned(),
                category: crate::properties::Category::Other,
                depth: 0,
                ty: crate::properties::FieldType::Bool,
                value: RowValue::One {
                    json: Value::Bool(on),
                    text: on.to_string(),
                },
                actions: vec![RowAction::Edit],
                route: crate::properties::EditRoute::Command {
                    command: SetProjectSettings::NAME.to_owned(),
                },
                identifier: false,
                source: None,
                named_reference: false,
                label: ew_api::Text::from(key!("field-project-settings-drawing-wire-numbers")).into(),
                link: None,
                note: None,
                words: Vec::new(),
                ..model
            });
        }
    }
}

impl Whole {
    /// Show wire numbers on the pages ticked or cleared in the project's Properties: `project.wire_numbers` with `on`; `None` for
    /// another row.
    pub(super) fn commit_wire_numbers_row(&mut self, key: &str, text: &str) -> Option<Outcome> {
        if key != Frame::WIRE_NUMBERS_ROW {
            return None;
        }
        // The checkbox sends `yes` or `no`, as for every other yes-or-no row.
        let on = match text.trim().to_ascii_lowercase().as_str() {
            "true" | "yes" | "1" => true,
            "false" | "no" | "0" => false,
            _ => return Some(failed(key!("error-bad-param"), &["value"])),
        };
        let mut p = Map::new();
        p.insert("on".to_owned(), Value::Bool(on));
        let out = self.act_wire_numbers(&p);
        match &out {
            Outcome::Failed { message } => self.error_under_row(key.to_owned(), message.clone()),
            _ => {
                self.property_grid.edit = None;
                self.property_grid.error = None;
            }
        }
        Some(out)
    }

    /// `project.plc_addresses_at_terminals {on?}` (Project ▸ Channel addresses at terminals, FR-PLC-018, doc 10 §3.5):
    /// commits the drawing setting (`project.settings.set`) with `plc_address_at_terminals: true`, or `null` to turn it off; without `on` it
    /// toggles. A terminal on a traced channel's path then prints the channel's address in its `PlcAddress` slot.
    pub(crate) fn act_plc_addresses_at_terminals(&mut self, p: &Map<String, Value>) -> Outcome {
        let on = if p.contains_key("on") {
            flag(p, "on")
        } else {
            !self.plc_addresses_at_terminals_on()
        };
        let cmd = SetProjectSettings {
            member: "drawing".to_owned(),
            value: json!({ "plc_address_at_terminals": if on { json!(true) } else { Value::Null } }),
            copies: Vec::new(),
        };
        self.run_commit(&cmd)
    }
}

impl Frame {
    /// Whether the project prints Channel addresses at terminals (the drawing setting `plc_address_at_terminals`).
    pub fn plc_addresses_at_terminals_on(&self) -> bool {
        self.project.as_ref().is_some_and(|p| {
            p.session
                .query()
                .project()
                .settings
                .extra
                .get("drawing")
                .and_then(|d| d.get("plc_address_at_terminals"))
                .and_then(Value::as_bool)
                == Some(true)
        })
    }

    /// The refusal of a channel drop whose module no electrical page draws yet: none of its pins is on a page to bind,
    /// so the toast says how the module gets onto one (its row's Place here). `None` for a module drawn on one.
    fn refuse_undrawn_module(&mut self, channel: ew_api::output::Uuid) -> Option<Outcome> {
        let session = self.project_session()?;
        let module = session.channel_module(channel)?;
        let station = session.plc_station_of(module)?;
        if !session.off_electrical_pages(station).contains(&module) {
            return None;
        }
        let tag = session.device_tag(module).unwrap_or_default();
        let text = strings::format(key!("toast-bind-module-undrawn"), &[&tag]);
        self.notify_toned(text, crate::notifications::NoteTone::Warning);
        Some(Outcome::refused(key!("reason-bind-module-undrawn")))
    }
}

impl Whole {
    /// `navigator.bind {channel, x_mm, y_mm, group?}` (FR-PLC-020): a PLC channel row dropped on the
    /// canvas at the sheet point. The connection point under it, resolved as the Wire tool resolves its targets (the
    /// nearest CP within [`crate::pointer::CP_SNAP_PT`] screen points), takes the channel: one `plc.bind_channel` with `endpoint: {cp: {function,
    /// idx}}`, whose own rules decide. A drop with no CP under it is refused with `reason-drop-on-cp`; for a channel
    /// whose module no electrical page draws yet, with the way to draw it ([`Self::refuse_undrawn_module`]).
    ///
    /// A CP off the channel's card (`Session::off_card_bind`) is reached in the model's terms: a device
    /// **wired** to one channel pin of the card binds the channel to that pin (wired to two or more, the drop is
    /// refused with `reason-bind-wired-pins` and a toast naming the pins, so that the channel is dropped on the pin
    /// meant); a device not wired to the card, when the card is a valve terminal with a free position, is attached
    /// there (`assembly.attach`) and then bound where it was dropped, two commands and two undo steps that the toast
    /// names; **neither** is refused before the commit with `reason-bind-off-card` and a toast that says what to do.
    /// A bind that unbinds another channel (FR-PLC-005) names it in the toast by its address and the pin.
    pub(crate) fn act_navigator_bind(&mut self, p: &Map<String, Value>) -> Outcome {
        let channel = match string_param(p, "channel") {
            Ok(Some(c)) => c.trim().trim_start_matches("id:").to_owned(),
            Ok(None) => return failed(key!("error-missing-param"), &["channel"]),
            Err(e) => return e,
        };
        let Ok(ch) = channel.parse::<ew_api::output::Uuid>() else {
            return failed(key!("error-bad-param"), &["channel"]);
        };
        let at = match super::canvas_actions::point_mm(p) {
            Ok(Some(at)) => at,
            Ok(None) => return failed(key!("error-missing-param"), &["x_mm"]),
            Err(e) => return e,
        };
        let g = or_return!(self.group_param(p));
        if let Some(a) = &mut self.area
            && a.focused != g
        {
            a.focused = g;
        }
        let Some(c) = self.canvas() else {
            return Outcome::refused(key!("reason-no-page"));
        };
        let (page, ppn, pane) = (Arc::clone(c.page()), c.points_per_nm(), c.pane());
        let cx = crate::tools::ToolCx {
            page: &page,
            points_per_nm: ppn,
            pane,
            snapper: &page.snapper,
            selection: &self.tools.selection,
            layout: self.tools.layout_options,
            connect_on_move: self.tools.connect_on_move,
        };
        let crate::tools::wire::WireTarget::Cp { function, idx, .. } =
            crate::tools::wire::resolve_target(&cx, at, false)
        else {
            return self
                .refuse_undrawn_module(ch)
                .unwrap_or_else(|| Outcome::refused(key!("reason-drop-on-cp")));
        };
        let pr = or_return!(crate::shell::gated(&self.project));
        // (where the channel binds, the device wired to that card pin, the attachment: device, tag, card, card tag,
        // position)
        type Attach = (ew_api::output::Uuid, String, ew_api::output::Uuid, String, u32);
        let (target, wired_to, attach): ((ew_api::output::Uuid, u16), Option<String>, Option<Attach>) =
            match pr.session.off_card_bind(ch, function.0, idx) {
                // A valve's symbol stands for its internal coil.
                None => (
                    pr.session
                        .valve_coil_target(ch, function.0, idx)
                        .unwrap_or((function.0, idx)),
                    None,
                    None,
                ),
                Some(OffCardBind::Wired { device, card, pins }) => match pins.as_slice() {
                    [pin] => ((pin.function, pin.idx), Some(device), None),
                    _ => {
                        let list: Vec<String> = pins
                            .iter()
                            .map(|p| crate::describe::pin_in_sentence(&p.label))
                            .collect();
                        let text = strings::format(
                            key!("toast-bind-wired-pins"),
                            &[&device, &card, &pins.len().to_string(), &list.join(", ")],
                        );
                        self.notify_toned(text, crate::notifications::NoteTone::Warning);
                        return Outcome::refused(key!("reason-bind-wired-pins"));
                    }
                },
                Some(OffCardBind::Attach {
                    device,
                    tag,
                    card,
                    card_tag,
                    position,
                }) => (
                    // Its symbol stands for its internal coil here too; a coil to wire is refused by the command.
                    pr.session
                        .valve_coil_target(ch, function.0, idx)
                        .unwrap_or((function.0, idx)),
                    None,
                    Some((device, tag, card, card_tag, position)),
                ),
                // Refused here in words, by the rule the command applies (`is_on_module`), not left to the
                // command's error with record IDs; the words say what to do.
                Some(OffCardBind::Neither {
                    device,
                    card,
                    valve_terminal,
                }) => {
                    if let Some(out) = self.refuse_undrawn_module(ch) {
                        return out;
                    }
                    let text = match (device.is_empty(), valve_terminal) {
                        (true, _) => strings::format(key!("toast-bind-off-card-untagged"), &[&card]),
                        (false, false) => strings::format(key!("toast-bind-off-card"), &[&device, &card]),
                        (false, true) => strings::format(key!("toast-bind-no-position"), &[&device, &card]),
                    };
                    self.notify_toned(text, crate::notifications::NoteTone::Warning);
                    return Outcome::refused(key!("reason-bind-off-card"));
                }
            };
        // The channels the bind unbinds (FR-PLC-005), named in the toast by their addresses.
        let words = pr.session.channel_words(ch).unwrap_or_default();
        let pin = crate::describe::pin_in_sentence(&pr.session.cp_text(target.0, target.1));
        let displaced: Vec<String> = pr
            .session
            .channels_bound_at(target.0, target.1, ch)
            .into_iter()
            .filter_map(|o| pr.session.channel_words(o))
            .collect();
        // A device wired off the card is attached to it by the same command, one undo step.
        let cmd = BindChannel {
            channel: Id::from_uuid(ch),
            endpoint: Some(EndpointParam::Cp {
                function: Id::from_uuid(target.0),
                idx: target.1,
            }),
            attach_at: attach.as_ref().map(|(_, _, _, _, position)| *position),
        };
        let out = self.run_commit(&cmd);
        if out != Outcome::Done {
            return out;
        }
        let mut text = match (&attach, &wired_to) {
            (Some((_, tag, _, card_tag, position)), _) => strings::format(
                key!("toast-bind-attached"),
                &[tag, card_tag, &position.to_string(), &words, &pin],
            ),
            (None, Some(device)) => strings::format(key!("toast-bind-wired"), &[&words, &pin, device]),
            (None, None) => strings::format(key!("toast-bind-done"), &[&words, &pin]),
        };
        // Each displaced channel goes inside the sentence, before its full stop.
        for d in &displaced {
            text = format!(
                "{}{}.",
                strings::without_stop(&text),
                strings::format(key!("toast-bind-displaced"), &[d])
            );
        }
        self.notify(text, true);
        Outcome::Done
    }
}

impl Whole {
    /// The tool context of the focused canvas for a host duty that calls the active tool directly.
    fn with_tool_cx<R>(
        &mut self,
        f: impl FnOnce(&mut dyn Tool, &crate::tools::ToolCx<'_>) -> R,
    ) -> Option<R> {
        let c = self.canvas()?;
        let (page, ppn, pane) = (Arc::clone(c.page()), c.points_per_nm(), c.pane());
        let host = &mut self.tools;
        let cx = crate::tools::ToolCx {
            page: &page,
            points_per_nm: ppn,
            pane,
            snapper: &page.snapper,
            selection: &host.selection,
            layout: host.layout_options,
            connect_on_move: host.connect_on_move,
        };
        Some(f(host.tool.as_mut(), &cx))
    }

    /// Enter with Select idle and exactly one junction selected opens its editor; `None` otherwise.
    pub(super) fn enter_opens_junction(&mut self) -> Option<Outcome> {
        if self.tools.tool.name() != "select" || self.tools.tool.state() != "idle" {
            return None;
        }
        let tables = Arc::clone(&self.canvas()?.page().tables);
        let kinds = selection_kinds(&self.tools.selection, &tables);
        match kinds.as_slice() {
            [(_, EntityKind::Junction)] => Some(self.act_junction_open(&Map::new())),
            _ => None,
        }
    }
}

impl Whole {
    /// Sends a tool key that only some tools take (Tab): the active tool answers.
    /// `tool.wire_dot` (`.`): while a wire is drawn, the joint it makes on a wire is a dot instead of the bevel, or the
    /// bevel again (docs/design/06a-drafting.md §7.6); refused in words while no wire is drawn.
    pub(crate) fn act_wire_dot(&mut self) -> Outcome {
        if self.tools.tool.name() != "wire" || self.tools.tool.state() != "routing" {
            return Outcome::refused(key!("reason-wire-dot"));
        }
        self.send_tool(&CanvasEvent::Key(crate::tools::ToolKey::Dot))
    }

    pub(crate) fn send_proposal_key(&mut self) -> Outcome {
        self.send_tool(&CanvasEvent::Key(crate::tools::ToolKey::NextProposal))
    }

    // -----------------------------------------------------------------------------------------------------------
    // Route (docs/design/06a-drafting.md §7.1, §7.2)
}

impl Whole {
    /// `layout.route` (Route): the plan of the selected wires and every wire with an end on a selected symbol, or with
    /// nothing of the page selected, of the page's wires that are unrouted, broken or routed by the program (doc 06a §3.2).
    /// Nothing to do: a toast says so, and names the number of wires a page-wide Route left as the person's; where
    /// routing those anew would make the page better, its action Route these too… previews that ([`Self::route_his_card`]).
    /// No route of the person's would change: applied at once as one `layout.apply` (one undo step), a toast names the
    /// wires with Undo and the page draws them as selected while it is up; the wires without a way are named with what
    /// is in it. A broken route the person drew would change: a preview card with those wires named, and nothing
    /// changes until Apply.
    pub(crate) fn act_layout_route(&mut self) -> Outcome {
        // On a panel page that shows a cabinet's plate Route lays the cabinet's wires (doc 12 §8.5).
        if let Some(folio) = self.current_folio().map(str::to_owned)
            && self
                .project
                .as_ref()
                .is_some_and(|p| p.session.cabinet_of_folio(&folio).is_some())
        {
            return self.cabinet_route_card(&folio, false);
        }
        let ids = self.route_selection_ids();
        // A Route on a selection says so, and how to route the page.
        let selected = ids.len();
        let hint = (selected > 0).then(|| strings::text(key!("route-selection-hint")).to_owned());
        let scope = if ids.is_empty() {
            ew_api::routing::RouteScope::Page
        } else {
            ew_api::routing::RouteScope::Selection(ids)
        };
        let Some(folio) = self.current_folio().map(str::to_owned) else {
            return Outcome::refused(key!("reason-no-page"));
        };
        let session = &or_return!(crate::shell::gated(&self.project)).session;
        let Some(plan) = session.route_plan(&folio, &scope) else {
            return Outcome::refused(key!("reason-no-page"));
        };
        let rows = route_rows(session, &folio, &plan);
        let changed = plan.changed();
        let kept = plan.kept.len();
        let Some(params) = plan.params.clone() else {
            // Nothing changed: the wires left as the person's are named by their number, with the offer where routing
            // them anew would make the page better.
            let gain = kept > 0
                && session
                    .route_plan(&folio, &ew_api::routing::RouteScope::Selection(plan.kept.clone()))
                    .is_some_and(|p| p.params.is_some());
            let lead = match (gain, kept) {
                (false, _) if selected > 0 => {
                    strings::format_count(crate::count_key!("toast-route-nothing-selected"), selected)
                }
                (false, _) => strings::text(key!("toast-route-nothing")).to_owned(),
                (true, n) => strings::format_count(crate::count_key!("toast-route-kept"), n),
            };
            let text = std::iter::once(lead)
                .chain(rows.iter().map(strings::render))
                .chain(hint)
                .collect::<Vec<_>>()
                .join(" ");
            let page = PageRow::by_folio(self.page_rows(), &folio).map(|r| r.id);
            match page.filter(|_| gain) {
                Some(page) => {
                    let his = self.page_validity(page, true).map(|v| {
                        crate::notifications::Offer::new(
                            "route_his",
                            strings::text(key!("note-action-route-his")).to_owned(),
                            v,
                            crate::notifications::Run::RouteHis,
                        )
                    });
                    self.notify_offer(text, his);
                }
                None => self.notify(text, false),
            }
            return Outcome::Done;
        };
        let names = wire_names(session, &folio, &changed);
        if !plan.plan.his.is_empty() {
            let his = plan.plan.his.len().to_string();
            let lead = strings::keyed(
                key!("route-preview-lead"),
                vec![
                    route_folio(&folio).into(),
                    changed.len().to_string().into(),
                    his.into(),
                ],
            );
            let ghost = route_ghost(&params);
            return self.preview_host_card_as(
                &params,
                key!("reason-route"),
                crate::shell::CardOrigin::Route {
                    lead,
                    rows,
                    folio,
                    routed: changed.len(),
                    ghost,
                },
            );
        }
        let out = self.run_commit(&params);
        if out != Outcome::Done {
            return out;
        }
        let done = if selected > 0 {
            crate::count_key!("toast-route-done-selected")
        } else {
            crate::count_key!("toast-route-done")
        };
        let lead = strings::format_counted(done, changed.len(), &[&names]);
        let kept = match kept {
            0 => None,
            n => Some(strings::format_count(crate::count_key!("route-kept"), n)),
        };
        let text = std::iter::once(lead)
            .chain(rows.iter().map(strings::render))
            .chain(kept)
            .chain(hint)
            .collect::<Vec<_>>()
            .join(" ");
        self.notify(text, true);
        self.tools.last_routed = Some((self.notes.newest_serial(), self.revision(), changed));
        Outcome::Done
    }
}

impl Whole {
    /// Route these too… (the action of Route's toast): the preview card of Route over the wires a page-wide Route
    /// leaves as the person's on the page on show, the card a broken route of his gets; nothing changes until Apply,
    /// one undo step. Where none would run better now, a toast says so.
    pub(super) fn route_his_card(&mut self) -> Outcome {
        let Some(folio) = self.current_folio().map(str::to_owned) else {
            return Outcome::refused(key!("reason-no-page"));
        };
        let session = &or_return!(crate::shell::gated(&self.project)).session;
        let Some(kept) = session
            .route_plan(&folio, &ew_api::routing::RouteScope::Page)
            .map(|p| p.kept)
        else {
            return Outcome::refused(key!("reason-no-page"));
        };
        let plan = session.route_plan(&folio, &ew_api::routing::RouteScope::Selection(kept));
        let Some((plan, params)) = plan.and_then(|p| p.params.clone().map(|params| (p, params))) else {
            self.notify(strings::text(key!("toast-route-nothing")).to_owned(), false);
            return Outcome::Done;
        };
        let rows = route_rows(session, &folio, &plan);
        let routed = plan.changed().len();
        let lead = strings::counted(
            crate::count_key!("route-preview-lead-his"),
            routed,
            vec![route_folio(&folio).into()],
        );
        let ghost = route_ghost(&params);
        self.preview_host_card_as(
            &params,
            key!("reason-route"),
            crate::shell::CardOrigin::Route {
                lead,
                rows,
                folio,
                routed,
                ghost,
            },
        )
    }
}

impl Frame {
    /// The wires the last Route changed, while its toast is on screen and the project is at the revision Route left:
    /// the page draws them as it draws a selected wire, so a person sees which ones moved.
    pub(super) fn last_routed_wires(&self) -> &[ew_api::output::Uuid] {
        match &self.tools.last_routed {
            Some((serial, rev, ids))
                if *rev == self.revision() && self.notes.visible().iter().any(|n| n.serial == *serial) =>
            {
                ids
            }
            _ => &[],
        }
    }

    /// The routes an open Route card plans on the page of canvas `group`, in sheet nm, while the card is current: the
    /// canvas draws them as the preview's ghost until Apply or Cancel.
    pub fn route_preview(&self, group: usize) -> Vec<Vec<(i64, i64)>> {
        let Some(ghost) = self
            .property_grid
            .card
            .as_ref()
            .filter(|c| self.revision() == Some(c.preview.base_rev))
            .and_then(|c| match &c.origin {
                crate::shell::CardOrigin::Route { ghost, .. } => Some(ghost),
                _ => None,
            })
        else {
            return Vec::new();
        };
        let Some(canvas) = self.canvas_of(group) else {
            return Vec::new();
        };
        let page = canvas.page();
        ghost
            .iter()
            .filter(|(connection, _)| page.tables.connections.iter().any(|t| t.id == *connection))
            .map(|(_, route)| route.iter().map(|p| page.snapper.page_to_sheet(*p)).collect())
            .collect()
    }
}

impl Whole {
    /// The wire whose handles the keyboard reaches: with Select at rest, the one connection selected on the focused
    /// page, and its line.
    pub(crate) fn wire_handles(&self) -> Option<(EntityRef, Vec<(i64, i64)>)> {
        if self.tools.tool.name() != "select" || self.tools.tool.state() != "idle" {
            return None;
        }
        let page = self.canvas()?.page();
        let [one] = self.tools.selection.items.as_slice() else {
            return None;
        };
        let c = page.tables.connections.iter().find(|c| c.id == one.0)?;
        Some((*one, crate::tools::autoconnect::dedup(&c.polyline)))
    }
}

impl Frame {
    /// The wire whose handle has the keyboard's focus (`route.handle`), while one has.
    pub(crate) fn handle_focus(&self) -> Option<EntityRef> {
        self.tools.handle.map(|(w, _)| w)
    }
}

impl Whole {
    /// The handle that a step of `step` (1 or −1) reaches on the one selected wire, along the wire as a person reads it,
    /// from its end that comes first (the upper, else the left one) to the other: the first Tab takes the first, the
    /// first Shift+Tab the last, then the next or the previous; `None` past an end, where the walk stops: it does not
    /// wrap. `route.handle` takes it, and the keyboard leaves the canvas where there is none ([`Whole::canvas_steps`]).
    pub(crate) fn handle_after(&self, step: i64) -> Option<(EntityRef, usize)> {
        let (wire, line) = self.wire_handles()?;
        let n = i64::try_from(crate::tools::route_edit::handle_parts(&line).len()).unwrap_or(0);
        let step = step.signum()
            * if crate::tools::route_edit::reads_backwards(&line) {
                -1
            } else {
                1
            };
        let next = match self.tools.handle {
            Some((w, k)) if w == wire => i64::try_from(k).unwrap_or(0) + step,
            _ if step < 0 => n - 1,
            _ => 0,
        };
        (0..n)
            .contains(&next)
            .then(|| (wire, usize::try_from(next).unwrap_or(0)))
    }

    /// `route.handle {step}` (Tab +1, Shift+Tab −1): the focus goes to the next or the previous handle of the
    /// one selected wire ([`Whole::handle_after`]); past its last (before its first) the keyboard leaves the canvas for
    /// the next pane (the previous). Refused without one wire selected.
    pub(crate) fn act_route_handle(&mut self, p: &Map<String, Value>) -> Outcome {
        if self.wire_handles().is_none() {
            return Outcome::refused(key!("reason-route-handle"));
        }
        let step = p.get("step").and_then(Value::as_i64).unwrap_or(1);
        match self.handle_after(step) {
            Some(handle) => {
                self.tools.handle = Some(handle);
                Outcome::Done
            }
            None => self.leave_canvas(step),
        }
    }
}

impl Whole {
    /// `route.handle_move {dx, dy}` (the arrow keys while a handle has the focus): the focused handle moved by
    /// grid steps as a drag moves it (a segment across itself, a bend both ways), committed as `connection.route` in
    /// one undo step; the focus stays on the moved handle. Refused without a focused handle.
    pub(crate) fn act_route_handle_move(&mut self, p: &Map<String, Value>) -> Outcome {
        use crate::tools::route_edit::{
            GripMove, grip_move, handle_at, handle_parts, moved_part, route_command,
        };
        use crate::tools::wire::PageGridMap;
        let (dx, dy) = (
            p.get("dx").and_then(Value::as_i64).unwrap_or(0),
            p.get("dy").and_then(Value::as_i64).unwrap_or(0),
        );
        let (Some((wire, line)), Some((focused, k))) = (self.wire_handles(), self.tools.handle) else {
            return Outcome::refused(key!("reason-route-handle-move"));
        };
        let parts = handle_parts(&line);
        let (Some(&part), true) = (parts.get(k), focused == wire) else {
            return Outcome::refused(key!("reason-route-handle-move"));
        };
        let Some(grid) = self.canvas().map(|c| PageGridMap::new(c.page().tables.grid)) else {
            return Outcome::refused(key!("reason-no-page"));
        };
        // A segment moves across itself only: a step along it moves nothing, and says so in the status line.
        let steps = match grip_move(&line, part) {
            GripMove::UpDown => (0, dy),
            GripMove::Sideways => (dx, 0),
            GripMove::Free => (dx, dy),
        };
        if steps == (0, 0) {
            let note = match grip_move(&line, part) {
                GripMove::Sideways => key!("status-handle-moves-sideways"),
                _ => key!("status-handle-moves-up-down"),
            };
            self.note_status(strings::keyed(note, Vec::new()).into());
            return Outcome::Done;
        }
        let moved = moved_part(&line, part, steps, grid).filter(|m| *m != line);
        let (Some(moved), Some(at)) = (moved, handle_at(&line, part)) else {
            self.note_status(strings::keyed(key!("status-handle-cannot-move"), Vec::new()).into());
            return Outcome::Done;
        };
        let out = self.commit_from_host(&route_command(wire, &moved));
        // A route the page refuses (an end off its point, a corner no longer square) moves nothing and says why.
        if let Outcome::Failed { message } = &out {
            let note = strings::format(key!("status-handle-refused"), &[message]);
            self.note_status(strings::Kept::said(note));
            return Outcome::Done;
        }
        if out == Outcome::Done {
            // The focus follows the handle: the one nearest to where it went.
            let want = (at.0 + steps.0 * grid.step(), at.1 + steps.1 * grid.step());
            let line = self.wire_handles().map_or(moved, |(_, l)| l);
            let near = handle_parts(&line)
                .iter()
                .enumerate()
                .filter_map(|(i, &q)| handle_at(&line, q).map(|h| (i, h)))
                .min_by_key(|(_, h)| (h.0 - want.0).abs() + (h.1 - want.1).abs())
                .map(|(i, _)| i);
            self.tools.handle = near.map(|i| (wire, i));
        }
        out
    }
}

impl Whole {
    /// The selected connections and representations of the focused page, which Route routes.
    pub(crate) fn route_selection_ids(&self) -> Vec<ew_api::output::Uuid> {
        self.canvas().map_or_else(Vec::new, |c| {
            selection_kinds(&self.tools.selection, &c.page().tables)
                .into_iter()
                .filter(|(_, k)| matches!(k, EntityKind::Connection | EntityKind::Rep))
                .map(|(e, _)| e.0)
                .collect()
        })
    }
}

impl Whole {
    /// Apply on a Route card: the plan's `layout.apply` commits as a bulk card's command does, and the toast says how
    /// many wires it routed.
    pub(super) fn apply_route_card(&mut self, card: crate::properties::Card) -> Outcome {
        let toast = match &card.origin {
            crate::shell::CardOrigin::Route { folio, routed, .. } => strings::format_counted(
                crate::count_key!("toast-route-applied"),
                *routed,
                &[&strings::render(&route_folio(folio))],
            ),
            _ => String::new(),
        };
        let fresh = self.revision() == Some(card.preview.base_rev) && card.preview.result.is_ok();
        let out = self.apply_bulk_card(card);
        if fresh && out == Outcome::Done {
            self.notify(toast, true);
        }
        out
    }
}

/// How many wires Route names in its toast before it says how many more there are.
const NAMED: usize = 3;

/// The wires `ids` of page `folio` as Route's toast names them: each by its number, else by its ends in words,
/// the first [`NAMED`] of them and then how many more.
fn wire_names(session: &ew_api::Session, folio: &str, ids: &[ew_api::output::Uuid]) -> String {
    let name = |id: &ew_api::output::Uuid| match session.selection_words(*id) {
        Some(ew_api::output::SelectionWords::Wire {
            number: Some(number), ..
        }) => number,
        _ => session
            .connection_words(folio, *id)
            .map(|t| super::tools::rejected_words(&t))
            .unwrap_or_default(),
    };
    let mut names: Vec<String> = ids.iter().take(NAMED).map(name).collect();
    if ids.len() > NAMED {
        let more = (ids.len() - NAMED).to_string();
        names.push(strings::format(key!("route-more"), &[&more]));
    }
    strings::and_list(&names)
}

/// One sentence per wire a plan leaves without a way, with what is in it; per broken wire of the person's it replaces;
/// per net whose wiring order runs against its parts' places; each naming the wire by its ends in words.
pub(super) fn route_rows(
    session: &ew_api::Session,
    folio: &str,
    plan: &ew_api::routing::RoutePlan,
) -> Vec<ew_api::Text> {
    use ew_api::drafting::Reason;
    let wire = |id: ew_api::output::Uuid| connection_arg(session, folio, id);
    let p = &plan.plan;
    p.unrouted
        .iter()
        .map(|(id, reason)| {
            let key = match reason {
                Reason::Wires => key!("route-reason-wires"),
                Reason::Parts => key!("route-reason-symbols"),
                Reason::Points => key!("route-reason-points"),
                Reason::FourArms => key!("route-reason-four-way"),
                Reason::Reach => key!("route-reason-reach"),
            };
            strings::keyed(key, vec![wire(id.0)])
        })
        .chain(
            p.his
                .iter()
                .map(|id| strings::keyed(key!("route-his"), vec![wire(id.0)])),
        )
        .chain(p.notes.iter().filter_map(|net| {
            let first = net.first()?;
            Some(strings::keyed(key!("route-against-order"), vec![wire(first.0)]))
        }))
        .collect()
}

/// The page `folio` as a card's lead and its toast name it ("folio 101").
pub(super) fn route_folio(folio: &str) -> ew_api::Text {
    strings::keyed(key!("route-folio"), vec![folio.into()])
}

/// A wire of page `folio` by its ends in words, as an argument of a text: the session's own text of it, so that it is
/// worded where the text is.
pub(super) fn connection_arg(
    session: &ew_api::Session,
    folio: &str,
    id: ew_api::output::Uuid,
) -> ew_api::TextArg {
    ew_api::TextArg::Text(
        session
            .connection_words(folio, id)
            .unwrap_or_else(|| ew_api::Text::bare("")),
    )
}
