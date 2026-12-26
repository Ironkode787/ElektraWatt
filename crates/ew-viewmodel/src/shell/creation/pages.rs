// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The creation actions of pages, sections and structure nodes: New page, New section, Edit section and New structure node.

use super::{
    PAGE_GRIDS, PAGE_NEW, PAGE_TYPES, SECTION_EDIT, SECTION_NEW, SIGNS, STRUCTURE_KINDS, STRUCTURE_NEW,
    aspect_sign, aspect_word, folio_after_last, is_list_kind, page_grid_value, page_grid_word, parse_folio,
    report_kinds, section_of, slot_node_uuid, strip_sign, structure_node_options,
};
use crate::key;
use crate::shell::Frame;
use crate::shell::forms::{FormDialog, FormField, text_param};
use crate::shell::{Dialog, Mode, Outcome, Whole, failed};
use crate::strings;
use ew_api::AnyCommand;
use ew_api::commands::{CreatePage, CreateSection, CreateStructureNode};
use ew_api::commands::{KindName, SetFields, SetManyFields};
use serde_json::{Map, Value, json};

impl Whole {
    // -----------------------------------------------------------------------------------------------------------
    // The actions

    /// `page.new {folio, type?, title?, section?, grid?, at?}`: one `page.create` with the explicit folio and the
    /// connection grid given, else the current page's, then the new page is shown; a `type` that is a list Report
    /// block… offers makes that list from the folio, in the section given, as `report_block.new` does, and refuses a
    /// grid, which a list's frame does not have. Without a folio the dialog opens
    /// with the folio proposed after the Pages row `at` the menu was opened on, else after the open page
    /// ([`Frame::new_page_proposal`]).
    pub(crate) fn act_page_new(&mut self, p: &Map<String, Value>) -> Outcome {
        let mut v = Vec::new();
        for f in PAGE_NEW.fields {
            if f.name == "title" && p.get("title").is_some_and(Value::is_object) {
                v.push(String::new());
                continue;
            }
            match text_param(p, f.name) {
                Ok(t) => v.push(t),
                Err(e) => return e,
            }
        }
        let [folio, ty, title, section, place, grid, function, location] =
            <[String; 8]>::try_from(v).expect("eight fields");
        let surface = match text_param(p, "surface") {
            Ok(t) => t,
            Err(e) => return e,
        };
        // The grid of the page in front; with a station's view in front (no canvas), the page tab beside it.
        let current = self.canvas().map(|c| c.page().snapper.grid()).or_else(|| {
            let page = self.current_page()?;
            let rows = self.page_rows();
            let row = rows.iter().find(|r| crate::canvas::PageId::of(r) == page)?;
            self.project_session()?
                .page_grid(&row.folio)
                .map(|g| (g.num_nm, g.den))
        });
        let current_grid = current
            .and_then(|(num, den)| page_grid_word(num, den))
            .unwrap_or_default();
        if folio.is_empty() {
            // The dialog opens with the proposed folio and section filled in.
            if !self.in_form_of(PAGE_NEW.action) {
                // The Pages row the menu was opened on, when it was.
                let at = p.get("at").and_then(Value::as_str);
                let kind = if ty.is_empty() { "multi_line" } else { ty.as_str() };
                // A list's first page goes after the last page, as Report block… proposes it.
                let (mut proposal, proposed_section) = if is_list_kind(kind) {
                    (folio_after_last(self).to_string(), String::new())
                } else {
                    self.new_page_proposal(at, Some(kind))
                };
                if place == "end"
                    && let Some(end) = self.section_free_folio(&proposed_section)
                {
                    proposal = end.to_string();
                }
                self.tools.page_proposal = Some((proposal.clone(), at.map(str::to_owned)));
                let mut filled = p.clone();
                if !proposal.is_empty() {
                    filled.insert("folio".into(), Value::String(proposal));
                }
                if section.is_empty() && !proposed_section.is_empty() {
                    filled.insert("section".into(), Value::String(proposed_section));
                }
                if grid.is_empty() && !current_grid.is_empty() && !is_list_kind(kind) {
                    filled.insert("grid".into(), Value::String(current_grid.to_owned()));
                }
                if self.mode == Mode::Gui {
                    let out = self.open_dialog(Dialog::Form(PAGE_NEW.dialog(&filled)));
                    self.page_type_options();
                    self.page_place_options();
                    self.page_structure_options();
                    return out;
                }
            }
            return self.form_missing(&PAGE_NEW, p, "folio");
        }
        // A list is made as Report block… makes it: its report block from the folio, titled as given, else by its
        // name, in the section given, else the one that holds the folio. It prints on the list frame, which has no
        // connection grid: a grid given is refused, never dropped.
        if is_list_kind(&ty) {
            if !grid.is_empty() {
                return self.form_failed(PAGE_NEW.action, strings::text(key!("error-list-grid")).to_owned());
            }
            let list = Map::from_iter([
                ("kind".to_owned(), Value::String(ty)),
                ("folio".to_owned(), Value::String(folio)),
                ("title".to_owned(), Value::String(title)),
                ("section".to_owned(), Value::String(section)),
            ]);
            let out = self.act_report_block_new(&list);
            return self.form_done(PAGE_NEW.action, out);
        }
        let (number, label) = match parse_folio(&folio) {
            Ok(f) => f,
            Err(message) => return self.form_failed(PAGE_NEW.action, message),
        };
        let mut params = json!({ "number": number });
        if let Some(label) = label {
            params["label"] = Value::String(label);
        }
        // A page the project's frame defaults leave without a frame (an imported QElectroTech project) takes the
        // frame and title block of the page it is made from.
        let kind = if ty.is_empty() { "multi_line" } else { ty.as_str() };
        if let Some(form) = self
            .focused_page_id()
            .zip(self.project.as_ref())
            .and_then(|(page, project)| project.session.new_page_form(page, kind))
        {
            params["form"] = Value::String(form.to_string());
        }
        if !ty.is_empty() {
            if !PAGE_TYPES.contains(&ty.as_str()) {
                let types: Vec<&str> = PAGE_TYPES.iter().copied().chain(report_kinds()).collect();
                return self.form_failed(
                    PAGE_NEW.action,
                    strings::format(key!("error-page-type"), &[&ty, &types.join(", ")]),
                );
            }
            params["kind"] = Value::String(ty.clone());
        }
        let kind = if ty.is_empty() { "multi_line" } else { ty.as_str() };
        if let Some(obj @ Value::Object(_)) = p.get("title") {
            params["title"] = obj.clone();
        } else if !title.is_empty() {
            params["title"] = Value::String(title);
        }
        let grid = if grid.is_empty() {
            current_grid
        } else {
            grid.as_str()
        };
        if !grid.is_empty() {
            let Some(value) = page_grid_value(grid) else {
                return self.form_failed(
                    PAGE_NEW.action,
                    strings::format(key!("error-page-grid"), &[grid, &PAGE_GRIDS.join(", ")]),
                );
            };
            params["grid"] = value;
        } else if let Some((num, den)) = current {
            // A current page on a grid neither choice names (an imported one) still gives its grid; the
            // dialog's field is then empty.
            params["grid"] = json!({"num": num, "den": den});
        }
        // The section to make for a page of this kind where no section is for it (doc 06 §2.3, "Where a made page
        // goes"), when it holds the folio: the proposal names it by the number it will have.
        let to_make = self.new_section_for(kind, number);
        let mut target_section_id = None;
        if !section.is_empty() {
            let project = or_return!(crate::shell::gated(&self.project));
            match project.session.resolve_reference(&format!("section:{section}")) {
                Ok(id) => {
                    target_section_id = Some(ew_api::output::Id::from_uuid(id));
                    params["section"] = Value::String(id.to_string());
                }
                Err(why) => match to_make {
                    Some((n, made)) if n.to_string() == section.trim() => params["new_section"] = json!(made),
                    _ => {
                        return self.form_failed(PAGE_NEW.action, crate::shell::tools::rejected_words(&why));
                    }
                },
            }
        } else if let Some(id) = section_of(self, number) {
            // A new page belongs to the section whose folio range holds its number (window check, item 7): a sub-page
            // of 102 in the range 100–199 sits beside 102 in the navigator, not in the section-less group.
            target_section_id = Some(id);
            params["section"] = Value::String(id.as_uuid().to_string());
        } else if let Some((_, made)) = to_make {
            params["new_section"] = json!(made);
        }
        let section_has_location = target_section_id
            .zip(self.project.as_ref())
            .is_some_and(|(id, p)| {
                p.session
                    .query()
                    .sections()
                    .get(id)
                    .is_some_and(|s| s.structure.location.is_some())
            });
        // Explicit structure overrides/inheritance on page.new; fallback to made_after_location when no location is
        // passed and the target section has no location of its own.
        let mut structure_map = Map::new();
        for (aspect, raw) in [("function", function.trim()), ("location", location.trim())] {
            if raw == "__none__" || raw == "none" {
                structure_map.insert(aspect.to_owned(), Value::String("none".to_owned()));
            } else if !raw.is_empty() {
                match self.structure_node(aspect, raw) {
                    Ok(id) => {
                        structure_map.insert(aspect.to_owned(), Value::String(id.to_string()));
                    }
                    Err(message) => return self.form_failed(PAGE_NEW.action, message),
                }
            }
        }
        if !structure_map.contains_key("location") && location.trim().is_empty() && !section_has_location {
            let at = p
                .get("at")
                .and_then(Value::as_str)
                .map(str::to_owned)
                .or_else(|| {
                    self.in_form_of(PAGE_NEW.action)
                        .then(|| self.tools.page_proposal.as_ref().and_then(|(_, at)| at.clone()))
                        .flatten()
                });
            if let Some(loc) = self.made_after_location(at.as_deref()) {
                structure_map.insert("location".to_owned(), Value::String(loc.to_string()));
            }
        }
        if !structure_map.is_empty() {
            params["structure"] = Value::Object(structure_map);
        }
        let command = AnyCommand::named::<CreatePage>(params);
        let (out, notices) = self.host_create_noticed(&command);
        let out = self.form_done(PAGE_NEW.action, out);
        if out == Outcome::Done
            && let Some(id) = self.tools.last_primary.clone()
        {
            // The new page holds none of the old page's selection (item 4: here, not in `show`).
            self.tools.selection.clear();
            self.show_page_by_id(&id);
            if kind == "panel_layout" && !surface.is_empty() {
                let bound = self.bind_surface_to_current_page(&surface, 1);
                if bound != Outcome::Done {
                    return bound;
                }
            }
            // A section made for the page is said, in a toast of its own that the toast of a command making the page
            // (a station's pages, a layout page) leaves up.
            if !notices.is_empty() {
                let folio = self.current_folio().unwrap_or_default().to_owned();
                self.notify_with(
                    strings::format(
                        key!("toast-page-new-section"),
                        &[&folio, strings::without_stop(&ew_l10n::listed(&notices))],
                    ),
                    "section",
                    true,
                );
            }
        }
        out
    }
}

impl Frame {
    /// The location node of the page a new page is made after: the page of the Pages row `at` (its key ends in
    /// `p:<page>`), else the page open; `None` where that page names no location.
    fn made_after_location(&self, at: Option<&str>) -> Option<ew_api::output::Uuid> {
        let rows = self.page_rows();
        let page = at
            .and_then(|k| k.rsplit('/').next()?.strip_prefix("p:")?.parse().ok())
            .or_else(|| {
                let current = self.current_page()?;
                rows.iter()
                    .find(|r| crate::canvas::PageId::of(r) == current)
                    .map(|r| r.id)
            })?;
        self.project_session()?.page_structure(page).0
    }

    /// What New section proposes: the number after the highest section's, and the hundred of folios after the last
    /// folio any section holds (the sections of a drawing set are hundreds by convention: 100 to 199, 200 to 299).
    pub fn new_section_proposal(&self) -> (u16, u32, u32) {
        let (mut number, mut end) = (0u16, 0u32);
        if let Some(project) = &self.project {
            for (_, s) in project.session.query().sections().iter() {
                number = number.max(s.number);
                end = end.max(s.folio_range.1);
            }
        }
        let first = (end / 100 + 1) * 100;
        (number.saturating_add(1), first, first + 99)
    }
}

impl Whole {
    /// `section.new {title, first, last, number?, function?, location?}`: one `section.create` of the folio range
    /// `first` to `last`, with optional structure attachments inherited by its pages. Without a range the window opens
    /// the form with the number and the range proposed.
    pub(crate) fn act_section_new(&mut self, p: &Map<String, Value>) -> Outcome {
        let mut v = Vec::new();
        for f in SECTION_NEW.fields {
            match text_param(p, f.name) {
                Ok(t) => v.push(t),
                Err(e) => return e,
            }
        }
        let [title, first, last, number, function, location] =
            <[String; 6]>::try_from(v).expect("six fields");
        let (next, from, to) = self.new_section_proposal();
        if first.is_empty() || last.is_empty() {
            if self.mode == Mode::Gui && !self.in_form_of(SECTION_NEW.action) {
                let mut filled = p.clone();
                for (name, typed, proposal) in [
                    ("first", &first, from),
                    ("last", &last, to),
                    ("number", &number, u32::from(next)),
                ] {
                    if typed.is_empty() {
                        filled.insert(name.into(), Value::String(proposal.to_string()));
                    }
                }
                let out = self.open_dialog(Dialog::Form(SECTION_NEW.dialog(&filled)));
                self.section_structure_options();
                return out;
            }
            let missing = if first.is_empty() { "first" } else { "last" };
            return self.form_missing(&SECTION_NEW, p, missing);
        }
        let whole = |name: &str, text: &str| {
            text.parse::<u32>()
                .map_err(|_| strings::format(key!("error-section-whole-number"), &[name, text]))
        };
        let parsed = whole("first", &first)
            .and_then(|a| Ok((a, whole("last", &last)?)))
            .and_then(|(a, b)| {
                let n = if number.is_empty() {
                    u32::from(next)
                } else {
                    whole("number", &number)?
                };
                let n = u16::try_from(n)
                    .map_err(|_| strings::format(key!("error-section-whole-number"), &["number", &number]))?;
                Ok((a, b, n))
            });
        let (first, last, number) = match parsed {
            Ok(v) => v,
            Err(message) => return self.form_failed(SECTION_NEW.action, message),
        };
        let mut params = json!({ "number": number, "folio_range": [first, last] });
        if !title.is_empty() {
            params["title"] = Value::String(title.clone());
        }
        let mut structure_map = Map::new();
        for (aspect, raw) in [("function", function.trim()), ("location", location.trim())] {
            if !raw.is_empty() && raw != "__none__" {
                match self.structure_node(aspect, raw) {
                    Ok(id) => {
                        structure_map.insert(aspect.to_owned(), Value::String(id.to_string()));
                    }
                    Err(message) => return self.form_failed(SECTION_NEW.action, message),
                }
            }
        }
        if !structure_map.is_empty() {
            params["structure"] = Value::Object(structure_map);
        }
        let command = AnyCommand::named::<CreateSection>(params);
        let out = self.host_create(&command);
        if out == Outcome::Done {
            self.notify(
                strings::format(
                    key!("toast-section-new"),
                    &[&number.to_string(), &title, &first.to_string(), &last.to_string()],
                ),
                true,
            );
        }
        self.form_done(SECTION_NEW.action, out)
    }
}

impl Frame {
    /// The project's sections by number with their titles.
    pub fn project_sections(&self) -> &[(u16, String)] {
        self.project.as_ref().map_or(&[], |p| p.sections.as_slice())
    }
}

impl Whole {
    /// `section.edit {number, title?, first?, last?, function?, location?}` (Edit section… on a section of the Pages
    /// list, Project properties): the section's title, folio range, and structure attachments in one step.
    pub(crate) fn act_section_edit(&mut self, p: &Map<String, Value>) -> Outcome {
        let mut v = Vec::new();
        for name in ["number", "title", "first", "last", "function", "location"] {
            match text_param(p, name) {
                Ok(t) => v.push(t),
                Err(e) => return e,
            }
        }
        let [number, title, first, last, function, location] =
            <[String; 6]>::try_from(v).expect("six fields");
        let project = or_return!(crate::shell::gated(&self.project));
        let session = &project.session;
        let q = session.query();
        let found = number.parse::<u16>().ok().and_then(|n| {
            q.sections().iter().find(|(_, s)| s.number == n).map(|(id, s)| {
                (
                    id.cast::<()>(),
                    s.folio_range,
                    slot_node_uuid(&s.structure, "function").unwrap_or_default(),
                    slot_node_uuid(&s.structure, "location").unwrap_or_default(),
                )
            })
        });
        let Some((id, (from, to), cur_fn, cur_loc)) = found else {
            let message = strings::format(key!("error-section-missing"), &[&number]);
            return self.form_failed(SECTION_EDIT, message);
        };
        let base = session.member_base("section", id.as_uuid(), "title");
        let shown = base.opened().to_owned();
        let in_form = self.in_form_of(SECTION_EDIT);
        if !in_form
            && title.is_empty()
            && first.is_empty()
            && last.is_empty()
            && function.is_empty()
            && location.is_empty()
        {
            if self.mode != Mode::Gui {
                return failed(key!("error-missing-param"), &["title"]);
            }
            let field = |name: &'static str, label_key, value: String| FormField {
                label: None,
                name: name.into(),
                label_key,
                choices: &crate::shell::choices::NONE,
                options: Vec::new(),
                value,
            };
            // The number names the section edited: a fact, its one value shown as text (`FormField::fixed`).
            let fact = FormField {
                options: vec![(number.clone(), number.clone())],
                ..field("number", key!("form-section"), number)
            };
            let out = self.open_dialog(Dialog::Form(FormDialog {
                action: SECTION_EDIT,
                title_key: key!("edit-section-title"),
                ok_key: key!("dialog-apply"),
                fields: vec![
                    fact,
                    field("title", key!("form-title"), shown),
                    field("first", key!("form-first-folio"), from.to_string()),
                    field("last", key!("form-section-last"), to.to_string()),
                    field("function", key!("form-structure-function"), cur_fn),
                    field("location", key!("form-structure-location"), cur_loc),
                ],
                error: None,
                table: None,
            }));
            self.section_structure_options();
            return out;
        }
        let whole = |name: &str, text: &str, kept: u32| {
            if text.is_empty() {
                return Ok(kept);
            }
            text.parse::<u32>()
                .map_err(|_| strings::format(key!("error-section-whole-number"), &[name, text]))
        };
        let range = whole("first", &first, from).and_then(|a| Ok((a, whole("last", &last, to)?)));
        let (a, b) = match range {
            Ok((a, b)) if a <= b => (a, b),
            Ok((a, b)) => {
                let message = strings::format(key!("error-section-range"), &[&a.to_string(), &b.to_string()]);
                return self.form_failed(SECTION_EDIT, message);
            }
            Err(message) => return self.form_failed(SECTION_EDIT, message),
        };
        let edit = |path: &str, value: Value| SetFields {
            kind: KindName::Section,
            targets: vec![id],
            path: path.to_owned(),
            value,
            copies: Vec::new(),
        };
        // The range only where it changes: `fields.set` judges it against the section's pages and the other sections.
        let mut edits = Vec::new();
        if (a, b) != (from, to) {
            edits.push(edit("folio_range", json!([a, b])));
        }
        // The title only where it changes, in the language its field opened on: its other languages stay.
        if title != shown && (in_form || !title.is_empty()) {
            let typed = session.typed_value("section", "title", id.as_uuid(), &Value::String(title));
            edits.push(edit("title", typed));
        }
        for (aspect, raw) in [("function", function.trim()), ("location", location.trim())] {
            if in_form || !raw.is_empty() {
                let value = if raw.is_empty() || raw == "__none__" {
                    Value::Null
                } else {
                    match self.structure_node(aspect, raw) {
                        Ok(nid) => Value::String(nid.to_string()),
                        Err(message) => return self.form_failed(SECTION_EDIT, message),
                    }
                };
                edits.push(edit(&format!("structure.{aspect}"), value));
            }
        }
        if edits.is_empty() {
            return self.form_done(SECTION_EDIT, Outcome::Done);
        }
        let cmd = SetManyFields {
            edits,
            copies: Vec::new(),
        };
        let out = self.run_commit(&cmd);
        self.form_done(SECTION_EDIT, out)
    }
}

impl Frame {
    /// The parent the New structure node dialog proposes for a node of aspect `kind`: the
    /// first marked node of the Structure navigator (else its cursor row) when that node's aspect is `kind`,
    /// by its designation when the designation names it, else by its ID; empty otherwise.
    pub fn new_structure_parent(&self, kind: &str) -> String {
        let Some(nav) = self.nav(crate::navigators::NavKind::Structure) else {
            return String::new();
        };
        let q = self.project.as_ref().map(|p| p.session.query());
        let matches_aspect = |k: &str| {
            let Some((_, node)) = nav.node_of(k) else {
                return false;
            };
            if node.role != crate::navigators::NavRole::StructureNode {
                return false;
            }
            if k.starts_with(&format!("aspect:{kind}/")) {
                return true;
            }
            node.records
                .first()
                .zip(q.as_ref())
                .and_then(|(id, q)| {
                    id.to_string()
                        .parse()
                        .ok()
                        .and_then(|tid| q.structure_nodes().get(tid))
                })
                .is_some_and(|sn| aspect_word(&sn.aspect) == kind)
        };
        let pick = nav
            .marked()
            .iter()
            .find(|k| matches_aspect(k))
            .cloned()
            .or_else(|| nav.cursor_key().filter(|k| matches_aspect(k)));
        let Some((_, node)) = pick.as_deref().and_then(|k| nav.node_of(k)) else {
            return String::new();
        };
        let Some(id) = node.records.first().map(ToString::to_string) else {
            return String::new();
        };
        let code_label = q
            .as_ref()
            .and_then(|q| id.parse().ok().and_then(|tid| q.structure_nodes().get(tid)))
            .map(|sn| format!("{}{}", aspect_sign(kind), sn.code.as_str()))
            .unwrap_or_else(|| node.label.clone());
        match self.structure_node(kind, &code_label) {
            Ok(found) if found.to_string() == id => code_label,
            _ => id,
        }
    }
}

impl Whole {
    /// `structure.new {kind, designation, parent?, description?}`: one `structure.create_node`.
    pub(crate) fn act_structure_new(&mut self, p: &Map<String, Value>) -> Outcome {
        let mut v = Vec::new();
        for f in STRUCTURE_NEW.fields {
            match text_param(p, f.name) {
                Ok(t) => v.push(t),
                Err(e) => return e,
            }
        }
        let [kind, designation, parent, description] = <[String; 4]>::try_from(v).expect("four fields");
        for (name, value) in [("kind", &kind), ("designation", &designation)] {
            if value.is_empty() {
                if self.mode == Mode::Gui && !self.in_form_of(STRUCTURE_NEW.action) {
                    let chosen = if kind.is_empty() {
                        STRUCTURE_NEW.fields[0].default
                    } else {
                        kind.as_str()
                    };
                    let mut filled = p.clone();
                    if parent.is_empty() {
                        let proposal = self.new_structure_parent(chosen);
                        if !proposal.is_empty() {
                            filled.insert("parent".into(), Value::String(proposal));
                        }
                    }
                    let out = self.open_dialog(Dialog::Form(STRUCTURE_NEW.dialog(&filled)));
                    self.structure_new_form_refresh();
                    return out;
                }
                return self.form_missing(&STRUCTURE_NEW, p, name);
            }
        }
        if !STRUCTURE_KINDS.contains(&kind.as_str()) {
            return self.form_failed(
                STRUCTURE_NEW.action,
                strings::format(
                    key!("error-structure-kind"),
                    &[&kind, &STRUCTURE_KINDS.join(", ")],
                ),
            );
        }
        let designation = match strip_sign(&kind, &designation) {
            Ok(d) if !d.is_empty() => d,
            Ok(_) => return self.form_missing(&STRUCTURE_NEW, p, "designation"),
            Err(message) => return self.form_failed(STRUCTURE_NEW.action, message),
        };
        let mut params = json!({ "aspect": kind, "code": designation });
        let mut parent_id = None;
        if !parent.is_empty() {
            match self.structure_node(&kind, &parent) {
                Ok(id) => {
                    params["parent"] = Value::String(id.to_string());
                    parent_id = Some(id);
                }
                Err(message) => return self.form_failed(STRUCTURE_NEW.action, message),
            }
        }
        if !description.trim().is_empty() {
            params["description"] = Value::String(description.trim().to_owned());
        }
        let command = AnyCommand::named::<CreateStructureNode>(params);
        let out = self.host_create(&command);
        if out == Outcome::Done {
            // The node as a person reads it: its aspect's word and its full designation, its parents with it.
            let sign = SIGNS.iter().find(|(_, of)| *of == kind).map_or("", |(s, _)| *s);
            let name = self
                .project_session()
                .and_then(|s| s.child_designation(parent_id?.as_uuid(), &designation))
                .unwrap_or_else(|| format!("{sign}{designation}"));
            self.notify(
                strings::format(
                    key!("toast-structure-new"),
                    &[
                        strings::format(key!("structure-aspect"), &[&kind]).as_str(),
                        &name,
                    ],
                ),
                true,
            );
        }
        self.form_done(STRUCTURE_NEW.action, out)
    }
}

impl Frame {
    /// Populates `function` and `location` dropdown options on the open `page.new` dialog, reflecting inheritance
    /// from the selected (or folio-matched) section.
    pub(crate) fn page_structure_options(&mut self) {
        let Some(project) = &self.project else { return };
        let (folio, section_text) = match &self.dialog {
            Some(Dialog::Form(f)) if f.action == PAGE_NEW.action => (
                f.fields
                    .iter()
                    .find(|x| x.name == "folio")
                    .map(|x| x.value.trim().to_owned())
                    .unwrap_or_default(),
                f.fields
                    .iter()
                    .find(|x| x.name == "section")
                    .map(|x| x.value.trim().to_owned())
                    .unwrap_or_default(),
            ),
            _ => return,
        };
        let q = project.session.query();
        let target_sec = if !section_text.is_empty() {
            project
                .session
                .resolve_reference(&format!("section:{section_text}"))
                .ok()
                .and_then(|id| id.to_string().parse().ok())
                .or_else(|| {
                    section_text.parse::<u16>().ok().and_then(|num| {
                        q.sections()
                            .iter()
                            .find(|(_, s)| s.number == num)
                            .map(|(id, _)| id)
                    })
                })
        } else if let Ok((num, _)) = parse_folio(&folio) {
            section_of(self, num)
        } else {
            None
        };
        let sec = target_sec.and_then(|id| q.sections().get(id));

        let build_opts = |aspect: &str| {
            let sign = aspect_sign(aspect);
            let inherited_label = sec
                .and_then(|s| slot_node_uuid(&s.structure, aspect))
                .and_then(|nid_str| nid_str.parse().ok())
                .and_then(|nid| q.structure_nodes().get(nid))
                .map(|sn| format!("{sign}{}", sn.code.as_str()));
            let mut opts = Vec::new();
            if let Some(lbl) = inherited_label {
                opts.push((
                    String::new(),
                    strings::format(key!("choice-structure-inherit"), &[&lbl]),
                ));
                opts.push((
                    "__none__".to_owned(),
                    strings::text(key!("choice-structure-explicit-none")).to_owned(),
                ));
            } else {
                opts.push((
                    String::new(),
                    strings::text(key!("choice-structure-none")).to_owned(),
                ));
            }
            opts.extend(structure_node_options(
                &project.session,
                aspect,
                &Default::default(),
                false,
            ));
            opts
        };

        let fn_opts = build_opts("function");
        let loc_opts = build_opts("location");
        if let Some(Dialog::Form(f)) = &mut self.dialog
            && f.action == PAGE_NEW.action
        {
            for field in &mut f.fields {
                if field.name == "function" {
                    field.options = fn_opts.clone();
                } else if field.name == "location" {
                    field.options = loc_opts.clone();
                }
            }
        }
    }
}

impl Frame {
    /// Populates `function` and `location` dropdown options on `section.new` / `section.edit`.
    fn section_structure_options(&mut self) {
        let Some(project) = &self.project else { return };
        let build_opts = |aspect: &str| {
            let mut opts = vec![(
                String::new(),
                strings::text(key!("choice-structure-none")).to_owned(),
            )];
            opts.extend(structure_node_options(
                &project.session,
                aspect,
                &Default::default(),
                false,
            ));
            opts
        };
        let fn_opts = build_opts("function");
        let loc_opts = build_opts("location");
        if let Some(Dialog::Form(f)) = &mut self.dialog
            && matches!(f.action, "section.new" | "section.edit")
        {
            for field in &mut f.fields {
                if field.name == "function" {
                    field.options = fn_opts.clone();
                } else if field.name == "location" {
                    field.options = loc_opts.clone();
                }
            }
        }
    }

    /// Refreshes `kind` options (Function `=` & Location `+` first) and `parent` node options on `structure.new`.
    pub(crate) fn structure_new_form_refresh(&mut self) {
        let kind = match &self.dialog {
            Some(Dialog::Form(f)) if f.action == STRUCTURE_NEW.action => f
                .fields
                .iter()
                .find(|x| x.name == "kind")
                .map(|x| x.value.clone())
                .unwrap_or_else(|| "location".to_owned()),
            _ => return,
        };
        let kind_order = [
            "function",
            "location",
            "functional_assignment",
            "installation_site",
            "document_kind",
            "user_defined",
            "type",
        ];
        let kind_opts: Vec<(String, String)> = kind_order
            .into_iter()
            .map(|k| (k.to_owned(), strings::choice_text(k)))
            .collect();
        let mut parent_opts = vec![(
            String::new(),
            strings::text(key!("choice-structure-none")).to_owned(),
        )];
        if let Some(project) = &self.project {
            parent_opts.extend(structure_node_options(
                &project.session,
                &kind,
                &Default::default(),
                true,
            ));
        }
        let proposed = self.new_structure_parent(&kind);
        if let Some(Dialog::Form(f)) = &mut self.dialog
            && f.action == STRUCTURE_NEW.action
        {
            for field in &mut f.fields {
                if field.name == "kind" {
                    field.options = kind_opts.clone();
                } else if field.name == "parent" {
                    let valid = parent_opts.iter().any(|(v, _)| v == &field.value);
                    if !valid {
                        field.value.clone_from(&proposed);
                    }
                    field.options = parent_opts.clone();
                }
            }
        }
    }
}
