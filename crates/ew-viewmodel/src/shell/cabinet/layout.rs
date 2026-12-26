// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The panel page's host duties (doc 12 §12.4): arming the layout place tool, the keyboard
//! placement (Tab and Shift+Tab cycle a rail's placements, the arrows nudge, R turns on the plate, X flips on a rail),
//! Lock and Unlock, the placing options and the canvas's live region for a selected placement.
//!
//! **Reads.** The page's panel tables ([`crate::canvas::CanvasPage::panel`], fetched once per (session, revision,
//! folio)) and, for the live region's findings, the online check of the revision (memoised in the session).
//!
//! **Commits** go through the host's commit path, one `layout.move` or `layout.lock` per key (one undo step each).

use std::sync::Arc;

use ew_api::checks::{CheckMode, FindingState};
use ew_api::commands::{
    Command as _, LockPlacement, MoveLayoutLabel, MovePlacement, PlaceMode, ResetLayoutLabels, ShiftThings,
};
use ew_api::output::{Fit, Id, PanelPlacement, PanelTables, Quarter, SnapMode, Uuid, fits_rail};
use ew_api::{AnyCommand, DynCommand};
use ew_dl::EntityRef;
use ew_units::{Nm, Pose3, Pt2};
use serde_json::{Map, Value, json};

use super::State;
use crate::shell::navigation::bump;
use crate::shell::whole::{Area, run_handler};
use crate::shell::{Outcome, failed, flag, string_param};
use crate::strings;
use crate::strings::Key;
use crate::tools::layout::{Step, Stop, Waiting, nudge_stop, place_mode};
use crate::tools::{
    CanvasEvent, EntityKind, LayoutOptions, LayoutPlaceTool, SelectionChange, ToolKey, clamp64,
    page_entity_kind,
};
use crate::{count_key, key};

// Setting the panel up from the window
mod setup;
use crate::shell::creation::report_block;
use ew_api::ReportKind;
use ew_api::commands::CreateReportBlock;
use ew_api::commands::DeleteSelection;
use ew_api::commands::ResetRepTexts;
use ew_api::commands::SetFields;
use ew_api::commands::SetRepText;
use ew_api::commands::{KindName, TargetRef};
use ew_api::symbols::MlText;
use ew_api::symbols::schema::{Bounds, EmbedSpec, ReportColumn, ReportSource};
use setup::in_words;

impl Area<State> {
    // -----------------------------------------------------------------------------------------------------------
    // Getters

    /// The panel tables of the focused canvas's page (a panel-layout page); `None` on any other page.
    pub fn panel_tables(&self) -> Option<Arc<PanelTables>> {
        self.canvas()?.page().panel.clone()
    }

    /// While the preview card of a layout command (`layout.*`: Route; a delete of a space, an enclosure or a carrier
    /// that takes many placements with it) is open over a panel page, the focused canvas shows the page's surface whole
    /// in the room the card leaves it (doc 12-3d §12.5: Route's card shows the cabinet whole); when the card closes the
    /// view the person had comes back. A card of another command (a frame's grid, an edit in Properties) keeps the whole
    /// page, as a fitted view refits to the smaller pane. A wire selected itself whose way the page draws (doc 12-3d
    /// §12.5: a row of the Connections table beside the page) shows the surface whole too. Run after every action.
    pub(in crate::shell) fn sync_card_view(&mut self) {
        let group = self.area.as_ref().map_or(0, |a| a.focused);
        let layout = self
            .property_grid
            .card
            .as_ref()
            .is_some_and(|c| c.preview.name.starts_with("layout."));
        // So does a wire selected itself (a row of the Connections table) whose way the panel page draws.
        let wire =
            self.property_grid.card.is_none() && self.shown_ways(group).iter().any(|w| w.chip.is_some());
        let region = if layout || wire {
            self.panel_tables().and_then(|t| {
                let snapper = &self.canvas()?.page().snapper;
                let sheet: Vec<(i64, i64)> = t
                    .usable
                    .iter()
                    .map(|&(u, v)| snapper.page_to_sheet(t.to_page((i128::from(u), i128::from(v)))))
                    .collect();
                let (x0, x1) = (sheet.iter().map(|p| p.0).min()?, sheet.iter().map(|p| p.0).max()?);
                let (y0, y1) = (sheet.iter().map(|p| p.1).min()?, sheet.iter().map(|p| p.1).max()?);
                // A tenth more on each side: the enclosure's outline around the surface, and the ways' marks at its edge.
                let (mx, my) = ((x1 - x0) / 10, (y1 - y0) / 10);
                Some([x0 - mx, y0 - my, x1 + mx, y1 + my])
            })
        } else {
            None
        };
        let Some(canvas) = self.canvas_mut(group) else {
            return;
        };
        match region {
            Some(r) if canvas.region() != Some(r) => canvas.show_region(r),
            Some(_) => {}
            None => canvas.release_region(),
        }
    }

    /// How many placements of the panel page shown the selection holds.
    pub fn selected_placements(&self) -> usize {
        let Some(c) = self.canvas() else { return 0 };
        let page = c.page();
        if page.panel.is_none() {
            return 0;
        }
        self.tools
            .selection
            .items
            .iter()
            .filter(|e| page_entity_kind(page, **e) == Some(EntityKind::Placement))
            .count()
    }

    /// The things of the panel page shown that the selection holds (devices, glands, holes, rails and ducts), in reading
    /// order (`PanelTables::things`, doc 12-3d §12.6); empty off a panel page. A legend selected with them is none.
    pub(crate) fn selected_things(&self) -> Vec<ew_api::output::FaceThing> {
        let Some(panel) = self.panel_tables() else {
            return Vec::new();
        };
        let items = &self.tools.selection.items;
        panel
            .things
            .iter()
            .filter(|t| items.contains(&EntityRef(ew_api::output::thing_uuid(t.record))))
            .cloned()
            .collect()
    }

    /// Whether the selected placement is locked (the canvas context menu offers Unlock then).
    pub(crate) fn selected_placement_locked(&self) -> bool {
        self.selected_placement().is_some_and(|(_, r)| r.locked)
    }

    /// Whether the selected placement's label was moved by a person (its menu offers Reset label position).
    pub(crate) fn selected_label_moved(&self) -> bool {
        self.selected_placement().is_some_and(|(_, r)| r.label_moved)
    }

    /// Whether the pointer, on a panel page with Select, is over a label that a drag moves on its own
    /// (`tools::grabbed_label`): the window shows the grab pointer there.
    pub fn label_under_pointer(&self) -> bool {
        if self.tools.tool.name() != "select" {
            return false;
        }
        let Some(c) = self.canvas() else { return false };
        let Some(at) = c.pointer() else { return false };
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
        crate::tools::grabbed_label(&cx, at).is_some()
    }

    /// Whether the project has a mounting plate a layout page can show (an enclosure brings one).
    pub(crate) fn has_plates(&self) -> bool {
        self.project
            .as_ref()
            .is_some_and(|p| !p.session.surface_choices().is_empty())
    }

    /// `layout.choose_plate` (Draw ▸ Layout ▸ Plate): the page's Surface row in Properties, opened on its choice of
    /// the project's mounting plates (the page selected, so Properties shows it).
    pub(crate) fn act_layout_choose_plate(&mut self) -> Outcome {
        if !self.has_plates() {
            return Outcome::refused(key!("reason-no-plate"));
        }
        let out = self.dispatch("select.set", &json!({"ids": []}));
        if out != Outcome::Done {
            return out;
        }
        // The Surface row on show whatever the pane held: the pane shown and its filter cleared.
        let out = self.dispatch("props.show", &json!({"on": true}));
        if out != Outcome::Done {
            return out;
        }
        if !self.properties_filter().is_empty() {
            let out = self.dispatch("props.filter", &json!({"text": ""}));
            if out != Outcome::Done {
                return out;
            }
        }
        self.dispatch("props.edit", &json!({"row": "page/derived.surface"}))
    }

    /// The placements of the panel page shown whose labels were moved by a person.
    pub(crate) fn moved_labels(&self) -> Vec<Uuid> {
        self.panel_tables()
            .map(|p| {
                p.placements
                    .iter()
                    .filter(|r| r.label_moved)
                    .map(|r| r.id)
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Where Add legend would put the focused page's legend (`Session::legend_offer`); a page of another kind than a
    /// panel layout asks nothing.
    pub fn legend_offer(&self) -> ew_api::output::LegendOffer {
        match (self.focused_page_id(), self.project_session()) {
            (Some(page), Some(s)) if self.on_panel_page() => s.legend_offer(page),
            _ => ew_api::output::LegendOffer::NoLayout,
        }
    }

    /// The poses the floating layout ghost predicts (`LayoutGesture::predicted_poses`: the dropped item first, then
    /// each moved neighbour); empty without one. The tests compare them with the committed poses (R1).
    pub fn layout_predicted_poses(&self) -> Vec<(Uuid, (i64, i64, u8))> {
        match (self.tools.tool.layout_gesture(), self.panel_tables()) {
            (Some(g), Some(panel)) => g.predicted_poses(&panel),
            _ => Vec::new(),
        }
    }

    /// The placing options of the tool options card (the sticky mode and the grid step).
    pub fn layout_options(&self) -> LayoutOptions {
        self.tools.layout_options
    }

    /// What the tool options card shows: the sticky options, with the mode of the floating ghost while one floats (Ctrl
    /// held shows Push, Alt Swap, a member's slot Push).
    pub fn layout_card_options(&self) -> LayoutOptions {
        let mut options = self.tools.layout_options;
        if let Some(crate::tools::Ghost::Layout { mode, .. }) = self.tools.tool.ghost() {
            options.mode = match mode {
                "push" => SnapMode::Push,
                "swap" => SnapMode::Swap,
                _ => SnapMode::Free,
            };
        }
        options
    }

    /// Whether the tool options card shows the placing options: the layout place tool runs, or Select drags a
    /// placement (doc 16a §5.2).
    pub fn layout_options_shown(&self) -> bool {
        self.tools.tool.name() == "layout_place"
            || matches!(self.tools.tool.ghost(), Some(crate::tools::Ghost::Layout { .. }))
    }

    /// The selected placement (the primary entity, else the first placement of the selection) with the panel tables.
    pub(in crate::shell) fn selected_placement(&self) -> Option<(Arc<PanelTables>, PanelPlacement)> {
        let panel = self.panel_tables()?;
        let sel = &self.tools.selection;
        let row = sel
            .primary
            .and_then(|e| panel.placement(e.0))
            .or_else(|| sel.items.iter().find_map(|e| panel.placement(e.0)))?
            .clone();
        Some((panel, row))
    }

    /// The live region's text of the selected placement (doc 12 §12.4): "-102F1, rail 1 at 158 mm, no findings"
    /// (its clip point along the rail), on the plate "E55, plate at 120, 300 mm"; the findings are the online check's
    /// open findings that target the placement or its device. `None` unless exactly one placement is selected.
    pub fn layout_live_text(&self) -> Option<String> {
        if self.tools.selection.items.len() != 1 {
            return None;
        }
        let (panel, row) = self.selected_placement()?;
        let of = strings::LengthOf::Project(panel.decimal_comma);
        match row.carrier.and_then(|c| panel.carrier(c)) {
            Some(rail) => {
                let n = self.findings_of(&[row.id, row.device]);
                let findings = match n {
                    0 => strings::text(key!("layout-findings-none")).to_owned(),
                    n => strings::format_count(count_key!("layout-findings"), n),
                };
                Some(strings::format(
                    key!("layout-live-rail"),
                    &[
                        &row.tag,
                        &strings::render(&rail.sentence),
                        &strings::mm(rail.from_start(i128::from(row.pose.0)), of),
                        &findings,
                    ],
                ))
            }
            None => Some(strings::format(
                key!("layout-live-plate"),
                &[
                    &row.tag,
                    &strings::mm(i128::from(row.pose.0), of),
                    &strings::mm(i128::from(row.pose.1), of),
                ],
            )),
        }
    }

    /// Of `things`, by their records, those the online check of this revision reports over the edge of their face or
    /// in its edge margin: the open findings of EW-LAY-010 `outside` and `outside_margin` (a device) and EW-LAY-012
    /// `edge` and `off` (a hole or a gland) that target them, the rules' own reading.
    fn over_edge(&self, things: &[ew_api::output::FaceThing]) -> Vec<ew_api::output::FaceThing> {
        let Some(project) = self.project.as_ref() else {
            return Vec::new();
        };
        let report = project
            .session
            .check(project.session.online_scheme(), CheckMode::Online);
        let hit: std::collections::BTreeSet<Uuid> = (report.findings.iter())
            .filter(|f| matches!(f.state, FindingState::Open))
            .filter(|f| match f.rule {
                "EW-LAY-010" => matches!(f.discriminator.as_str(), "outside" | "outside_margin"),
                "EW-LAY-012" => f.discriminator.starts_with("edge:") || f.discriminator.starts_with("off:"),
                _ => false,
            })
            .flat_map(|f| f.targets.iter().map(|t| t.id.as_uuid()))
            .collect();
        (things.iter())
            .filter(|t| hit.contains(&ew_api::output::thing_uuid(t.record)))
            .cloned()
            .collect()
    }

    /// The number of open findings of the online check of this revision that target any of `ids`.
    fn findings_of(&self, ids: &[Uuid]) -> usize {
        let Some(project) = self.project.as_ref() else {
            return 0;
        };
        let report = project
            .session
            .check(project.session.online_scheme(), CheckMode::Online);
        report
            .findings
            .iter()
            .filter(|f| matches!(f.state, FindingState::Open))
            .filter(|f| f.targets.iter().any(|t| ids.contains(&t.id.as_uuid())))
            .count()
    }

    // -----------------------------------------------------------------------------------------------------------
    // Actions

    /// Refuses with `text` in the HUD and the live region (a reason in words that names devices or keys), under the
    /// static `reason_key` for the transcript.
    fn refuse_with(&mut self, text: String, reason_key: Key<'static>) -> Outcome {
        self.tools.notice = Some(crate::strings::Kept::said(text.clone()));
        self.tools.notice_sticky = false;
        self.tools.announcement = Some(text);
        Outcome::Refused {
            reason: reason_key.into(),
        }
    }

    /// `tool.place_layout {device, part?, added?}` (Place device, Enter on an Unplaced devices row, a drop of the row):
    /// arms the layout place tool with the device, and the part use `part` and `added` name, on the focused panel page;
    /// refused without one ("Open a panel layout page").
    pub(crate) fn act_place_layout(&mut self, p: &Map<String, Value>) -> Outcome {
        let device = match string_param(p, "device") {
            Ok(Some(d)) => d.trim().trim_start_matches("id:").to_owned(),
            Ok(None) => return failed(key!("error-missing-param"), &["device"]),
            Err(e) => return e,
        };
        // An Unplaced devices row of a second part use drags as `<device>/<part>`, of an added part as
        // `<device>/<part>/<added>`.
        let given = |name: &str| string_param(p, name).ok().flatten().map(|s| s.trim().to_owned());
        let mut ids = device.split('/').map(str::to_owned);
        let device = ids.next().unwrap_or_default();
        let (part, added) = match (ids.next(), ids.next()) {
            (Some(part), added) => (Some(part), added),
            (None, _) => (given("part"), given("added")),
        };
        let added = match added.map(|a| a.parse::<u16>()) {
            Some(Ok(n)) => Some(n),
            Some(Err(_)) => return failed(key!("error-bad-param"), &["added"]),
            None => None,
        };
        // A device by its ID or by a reference (`tag:-102S1`), as a script names it.
        let resolved = device.parse::<Uuid>().ok().or_else(|| {
            self.project
                .as_ref()
                .and_then(|p| p.session.resolve_reference(&device).ok())
        });
        let Some(device) = resolved else {
            return failed(key!("error-bad-param"), &["device"]);
        };
        let part = match part.map(|p| p.parse::<Uuid>()) {
            Some(Ok(p)) => Some(p),
            Some(Err(_)) => return failed(key!("error-bad-param"), &["part"]),
            None => None,
        };
        self.place_layout_device(device, part, added, false)
    }

    /// Arms the layout place tool with `device` and its part use `part`, `added` (see
    /// [`Self::act_place_layout`]); `by_key`: armed by a key, the ghost starts at the start place of doc 12-3d
    /// §12.7, never under the pointer.
    pub(in crate::shell) fn place_layout_device(
        &mut self,
        device: Uuid,
        part: Option<Uuid>,
        added: Option<u16>,
        by_key: bool,
    ) -> Outcome {
        // Off a panel page, the page of the face the device waits for opens first (its cabinet's door or plate).
        if self.panel_tables().is_none()
            && let Some(folio) = self.project_session().and_then(|s| s.layout_folio_for(device))
        {
            let out = self.dispatch("page.goto", &json!({ "folio": folio }));
            if out != Outcome::Done {
                return out;
            }
        }
        let Some(panel) = self.panel_tables() else {
            let text = strings::text(key!("reason-no-panel-page")).to_owned();
            return self.refuse_with(text, key!("reason-no-panel-page"));
        };
        if panel.unplaced_device(device).is_none() {
            let text = strings::text(key!("reason-no-unplaced-device")).to_owned();
            return self.refuse_with(text, key!("reason-no-unplaced-device"));
        }
        self.activate_tool(Box::new(LayoutPlaceTool::new(Some(device), part, added)));
        self.tools.layout_measure = None;
        // The ghost floats at once: under the pointer when the canvas knows where it is, else at the grid cursor, else
        // at the start of the first rail it fits (on the plate's centre for a device that no rail takes); the canvas
        // takes the focus, so the arrows step it and Enter drops it (doc 16 §4.8's keyboard twin).
        if let Some(g) = self.area.as_ref().map(|a| a.focused) {
            self.focus = Some(crate::shell::Focus::Canvas(g));
        }
        let canvas = self.canvas();
        if by_key {
            if let Some(at) = self.layout_start(&panel, device, part, added) {
                let _ = self.send_tool(&CanvasEvent::CursorMove { at });
            }
        } else if let Some(at) = canvas.and_then(crate::canvas::CanvasModel::pointer) {
            let _ = self.send_tool(&CanvasEvent::PointerMove {
                at,
                mods: crate::tools::Mods::default(),
            });
        } else if let Some(at) = canvas
            .and_then(crate::canvas::CanvasModel::cursor)
            .or_else(|| self.layout_start(&panel, device, part, added))
        {
            let _ = self.send_tool(&CanvasEvent::CursorMove { at });
        }
        Outcome::Done
    }

    /// What waits for the face of the panel page shown (doc 12-3d §12.7), in the order of Unplaced devices: the devices
    /// whose part goes on the face itself or on a rail of it, then the cable glands of a side, the top or the bottom.
    pub(crate) fn waiting_here(&self) -> Vec<Waiting> {
        let Some(t) = self.panel_tables() else {
            return Vec::new();
        };
        let mut out: Vec<Waiting> = t
            .unplaced
            .iter()
            .filter(|u| t.waits_here(u))
            .map(|u| Waiting::Device(u.device, u.part, u.added))
            .collect();
        if self.glands_waiting(t.surface).1
            && let Some(session) = self.project_session()
        {
            out.extend(session.waiting_glands(t.surface).into_iter().map(Waiting::Gland));
        }
        out
    }

    /// `layout.place_next {step?}` (Place next, the key of Place on a panel page; Tab and Shift+Tab while it floats):
    /// floats the first thing that waits for this face (`step` 1 or −1: the one after or before the one floating) as its
    /// row of Unplaced devices arms it, the ghost at its start place, Unplaced devices shown, the keys staying with the
    /// page (doc 12-3d §12.7). With nothing waiting, said in words.
    pub(crate) fn act_layout_place_next(&mut self, p: &Map<String, Value>) -> Outcome {
        let step = p.get("step").and_then(Value::as_i64).unwrap_or(0).signum();
        let Some(panel) = self.panel_tables() else {
            return Outcome::refused(key!("reason-no-panel-page"));
        };
        let waiting = self.waiting_here();
        let face = self
            .project_session()
            .and_then(|s| s.surface_kind_word(panel.surface))
            .unwrap_or("plate");
        if waiting.is_empty() {
            let elsewhere = panel.unplaced.len();
            let text = if elsewhere == 0 {
                strings::format(key!("layout-nothing-waits"), &[face, &panel.location])
            } else {
                strings::format_counted(count_key!("layout-nothing-waits-here"), elsewhere, &[face])
            };
            return self.refuse_with(text, key!("reason-nothing-waits"));
        }
        // The one floating now, armed by this key.
        let now = self
            .tools
            .layout_waiting
            .filter(|_| matches!(self.tools.tool.name(), "layout_place" | "gland_place"))
            .and_then(|w| waiting.iter().position(|x| *x == w));
        let n = waiting.len();
        let i = match (now, step) {
            (Some(i), 0) => i,
            (Some(i), s) if s > 0 => (i + 1) % n,
            (Some(i), _) => (i + n - 1) % n,
            (None, s) if s < 0 => n - 1,
            (None, _) => 0,
        };
        let out = match waiting[i] {
            Waiting::Device(device, part, added) => self.place_layout_device(device, part, added, true),
            Waiting::Gland(cable) => {
                let out = self.dispatch("tool.place_glands", &json!({ "cables": format!("id:{cable}") }));
                if out == Outcome::Done
                    && let Some(at) = self.gland_start(&panel, cable)
                {
                    let _ = self.send_tool(&CanvasEvent::PointerMove {
                        at,
                        mods: crate::tools::Mods {
                            shift: true,
                            ..crate::tools::Mods::default()
                        },
                    });
                }
                out
            }
        };
        if out != Outcome::Done {
            return out;
        }
        self.tools.layout_waiting = Some(waiting[i]);
        // Unplaced devices shown with the row on the cursor; the keys stay with the page.
        let _ = self.dispatch("navigator.show", &json!({"kind": "unplaced", "on": true}));
        // A device's row is the one of the part use floating (of two blocks of one copy, its number's).
        let (id, added) = match waiting[i] {
            Waiting::Device(device, _, added) => (device, added),
            Waiting::Gland(cable) => (cable, None),
        };
        if let Some(key) = self
            .nav(crate::navigators::NavKind::Unplaced)
            .and_then(|n| n.table())
            .and_then(|t| {
                (t.nodes.iter()).find(|n| {
                    n.records.first() == Some(&id) && crate::navigators::unplaced_added(&n.key) == added
                })
            })
            .map(|n| n.key.clone())
        {
            let _ = self.dispatch("navigator.row", &json!({"kind": "unplaced", "key": key}));
        }
        if let Some(g) = self.area.as_ref().map(|a| a.focused) {
            self.focus = Some(crate::shell::Focus::Canvas(g));
        }
        Outcome::Done
    }

    /// Where a cable's gland armed by a key floats first, as a sheet point: where Place cable glands puts it
    /// (`Session::gland_start`).
    fn gland_start(&self, panel: &PanelTables, cable: Uuid) -> Option<(i64, i64)> {
        let start = self.project_session()?.gland_start(panel.surface, &[cable])?;
        Some(
            self.canvas()?
                .page()
                .snapper
                .page_to_sheet(panel.to_page(start.at)),
        )
    }

    /// `layout.measure {field, text}` (doc 12-3d §12.7 item 5): a measure typed for the floating ghost: `x` or `y`, its
    /// centre from the face's datum, or `position`, along its rail from the rail's start, in millimetres. The ghost goes
    /// there without snapping; a text that does not read, or a place the ghost cannot take, is said under the field and
    /// nothing is placed until Enter takes a measure that can be.
    pub(crate) fn act_layout_measure(&mut self, p: &Map<String, Value>) -> Outcome {
        use crate::tools::layout::Place;
        let field = match p.get("field").and_then(Value::as_str) {
            Some("x") => "x",
            Some("y") => "y",
            Some("position") => "position",
            _ => return failed(key!("error-bad-param"), &["field"]),
        };
        let text = p
            .get("text")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let (Some(panel), Some(place)) = (
            self.panel_tables(),
            self.tools.tool.place_card().map(|(_, place)| place.clone()),
        ) else {
            return Outcome::refused(key!("reason-layout-no-ghost"));
        };
        self.tool_takes_typed();
        let Ok(mm) = crate::tools::rail_draw::typed_length(&text, panel.decimal_comma) else {
            self.tools.layout_measure = Some((field, text));
            return Outcome::Done;
        };
        let surface = match place {
            Place::Face((x, y)) => {
                let m = match field {
                    "x" => (mm, y),
                    "y" => (x, mm),
                    _ => return Outcome::refused(key!("reason-layout-no-ghost")),
                };
                panel.from_measured(m)
            }
            Place::Rail(rail, _) => {
                let Some(c) = panel.carrier(rail) else {
                    return Outcome::refused(key!("reason-layout-no-ghost"));
                };
                let Some(axis) = c.axis.filter(|_| field == "position") else {
                    return Outcome::refused(key!("reason-layout-no-ghost"));
                };
                axis.point_at(c.from_start(mm))
            }
        };
        let Some(at) = self
            .canvas()
            .map(|c| c.page().snapper.page_to_sheet(panel.to_page(surface)))
        else {
            return Outcome::refused(key!("reason-no-panel-page"));
        };
        // The measure as typed, without snapping.
        let _ = self.send_tool(&CanvasEvent::PointerMove {
            at,
            mods: crate::tools::Mods {
                shift: true,
                ..crate::tools::Mods::default()
            },
        });
        self.tools.layout_measure = Some((field, text));
        Outcome::Done
    }

    /// Why the measure typed does not read, in the window's language: it is no length in millimetres, or it reads two
    /// ways in the project.
    fn measure_unread(&self, text: &str) -> Option<String> {
        let comma = strings::LengthOf::project(self.project_session()).comma();
        let why = crate::tools::rail_draw::typed_length(text, comma).err()?;
        Some(crate::shell::text_words(&why))
    }

    /// Why the measure typed cannot be, read when it is shown: a text that does not read, else the floating ghost's own
    /// refusal where it stands now; `None` when it can be.
    fn layout_measure_refusal(&self, text: &str) -> Option<String> {
        if let Some(why) = self.measure_unread(text) {
            return Some(why);
        }
        self.tools
            .tool
            .layout_gesture()
            .and_then(crate::tools::layout::LayoutGesture::refusal)
            .filter(|t| !t.is_empty())
    }

    /// Enter while the layout place tool floats a ghost (doc 12-3d §12.7 item 6): it places where the ghost stands,
    /// wherever the grid cursor is; a measure typed that does not read places nothing and says so under its field.
    pub(in crate::shell) fn layout_enter(&mut self) -> Outcome {
        if let Some((_, text)) = &self.tools.layout_measure
            && let Some(why) = self.measure_unread(text)
        {
            return self.refuse_with(why, key!("reason-layout-refused"));
        }
        self.send_tool(&CanvasEvent::Activate)
    }

    /// The tool options card's place while a layout ghost or a cable's gland floats (doc 12-3d §12.7 item 4): the thing,
    /// its measures as fields with their values (a typed one as typed), which has the keys, where they count from and
    /// why a typed one cannot be; `None` while nothing floats.
    pub fn layout_place_card(&self) -> Option<PlaceCard> {
        use crate::tools::layout::Place;
        let panel = self.panel_tables()?;
        let (label, place) = self.tools.tool.place_card()?;
        let mm = |n: i128| strings::mm(n, strings::LengthOf::Project(panel.decimal_comma));
        let typed = self.tools.layout_measure.as_ref();
        let value = |field: &'static str, v: i128| match typed {
            Some((f, text)) if *f == field => text.clone(),
            _ => mm(v),
        };
        let (fields, from) = match place {
            Place::Face((x, y)) => (
                vec![
                    ("x", key!("field-word-centre-x"), value("x", *x)),
                    ("y", key!("field-word-centre-y"), value("y", *y)),
                ],
                strings::format(key!("layout-card-from"), &[&strings::render(&panel.datum_words)]),
            ),
            Place::Rail(rail, s) => {
                let c = panel.carrier(*rail)?;
                (
                    vec![("position", key!("field-word-position"), value("position", *s))],
                    strings::format(
                        key!("layout-card-from-rail"),
                        &[
                            &strings::render(&c.label),
                            &c.start_words.as_ref().map(strings::render).unwrap_or_default(),
                        ],
                    ),
                )
            }
        };
        Some(PlaceCard {
            label: label.to_owned(),
            fields,
            from,
            typing: typed.map(|(f, _)| *f),
            error: typed.and_then(|(_, text)| self.layout_measure_refusal(text)),
        })
    }

    /// Where a device armed from the keyboard floats first, as a sheet point (doc 12-3d §12.7 item 3): the clip point at
    /// the start of the first rail (in carrier order) that the device fits; for the face itself, to the right of the
    /// device placed last there, on its centre and clear of it; else the centre of the face's usable area.
    fn layout_start(
        &self,
        panel: &PanelTables,
        device: Uuid,
        part: Option<Uuid>,
        added: Option<u16>,
    ) -> Option<(i64, i64)> {
        let u = panel.unplaced_part(device, part, added)?;
        // The free device placed last on the face (placements are made in time order).
        let last = panel
            .things
            .iter()
            .filter_map(|t| match (t.held, t.record) {
                (ew_api::output::Held::Free, ew_api::output::ThingRecord::Placement(p)) => Some(p),
                _ => None,
            })
            .max()
            .and_then(|p| panel.placement(p.as_uuid()));
        let rail = panel.carriers.iter().find(|c| {
            c.axis.is_some()
                && c.profile
                    .as_ref()
                    .is_some_and(|p| fits_rail(u.mount_kind.as_ref(), p) == Fit::Fits)
        });
        let p = match (rail.and_then(|c| c.axis), last) {
            (Some(axis), _) => axis.point_at(u.extent.clip),
            (None, Some(last)) => {
                let fp = last.footprint;
                let half = u.size.map_or(10_000_000, |(w, _)| w / 2);
                let grid = self.tools.layout_options.grid().max(1);
                let x = i128::from(fp.max().x.0) + grid + half;
                (
                    (x + grid - 1).div_euclid(grid) * grid,
                    (i128::from(fp.min().y.0) + i128::from(fp.max().y.0)) / 2,
                )
            }
            (None, None) => {
                let (us, vs): (Vec<i64>, Vec<i64>) = panel.usable.iter().copied().unzip();
                let mid = |v: &[i64]| {
                    (i128::from(v.iter().copied().min().unwrap_or(0))
                        + i128::from(v.iter().copied().max().unwrap_or(0)))
                        / 2
                };
                (mid(&us), mid(&vs))
            }
        };
        Some(self.canvas()?.page().snapper.page_to_sheet(panel.to_page(p)))
    }

    /// The arrows while a layout ghost floats: the gesture's keyboard step (`LayoutGesture::step`), sent to the tool as
    /// a cursor move; nothing further that way is no error. Along a rail the ghost stops at a neighbour and at the rail
    /// end in words, as a selected placement does ("Blocked by -102F2", "At the rail end"); the ghost stays.
    fn step_layout_ghost(&mut self, dx: i64, dy: i64) -> Outcome {
        let Some(panel) = self.panel_tables() else {
            return Outcome::refused(key!("reason-no-panel-page"));
        };
        let grid = self.tools.layout_options.grid();
        let (p, exact) = match self
            .tools
            .tool
            .layout_gesture()
            .and_then(|g| g.step(&panel, (dx, dy), grid))
        {
            None => return Outcome::Done,
            Some(Step::To(p)) => (p, false),
            Some(Step::Exact(p)) => (p, true),
            Some(Step::Blocked(by)) => {
                let text = blocked_text(&panel, by);
                return self.refuse_with(text, key!("reason-layout-blocked"));
            }
        };
        let Some(at) = self
            .canvas()
            .map(|c| c.page().snapper.page_to_sheet(panel.to_page(p)))
        else {
            return Outcome::Done;
        };
        // The ghost leaves the measure typed: the card shows where it stands now.
        self.tools.layout_measure = None;
        if exact {
            // The tool resolves the step without snapping, as a pointer move with Shift held.
            let mods = crate::tools::Mods {
                shift: true,
                ..crate::tools::Mods::default()
            };
            return self.send_tool(&CanvasEvent::PointerMove { at, mods });
        }
        self.send_tool(&CanvasEvent::CursorMove { at })
    }

    /// The devices, glands and holes of the face in reading order (`face_things`: row by row from the top, a rail's
    /// devices as one row), which Tab steps through; empty off a panel page.
    fn steppable_things(&self) -> Vec<Uuid> {
        use ew_api::output::{ThingKind, thing_uuid};
        self.panel_tables().map_or_else(Vec::new, |panel| {
            panel
                .things
                .iter()
                .filter(|t| matches!(t.kind, ThingKind::Device | ThingKind::Gland | ThingKind::Hole))
                .map(|t| thing_uuid(t.record))
                .collect()
        })
    }

    /// The thing that a step of `step` (1 or −1) from the selection reaches: with none of them selected the first
    /// (the last for −1), else the one after (before) the selected; `None` past an end, where the walk stops: it does not
    /// wrap. `layout.next` takes it, and the keyboard leaves the canvas where there is none ([`Whole::canvas_steps`]).
    pub(crate) fn thing_after(&self, step: i64) -> Option<Uuid> {
        let on = self.steppable_things();
        let sel = &self.tools.selection;
        let current = sel
            .primary
            .map(|e| e.0)
            .filter(|id| on.contains(id))
            .or_else(|| sel.items.iter().map(|e| e.0).find(|id| on.contains(id)));
        let at = current.and_then(|c| on.iter().position(|p| *p == c));
        match at {
            Some(i) if step > 0 => on.get(i + 1),
            Some(i) => i.checked_sub(1).and_then(|j| on.get(j)),
            None if step > 0 => on.first(),
            None => on.last(),
        }
        .copied()
    }

    /// `layout.next` (Tab on a panel page) and `layout.previous` (Shift+Tab): the next or previous device, gland or hole
    /// of the face in reading order ([`Self::thing_after`], doc 12-3d §12.6); past the last (before the first) the
    /// keyboard leaves the canvas for the next pane (the previous), and nothing wraps. On a face that holds none, said in
    /// words.
    pub(crate) fn act_layout_step(&mut self, step: i64) -> Outcome {
        if self.panel_tables().is_none() {
            return Outcome::refused(key!("reason-no-panel-page"));
        }
        if self.steppable_things().is_empty() {
            let text = strings::text(key!("reason-no-things")).to_owned();
            return self.refuse_with(text, key!("reason-no-things"));
        }
        let Some(next) = self.thing_after(step) else {
            return self.leave_canvas(step);
        };
        if self
            .tools
            .selection
            .apply(&SelectionChange::Replace(vec![EntityRef(next)]))
        {
            self.announce_selection();
        }
        Outcome::Done
    }

    /// The turn keys turn one device: a selection of more things is refused in words, and nothing turns.
    fn refuse_many_turned(&mut self) -> Option<Outcome> {
        let n = self.selected_things().len();
        (n > 1).then(|| {
            let text = strings::format(key!("layout-one-at-a-time"), &[&n.to_string()]);
            self.refuse_with(text, key!("reason-layout-one-at-a-time"))
        })
    }

    /// The arrows with several things of the face selected, or a hole or a gland alone (doc 12-3d §12.6): one
    /// `layout.shift` of them all by one grid step, all of them or none; what stops it is said in the HUD and the live
    /// region, and the move in words ("Moved 10 mm down: 4 devices, 3 cable glands."). A held arrow is one undo step.
    fn shift_selected(&mut self, things: &[ew_api::output::FaceThing], (dx, dy): (i64, i64)) -> Outcome {
        let grid = self.tools.layout_options.grid();
        let ids: Vec<Id<()>> = things
            .iter()
            .map(|t| Id::from_uuid(ew_api::output::thing_uuid(t.record)))
            .collect();
        // The page's y grows downwards, the surface's v upwards.
        let by = Pt2::new(
            Nm(clamp64(i128::from(dx) * grid)),
            Nm(clamp64(-i128::from(dy) * grid)),
        );
        let mut kinds: Vec<(ew_api::output::ThingKind, usize)> = Vec::new();
        for t in things {
            match kinds.iter_mut().find(|(k, _)| *k == t.kind) {
                Some((_, n)) => *n += 1,
                None => kinds.push((t.kind, 1)),
            }
        }
        kinds.sort();
        let way = match (dx, dy) {
            (0, d) if d < 0 => key!("layout-way-up"),
            (0, _) => key!("layout-way-down"),
            (d, _) if d < 0 => key!("layout-way-left"),
            _ => key!("layout-way-right"),
        };
        let said = strings::format(
            key!("layout-moved-things"),
            &[
                &strings::mm(
                    grid,
                    strings::LengthOf::Project(self.panel_tables().is_some_and(|p| p.decimal_comma)),
                ),
                strings::text(way),
                &strings::render(&ew_api::output::things_words(&kinds)),
            ],
        );
        let before = self.revision();
        let edge_before: Vec<_> = self.over_edge(things).iter().map(|t| t.record).collect();
        let out = self.commit_layout_said(&ShiftThings { things: ids, by }, Some(said.clone()));
        let after = self.revision();
        match out {
            Outcome::Done if after != before => {
                // The move itself stays allowed, the check judges the margin; what it brought over an edge or into
                // an edge margin is said at once, from the rules' own findings, not only later in Messages.
                let mut came: Vec<(ew_api::output::ThingKind, usize)> = Vec::new();
                for t in self
                    .over_edge(things)
                    .iter()
                    .filter(|t| !edge_before.contains(&t.record))
                {
                    match came.iter_mut().find(|(k, _)| *k == t.kind) {
                        Some((_, n)) => *n += 1,
                        None => came.push((t.kind, 1)),
                    }
                }
                came.sort();
                let said = if came.is_empty() {
                    said
                } else {
                    let edge = strings::format(
                        key!("layout-moved-over-edge"),
                        &[&strings::render(&ew_api::output::things_words(&came))],
                    );
                    format!("{said} {edge}")
                };
                self.tools.announcement = Some(said.clone());
                let first = ew_api::output::thing_uuid(things[0].record);
                self.fold_nudge(first, (dx, dy), before, after);
                self.note_status(strings::Kept::said(said));
                Outcome::Done
            }
            Outcome::Failed { message } => {
                let text = in_words(&message);
                self.refuse_with(text, key!("reason-layout-shift"))
            }
            other => other,
        }
    }

    /// Folds a nudge of `first` one way into the nudge before it when it follows it at once (a held key): one undo
    /// step, and one line of the record: a `layout.move`'s last pose holds the earlier ones; a `layout.shift` moves by
    /// what both moved, as its amount is relative.
    fn fold_nudge(&mut self, first: Uuid, dir: (i64, i64), before: Option<u64>, after: Option<u64>) {
        let run = (first, dir, before);
        if self.tools.last_nudge == Some(run)
            && let Some(p) = &mut self.project
            && p.session.fold_last_step()
        {
            let last = self.record.steps.pop();
            let earlier = self.record.steps.pop();
            self.record.steps.extend(last.map(|mut l| {
                let shift_of = |params: &Value| serde_json::from_value::<ShiftThings>(params.clone());
                if l.cmd == ShiftThings::NAME
                    && let Some(e) = earlier.filter(|e| e.cmd == l.cmd)
                    && let (Ok(was), Ok(now)) = (shift_of(&e.params), shift_of(&l.params))
                {
                    let sum = |a: ew_units::Nm, b: ew_units::Nm| {
                        ew_units::Nm(clamp64(i128::from(a.0) + i128::from(b.0)))
                    };
                    let by = ew_units::Pt2::new(sum(was.by.x, now.by.x), sum(was.by.y, now.by.y));
                    if let Ok(merged) = AnyCommand::of(&ShiftThings { by, ..now }) {
                        l.params = merged.params;
                    }
                }
                l
            }));
        }
        self.tools.last_nudge = Some((first, dir, after));
    }

    /// `layout.nudge {dx, dy}` (the arrow keys with a placement selected): one grid step in the sticky mode. On a rail
    /// the arrow along the rail moves it; free stops where it would touch a neighbour at its minimum gap ("Blocked by
    /// -102F2") or the rail end, push pushes. On the plate it moves by the step in the arrow's direction. Nudges of one
    /// placement one way after each other (a held key) are one undo step.
    pub(crate) fn act_layout_nudge(&mut self, p: &Map<String, Value>) -> Outcome {
        let dir = |name: &str| p.get(name).and_then(Value::as_i64).unwrap_or(0).signum();
        let (dx, dy) = (dir("dx"), dir("dy"));
        if self.tools.tool.layout_gesture().is_some() {
            return self.step_layout_ghost(dx, dy);
        }
        // Several things, or a hole or a gland alone, move together; one device keeps its own way with push and swap.
        let things = self.selected_things();
        if things.len() > 1
            || things
                .first()
                .is_some_and(|t| t.kind != ew_api::output::ThingKind::Device)
        {
            return self.shift_selected(&things, (dx, dy));
        }
        let Some((panel, row)) = self.selected_placement() else {
            return Outcome::refused(key!("reason-no-placement"));
        };
        let grid = self.tools.layout_options.grid();
        let mode = self.tools.layout_options.mode;
        let q = Quarter::new(row.pose.2).quat();
        let cmd = match row.carrier.and_then(|c| panel.carrier(c)) {
            Some(rail) => {
                let (Some(axis), Some(length)) = (rail.axis, rail.length) else {
                    return Outcome::refused(key!("reason-no-placement"));
                };
                // The page's y grows downwards, the surface's v upwards.
                let sign = i128::from(dx) * axis.dir.0 + i128::from(-dy) * axis.dir.1;
                if sign == 0 {
                    return Outcome::Done;
                }
                let Some(own) = rail
                    .items
                    .iter()
                    .find(|i| i.placement.is_some_and(|x| x.as_uuid() == row.id))
                else {
                    return Outcome::refused(key!("reason-no-placement"));
                };
                let s0 = own.s0;
                let target = s0 + sign * grid;
                let s_left = if mode == SnapMode::Push && sign > 0 {
                    target
                } else {
                    match nudge_stop(&rail.items, own, length, target, sign) {
                        Stop::Free(s) => s,
                        Stop::Blocked(by) => {
                            let text = blocked_text(&panel, by);
                            return self.refuse_with(text, key!("reason-layout-blocked"));
                        }
                    }
                };
                let mode = if mode == SnapMode::Push && sign > 0 {
                    SnapMode::Push
                } else {
                    SnapMode::Free
                };
                let Some(x) = Nm::within_file(s_left + row.clip) else {
                    return Outcome::refused(key!("reason-point-outside-drawing"));
                };
                MovePlacement {
                    placement: Id::from_uuid(row.id),
                    carrier: None,
                    pose: Pose3 {
                        t: [x, Nm(0), Nm(0)],
                        q,
                    },
                    mode: Some(place_mode(mode)),
                    part: None,
                    added: None,
                }
            }
            None => {
                let (Some(x), Some(y)) = (
                    Nm::within_file(i128::from(row.pose.0) + i128::from(dx) * grid),
                    Nm::within_file(i128::from(row.pose.1) - i128::from(dy) * grid),
                ) else {
                    return Outcome::refused(key!("reason-point-outside-drawing"));
                };
                MovePlacement {
                    placement: Id::from_uuid(row.id),
                    carrier: None,
                    pose: Pose3 { t: [x, y, Nm(0)], q },
                    mode: None,
                    part: None,
                    added: None,
                }
            }
        };
        let said = strings::format(key!("toast-layout-moved"), &[&row.tag]);
        let before = self.revision();
        let out = self.commit_layout_said(&cmd, Some(said));
        let after = self.revision();
        if out == Outcome::Done && after != before {
            self.fold_nudge(row.id, (dx, dy), before, after);
        }
        out
    }

    /// `layout.rotate` (R) and `layout.flip` (X) on a panel page: to a floating ghost, its turn; to the selected
    /// placement, R turns it 90° on the plate and X turns it 180° on a rail (`layout.move`); R on a rail and X on the
    /// plate are refused in words with the keys of the keymap.
    pub(crate) fn act_layout_turn(&mut self, key: ToolKey) -> Outcome {
        if matches!(self.tools.tool.ghost(), Some(crate::tools::Ghost::Layout { .. })) {
            return self.send_tool(&CanvasEvent::Key(key));
        }
        if let Some(refused) = self.refuse_many_turned() {
            return refused;
        }
        let Some((panel, row)) = self.selected_placement() else {
            return Outcome::refused(key!("reason-no-placement"));
        };
        let on_rail = row.carrier.and_then(|c| panel.carrier(c)).is_some();
        let cmd = match (key, on_rail) {
            (ToolKey::RotateCw, false) => MovePlacement {
                placement: Id::from_uuid(row.id),
                carrier: None,
                pose: Pose3 {
                    t: [Nm(row.pose.0), Nm(row.pose.1), Nm(0)],
                    q: Quarter::new(row.pose.2 + 1).quat(),
                },
                mode: None,
                part: None,
                added: None,
            },
            (ToolKey::MirrorX, true) => MovePlacement {
                placement: Id::from_uuid(row.id),
                carrier: None,
                pose: Pose3 {
                    t: [Nm(row.pose.0), Nm(0), Nm(0)],
                    q: Quarter::new(if row.pose.2 == 2 { 0 } else { 2 }).quat(),
                },
                mode: Some(PlaceMode::Free),
                part: None,
                added: None,
            },
            _ => {
                let text = self.layout_turn_refusal();
                return self.refuse_with(text, key!("reason-layout-turn"));
            }
        };
        let said = strings::format(key!("toast-layout-turned"), &[&row.tag]);
        self.commit_layout_said(&cmd, Some(said))
    }

    /// The words of a refused turn (R on a rail, X on the plate) with the keys of the keymap: the text of
    /// `reason-layout-turn` wherever it shows, from `layout.rotate` and `layout.flip` here and from the layout place
    /// and Select tools' turn keys during a drag (`Whole::refusal_text`).
    pub(in crate::shell) fn layout_turn_refusal(&self) -> String {
        strings::format(
            key!("layout-wrong-turn"),
            &[
                &crate::command_bar::key_name(self, "tool.rotate_cw"),
                &crate::command_bar::key_name(self, "tool.mirror_x"),
            ],
        )
    }

    /// `layout.lock_selection` and `layout.unlock_selection` (Lock and Unlock in the canvas context menu over a
    /// placement): `layout.lock {placement, locked}` of the selected placement.
    pub(crate) fn act_layout_lock(&mut self, locked: bool) -> Outcome {
        let Some((_, row)) = self.selected_placement() else {
            return Outcome::refused(key!("reason-no-placement"));
        };
        self.commit_layout(&LockPlacement {
            placement: Id::from_uuid(row.id),
            locked,
        })
    }

    /// The one selected symbol and its texts where the page prints them; `None` unless exactly one representation is
    /// selected on a drawn page.
    pub fn selected_rep_texts(&self) -> Option<(Uuid, Vec<ew_api::output::SlotTextBox>)> {
        let canvas = self.canvas()?;
        let page = canvas.page();
        if page.panel.is_some() {
            return None;
        }
        let reps = crate::tools::transform::selected_reps(&self.tools.selection, page);
        let [rep] = reps.as_slice() else { return None };
        Some((
            rep.0,
            page.texts.iter().filter(|t| t.rep == rep.0).copied().collect(),
        ))
    }

    /// The selected symbols with a text a person moved, turned or showed, or held at a place the program keeps for it.
    pub(crate) fn selected_reps_with_moved_texts(&self) -> Vec<Uuid> {
        let Some(canvas) = self.canvas() else {
            return Vec::new();
        };
        let page = canvas.page();
        let mut out: Vec<Uuid> = crate::tools::transform::selected_reps(&self.tools.selection, page)
            .into_iter()
            .map(|e| e.0)
            .filter(|r| page.texts.iter().any(|t| t.rep == *r && (t.moved || t.kept)))
            .collect();
        out.dedup();
        out
    }

    /// The slot of the selected symbol's text under the pointer.
    pub fn text_under_pointer(&self) -> Option<u16> {
        self.text_at(self.canvas()?.pointer()?)
    }

    /// The slot of the selected symbol's text at the sheet point `at`: the canvas context menu's, where it was opened.
    pub(crate) fn text_at(&self, at: (i64, i64)) -> Option<u16> {
        let p = self.canvas()?.page().snapper.sheet_to_page(at);
        let (_, texts) = self.selected_rep_texts()?;
        texts
            .iter()
            .rev()
            .find(|t| {
                (t.rect.min().x.0..=t.rect.max().x.0).contains(&p.0)
                    && (t.rect.min().y.0..=t.rect.max().y.0).contains(&p.1)
            })
            .map(|t| t.slot)
    }

    /// `rep.hide_text {slot}` (Hide text in the canvas context menu over a text of the one selected symbol):
    /// `rep.text_set {rep, slot, visible: false}` at it and at each symbol of its row whose text the program places, one
    /// undo step (doc 06a §5.6 rule 2: else the next symbol of the row would print the words).
    pub(crate) fn act_rep_hide_text(&mut self, p: &Map<String, Value>) -> Outcome {
        let row = |s: &Self, rep: Uuid, slot: u64| match (&s.project, u16::try_from(slot)) {
            (Some(p), Ok(slot)) => p.session.row_symbols_with_text(rep, slot),
            _ => vec![rep],
        };
        self.show_text(p, (false, key!("action-rep-hide-text")), row)
    }

    /// `rep.show_text {slot}` (Show it here on a symbol's text that does not print, in Properties): `rep.text_set {rep,
    /// slot, visible: true}` at the one selected symbol.
    pub(crate) fn act_rep_show_text(&mut self, p: &Map<String, Value>) -> Outcome {
        self.show_text(p, (true, key!("action-rep-show-text")), |_, rep, _| vec![rep])
    }

    /// Shows or hides the slot `p` names at the symbols `at` gives for the one selected symbol, one undo step named
    /// `step`.
    fn show_text(
        &mut self,
        p: &Map<String, Value>,
        (visible, step): (bool, crate::strings::Key<'static>),
        at: impl Fn(&Self, Uuid, u64) -> Vec<Uuid>,
    ) -> Outcome {
        let Some((rep, _)) = self.selected_rep_texts() else {
            return Outcome::refused(key!("reason-text-one-symbol"));
        };
        let Some(slot) = p.get("slot").and_then(Value::as_u64) else {
            return failed(key!("error-missing-param"), &["slot"]);
        };
        let before = self.history_cursor();
        let mut first = None;
        for rep in at(self, rep, slot) {
            // The slot is the script's or the menu's parameter: the engine reads it and refuses one past a slot's range.
            let outcome = self.commit_from_host(&AnyCommand::named::<SetRepText>(
                json!({"rep": rep.to_string(), "slot": slot, "visible": visible}),
            ));
            if outcome != Outcome::Done {
                return outcome;
            }
            first.get_or_insert_with(|| self.step_mark());
        }
        if let Some(mark) = first {
            self.fold_since(&mark);
        }
        self.name_step(before, Some(step));
        Outcome::Done
    }

    /// `rep.reset_texts` (Put the text back in the canvas context menu over a text or a symbol): `rep.texts_reset` of the
    /// selected symbols whose texts were moved or turned, or are kept at a place.
    pub(crate) fn act_rep_reset_texts(&mut self) -> Outcome {
        let reps = self.selected_reps_with_moved_texts();
        if reps.is_empty() {
            return Outcome::refused(key!("reason-texts-not-moved"));
        }
        let reps = reps.iter().copied().map(Id::from_uuid).collect();
        self.commit_from_host(&ResetRepTexts { reps })
    }

    /// The selected symbols of a drawn page, in selection order; none on a panel layout.
    pub(crate) fn selected_rep_rows(&self) -> Vec<&ew_api::output::TableRep> {
        let Some(canvas) = self.canvas() else {
            return Vec::new();
        };
        let page = canvas.page();
        if page.panel.is_some() {
            return Vec::new();
        }
        crate::tools::transform::selected_reps(&self.tools.selection, page)
            .into_iter()
            .filter_map(|e| page.tables.reps.iter().find(|r| r.id == e.0))
            .collect()
    }

    /// Whether every selected symbol is kept in place (and one is selected): Keep in place shows its check.
    pub(crate) fn selection_kept_in_place(&self) -> bool {
        let reps = self.selected_rep_rows();
        !reps.is_empty() && reps.iter().all(|r| r.locked)
    }

    /// `rep.keep_in_place` (Keep in place in the canvas context menu over a symbol, doc 06a §2.4): `fields.set` of
    /// `locked` on the selected symbols, one undo step: kept when one of them is not yet, else let go. A toast with
    /// Undo names them by their tags.
    pub(crate) fn act_rep_keep_in_place(&mut self) -> Outcome {
        let reps = self.selected_rep_rows();
        if reps.is_empty() {
            return Outcome::refused(key!("reason-keep-in-place-no-symbol"));
        }
        let keep = !reps.iter().all(|r| r.locked);
        let targets: Vec<Id<()>> = reps.iter().map(|r| Id::from_uuid(r.id)).collect();
        let mut names: Vec<String> = Vec::new();
        for r in &reps {
            let name = r
                .device
                .and_then(|d| self.project.as_ref()?.session.device_tag(d))
                .or_else(|| r.ip.as_ref().map(|ip| ip.name.clone()))
                .unwrap_or_else(|| strings::text(key!("keep-in-place-untagged")).to_owned());
            if !names.contains(&name) {
                names.push(name);
            }
        }
        let out = self.commit_from_host(&SetFields {
            kind: KindName::Representation,
            targets,
            path: "locked".to_owned(),
            value: Value::Bool(keep),
            copies: Vec::new(),
        });
        if out == Outcome::Done {
            let (count, names) = (names.len(), names.join(", "));
            let text = if keep {
                strings::format_counted(crate::count_key!("toast-kept-in-place"), count, &[&names])
            } else {
                strings::format(key!("toast-let-go"), &[&names])
            };
            self.notify(text, true);
        }
        out
    }

    /// `layout.reset_label` (Reset label position in the canvas context menu over a placement): `layout.label_move
    /// {placement}` of the selected placement, which puts its label back where the label rules place it.
    pub(crate) fn act_layout_reset_label(&mut self) -> Outcome {
        let Some((_, row)) = self.selected_placement() else {
            return Outcome::refused(key!("reason-no-placement"));
        };
        self.commit_layout(&MoveLayoutLabel {
            placement: Id::from_uuid(row.id),
            at: None,
        })
    }

    /// `layout.labels {show}` (Labels: Tags, Item numbers or Both in a panel page's menu): the page's Labels row set
    /// through its own edit (`Session::layout_edit`), one undo step.
    pub(crate) fn act_layout_labels(&mut self, p: &Map<String, Value>) -> Outcome {
        let row_word = match p.get("show").and_then(Value::as_str) {
            Some("tags") => "Tags",
            Some("item_numbers") => "Item numbers",
            Some("both") => "Both",
            Some("tags_or_numbers") => "Tags or numbers",
            Some(_) => return failed(key!("error-bad-param"), &["show"]),
            None => return failed(key!("error-missing-param"), &["show"]),
        };
        let (Some(page), Some(project)) = (self.focused_page_id(), &self.project) else {
            return Outcome::refused(key!("reason-no-panel-page"));
        };
        let edit = ew_api::output::LayoutEdit {
            kind: "page".to_owned(),
            target: page,
            others: Vec::new(),
            row: "derived.labels".to_owned(),
            text: row_word.to_owned(),
        };
        match project.session.layout_edit(&edit) {
            Ok(cmd) => self.commit_from_host(&cmd),
            Err(e) => Outcome::Failed {
                message: crate::shell::tools::layout_edit_words(&e),
            },
        }
    }

    /// `layout.reset_labels` (Reset label positions in the canvas context menu over an empty spot of a panel page):
    /// `layout.labels_reset` of every placement of the page whose label was moved, one undo step.
    pub(crate) fn act_layout_reset_labels(&mut self) -> Outcome {
        let moved = self.moved_labels();
        if moved.is_empty() {
            return Outcome::refused(key!("reason-labels-not-moved"));
        }
        let placements = moved.iter().copied().map(Id::from_uuid).collect();
        self.commit_layout(&ResetLayoutLabels { placements })
    }

    /// `layout.fit_sheet` (Fit the layout to the sheet, in a panel page's menu and Page ▸ Order): the focused page's
    /// view at the fitting scale, centred on the sheet (`Session::sheet_fit`), one undo step; refused in words where
    /// the layout takes the whole sheet already.
    pub(crate) fn act_layout_fit_sheet(&mut self) -> Outcome {
        let (Some(page), Some(project)) = (self.focused_page_id(), &self.project) else {
            return Outcome::refused(key!("reason-no-panel-page"));
        };
        match project.session.sheet_fit(page) {
            Some(cmd) => self.commit_from_host(&cmd),
            None => Outcome::refused(key!("reason-layout-fits-sheet")),
        }
    }

    /// `page.add_legend` (Page ▸ Add legend): the legend of the focused panel page's layout. Where it prints every row
    /// and every text whole beside the layout (`Session::legend_offer`), an embedded legend block there
    /// (`report_block.create` of kind `enclosure_legend`, the no-grid frame's form as Report… takes it); else its legend
    /// page, and a toast that says why (doc 12 §5.4). One undo step.
    pub(crate) fn act_page_add_legend(&mut self) -> Outcome {
        let Some(page) = self.focused_page_id() else {
            return Outcome::refused(key!("reason-legend-no-layout"));
        };
        let r = match self.legend_offer() {
            ew_api::output::LegendOffer::At(r) => r,
            ew_api::output::LegendOffer::NoRoom => {
                let out = self.add_legend_page(page);
                if out == Outcome::Done {
                    let folio = self.legend_page_folio(page);
                    self.notify(strings::format(key!("toast-legend-own-page"), &[&folio]), false);
                }
                return out;
            }
            ew_api::output::LegendOffer::Exists(_) => return Outcome::refused(key!("reason-legend-exists")),
            ew_api::output::LegendOffer::Paged => return Outcome::refused(key!("reason-legend-paged")),
            ew_api::output::LegendOffer::NoLayout => {
                return Outcome::refused(key!("reason-legend-no-layout"));
            }
        };
        let Some(form) = crate::wizard::shipped_form_id(crate::wizard_data::NOGRID_FRAME) else {
            return Outcome::refused(key!("reason-no-project"));
        };
        let held = self
            .project_session()
            .is_some_and(|s| s.query().forms().iter().any(|(f, _)| f == form));
        let form_copies = match self.project_session() {
            Some(session) if !held => {
                let keys = [crate::wizard_data::NOGRID_FRAME, crate::wizard_data::TITLE_BLOCK];
                crate::wizard::shipped_forms_lacking(session, &keys)
            }
            _ => Vec::new(),
        };
        let out = self.commit_from_host(&CreateReportBlock {
            embedded: Some(EmbedSpec {
                page: Id::from_uuid(page),
                rect: Bounds(r),
                extra: Default::default(),
            }),
            columns: legend_columns(),
            form_copies,
            ..report_block(ReportSource::Kind(ReportKind::EnclosureLegend), form)
        });
        // A legend beside devices that show their tags offers their numbers.
        if out == Outcome::Done && !self.panel_view_shows_numbers() {
            let numbers = self.session_offer(
                "item_numbers",
                key!("layout-show-item-numbers"),
                vec![("layout.labels", serde_json::json!({ "show": "item_numbers" }))],
            );
            self.notify_offer(strings::text(key!("toast-legend-tags")).to_owned(), numbers);
        }
        out
    }

    /// The legend page of the panel page `page`'s layout (doc 12 §5.4): a page block of kind `enclosure_legend` that
    /// names `page` (`layout_page`; its folio and section follow the page), on the set's own frame as Report… makes a
    /// list, with the legend's five columns and the title that names its layout. One undo step.
    fn add_legend_page(&mut self, page: Uuid) -> Outcome {
        self.add_legend_list(page, legend_columns())
    }

    /// [`Self::add_legend_page`] with the printed `columns`.
    fn add_legend_list(&mut self, page: Uuid, columns: Vec<ReportColumn>) -> Outcome {
        let Some((form, copies)) = self.list_form() else {
            return Outcome::refused(key!("reason-no-project"));
        };
        self.commit_from_host(&CreateReportBlock {
            layout_page: Some(Id::from_uuid(page)),
            columns,
            title: strings::shipped_mltext(&strings::keyed(key!("layout-legend-title"), Vec::new())),
            form_copies: copies,
            ..report_block(ReportSource::Kind(ReportKind::EnclosureLegend), form)
        })
    }

    /// The printed folio of the first legend page of the panel page `page`'s layout; empty without one.
    fn legend_page_folio(&self, page: Uuid) -> String {
        self.project_session()
            .and_then(|s| s.legend_page_folio(page))
            .unwrap_or_default()
    }

    /// The legend page a new layout view gets (doc 12 §5.4), in the undo step of the act that made the view, so that
    /// one undo takes back both.
    pub(in crate::shell) fn add_view_legend(&mut self) {
        let Some(page) = self.focused_page_id() else {
            return;
        };
        if matches!(
            self.legend_offer(),
            ew_api::output::LegendOffer::NoLayout
                | ew_api::output::LegendOffer::Exists(_)
                | ew_api::output::LegendOffer::Paged
        ) {
            return;
        }
        let mark = self.step_mark();
        if self.add_legend_page(page) == Outcome::Done {
            self.fold_since(&mark);
        }
    }

    /// `report_block.legend_to_page` (Move the legend to its own page, in the legend's menu and Page ▸ Order): the
    /// embedded legend of the focused panel page becomes its legend page (doc 12 §5.4): the page block is made, with
    /// the box's own printed columns (else the legend's five), and the box removed, in one undo step.
    pub(crate) fn act_report_block_legend_to_page(&mut self) -> Outcome {
        let (Some(page), ew_api::output::LegendOffer::Exists(block)) =
            (self.focused_page_id(), self.legend_offer())
        else {
            return Outcome::refused(key!("reason-legend-no-box"));
        };
        let own: Vec<ReportColumn> = self
            .project_session()
            .and_then(|s| {
                let q = s.query();
                let (_, b) = q.report_blocks().iter().find(|(id, _)| id.as_uuid() == block)?;
                Some(b.columns.clone())
            })
            .unwrap_or_default();
        let columns = if own.is_empty() { legend_columns() } else { own };
        let out = self.add_legend_list(page, columns);
        if out != Outcome::Done {
            return out;
        }
        let mark = self.step_mark();
        let gone = self.commit_from_host(&DeleteSelection {
            targets: vec![TargetRef {
                kind: KindName::ReportBlock,
                id: Id::from_uuid(block),
            }],
        });
        if gone != Outcome::Done {
            let _ = run_handler!(self, "edit.undo", &Map::new());
            return gone;
        }
        self.fold_since(&mark);
        self.tools.selection.clear();
        let folio = self.legend_page_folio(page);
        self.notify(strings::format(key!("toast-legend-moved"), &[&folio]), true);
        Outcome::Done
    }

    /// `layout.options {mode?, grid?}` (the tool options card's segmented controls): the sticky mode (`free`, `push`,
    /// `swap`) and the grid step (`5`, `1` mm).
    pub(crate) fn act_layout_options(&mut self, p: &Map<String, Value>) -> Outcome {
        let mut options = self.tools.layout_options;
        match p.get("mode").and_then(Value::as_str) {
            None => {}
            Some("free") => options.mode = SnapMode::Free,
            Some("push") => options.mode = SnapMode::Push,
            Some("swap") => options.mode = SnapMode::Swap,
            Some(_) => return failed(key!("error-bad-param"), &["mode"]),
        }
        match p.get("grid").and_then(Value::as_u64) {
            None => {}
            Some(g @ (1 | 5)) => options.grid_mm = g as u8,
            Some(_) => return failed(key!("error-bad-param"), &["grid"]),
        }
        self.tools.layout_options = options;
        Outcome::Done
    }

    /// Commits a `layout.*` command built by the host ([`Self::commit_layout_said`] without words of its own).
    fn commit_layout(&mut self, cmd: &dyn DynCommand) -> Outcome {
        self.commit_layout_said(cmd, None)
    }

    /// Commits a `layout.*` command built by the host. A commit that leaves ways of the cabinet's wires no longer
    /// holding says so, after `said` (what the step did: "Turned -X1031."), with Undo and Route (doc 12-3d §12.5:
    /// "Turned -X1031. The routes of 5 wires are no longer valid.").
    fn commit_layout_said(&mut self, cmd: &dyn DynCommand, said: Option<String>) -> Outcome {
        let before = self.stale_ways();
        let out = self.commit_from_host(cmd);
        self.tools.layout_announce |= out == Outcome::Done;
        if out == Outcome::Done {
            self.say_stale_ways(before, said);
        }
        out
    }

    /// Where the placement `id` stands and how many things still wait for the face, in words ("-102S1 placed on the
    /// door at X 370, Y 300 · 2 wait", doc 12-3d §12.7).
    fn placed_said(&self, id: Uuid) -> Option<String> {
        let panel = self.panel_tables()?;
        let row = panel.placement(id)?;
        let thing = panel.thing(id)?;
        let mm = |n: i128| strings::mm(n, strings::LengthOf::Project(panel.decimal_comma));
        let face = self
            .project_session()
            .and_then(|s| s.surface_kind_word(panel.surface))
            .unwrap_or("plate");
        let at = match (thing.centre, row.carrier.and_then(|c| panel.carrier(c))) {
            (Some((x, y)), _) => strings::format(key!("layout-place-face"), &[face, &mm(x), &mm(y)]),
            (None, Some(rail)) => strings::format(
                key!("layout-place-rail"),
                &[
                    &strings::render(&rail.label),
                    &mm(rail.from_start(i128::from(row.pose.0))),
                ],
            ),
            (None, None) => return None,
        };
        Some(strings::format_counted(
            count_key!("layout-placed"),
            self.waiting_here().len(),
            &[&row.tag, &at],
        ))
    }

    /// How many wires of the cabinet of the page shown have a way that no longer valids (`Session::cabinet_due`); 0 off
    /// a panel page.
    pub(in crate::shell) fn stale_ways(&self) -> usize {
        self.current_folio()
            .and_then(|f| self.project_session().and_then(|p| p.cabinet_due(f)))
            .map_or(0, |(_, stale)| stale)
    }

    /// After a committed step of the layout (the arrows, a turn key, a drag, a measure typed in Properties): when it
    /// left more ways no longer validing than `before`, the toast says what the step did (`said`, "Turned -X1031.") and
    /// that, with Undo and Route (doc 12-3d §12.5: "Turned -X1031. The routes of 5 wires are no longer valid."). A stale way
    /// stays drawn dashed where it was laid until Route lays it again; the toast says why.
    pub(in crate::shell) fn say_stale_ways(&mut self, before: usize, said: Option<String>) {
        let after = self.stale_ways();
        if after <= before {
            return;
        }
        let text = strings::format_count(count_key!("toast-ways-stale"), after);
        let route = self.session_offer(
            "route",
            key!("action-layout-route"),
            vec![("layout.route", Value::Null)],
        );
        let undo = self.undo_offer();
        let sentences: Vec<String> = said.into_iter().chain([text]).collect();
        self.notes
            .push(crate::notifications::Note::of("edit", sentences).offering([undo, route]));
    }

    /// The after-commit duty of a `layout.*` commit (at the end of its dispatch, the page read again): the live region
    /// says where the selected placement now is ("-102F1, rail 1 at 163 mm, no findings").
    pub(in crate::shell) fn after_layout_commit(&mut self) {
        // The placement a layout drop made (the one its outcome names: of a device's two blocks, the one placed) is the
        // selection, replacing it; where it stands and what still waits is said (doc 12-3d §12.7: "-102S1 placed at
        // X 370, Y 300 · 2 wait").
        let made = self
            .tools
            .last_primary
            .as_deref()
            .and_then(|s| s.parse::<Uuid>().ok());
        if let Some(device) = self.tools.placed_device.take()
            && let Some(id) = self.panel_tables().and_then(|p| {
                (p.placements.iter())
                    .find(|r| r.device == device && Some(r.id) == made)
                    .map(|r| r.id)
            })
            && self
                .tools
                .selection
                .apply(&SelectionChange::Replace(vec![EntityRef(id)]))
        {
            self.announce_selection();
            self.tools.layout_measure = None;
            if let Some(said) = self.placed_said(id) {
                self.tools.layout_announce = false;
                self.tools.announcement = Some(said.clone());
                self.note_status(strings::Kept::said(said));
            }
        }
        if std::mem::take(&mut self.tools.layout_announce)
            && let Some(text) = self.layout_live_text()
        {
            self.tools.announcement = Some(text);
        }
    }
}

/// The printed columns of a legend a person makes ([`ew_api::output::LEGEND_COLUMNS`]) as `report_block.create`
/// takes them.
fn legend_columns() -> Vec<ReportColumn> {
    ew_api::output::LEGEND_COLUMNS
        .iter()
        .map(|(key, weight)| ReportColumn {
            key: (*key).to_owned(),
            weight: *weight,
            heading: MlText::new(),
            extra: Default::default(),
        })
        .collect()
}

impl Area<State> {
    /// What Delete does to placements on the panel page shown, by the face's word ("Take off the door"): a placement
    /// is taken off its face and its device waits in Unplaced devices. `None` off a panel page.
    pub(crate) fn take_off_label(&self) -> Option<String> {
        let surface = self.panel_tables()?.surface;
        let key = match self.project_session()?.surface_kind_word(surface)? {
            "plate" => key!("layout-take-off-plate"),
            "door" => key!("layout-take-off-door"),
            "left" => key!("layout-take-off-left"),
            "right" => key!("layout-take-off-right"),
            "top" => key!("layout-take-off-top"),
            "bottom" => key!("layout-take-off-bottom"),
            _ => return None,
        };
        Some(strings::text(key).to_owned())
    }

    /// After placements were taken off their face by Delete (`tags`, as they read before): the toast says they wait
    /// in Unplaced devices, with Undo.
    pub(in crate::shell) fn say_taken_off(&mut self, tags: &[String]) {
        let Some(first) = tags.first() else {
            return;
        };
        let text = strings::format_counted(count_key!("layout-taken-off"), tags.len(), &[first]);
        let undo = self.undo_offer();
        self.notes
            .push(crate::notifications::Note::of("edit", vec![text]).offering([undo]));
    }

    /// What a position typed in Properties for the placement `before` on a rail became, the page's tables `panel` as
    /// they stood before it (`layout.move` in mode free goes to the nearest place that fits): in the words of a stopped
    /// nudge, with where it stands now ("Blocked by -101G1: -201X1 stands at 328.2 mm."); `None` where it stands at
    /// `typed`, the clip point typed.
    pub(in crate::shell) fn typed_position_said(
        &self,
        panel: &PanelTables,
        before: &PanelPlacement,
        typed: i128,
    ) -> Option<String> {
        let now = i128::from(self.panel_tables()?.placement(before.id)?.pose.0);
        if now == typed {
            return None;
        }
        let rail = panel.carrier(before.carrier?)?;
        let own = rail
            .items
            .iter()
            .find(|i| i.placement.is_some_and(|x| x.as_uuid() == before.id))?;
        let why = match crate::tools::layout::blocker_at(&rail.items, own, rail.length?, typed - before.clip)
        {
            Some(by) => blocked_text(panel, by),
            None => strings::text(key!("layout-no-room")).to_owned(),
        };
        Some(strings::format(
            key!("layout-typed-moved"),
            &[
                &why,
                &before.tag,
                &strings::mm(
                    rail.from_start(now),
                    strings::LengthOf::Project(panel.decimal_comma),
                ),
            ],
        ))
    }
}

/// The tool options card's place of a floating layout ghost (`Whole::layout_place_card`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PlaceCard {
    /// The thing: its tag.
    pub label: String,
    /// The measures: (field, its label's key, its value as shown or typed).
    pub fields: Vec<(&'static str, Key<'static>, String)>,
    /// Where they count from: "mm from the bottom-left corner", "mm along Rail 1 from its left end".
    pub from: String,
    /// The field typed into, which has the keys.
    pub typing: Option<&'static str>,
    /// Why the measure typed cannot be.
    pub error: Option<String>,
}

/// The words of a stopped nudge: "Blocked by -102F2" for a neighbour's placement, "At the rail end" for the end.
fn blocked_text(panel: &PanelTables, by: Option<Uuid>) -> String {
    match by.and_then(|p| panel.placement(p)) {
        Some(n) => strings::format(key!("layout-blocked"), &[&n.tag]),
        None => strings::text(key!("layout-rail-end")).to_owned(),
    }
}
