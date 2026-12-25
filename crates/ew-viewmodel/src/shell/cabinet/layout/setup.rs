// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Setting the panel up from the window (doc 12 §3): the draw tools of a rail and a duct, Create enclosure, a
//! cabinet's other part, Auto-fill rail and Give location, each a dialog whose refusal reads as a sentence.

use super::*;
use crate::shell::cabinet::dialogs::CabinetOrigin;
use crate::shell::forms::{NEW_ENCLOSURE, NEW_LOCATION, first_part, given_flag, new_location_field};
use ew_api::AnyCommand;
use ew_api::commands::SetFields;
use ew_api::commands::{AutoFill, CreateEnclosureFromPart, CreateStructureNode, FillOrder};
use ew_api::output::Id;

/// A command's refusal as a sentence under a set-up dialog's fields: without the command's name before it
/// (`layout.enclosure.create_from_part: location J-E-2416 already has …` reads "Location J-E-2416 already has …."),
/// capitalised and with its full stop.
pub(super) fn in_words(message: &str) -> String {
    let rest = match message.split_once(": ") {
        Some((name, rest)) if name.starts_with("layout.") && !name.contains(' ') => rest,
        _ => message,
    };
    let mut chars = rest.chars();
    let mut out: String = match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    };
    if !out.ends_with('.') {
        out.push('.');
    }
    out
}

/// A device Auto-fill rail lists.
struct FillOffer {
    device: Uuid,
    tag: String,
    /// Whether it starts ticked.
    ticked: bool,
    /// Its tag and why it does not go on a rail; `None` for one that can be ticked.
    why: Option<String>,
}

/// The orders of the Auto-fill rail dialog, `(value, words)` (a choice list built at run time).
fn fill_orders() -> Vec<(String, String)> {
    vec![
        (
            "schematic".to_owned(),
            strings::text(key!("auto-fill-order-schematic")).to_owned(),
        ),
        (
            "dt".to_owned(),
            strings::text(key!("auto-fill-order-dt")).to_owned(),
        ),
    ]
}

/// The draw tool's carrier kind (`rail`, `duct`) of the tool name `name`.
fn draw_kind(name: &str) -> Option<&'static str> {
    match name {
        "rail_draw" => Some("rail"),
        "duct_draw" => Some("duct"),
        _ => None,
    }
}

impl Area<State> {
    /// The page the focused canvas shows, by ID; `None` without one.
    pub(in crate::shell) fn focused_page_id(&self) -> Option<Uuid> {
        match self.current_page()? {
            crate::canvas::PageId(ew_dl::Destination::Page(id)) => Some(id),
            _ => None,
        }
    }

    /// The parts a draw tool of `kind` (`rail`, `duct`) offers: the project's copies of the kind, then the
    /// installed libraries' parts, embedded through `copies` when drawn.
    ///
    /// The offers are kept for (session, revision, kind): arming the tool or changing its options computes
    /// them afresh, a new revision too; the options card's every frame reuses them.
    pub fn draw_part_offers(&self, kind: &str) -> Vec<crate::tools::DrawPart> {
        let Some(project) = &self.project else {
            return Vec::new();
        };
        let Some(kind) = ["rail", "duct"].into_iter().find(|k| *k == kind) else {
            return Vec::new();
        };
        let key = (
            self.project_epoch().unwrap_or(0),
            self.revision().unwrap_or(0),
            kind,
        );
        if let Some((k, offers)) = self.tools.draw_offers.borrow().as_ref()
            && *k == key
        {
            return offers.clone();
        }
        bump(&self.calls, |c| c.layout_part_offers += 1);
        let offers: Vec<crate::tools::DrawPart> = project
            .session
            .layout_part_offers(kind)
            .into_iter()
            .map(|o| crate::tools::DrawPart {
                part: o.part,
                number: o.number,
                profile: o.profile,
                size: o.size,
                copies: o.copies,
            })
            .collect();
        *self.tools.draw_offers.borrow_mut() = Some((key, offers.clone()));
        offers
    }

    /// Drops the draw tools' kept part offers: the next read computes them (a draw tool armed, its options changed).
    fn forget_draw_offers(&self) {
        *self.tools.draw_offers.borrow_mut() = None;
    }

    /// The part a draw tool of `kind` draws with: the tool option's when it is still offered, else the first offer.
    fn draw_part(&self, kind: &str) -> Option<crate::tools::DrawPart> {
        let offers = self.draw_part_offers(kind);
        let sticky = match kind {
            "rail" => self.tools.layout_options.rail_part,
            _ => self.tools.layout_options.duct_part,
        };
        sticky
            .and_then(|s| offers.iter().find(|o| o.part == s).cloned())
            .or_else(|| offers.into_iter().next())
    }

    /// The tool options card of Draw rail or Draw duct; `None` while another tool runs.
    pub fn draw_card(&self) -> Option<crate::tools::DrawCard> {
        let kind = draw_kind(self.tools.tool.name())?;
        let parts: Vec<String> = self
            .draw_part_offers(kind)
            .into_iter()
            .map(|o| o.number)
            .collect();
        let part = self.draw_part(kind);
        let panel = self.panel_tables();
        let of = strings::LengthOf::Project(panel.as_ref().is_some_and(|p| p.decimal_comma));
        let size = (kind == "duct" && part.as_ref().and_then(|p| p.size).is_none()).then(|| {
            let (w, h) = self.tools.layout_options.duct_size;
            (strings::mm(w, of), strings::mm(h, of))
        });
        let part_number = part.map(|p| p.number);
        let any = self.tools.tool.as_any()?;
        if let Some(t) = any.downcast_ref::<crate::tools::RailDrawTool>() {
            Some(t.draw_card_state(parts, part_number, panel.as_deref()))
        } else {
            any.downcast_ref::<crate::tools::DuctDrawTool>()
                .map(|t| t.draw_card_state(parts, part_number, size, panel.as_deref()))
        }
    }

    /// `tool.rail_draw` (Draw ▸ Layout ▸ Rail): arms Draw rail with the tool option's rail part.
    pub(crate) fn act_tool_rail_draw(&mut self) -> Outcome {
        self.forget_draw_offers();
        let part = self.draw_part("rail");
        self.activate_tool(Box::new(crate::tools::RailDrawTool::new(part)));
        Outcome::Done
    }

    /// `tool.duct_draw` (Draw ▸ Layout ▸ Duct): arms Draw duct with the tool option's duct part and size.
    pub(crate) fn act_tool_duct_draw(&mut self) -> Outcome {
        self.forget_draw_offers();
        let part = self.draw_part("duct");
        let size = self.tools.layout_options.duct_size;
        self.activate_tool(Box::new(crate::tools::DuctDrawTool::new(part, size)));
        Outcome::Done
    }

    /// `layout.draw_options {part?, width?, height?}` (the draw tools' options card): the part by its number, a
    /// duct's width and height in millimetres; the choice stays for the next drawing, and the running tool takes it.
    pub(crate) fn act_layout_draw_options(&mut self, p: &Map<String, Value>) -> Outcome {
        let Some(kind) = draw_kind(self.tools.tool.name()) else {
            return Outcome::refused(key!("reason-no-draw-tool"));
        };
        self.forget_draw_offers();
        if let Some(number) = p.get("part").and_then(Value::as_str) {
            let Some(offer) = self
                .draw_part_offers(kind)
                .into_iter()
                .find(|o| o.number == number)
            else {
                return failed(key!("error-bad-param"), &["part"]);
            };
            match kind {
                "rail" => self.tools.layout_options.rail_part = Some(offer.part),
                _ => self.tools.layout_options.duct_part = Some(offer.part),
            }
        }
        let mut size = self.tools.layout_options.duct_size;
        for (name, first) in [("width", true), ("height", false)] {
            let Some(v) = p.get(name) else { continue };
            let text = match v {
                Value::String(s) => s.clone(),
                Value::Number(n) => n.to_string(),
                _ => return failed(key!("error-bad-param"), &[name]),
            };
            match ew_api::output::parse_mm(&text).filter(|n| *n > 0 && *n <= 10_000_000_000) {
                Some(nm) if first => size.0 = nm,
                Some(nm) => size.1 = nm,
                None => return failed(key!("reason-draw-size"), &[text.trim()]),
            }
        }
        self.tools.layout_options.duct_size = size;
        let part = self.draw_part(kind);
        if let Some(any) = self.tools.tool.as_any_mut() {
            if let Some(t) = any.downcast_mut::<crate::tools::RailDrawTool>() {
                t.set_part(part);
            } else if let Some(t) = any.downcast_mut::<crate::tools::DuctDrawTool>() {
                t.set_part(part);
                t.set_option_size(size);
            }
        }
        Outcome::Done
    }

    /// `layout.draw_measure {field, text?, commit?}` (Draw rail / Draw duct options card): types datum-relative
    /// coordinates or length (`start_x`, `start_y`, `length`, `end_x`, `end_y`), toggles `direction` (`horizontal` |
    /// `vertical`), or commits (`place` / `finish` / `commit: true`).
    pub(crate) fn act_layout_draw_measure(&mut self, p: &Map<String, Value>) -> Outcome {
        let field = match p.get("field").and_then(Value::as_str) {
            Some(
                f @ ("start_x" | "start_y" | "length" | "end_x" | "end_y" | "direction" | "place" | "finish"),
            ) => f,
            _ => return failed(key!("error-bad-param"), &["field"]),
        };
        let text = p
            .get("text")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        if field == "direction"
            && !matches!(
                text.to_ascii_lowercase().as_str(),
                "horizontal" | "h" | "vertical" | "v"
            )
        {
            return failed(key!("error-bad-param"), &["text"]);
        }
        let commit = p.get("commit").and_then(Value::as_bool).unwrap_or(false);
        if draw_kind(self.tools.tool.name()).is_none() {
            return Outcome::refused(key!("reason-no-draw-tool"));
        }
        let Some((page, points_per_nm, pane)) = self.focused_canvas() else {
            return Outcome::refused(key!("reason-no-panel-page"));
        };
        let Some(panel) = page.panel.as_deref() else {
            return Outcome::refused(key!("reason-no-panel-page"));
        };
        let before = self.tools.tool.status_hint();
        self.tool_takes_typed();
        let out = {
            let host = &mut self.tools;
            let cx = crate::tools::ToolCx {
                page: &page,
                points_per_nm,
                pane,
                snapper: &page.snapper,
                selection: &host.selection,
                layout: host.layout_options,
                connect_on_move: host.connect_on_move,
            };
            let Some(any) = host.tool.as_any_mut() else {
                return Outcome::refused(key!("reason-no-draw-tool"));
            };
            if let Some(t) = any.downcast_mut::<crate::tools::RailDrawTool>() {
                t.apply_measure(field, &text, commit, &cx, panel)
            } else if let Some(t) = any.downcast_mut::<crate::tools::DuctDrawTool>() {
                t.apply_measure(field, &text, commit, &cx, panel)
            } else {
                return Outcome::refused(key!("reason-no-draw-tool"));
            }
        };
        let after = self.tools.tool.status_hint();
        if after != before {
            self.announce_tool();
        }
        self.apply_tool_output(out)
    }

    /// `layout.enclosure_new {location, part, new_location?}` (Project ▸ Enclosure…):
    /// `layout.enclosure.create_from_part` of the location (its code or ID) with the enclosure part (its number or ID:
    /// a project copy, or an installed library's part, embedded through `copies` with its plate part), the focused
    /// page's function as the enclosure device's. The location `new` (the form's first choice, "New location"), or
    /// `new_location` given alone, makes the location node of the code `new_location` first (`structure.create_node`,
    /// one undo step more; a code an existing location has takes that location), so a new project gets its panel
    /// layout without a detour through Structure node… (Enclosure… is not disabled in a
    /// project without a location). If the enclosure is refused after the node is made, the node is taken back. In the
    /// window without a location and a part the Create enclosure dialog opens (the focused page's location, else a new
    /// one, and the first part chosen); a refusal stays under its fields.
    pub(crate) fn act_layout_enclosure_new(&mut self, p: &Map<String, Value>) -> Outcome {
        const ACTION: &str = "layout.enclosure_new";
        let given = |name: &str| {
            p.get(name)
                .and_then(Value::as_str)
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty())
        };
        let new_code = given("new_location");
        // Change its cabinet… of the dialog on a location that has its enclosure: the part dialog of that enclosure's
        // device, whose choice of a cabinet changes the enclosure with its plate and its surfaces.
        if flag(p, "change_part") {
            let tag = given("location").and_then(|l| {
                (self.project.as_ref()?.session.location_enclosures().into_iter())
                    .find(|(id, ..)| id.to_string() == l)
                    .map(|(_, tag, ..)| tag)
            });
            let Some(tag) = tag else {
                return failed(key!("error-bad-param"), &["location"]);
            };
            self.dialog = None;
            let out = self.dispatch("select.set", &json!({ "refs": [format!("tag:{tag}")] }));
            if out != Outcome::Done {
                return out;
            }
            return self.dispatch("part.choose", &json!({}));
        }
        let (location, part) = (
            given("location").or_else(|| new_code.as_ref().map(|_| NEW_LOCATION.to_owned())),
            given("part"),
        );
        let (Some(location), Some(part)) = (location.clone(), part.clone()) else {
            let missing = if location.is_none() { "location" } else { "part" };
            return match self.mode {
                crate::shell::Mode::Headless => failed(key!("error-missing-param"), &[missing]),
                // Create is disabled while a field is empty; Enter in the form says why in the same words.
                crate::shell::Mode::Gui if self.in_form_of(ACTION) => {
                    let message = strings::text(if location.is_none() {
                        key!("reason-enclosure-location")
                    } else {
                        key!("reason-enclosure-part")
                    })
                    .to_owned();
                    self.form_failed(ACTION, message)
                }
                crate::shell::Mode::Gui => {
                    let form = self.enclosure_form(location, part);
                    self.open_dialog(crate::shell::Dialog::Form(form))
                }
            };
        };
        let page = self.focused_page_id();
        let project = or_return!(crate::shell::gated(&self.project));
        let locations = project.session.layout_locations();
        let listed = |id: Uuid| {
            (locations.iter())
                .find(|(l, _)| *l == id)
                .cloned()
                .unwrap_or_default()
        };
        // An existing location, else the new one's code (its sign taken off, as Structure node… takes it).
        let target = match project.session.typed_node(ew_api::Aspect::Location, &location) {
            Ok(id) => Ok(listed(id)),
            Err(_) if location == NEW_LOCATION => {
                let Some(code) = new_code else {
                    let message = strings::text(key!("reason-enclosure-new-location")).to_owned();
                    return self.form_failed(ACTION, message);
                };
                match crate::shell::creation::strip_sign("location", &code) {
                    Ok(code) if code.is_empty() => {
                        let message = strings::text(key!("reason-enclosure-new-location")).to_owned();
                        return self.form_failed(ACTION, message);
                    }
                    Ok(code) => (self.location_below(None, &code))
                        .map(|id| listed(id.as_uuid()))
                        .ok_or(code),
                    Err(message) => return self.form_failed(ACTION, message),
                }
            }
            Err(why) => return self.form_failed(ACTION, strings::render(&why)),
        };
        // A location that has an enclosure: drawn on this panel layout page when it does not show it yet, or on a new
        // one (the enclosure made from another page could not be drawn on the layout page).
        let new_page = p.get("new_page").and_then(Value::as_bool).unwrap_or(false);
        let existing = target.as_ref().ok().and_then(|(id, code)| {
            project
                .session
                .location_enclosures()
                .into_iter()
                .find(|(l, ..)| l == id)
                .map(|(l, tag, surface, _)| (tag, code.clone(), surface, l))
        });
        if let Some((tag, code, surface, location)) = existing {
            // The dialog takes no part it would not use (doc 12 §3.1): the enclosure is drawn as it is, so another
            // part named for it is refused in words.
            if let Some((copy, number)) = self.enclosure_part(&location.to_string()) {
                let named = (project.session.layout_part_offers("enclosure").into_iter())
                    .find(|o| o.part.to_string() == part || o.number == part);
                if named.as_ref().is_none_or(|o| o.part != copy) {
                    // The part named by its number, whether the script named it by its number or by its copy.
                    let other = named.map_or_else(|| part.clone(), |o| o.number);
                    return self.form_failed(
                        ACTION,
                        strings::format(
                            key!("error-enclosure-other-part"),
                            &[&tag, &code, &number, &other],
                        ),
                    );
                }
            }
            let shown = self.panel_tables().map(|t| t.surface);
            if new_page || (self.on_panel_page() && shown != Some(surface)) {
                return self.draw_enclosure(ACTION, new_page, &tag, (&code, location), surface);
            }
        }
        let project = or_return!(crate::shell::gated(&self.project));
        let offer = project
            .session
            .layout_part_offers("enclosure")
            .into_iter()
            .find(|o| o.part.to_string() == part || o.number == part);
        let Some(offer) = offer else {
            let message = strings::format(key!("error-no-enclosure-part"), &[&part]);
            return self.form_failed(ACTION, message);
        };
        let function = page.and_then(|pg| project.session.page_structure(pg).1);
        // The new location node first, its own undo step.
        let made = target.is_err();
        let (location_id, location_code) = match target {
            Ok(found) => found,
            Err(code) => {
                let command =
                    AnyCommand::named::<CreateStructureNode>(json!({"aspect": "location", "code": code}));
                let out = self.host_create(&command);
                if out != Outcome::Done {
                    return self.layout_form_done(ACTION, out);
                }
                let node = self.project.as_ref().and_then(|p| {
                    p.session.layout_locations().into_iter().find(|(id, c)| {
                        c.trim_start_matches('+') == code && !locations.iter().any(|(l, _)| l == id)
                    })
                });
                let Some(node) = node else {
                    return self.layout_form_done(ACTION, Outcome::refused(key!("reason-no-project")));
                };
                node
            }
        };
        let command = CreateEnclosureFromPart {
            location: Id::from_uuid(location_id),
            part: Id::from_uuid(offer.part),
            copies: offer.copies,
            function: function.map(Id::from_uuid),
            pose: None,
            pe_bond: None,
        };
        let before = self
            .project
            .as_ref()
            .map(|p| p.session.surface_choices())
            .unwrap_or_default();
        let words = if offer.description.is_empty() {
            offer.number.clone()
        } else {
            offer.description.clone()
        };
        // Off a panel layout page, Create and draw makes the layout page after the page shown first, its own undo step.
        let paged = new_page && {
            let out = self.new_layout_page(location_id);
            if out != Outcome::Done {
                if made {
                    let _ = run_handler!(self, "edit.undo", &Map::new());
                }
                return self.layout_form_done(ACTION, out);
            }
            true
        };
        let page = if paged { self.focused_page_id() } else { page };
        let out = self.host_create(&command);
        // All or nothing: a refused enclosure takes back the layout page and the location node made for it.
        if out != Outcome::Done {
            for _ in 0..(usize::from(made) + usize::from(paged)) {
                let _ = run_handler!(self, "edit.undo", &Map::new());
            }
        }
        let out = self.layout_form_done(ACTION, out);
        if out == Outcome::Done {
            let shown = self.show_new_surface(page, &before);
            if shown {
                self.add_view_legend();
                self.keys_to_page();
            }
            // One toast for the step; it replaces the toast of an earlier step. Its Undo takes back the
            // enclosure, so it is offered only when the plate shown on the page is not the newer step.
            let folio = self.current_folio().unwrap_or_default().to_owned();
            let text = match (shown, paged) {
                (true, true) => strings::format(
                    key!("toast-enclosure-new-page"),
                    &[&words, &location_code, &folio],
                ),
                (true, false) => {
                    strings::format(key!("toast-enclosure-new-shown"), &[&words, &location_code])
                }
                _ => strings::format(key!("toast-enclosure-new"), &[&words, &location_code]),
            };
            self.notify(text, !shown);
        }
        out
    }

    /// Whether the page shown is a panel layout page.
    pub(super) fn on_panel_page(&self) -> bool {
        self.page_rows()
            .get(self.page_index())
            .is_some_and(|r| r.kind == ew_api::PageType::PanelLayout)
    }

    /// The folio and the section number text (empty: no section) of the panel layout page [`Self::new_layout_page`]
    /// makes: where a made page of its kind goes (New page…'s proposal), else the first free number.
    fn new_layout_place(&self) -> (String, String) {
        let (proposal, section) = self.new_page_proposal(None, Some("panel_layout"));
        if !proposal.is_empty() {
            return (proposal, section);
        }
        let labels = self.page_labels();
        let free = (1u64..)
            .map(|n| n.to_string())
            .find(|n| !labels.contains(n))
            .unwrap_or_default();
        (free, String::new())
    }

    /// A panel layout page at [`Self::new_layout_place`], in the location `location`, which its title block prints (its
    /// title names no location, so that it holds when the location is renamed or merged), and shown: one undo step.
    fn new_layout_page(&mut self, location: Uuid) -> Outcome {
        let (folio, _) = self.new_layout_place();
        let mut p = Map::new();
        p.insert("folio".into(), Value::String(folio));
        p.insert("type".into(), Value::String("panel_layout".into()));
        p.insert(
            "title".into(),
            strings::shipped_render_map(&strings::keyed(key!("enclosure-layout-title"), Vec::new())),
        );
        p.insert("location".into(), Value::String(location.to_string()));
        run_handler!(self, "page.new", &p)
    }

    /// Draws the enclosure `tag` of the location `location` (its code `code`) on the panel layout page shown, or on a
    /// new one after it (`new_page`): the page's Surface view shows its mounting plate `surface`, as the page's Surface
    /// row would, with the legend where the page numbers its items. One toast says where; the new page and the view are
    /// an undo step each, and the page is taken back when the view cannot be set.
    fn draw_enclosure(
        &mut self,
        action: &str,
        new_page: bool,
        tag: &str,
        (code, location): (&str, Uuid),
        surface: Uuid,
    ) -> Outcome {
        if new_page {
            let out = self.new_layout_page(location);
            if out != Outcome::Done {
                return self.layout_form_done(action, out);
            }
        }
        if !self
            .focused_page_id()
            .is_some_and(|page| self.show_surface(page, surface))
        {
            if new_page {
                let _ = run_handler!(self, "edit.undo", &Map::new());
            }
            return self.layout_form_done(action, Outcome::refused(key!("reason-no-panel-page")));
        }
        self.add_view_legend();
        let folio = self.current_folio().unwrap_or_default().to_owned();
        self.notify(
            strings::format(key!("toast-enclosure-drawn"), &[tag, code, &folio]),
            false,
        );
        self.layout_form_done(action, Outcome::Done)
    }

    /// Whether the focused panel page's surface view labels its placements with item numbers (alone or with tags).
    /// Read from the session, not the canvas: the canvas's tables follow at the next frame, after the step that set the
    /// view.
    pub(super) fn panel_view_shows_numbers(&self) -> bool {
        match (self.current_folio(), &self.project) {
            (Some(folio), Some(p)) => p.session.panel_tables(folio).is_some_and(|t| t.numbered),
            _ => false,
        }
    }

    /// After Enclosure… on a panel layout page that shows no enclosure yet, the page shows the new enclosure's
    /// mounting plate, centred at its fitting scale, as the page's Surface row would (one more undo step): the
    /// person lands where the rails, ducts and devices are drawn. Another page, or one that shows a plate already,
    /// is left as it is. Whether the page now shows the plate.
    fn show_new_surface(&mut self, page: Option<Uuid>, before: &[(Uuid, ew_api::Text)]) -> bool {
        let Some(page) = page else { return false };
        if !self.on_panel_page() || self.panel_tables().is_some() {
            return false;
        }
        let Some(project) = &self.project else {
            return false;
        };
        let Some((surface, _)) = project
            .session
            .surface_choices()
            .into_iter()
            .find(|(id, _)| !before.iter().any(|(b, _)| b == id))
        else {
            return false;
        };
        self.show_surface(page, surface)
    }

    /// The panel layout page `page` shows the mounting surface `surface`, as its Surface row sets it: one undo step.
    /// Whether it does.
    pub(in crate::shell::cabinet) fn show_surface(&mut self, page: Uuid, surface: Uuid) -> bool {
        let Some(project) = &self.project else {
            return false;
        };
        let edit = ew_api::output::LayoutEdit {
            kind: "page".to_owned(),
            target: page,
            others: Vec::new(),
            row: "derived.surface".to_owned(),
            text: surface.to_string(),
        };
        match project.session.layout_edit(&edit) {
            Ok(cmd) => self.run_commit(&cmd) == Outcome::Done,
            Err(_) => false,
        }
    }

    /// The code Create enclosure proposes for a new location: `CAB1`, else the first `CAB<n>` no location of the
    /// project has (Structure node… proposes no code; a cabinet is what the location of a panel layout names).
    pub(in crate::shell) fn proposed_location_code(&self) -> String {
        let locations = self
            .project
            .as_ref()
            .map(|p| p.session.layout_locations())
            .unwrap_or_default();
        (1..=locations.len() + 1)
            .map(|n| format!("CAB{n}"))
            .find(|c| {
                !locations
                    .iter()
                    .any(|(_, code)| code.trim_start_matches('+') == c)
            })
            .unwrap_or_default()
    }

    /// The card of giving an enclosure another cabinet (doc 12 §3.1): the cabinet's own size and the sizes of its surfaces
    /// that change, what then no longer lies inside its surface, a door the new cabinet has no door for, a plate kept
    /// where the new cabinet names none, and each plate or door that then stands past the cabinet's outline; Apply makes
    /// it one step. The part dialog gives way to it.
    pub(in crate::shell) fn enclosure_part_card(
        &mut self,
        plan: ew_api::output::EnclosurePartPlan,
    ) -> Outcome {
        self.dialog = None;
        let mut lines: Vec<ew_api::Text> = plan.outside.clone();
        lines.extend(plan.doors_kept.iter().cloned());
        lines.push(match &plan.datum {
            Some(corner) => strings::keyed(
                key!("enclosure-part-kept-from"),
                vec![ew_api::TextArg::Text(corner.clone())],
            ),
            None => strings::keyed(key!("enclosure-part-kept-datum"), Vec::new()),
        });
        lines.extend(plan.plate_kept.iter().cloned());
        lines.extend(plan.stands_out.iter().cloned());
        let title = strings::keyed(
            key!("enclosure-part-card-title"),
            vec![plan.tag.as_str().into(), plan.number.as_str().into()],
        );
        let card = crate::properties::PartCard {
            fields: (plan.cabinet.iter().cloned())
                .chain(plan.sizes.iter().map(|(w, old, new)| {
                    (
                        w.clone(),
                        ew_api::Text::bare(old.as_str()),
                        ew_api::Text::bare(new.as_str()),
                    )
                }))
                .collect(),
            devices: vec![plan.tag.clone()],
            boxes: lines,
            ..crate::properties::PartCard::of(title)
        };
        self.preview_host_card_as(
            &plan.command,
            key!("reason-enclosure-set-part"),
            crate::shell::CardOrigin::Cabinet(CabinetOrigin::Part(Box::new(card))),
        )
    }

    /// Whether location `location` (its node's ID) has its enclosure: Create enclosure then offers Change its cabinet….
    pub(crate) fn location_has_enclosure(&self, location: &str) -> bool {
        (self.project.as_ref()).is_some_and(|p| {
            p.session
                .location_enclosures()
                .iter()
                .any(|(id, ..)| id.to_string() == location)
        })
    }

    /// The part of the enclosure that location `location` (its node's ID) has, by its copy and its number; `None` for a
    /// location without one.
    fn enclosure_part(&self, location: &str) -> Option<(Uuid, String)> {
        let project = self.project.as_ref()?;
        let (.., part) =
            (project.session.location_enclosures().into_iter()).find(|(l, ..)| l.to_string() == location)?;
        let copy = part?;
        let offer = (project.session.layout_part_offers("enclosure").into_iter()).find(|o| o.part == copy)?;
        Some((copy, offer.number))
    }

    /// The Create enclosure dialog's part choices for location `location`: the part its enclosure has, alone and
    /// chosen, where it has one (the dialog draws it as it is); else every enclosure part, the project's copies first,
    /// then New enclosure…, with no choice made.
    pub(in crate::shell) fn enclosure_part_choices(
        &self,
        location: &str,
    ) -> (Vec<(String, String)>, Option<String>) {
        let parts =
            (self.project.as_ref()).map_or_else(Vec::new, |p| p.session.layout_part_offers("enclosure"));
        let held = self.enclosure_part(location).map(|(copy, _)| copy);
        let mut options: Vec<(String, String)> = (parts.iter())
            .filter(|o| held.is_none_or(|c| o.part == c))
            .map(|o| {
                let words = if o.description.is_empty() {
                    o.number.clone()
                } else {
                    format!("{} \u{b7} {}", o.number, o.description)
                };
                (o.part.to_string(), words)
            })
            .collect();
        if held.is_none() {
            options.push((
                NEW_ENCLOSURE.to_owned(),
                strings::text(key!("form-enclosure-part-new")).to_owned(),
            ));
        }
        (options, held.map(|c| c.to_string()))
    }

    /// Back in the Create enclosure dialog `form` after New enclosure… saved a part, the project's `copy` of it: the
    /// part list again, the new part in it and chosen.
    pub(in crate::shell) fn enclosure_part_made(
        &mut self,
        mut form: crate::shell::FormDialog,
        copy: Option<Uuid>,
    ) {
        let location = (form.fields.iter())
            .find(|f| f.name == "location")
            .map(|f| f.value.clone())
            .unwrap_or_default();
        let (options, _) = self.enclosure_part_choices(&location);
        if let Some(f) = form.fields.iter_mut().find(|f| f.name == "part") {
            let made = copy.map(|c| c.to_string());
            if let Some(made) = made.filter(|m| options.iter().any(|(v, _)| v == m)) {
                f.value = made;
            }
            f.options = options;
        }
        self.dialog = Some(crate::shell::Dialog::Form(form));
    }

    /// The Create enclosure dialog: the location (the given one, else the proposed one,
    /// `Session::proposed_cabinet_location`; where none is, an empty field, and in a project without a location a new
    /// one: the list's first choice "New location", with its code proposed in the field under it) and the enclosure
    /// part (the part of the location's enclosure, where it has one; else the given one, else the first: the project's
    /// copies, then the libraries' parts).
    fn enclosure_form(&self, location: Option<String>, part: Option<String>) -> crate::shell::FormDialog {
        let page = self.focused_page_id();
        let (locations, proposed) = match &self.project {
            Some(project) => (
                project.session.layout_locations(),
                project.session.proposed_cabinet_location(page),
            ),
            None => (Vec::new(), None),
        };
        let location = location
            .filter(|l| locations.iter().any(|(id, _)| id.to_string() == *l))
            .or_else(|| proposed.map(|l| l.to_string()))
            .unwrap_or_else(|| {
                let none = locations.is_empty();
                none.then(|| NEW_LOCATION.to_owned()).unwrap_or_default()
            });
        let (parts, held) = self.enclosure_part_choices(&location);
        let part = held.or(part).or_else(|| first_part(&parts)).unwrap_or_default();
        let options = std::iter::once((
            NEW_LOCATION.to_owned(),
            strings::text(key!("enclosure-new-location")).to_owned(),
        ))
        .chain(locations.iter().map(|(id, code)| (id.to_string(), code.clone())))
        .collect();
        let mut form = crate::shell::FormDialog {
            action: "layout.enclosure_new",
            title_key: key!("enclosure-new-title"),
            ok_key: key!("enclosure-new-ok"),
            fields: vec![
                crate::shell::FormField {
                    label: None,
                    name: "location".into(),
                    label_key: key!("form-locate-location"),
                    choices: &crate::shell::choices::NONE,
                    options,
                    value: location,
                },
                crate::shell::FormField {
                    label: None,
                    name: "part".into(),
                    label_key: key!("form-enclosure-part"),
                    choices: &crate::shell::choices::NONE,
                    options: parts,
                    value: part,
                },
            ],
            error: None,
            table: None,
        };
        new_location_field(&mut form, &self.proposed_location_code());
        form
    }

    /// The rail Auto-fill rail fills by default: the selected rail, else the page's first rail.
    fn fill_rail(&self, panel: &PanelTables) -> Option<Uuid> {
        let sel = &self.tools.selection;
        sel.items
            .iter()
            .find_map(|e| panel.carrier(e.0).filter(|c| c.axis.is_some()).map(|c| c.id))
            .or_else(|| panel.carriers.iter().find(|c| c.axis.is_some()).map(|c| c.id))
    }

    /// The devices Auto-fill rail lists on the page shown (`Session::fill_candidates`: the cabinet's unplaced devices,
    /// then those without a location). Of those that go on a rail the ones marked in Unplaced devices start ticked,
    /// all of them where none is marked.
    fn fill_offer(&self, panel: &PanelTables) -> Vec<FillOffer> {
        let Some(project) = &self.project else {
            return Vec::new();
        };
        let marked = self.fill_devices();
        project
            .session
            .fill_candidates(panel.surface)
            .into_iter()
            .map(|(device, why)| {
                let tag = project.session.device_tag(device).unwrap_or_default();
                let why = why.map(|w| strings::format(key!("fill-row-not"), &[&tag, &strings::render(&w)]));
                FillOffer {
                    ticked: why.is_none() && (marked.is_empty() || marked.contains(&device)),
                    device,
                    tag,
                    why,
                }
            })
            .collect()
    }

    /// The devices marked in the Unplaced devices navigator: what Auto-fill rail ticks where some are.
    fn fill_devices(&self) -> std::collections::BTreeSet<Uuid> {
        let Some(nav) = self.nav(crate::navigators::NavKind::Unplaced) else {
            return std::collections::BTreeSet::new();
        };
        let Some(table) = nav.table() else {
            return std::collections::BTreeSet::new();
        };
        table
            .nodes
            .iter()
            .filter(|n| n.role == ew_api::output::NavRole::Device && nav.marked().contains(&n.key))
            .filter_map(|n| n.records.first().copied())
            .collect()
    }

    /// Why the Create enclosure dialog's Create is disabled: its location is empty ("Choose a location"), or new
    /// without a code, else its part ("Type or choose a part number"), or its location has an enclosure that this page
    /// shows; `None` while Create has something to do or another dialog is open.
    pub(crate) fn enclosure_create_reason(&self) -> Option<String> {
        let Some(crate::shell::Dialog::Form(f)) = &self.dialog else {
            return None;
        };
        if f.action != "layout.enclosure_new" {
            return None;
        }
        let empty = |name: &str| {
            f.fields
                .iter()
                .any(|x| x.name == name && x.value.trim().is_empty())
        };
        let new = f
            .fields
            .iter()
            .any(|x| x.name == "location" && x.value == NEW_LOCATION);
        if empty("location") {
            Some(strings::text(key!("reason-enclosure-location")).to_owned())
        } else if new && empty("new_location") {
            Some(strings::text(key!("reason-enclosure-new-location")).to_owned())
        } else if empty("part") {
            Some(strings::text(key!("reason-enclosure-part")).to_owned())
        } else {
            self.enclosure_shown_line()
        }
    }

    /// The Create enclosure dialog's line, and the reason its Create is disabled with, where the location chosen has an
    /// enclosure and the page shown draws it: nothing is left to create or to draw.
    fn enclosure_shown_line(&self) -> Option<String> {
        let Some(crate::shell::Dialog::Form(f)) = &self.dialog else {
            return None;
        };
        let location = &f.fields.iter().find(|x| x.name == "location")?.value;
        let shown = self.panel_tables()?.surface;
        let session = &self.project.as_ref()?.session;
        let (id, tag, ..) = (session.location_enclosures().into_iter())
            .find(|(l, _, surface, _)| l.to_string() == *location && *surface == shown)?;
        let (_, code) = (session.layout_locations().into_iter()).find(|(l, _)| *l == id)?;
        Some(strings::format(key!("enclosure-shown-here"), &[&tag, &code]))
    }

    /// The Create enclosure dialog's line when its part list has nothing to offer: no enclosure part in the project
    /// or an installed library (New enclosure… makes one); and the line of [`Self::enclosure_choice`].
    pub fn enclosure_form_notes(&self) -> Vec<String> {
        let Some(crate::shell::Dialog::Form(f)) = &self.dialog else {
            return Vec::new();
        };
        let mut notes = Vec::new();
        if f.action == "layout.enclosure_new" {
            let part = f.fields.iter().find(|x| x.name == "part");
            if part.is_some_and(|x| first_part(&x.options).is_none()) {
                notes.push(strings::text(key!("enclosure-new-no-part")).to_owned());
            }
            notes.extend(self.enclosure_shown_line());
        }
        notes.extend(self.enclosure_choice().and_then(|c| c.3));
        notes
    }

    /// What the Create enclosure dialog's Primary does where it does not just create: `(label, new_page,
    /// create_only, line)`. A location with an enclosure that the page does not show draws it: "Draw -UC1 of +CAB1 on
    /// this page" on a panel layout page that shows nothing yet, else "… on a new panel layout page" (`new_page`), so
    /// that no page loses what it shows. A location without one is made and drawn there likewise: Create on a page
    /// free for it, else on a new page, with Create only beside it (`create_only`). `line` says which page. `None` for
    /// an enclosure the page shows already ([`Self::enclosure_shown_line`]).
    pub fn enclosure_choice(&self) -> Option<(String, bool, bool, Option<String>)> {
        let Some(crate::shell::Dialog::Form(f)) = &self.dialog else {
            return None;
        };
        if f.action != "layout.enclosure_new" {
            return None;
        }
        let location = f.fields.iter().find(|x| x.name == "location")?.value.clone();
        let shown = self.panel_tables().map(|t| t.surface);
        let free = self.on_panel_page() && shown.is_none();
        let project = self.project.as_ref()?;
        let code = project
            .session
            .layout_locations()
            .into_iter()
            .find(|(id, _)| id.to_string() == location)
            .map(|(_, code)| code);
        let existing = project
            .session
            .location_enclosures()
            .into_iter()
            .find(|(l, ..)| l.to_string() == location);
        match (existing, code) {
            (Some((_, tag, surface, _)), Some(code)) => {
                if shown == Some(surface) {
                    return None;
                }
                let key = if free {
                    key!("enclosure-draw-here")
                } else {
                    key!("enclosure-draw-new-page")
                };
                let number = self.enclosure_part(&location).map(|(_, n)| n).unwrap_or_default();
                let mut line = strings::format(key!("enclosure-has-one"), &[&tag, &code, &number]);
                if !free {
                    let (folio, section) = self.new_layout_place();
                    let place = if section.is_empty() {
                        strings::format(key!("enclosure-drawn-page-front"), &[&folio])
                    } else {
                        strings::format(key!("enclosure-drawn-page"), &[&folio, &section])
                    };
                    line = format!("{line} {place}");
                }
                Some((strings::format(key, &[&tag, &code]), !free, false, Some(line)))
            }
            _ if free => Some((
                strings::text(key!("enclosure-new-ok")).to_owned(),
                false,
                false,
                Some(strings::text(key!("enclosure-on-this-page")).to_owned()),
            )),
            _ => {
                // Why not on the page shown: what it shows already, or that it is no layout page.
                let why = (shown.and_then(|s| {
                    let mut choices = project.session.surface_choices().into_iter();
                    choices.find(|(id, _)| *id == s)
                }))
                .map_or_else(
                    || strings::text(key!("enclosure-not-layout")).to_owned(),
                    |(_, words)| strings::format(key!("enclosure-page-taken"), &[&strings::render(&words)]),
                );
                // The line names the folio and the section the new page takes.
                let (folio, section) = self.new_layout_place();
                let place = if section.is_empty() {
                    strings::format(key!("enclosure-new-page-front"), &[&folio])
                } else {
                    strings::format(key!("enclosure-new-page"), &[&folio, &section])
                };
                let line = format!("{why} {place}");
                Some((
                    strings::text(key!("enclosure-create-new-page")).to_owned(),
                    true,
                    true,
                    Some(line),
                ))
            }
        }
    }

    /// Why Auto-fill rail on the page shown has nothing to offer, in words; `None` while it offers a device (a device
    /// that does not fit says so in the fill's own words).
    pub(crate) fn fill_cause(&self) -> Option<String> {
        let panel = self.panel_tables()?;
        let offer = self.fill_offer(&panel);
        if offer.iter().any(|o| o.why.is_none()) {
            return None;
        }
        if !offer.is_empty() {
            return Some(strings::text(key!("auto-fill-cause-no-rail-part")).to_owned());
        }
        let location = panel.location.as_str();
        Some(if panel.placements.is_empty() {
            strings::format(key!("auto-fill-cause-none"), &[location])
        } else {
            strings::format(key!("auto-fill-cause-all-placed"), &[location])
        })
    }

    /// The Auto-fill rail dialog's line on the devices it fills with.
    pub(crate) fn fill_devices_text(&self) -> String {
        match self.fill_devices().len() {
            0 => strings::text(key!("auto-fill-devices-all")).to_owned(),
            n => strings::format_count(count_key!("auto-fill-devices-marked"), n),
        }
    }

    /// `layout.auto_fill_rail {rail?, order, devices?}` (Draw ▸ Layout ▸ Auto-fill rail…):
    /// `layout.auto_fill` of the rail (its label or ID; by default the selected rail, else the page's first) in
    /// `order` (`schematic` or `dt`) with the devices chosen of those it offers ([`Self::fill_offer`]: the cabinet's
    /// unplaced devices, then those without a location). `devices` are device IDs or tags, or the rows of the
    /// window's table in its order (a ticked row's device); absent: the ticked ones. One whose part is not known to mount
    /// on a rail is listed with the reason and cannot be ticked, and a script that names it is refused with it. A chosen device without a location takes the cabinet's first (`fields.set` of `structure.location`),
    /// in the fill's undo step; a refused fill takes it back. A toast says what it placed and what did not fit. In the
    /// window without `order` the Auto-fill rail dialog opens with the devices each with its tick, saying why there is
    /// nothing to offer where that is so; a refusal stays under its fields.
    pub(crate) fn act_layout_auto_fill_rail(&mut self, p: &Map<String, Value>) -> Outcome {
        const ACTION: &str = "layout.auto_fill_rail";
        let Some(panel) = self.panel_tables() else {
            return Outcome::refused(key!("reason-no-panel-page"));
        };
        let given = |name: &str| {
            p.get(name)
                .and_then(Value::as_str)
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty())
        };
        let rails: Vec<(String, String)> = panel
            .carriers
            .iter()
            .filter(|c| c.axis.is_some())
            .map(|c| (c.id.to_string(), strings::render(&c.label)))
            .collect();
        let offer = self.fill_offer(&panel);
        let Some(order) = given("order") else {
            return match self.mode {
                crate::shell::Mode::Headless => failed(key!("error-missing-param"), &["order"]),
                crate::shell::Mode::Gui if self.in_form_of(ACTION) => {
                    let message = strings::format(key!("error-missing-param"), &["order"]);
                    self.form_failed(ACTION, message)
                }
                crate::shell::Mode::Gui => {
                    let rail = given("rail")
                        .or_else(|| self.fill_rail(&panel).map(|r| r.to_string()))
                        .unwrap_or_default();
                    let form = crate::shell::FormDialog {
                        action: ACTION,
                        title_key: key!("auto-fill-title"),
                        ok_key: key!("auto-fill-ok"),
                        fields: vec![
                            crate::shell::FormField {
                                label: None,
                                name: "rail".into(),
                                label_key: key!("form-auto-fill-rail"),
                                choices: &crate::shell::choices::NONE,
                                options: rails,
                                value: rail,
                            },
                            crate::shell::FormField {
                                label: None,
                                name: "order".into(),
                                label_key: key!("form-auto-fill-order"),
                                choices: &crate::shell::choices::NONE,
                                options: fill_orders(),
                                value: "schematic".to_owned(),
                            },
                        ],
                        error: None,
                        // Each device with its tick, or why it has none: the person chooses what goes on the rail.
                        table: (!offer.is_empty()).then(|| crate::shell::FormTable {
                            name: "devices",
                            heading_key: key!("form-auto-fill-devices"),
                            fixed: true,
                            key_label: key!("form-device"),
                            add_key: key!("form-value-set-add"),
                            columns: vec![(
                                strings::text(key!("form-auto-fill-tick")).to_owned(),
                                crate::shell::TICK.to_owned(),
                            )],
                            rows: offer
                                .iter()
                                .map(|o| crate::shell::FormRow {
                                    key: o.why.as_ref().unwrap_or(&o.tag).clone(),
                                    cells: vec![
                                        match (o.why.is_some(), o.ticked) {
                                            (true, _) => crate::shell::NO_TICK,
                                            (_, true) => crate::shell::TICKED,
                                            _ => "",
                                        }
                                        .to_owned(),
                                    ],
                                })
                                .collect(),
                            lists: Vec::new(),
                            supply: Default::default(),
                        }),
                    };
                    self.open_dialog(crate::shell::Dialog::Form(form))
                }
            };
        };
        let Ok(order) = serde_json::from_value::<FillOrder>(Value::String(order)) else {
            return failed(key!("error-bad-param"), &["order"]);
        };
        let devices: Vec<Uuid> = match p.get("devices") {
            None | Some(Value::Null) => offer.iter().filter(|o| o.ticked).map(|o| o.device).collect(),
            Some(Value::Array(items)) => {
                let mut out = Vec::new();
                for (i, item) in items.iter().enumerate() {
                    match item {
                        // A row of the window's table: its device when ticked.
                        Value::Object(row) => {
                            let ticked = row
                                .get("values")
                                .and_then(Value::as_object)
                                .is_some_and(|v| !v.is_empty());
                            match offer.get(i) {
                                Some(o) if ticked && o.why.is_none() => out.push(o.device),
                                Some(_) => {}
                                None => return failed(key!("error-bad-param"), &["devices"]),
                            }
                        }
                        // A device the script names by its ID or its tag, of those offered.
                        Value::String(s) => {
                            let s = s.trim();
                            match offer.iter().find(|o| o.device.to_string() == s || o.tag == s) {
                                Some(FillOffer { why: Some(why), .. }) => {
                                    return self.form_failed(ACTION, why.clone());
                                }
                                Some(o) => out.push(o.device),
                                None => {
                                    let message = strings::format(key!("error-fill-device"), &[s]);
                                    return self.form_failed(ACTION, message);
                                }
                            }
                        }
                        _ => return failed(key!("error-bad-param"), &["devices"]),
                    }
                }
                out
            }
            Some(_) => return failed(key!("error-bad-param"), &["devices"]),
        };
        if devices.is_empty() {
            // With nothing offered there is nothing to tick: say what waits (nothing), else ask for a tick.
            let message =
                (self.fill_cause()).unwrap_or_else(|| strings::text(key!("reason-fill-none")).to_owned());
            return self.form_failed(ACTION, message);
        }
        let rail = match given("rail") {
            Some(r) => rails
                .iter()
                .find(|(id, label)| *id == r || label.eq_ignore_ascii_case(&r))
                .and_then(|(id, _)| id.parse::<Uuid>().ok()),
            None => self.fill_rail(&panel),
        };
        let Some(rail) = rail else {
            let message = strings::text(key!("error-no-rail")).to_owned();
            return self.form_failed(ACTION, message);
        };
        let sentence = panel
            .carrier(rail)
            .map(|c| strings::render(&c.sentence))
            .unwrap_or_default();
        let before = panel
            .placements
            .iter()
            .filter(|x| x.carrier == Some(rail))
            .count();
        // The chosen devices without a location take the cabinet's first, in the fill's undo step.
        let unlocated: Vec<Uuid> = self.project.as_ref().map_or_else(Vec::new, |p| {
            let none: std::collections::BTreeSet<Uuid> = p.session.unlocated_devices().into_iter().collect();
            devices.iter().copied().filter(|d| none.contains(d)).collect()
        });
        let location = self.project.as_ref().and_then(|p| {
            p.session
                .layout_locations()
                .into_iter()
                .find(|(_, code)| *code == panel.location)
                .map(|(id, _)| id)
        });
        let located = match location {
            Some(location) if !unlocated.is_empty() => {
                let out = self.give_location(KindName::Device, &unlocated, location);
                if out != Outcome::Done {
                    return self.layout_form_done(ACTION, out);
                }
                true
            }
            _ => false,
        };
        let mark = self.step_mark();
        let (out, notices) = self.host_create_noticed(&AutoFill {
            carrier: Id::from_uuid(rail),
            devices: Some(devices.iter().copied().map(Id::from_uuid).collect()),
            order,
        });
        if located {
            // All or nothing: one undo takes back the location with the fill, and a refused fill takes it back.
            if out == Outcome::Done {
                self.fold_since(&mark);
            } else {
                let _ = run_handler!(self, "edit.undo", &Map::new());
            }
        }
        if out == Outcome::Done {
            // The page's tables follow at the next frame; the session's are current.
            let after = self
                .project
                .as_ref()
                .and_then(|p| p.session.panel_tables(&panel.folio))
                .map_or(before, |t| {
                    t.placements.iter().filter(|x| x.carrier == Some(rail)).count()
                });
            let devices =
                strings::format_count(count_key!("auto-fill-devices"), after.saturating_sub(before));
            let text = if notices.is_empty() {
                strings::format(key!("toast-auto-fill"), &[&devices, &sentence])
            } else {
                strings::format(
                    key!("toast-auto-fill-left"),
                    &[&devices, &sentence, &notices.join("; ")],
                )
            };
            self.notify(text, true);
        }
        self.layout_form_done(ACTION, out)
    }

    /// Whether devices drawn on the wiring pages have no location: what a layout page's Give location… offers.
    pub(crate) fn has_devices_to_locate(&self) -> bool {
        self.project
            .as_ref()
            .is_some_and(|p| !p.session.unlocated_drawn_devices().is_empty())
    }

    /// Gives the devices or pages `targets` the location node `location`: one `fields.set` of `structure.location`, one
    /// undo step.
    fn give_location(&mut self, kind: KindName, targets: &[Uuid], location: Uuid) -> Outcome {
        self.commit_from_host(&SetFields {
            kind,
            targets: targets.iter().copied().map(Id::from_uuid).collect(),
            path: "structure.location".to_owned(),
            value: Value::String(location.to_string()),
            copies: Vec::new(),
        })
    }

    /// `layout.locate_devices {location?, devices?, pages?}` (a layout page's Give location…: many devices at once,
    /// not Properties for each): gives devices the location `location` (its `+` path or node ID; by
    /// default the cabinet's the page shows) in one step. `devices` are device IDs, or the rows of the window's table
    /// in its order (a ticked row's device); by default the devices drawn on the wiring pages without a location
    /// (`Session::unlocated_drawn_devices`) but those outside the cabinet. In the window without `devices`
    /// the preview opens: the location, and those devices each with its tick, those outside unticked, a device
    /// whose tag will then print that location in front saying so (`Session::would_print_location`, for the location
    /// the preview opened with). With `pages` (the default; a tick of the preview) a page on which every device then has
    /// a location takes its cabinet's in the same undo step (`Session::pages_to_locate`), so that the cabinet's tags
    /// stay short there beside the field's. A toast says how many took the location and where they wait, and which
    /// pages took theirs.
    pub(crate) fn act_layout_locate_devices(&mut self, p: &Map<String, Value>) -> Outcome {
        const ACTION: &str = "layout.locate_devices";
        let Some(panel) = self.panel_tables() else {
            return Outcome::refused(key!("reason-no-panel-page"));
        };
        let project = or_return!(crate::shell::gated(&self.project));
        let candidates = project.session.unlocated_drawn_devices();
        let locations = project.session.layout_locations();
        let location = match string_param(p, "location") {
            Err(e) => return e,
            Ok(Some(l)) => match project.session.typed_node(ew_api::Aspect::Location, l) {
                Ok(id) => locations.iter().find(|(l, _)| *l == id),
                Err(why) => return self.form_failed(ACTION, strings::render(&why)),
            },
            Ok(None) => locations.iter().find(|(_, code)| *code == panel.location),
        };
        let Some((location, code)) = location.cloned() else {
            return failed(key!("error-bad-param"), &["location"]);
        };
        let with_pages = given_flag(p, "pages").unwrap_or(true);
        let inside: Vec<Uuid> = candidates.iter().filter(|(_, f)| !f).map(|(d, _)| *d).collect();
        let taking = project.session.pages_to_locate(&inside, location);
        // Each row names its device, and says where its tag will print the location in front: on a page that
        // draws another location (the prefix came unannounced).
        let tags: Vec<String> = candidates
            .iter()
            .map(|(d, _)| {
                let tag = project.session.device_tag(*d).unwrap_or_default();
                if project.session.would_print_location(*d, location, &taking) {
                    strings::format(key!("locate-row-prefixed"), &[&tag, &code])
                } else {
                    tag
                }
            })
            .collect();
        let devices: Vec<Uuid> = match p.get("devices") {
            None | Some(Value::Null) if self.mode == crate::shell::Mode::Gui && !self.in_form_of(ACTION) => {
                if candidates.is_empty() {
                    return Outcome::refused(key!("reason-locate-nothing"));
                }
                let tick = strings::text(key!("form-locate-tick")).to_owned();
                let form = crate::shell::FormDialog {
                    action: ACTION,
                    title_key: key!("locate-title"),
                    ok_key: key!("locate-ok"),
                    fields: vec![
                        crate::shell::FormField {
                            label: None,
                            name: "location".into(),
                            label_key: key!("form-locate-location"),
                            choices: &crate::shell::choices::NONE,
                            options: locations
                                .iter()
                                .map(|(id, c)| (id.to_string(), c.clone()))
                                .collect(),
                            value: location.to_string(),
                        },
                        crate::shell::FormField {
                            label: None,
                            name: "pages".into(),
                            label_key: key!("form-locate-pages"),
                            choices: &crate::shell::choices::BOOL,
                            options: Vec::new(),
                            value: with_pages.to_string(),
                        },
                    ],
                    error: None,
                    table: Some(crate::shell::FormTable {
                        name: "devices",
                        heading_key: key!("form-locate-devices"),
                        fixed: true,
                        key_label: key!("form-device"),
                        add_key: key!("form-value-set-add"),
                        columns: vec![(tick, crate::shell::TICK.to_owned())],
                        rows: candidates
                            .iter()
                            .zip(&tags)
                            .map(|((_, field), tag)| crate::shell::FormRow {
                                key: tag.clone(),
                                cells: vec![if *field {
                                    String::new()
                                } else {
                                    crate::shell::TICKED.to_owned()
                                }],
                            })
                            .collect(),
                        lists: Vec::new(),
                        supply: Default::default(),
                    }),
                };
                return self.open_dialog(crate::shell::Dialog::Form(form));
            }
            None | Some(Value::Null) => inside,
            Some(Value::Array(items)) => {
                let mut out = Vec::new();
                for (i, item) in items.iter().enumerate() {
                    match item {
                        // A row of the window's table: its device when ticked.
                        Value::Object(row) => {
                            let ticked = row
                                .get("values")
                                .and_then(Value::as_object)
                                .is_some_and(|v| !v.is_empty());
                            match candidates.get(i) {
                                Some((d, _)) if ticked => out.push(*d),
                                Some(_) => {}
                                None => return failed(key!("error-bad-param"), &["devices"]),
                            }
                        }
                        Value::String(s) => match s.trim().parse::<Uuid>() {
                            Ok(d) => out.push(d),
                            Err(_) => return failed(key!("error-bad-param"), &["devices"]),
                        },
                        _ => return failed(key!("error-bad-param"), &["devices"]),
                    }
                }
                out
            }
            Some(_) => return failed(key!("error-bad-param"), &["devices"]),
        };
        if devices.is_empty() {
            let message = strings::text(key!("reason-locate-none")).to_owned();
            return self.form_failed(ACTION, message);
        }
        let mut pages: std::collections::BTreeMap<Uuid, Vec<Uuid>> = Default::default();
        if let Some(project) = self.project.as_ref().filter(|_| with_pages) {
            for (page, l) in project.session.pages_to_locate(&devices, location) {
                pages.entry(l).or_default().push(page);
            }
        }
        let mut out = self.give_location(KindName::Device, &devices, location);
        for (l, pages) in &pages {
            // All or nothing: one undo takes back the pages' location with the devices'.
            if out != Outcome::Done {
                break;
            }
            let mark = self.step_mark();
            out = self.give_location(KindName::Page, pages, *l);
            if out == Outcome::Done {
                self.fold_since(&mark);
            } else {
                let _ = run_handler!(self, "edit.undo", &Map::new());
            }
        }
        if out == Outcome::Done {
            let n = strings::format_count(count_key!("auto-fill-devices"), devices.len());
            let mut text = strings::format(key!("toast-locate-devices"), &[&n, &code]);
            for (l, pages) in &pages {
                let folios: Vec<String> = pages.iter().filter_map(|p| self.folio_of(*p)).collect();
                let of = locations.iter().find(|(id, _)| id == l).map_or("", |(_, c)| c);
                text.push(' ');
                text.push_str(&strings::format_counted(
                    count_key!("toast-locate-pages"),
                    folios.len(),
                    &[&folios.join(", "), of],
                ));
            }
            self.notify(text, true);
        }
        self.layout_form_done(ACTION, out)
    }

    /// The page a set-up action has put on show takes the keys (Place next, the arrows), not the list that had them before
    /// its form.
    pub(in crate::shell::cabinet) fn keys_to_page(&mut self) {
        self.focus = self.area.as_ref().map(|a| crate::shell::Focus::Canvas(a.focused));
    }

    /// The end of a set-up action: a failure stays in its dialog, a success closes it.
    pub(in crate::shell::cabinet) fn layout_form_done(&mut self, action: &str, out: Outcome) -> Outcome {
        match out {
            Outcome::Failed { message } => self.form_failed(action, in_words(&message)),
            Outcome::Done => {
                if self.in_form_of(action) {
                    self.dialog = None;
                }
                Outcome::Done
            }
            other => other,
        }
    }
}
