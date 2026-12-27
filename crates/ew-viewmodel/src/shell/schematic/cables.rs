// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A cable with its cores from the window: Draw ▸ Connect ▸ New cable… (`cable.new`) and Connect
//! cores… (`cable.connect_cores`), the existing model commands behind a form, as the creation dialogs are.
//!
//! - **New cable…** creates a cable device from a cable part with one conductor per core of the part
//!   (`Session::create_cable`: one `cable.create` that embeds the part first when it comes from an installed library,
//!   FR-CBL-004, one undo step). Its form offers the cable parts of the project, then of the installed libraries.
//! - **Connect cores…** makes the selected wires of the page the cable's cores, by order (doc 08 §7.2): the wires left
//!   to right, then top to bottom, take the cable's free cores in its part's order (`Session::connect_cores`, one
//!   `fields.set_many`, one undo step). Its form offers the project's cables by tag, two cables with one tag told
//!   apart by their part and position (`Session::cables`).
//!
//! - **Cable…** (`cable.from_wires`) is the one flow from the Draw tab: the selected wires become the cores
//!   of a new cable, or of the cable one of them already belongs to, in one form (`Session::cable_form`, its tag, its
//!   type as written, `3G1.5`, and the wires with their cores) and one apply (`Session::cable_apply`).
//!
//! - **Cable…** on selected bus lines (`bus.cable`, doc 10 §2.7) opens the bus line's form instead: the cable that
//!   carries them (its tag, its part, those made for the bus first, its length) and, for one line, the plug at each end
//!   with its termination (`Session::bus_cable_form`, one `bus.cable.set`).
//!
//! In the window without its parameter each action opens its form; headless the parameter is required. A refusal stays
//! under the fields, a success closes the form with a toast.

use ew_api::output::{Id, Uuid};
use ew_dl::{Destination, EntityRef};
use serde_json::{Map, Value};

use super::State;
use crate::canvas::PageId;
use crate::key;
use crate::shell::forms::{
    BUS_CABLE, CABLE_FROM_WIRES, CABLE_NEW, NEW_BUS_PART, NEW_CABLE_TYPE, SKIPPED_CABLE_PREFIX,
    cable_part_choice, cable_refused_text, coreless, retype,
};
use crate::shell::whole::Area;
use crate::shell::{Dialog, FormDialog, FormField, Mode, Outcome, failed};
use crate::strings;
use crate::strings::Key;
use crate::tools::{EntityKind, SelectionChange, selection_kinds};
use ew_api::commands::DeleteCable;

/// The action of Connect cores….
const CONNECT: &str = "cable.connect_cores";

/// The list entry of New cable type….
fn new_type_entry() -> (String, String) {
    (
        NEW_CABLE_TYPE.to_owned(),
        strings::text(key!("form-cable-type-new")).to_owned(),
    )
}

/// The trimmed, non-empty text parameter `name`.
fn given(p: &Map<String, Value>, name: &str) -> Option<String> {
    p.get(name)
        .and_then(Value::as_str)
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
}

impl Area<State> {
    /// The form of `action` with its button `ok_key` and its one choice field `name` (its label `label`, the
    /// options, the first chosen).
    fn cable_form(
        action: &'static str,
        title_key: Key<'static>,
        ok_key: Key<'static>,
        name: &'static str,
        label_key: Key<'static>,
        options: Vec<(String, String)>,
    ) -> FormDialog {
        let value = options.first().map(|o| o.0.clone()).unwrap_or_default();
        FormDialog {
            action,
            title_key,
            ok_key,
            fields: vec![FormField {
                label: None,
                name: name.into(),
                label_key,
                choices: &crate::shell::choices::NONE,
                options,
                value,
            }],
            error: None,
            table: None,
        }
    }

    /// `cable.new {part}` (Draw ▸ Connect ▸ New cable…): a cable from the cable part `part` (its number or its
    /// ID), with its cores, then the toast naming the new cable. A project with no cable part, here or in an installed
    /// library, is refused in words.
    pub(crate) fn act_cable_new(&mut self, p: &Map<String, Value>) -> Outcome {
        let project = or_return!(crate::shell::gated(&self.project));
        let offers = project.session.layout_part_offers("cable");
        if offers.is_empty() {
            return Outcome::refused(key!("reason-no-cable-part"));
        }
        let Some(part) = given(p, "part") else {
            return match self.mode {
                Mode::Headless => failed(key!("error-missing-param"), &["part"]),
                Mode::Gui if self.in_form_of(CABLE_NEW) => {
                    let message = self.missing_text("part");
                    self.form_failed(CABLE_NEW, message)
                }
                Mode::Gui => {
                    let options = new_cable_options(&project.session);
                    let mut form = Self::cable_form(
                        CABLE_NEW,
                        key!("cable-new-title"),
                        key!("dialog-create"),
                        "part",
                        key!("form-cable-part"),
                        options,
                    );
                    if let Some(first) = form
                        .fields
                        .first()
                        .and_then(|f| f.options.iter().find(|o| o.0 != NEW_CABLE_TYPE))
                        .map(|o| o.0.clone())
                    {
                        form.fields[0].value = first;
                    }
                    self.read_without_gland();
                    self.open_dialog(Dialog::Form(form))
                }
            };
        };
        let offer = match project.session.cable_part_named(&part) {
            Ok(Some(offer)) => offer,
            Ok(None) => {
                let message = strings::format(key!("error-no-cable-part"), &[&part]);
                return self.form_failed(CABLE_NEW, message);
            }
            Err(several) => return self.form_failed(CABLE_NEW, cable_refused_text(&several)),
        };
        let Some(cmd) = project.session.create_cable(offer.part) else {
            let message = strings::format(key!("error-no-cable-part"), &[&part]);
            return self.form_failed(CABLE_NEW, message);
        };
        let cores = cmd.conductors.len();
        match self.host_create(&cmd) {
            Outcome::Done => {
                let tag = self
                    .tools
                    .last_primary
                    .as_deref()
                    .and_then(|id| Uuid::parse_str(id).ok())
                    .and_then(|id| self.project.as_ref()?.session.device_tag(id))
                    .unwrap_or_default();
                self.notify(
                    strings::format(
                        key!("toast-cable-new"),
                        &[
                            &tag,
                            &strings::format_count(crate::count_key!("toast-cable-new-cores"), cores),
                        ],
                    ),
                    true,
                );
                if self.in_form_of(CABLE_NEW) {
                    self.dialog = None;
                }
                Outcome::Done
            }
            Outcome::Failed { message } => self.form_failed(CABLE_NEW, message),
            other => other,
        }
    }

    /// The connections selected on the page shown, left to right, then top to bottom (by the leftmost, then the
    /// topmost point of each drawn path): the order a cable's line would cross them (doc 08 §7.2).
    pub(crate) fn selected_wires(&self) -> Vec<Uuid> {
        let Some(c) = self.canvas() else {
            return Vec::new();
        };
        let tables = &c.page().tables;
        let mut wires: Vec<((i64, i64), Uuid)> = selection_kinds(&self.tools.selection, tables)
            .into_iter()
            .filter(|(_, k)| *k == EntityKind::Connection)
            .filter_map(|(e, _)| tables.connections.iter().find(|c| c.id == e.0))
            .map(|c| {
                let x = c.polyline.iter().map(|p| p.0).min().unwrap_or(0);
                let y = c.polyline.iter().map(|p| p.1).min().unwrap_or(0);
                ((x, y), c.id)
            })
            .collect();
        wires.sort();
        wires.into_iter().map(|(_, id)| id).collect()
    }

    /// Shows the page of `cable`'s first wire in the focused tab, as a jump, with the cable's wires there selected
    /// (Cable… from a Cables row). A cable without a wire is refused in words.
    fn show_cable_wires(&mut self, cable: Uuid) -> Result<(), Outcome> {
        let project = crate::shell::gated(&self.project)?;
        let wires: Vec<Uuid> = (project.session.cable_wires(cable).into_iter())
            .map(|(w, _)| w)
            .collect();
        self.show_wires(&wires)
    }

    /// Shows the page of the first of `wires` in the focused tab, as a jump, with those of them on it selected. None of
    /// them drawn: refused in words.
    fn show_wires(&mut self, wires: &[Uuid]) -> Result<(), Outcome> {
        let project = crate::shell::gated(&self.project)?;
        let Some(page) = wires.first().and_then(|w| project.session.wire_page(*w)) else {
            return Err(Outcome::refused(key!("reason-cable-no-wire")));
        };
        let on_page: Vec<EntityRef> = wires
            .iter()
            .filter(|w| project.session.wire_page(**w) == Some(page))
            .map(|w| EntityRef(*w))
            .collect();
        let page = PageId(Destination::Page(page));
        if let Some(g) = self.area.as_ref().map(|a| a.focused)
            && self.current_page() != Some(page)
        {
            self.jump_to(g, page);
        }
        if self.tools.selection.apply(&SelectionChange::Replace(on_page)) {
            self.announce_selection();
        }
        Ok(())
    }

    /// `cable.connect_cores {cable}` (Draw ▸ Connect ▸ Connect cores…): the selected wires become cores of
    /// the cable `cable` (its ID, its tag, or its words in the form's list), by order, in one undo step, then the toast.
    /// No wire selected, no cable in the project, a tag that several cables print, a cable with too few free cores:
    /// refused in words.
    pub(crate) fn act_cable_connect_cores(&mut self, p: &Map<String, Value>) -> Outcome {
        let wires = self.selected_wires();
        if wires.is_empty() {
            return Outcome::refused(key!("reason-cores-no-wires"));
        }
        let project = or_return!(crate::shell::gated(&self.project));
        let cables = project.session.cables();
        if cables.is_empty() {
            return Outcome::refused(key!("reason-cores-no-cable"));
        }
        let Some(cable) = given(p, "cable") else {
            return match self.mode {
                Mode::Headless => failed(key!("error-missing-param"), &["cable"]),
                Mode::Gui if self.in_form_of(CONNECT) => {
                    let message = self.missing_text("cable");
                    self.form_failed(CONNECT, message)
                }
                Mode::Gui => {
                    let options = cables
                        .iter()
                        .map(|(id, _, words)| (id.to_string(), words.clone()))
                        .collect();
                    let form = Self::cable_form(
                        CONNECT,
                        key!("connect-cores-title"),
                        key!("dialog-connect"),
                        "cable",
                        key!("form-cable"),
                        options,
                    );
                    self.open_dialog(Dialog::Form(form))
                }
            };
        };
        // A tag that several cables print names none of them: refused in words, never the first.
        let shared = cables.iter().filter(|(_, tag, _)| *tag == cable).count();
        if shared > 1 {
            let message = strings::format(key!("error-cable-ambiguous"), &[&cable, &shared.to_string()]);
            return self.form_failed(CONNECT, message);
        }
        let Some((id, _, tag)) = cables
            .iter()
            .find(|(id, tag, words)| id.to_string() == cable || *tag == cable || *words == cable)
            .cloned()
        else {
            let message = strings::format(key!("error-no-cable"), &[&cable]);
            return self.form_failed(CONNECT, message);
        };
        let cmd = match project.session.connect_cores(id, &wires) {
            Ok(cmd) => cmd,
            Err(refused) if refused.args.is_empty() => {
                return Outcome::Refused {
                    reason: Key::run_time(refused.key).into(),
                };
            }
            Err(refused) => {
                let args: Vec<&str> = refused.args.iter().map(String::as_str).collect();
                let message = strings::format(Key::run_time(refused.key), &args);
                return self.form_failed(CONNECT, message);
            }
        };
        let out = self.commit_from_host(&cmd);
        match out {
            Outcome::Done => {
                // The cable is placed through its first core now, so the toast names it as it reads after
                // the step.
                let tag = self
                    .project
                    .as_ref()
                    .and_then(|p| p.session.cables().into_iter().find(|(i, _, _)| *i == id))
                    .map_or(tag, |(_, _, words)| words);
                self.notify(
                    strings::format(key!("toast-cores-connected"), &[&wires.len().to_string(), &tag]),
                    true,
                );
                if self.in_form_of(CONNECT) {
                    self.dialog = None;
                }
                Outcome::Done
            }
            Outcome::Failed { message } => self.form_failed(CONNECT, message),
            other => other,
        }
    }
}

impl Area<State> {
    /// The wires Cable… is about: those a finding opened its form on, else the selected ones.
    fn cable_wires(&self) -> Vec<Uuid> {
        (self.state().form_wires.clone()).unwrap_or_else(|| self.selected_wires())
    }

    /// Whether a person set the tick Pre-assembled of the open Cable form.
    pub(in crate::shell) fn cable_tick_set(&self) -> bool {
        self.state().tick_set
    }

    /// A person set the tick Pre-assembled of the open Cable form.
    pub(in crate::shell) fn set_cable_tick(&mut self) {
        self.state_mut().tick_set = true;
    }

    /// What the Cable form `form` says of the cable part chosen in it: that no gland is proposed for it, and why, unless
    /// the cable is pre-assembled, which is asked none (doc 12 §3.9).
    pub(in crate::shell) fn cable_part_note(&self, form: &FormDialog) -> Option<String> {
        if !crate::shell::forms::chooses_cable_type(form) {
            return None;
        }
        let value = |name: &str| {
            form.fields
                .iter()
                .find(|f| f.name == name)
                .map(|f| f.value.as_str())
        };
        if value("pre_assembled") == Some("true") {
            return None;
        }
        (self.state().without_gland.get(value("part")?)).map(strings::render)
    }

    /// Why the Cable form `form` proposes the size it does (or why no part fits, rule 5), while the type is still what
    /// the form opened with.
    pub(in crate::shell) fn cable_size_note(&self, form: &FormDialog) -> Option<String> {
        let (proposed, note) = self.state().size_from.as_ref()?;
        let typed = form.fields.iter().find(|f| f.name == "type")?;
        (form.action == CABLE_FROM_WIRES && typed.value == *proposed).then(|| note.clone())
    }

    /// What the Cable form `form` says under its Cores of each wire at a pin or terminal named SH or SHIELD that is
    /// on no PE, until its row names a shield of the type (doc 08 §7.2.1 rule 8).
    pub(in crate::shell) fn cable_shield_notes(&self, form: &FormDialog) -> Vec<String> {
        let ends = &self.state().shield_ends;
        let (Some(project), Some(table)) = (&self.project, &form.table) else {
            return Vec::new();
        };
        if ends.iter().all(|(_, end)| end.is_none()) {
            return Vec::new();
        }
        let wires: Vec<Uuid> = ends.iter().map(|(w, _)| *w).collect();
        let cable = wires.iter().find_map(|w| project.session.cable_of_wire(*w));
        let typed = form.fields.iter().find(|f| f.name == "type");
        let cores = typed
            .and_then(|f| project.session.cable_type(cable, &wires, &f.value))
            .map(|(cores, _)| cores)
            .unwrap_or_default();
        // The shield by the name the chosen type gives it; a type without one has the starter parts' name.
        let shield = (cores.iter().find(|c| c.shield)).map_or("SHIELD", |c| &c.core);
        (table.rows.iter().zip(ends))
            .filter_map(|(row, (_, end))| {
                let given = row.cells.first().map_or("", |c| c.trim());
                let end = end.as_ref()?;
                (!cores.iter().any(|c| c.shield && c.core == given))
                    .then(|| strings::format(key!("form-cable-shield-off-earth"), &[end, shield]))
            })
            .collect()
    }

    /// Why the wire `wire` has the cross-section it has, in the words of its Cross-section row; `None` where it is set
    /// by hand.
    fn size_words(&self, wire: Uuid) -> Option<String> {
        let sheet = self.project_session()?.property_sheet(&[wire]);
        let (_, row) = crate::properties::find_row(&sheet, "connection/derived.csa")?;
        let crate::properties::Provenance::Derived { via } = &row.provenance else {
            return None;
        };
        let size = crate::properties::value_text(row);
        Some(strings::format(
            key!("form-cable-size-from"),
            &[&size, &self.wire_words(wire), &strings::render(via)],
        ))
    }

    /// Why a wire whose drawn size exceeds the chosen cable size was not counted (doc 08 §7.2.1 rule 1): a shared
    /// return drawn thicker in the cabinet than the cable's own wires.
    fn size_under_words(&self, wire: Uuid) -> Option<String> {
        let sheet = self.project_session()?.property_sheet(&[wire]);
        let (_, csa_row) = crate::properties::find_row(&sheet, "connection/derived.csa")?;
        let size = crate::properties::value_text(csa_row);
        let name = crate::properties::find_row(&sheet, "connection/derived.potential")
            .map(|(_, r)| crate::properties::value_text(r))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| self.wire_words(wire));
        Some(strings::format(key!("form-cable-size-under"), &[&name, &size]))
    }

    /// Reads the parts of the Cable form's list that no gland can be proposed for ([`Self::cable_part_note`]).
    fn read_without_gland(&mut self) {
        let read = (self.project.as_ref()).map(|p| p.session.cables_without_gland());
        self.state_mut().without_gland = read.unwrap_or_default();
    }

    /// The wires of Cable…'s rows, in the rows' order: the form's rows of its wires.
    pub(in crate::shell) fn cable_row_wires(&self) -> Vec<Uuid> {
        self.project.as_ref().map_or_else(Vec::new, |p| {
            let form = p.session.cable_form(&self.cable_wires());
            form.rows.into_iter().map(|(w, _)| w).collect()
        })
    }

    /// A wire in words, by its ends as the page prints them (`-1K1:A1 → L1`); its ID without a page.
    fn wire_words(&self, wire: Uuid) -> String {
        let Some(project) = &self.project else {
            return wire.to_string();
        };
        project
            .session
            .wire_page(wire)
            .and_then(|p| self.page_rows().iter().find(|r| r.id == p))
            .and_then(|r| project.session.connection_words(&r.folio, wire))
            .map_or_else(|| wire.to_string(), |t| crate::shell::tools::rejected_words(&t))
    }

    /// `cable.from_wires {tag?, type?, cores?, length?, pre_assembled?, wires?}` (Draw ▸ Connect ▸ Cable…): the selected wires as the cores of
    /// a cable, in one form. Without `type` the window opens the form: the cable's tag (the cable one of the wires
    /// already belongs to, else the tag a new cable would take), its type (that cable's, else `<n>X<cross-section>`
    /// of the first wire), and the wires with the core each gets, which the person can change. With `type` it applies:
    /// a typed tag of another existing cable puts the wires in that cable; a tag other than the proposal is frozen.
    /// `cores` is the form's table, a list of cores (`["BU", "BN"]`) or a text of cores (`BU BN`), in the wires' order;
    /// absent, each wire keeps its core
    /// or takes the next free one. `pre_assembled` is the tick under the length; absent, it is as the form proposes it for
    /// a new cable, else as the cable has it. A new cable is one undo step; an existing cable that gains cores is two. No wire
    /// selected, a type, a core or a tag the form does not take: refused in words. With `cable` (its ID, a Cables row's
    /// Cable…) the page of its first wire shows first, the cable's wires there selected; with `wires` (their IDs, the
    /// fix of EW-CORE-034) so does theirs, and the form is about all of them, those on other pages too.
    pub(crate) fn act_cable_from_wires(&mut self, p: &Map<String, Value>) -> Outcome {
        if !self.in_form_of(CABLE_FROM_WIRES) {
            self.state_mut().form_wires = None;
        }
        if let Some(cable) = given(p, "cable") {
            let Ok(cable) = cable.parse::<Uuid>() else {
                return failed(key!("error-bad-param"), &["cable"]);
            };
            if let Err(out) = self.show_cable_wires(cable) {
                return out;
            }
        }
        if let Some(wires) = p.get("wires") {
            let Ok(wires) = serde_json::from_value::<Vec<Uuid>>(wires.clone()) else {
                return failed(key!("error-bad-param"), &["wires"]);
            };
            if let Err(out) = self.show_wires(&wires) {
                return out;
            }
            self.state_mut().form_wires = Some(wires);
        }
        // A bus line takes a bus cable and its plugs: its own form, never a refusal of a wire's cores.
        if self.only_bus_lines_selected() {
            return self.act_bus_cable(&Map::new());
        }
        let wires = self.cable_wires();
        if wires.is_empty() {
            return Outcome::refused(key!("reason-cores-no-wires"));
        }
        let project = or_return!(crate::shell::gated(&self.project));
        let form = project.session.cable_form(&wires);
        let proposed = match form.cable {
            Some(_) => Some(form.tag.clone()),
            None => self.tag_example("cable", "W"),
        };
        let Some(type_text) = given(p, "type") else {
            return self.cable_from_wires_form(wires, form, proposed);
        };
        // The cable: the one the wires belong to, else an existing one the typed tag names, else a new one.
        let typed_tag = given(p, "tag");
        let cables = project.session.cables();
        let named = typed_tag
            .as_ref()
            .and_then(|t| cables.iter().find(|(_, tag, _)| tag == t).map(|(id, _, _)| *id));
        let cable = form.cable.or(named);
        let rows: Vec<(Uuid, String)> = if form.cable.is_none() && named.is_some() {
            wires.iter().map(|w| (*w, String::new())).collect()
        } else {
            form.rows.clone()
        };
        let row_wires: Vec<Uuid> = rows.iter().map(|(w, _)| *w).collect();
        // The cores given: the form's table by row, a list of core names or a text, in the wires' order.
        let given_cores: Option<Vec<String>> = match p.get("cores") {
            Some(Value::Array(table)) => Some(
                table
                    .iter()
                    .map(|r| {
                        r.as_str()
                            .or_else(|| {
                                r.get("values")
                                    .and_then(Value::as_object)
                                    .and_then(|v| v.values().next())
                                    .and_then(Value::as_str)
                            })
                            .unwrap_or_default()
                            .trim()
                            .to_owned()
                    })
                    .collect(),
            ),
            Some(Value::String(s)) => Some(
                s.split([',', ' '])
                    .filter(|c| !c.is_empty())
                    .map(str::to_owned)
                    .collect(),
            ),
            _ => None,
        };
        let rows: Vec<(Uuid, String)> = match given_cores {
            Some(cores) => rows
                .iter()
                .enumerate()
                .map(|(i, (w, _))| (*w, cores.get(i).cloned().unwrap_or_default()))
                .collect(),
            None => {
                let cores = project
                    .session
                    .cable_type(cable, &row_wires, &type_text)
                    .map(|(c, _)| c)
                    .unwrap_or_default();
                project.session.assign_cores(&cores, &rows)
            }
        };
        // A typed tag other than the cable's own, or the proposal, is frozen.
        let current = match cable {
            Some(c) => project.session.device_tag(c),
            None => proposed.clone(),
        };
        let frozen = match typed_tag.filter(|t| Some(t) != current.as_ref() && named.is_none()) {
            None => None,
            Some(tag) => match project.session.parse_field_input("device", "tag.frozen", &tag) {
                Ok(parsed) if !parsed.value.is_null() => Some(parsed.value),
                _ => {
                    let such_as = proposed.unwrap_or_else(|| "-W1".to_owned());
                    let message = strings::format(key!("error-strip-tag"), &[&tag, &such_as]);
                    return self.form_failed(CABLE_FROM_WIRES, message);
                }
            },
        };
        // The length typed (the form asks for it, as a bus line's does), checked before anything is made.
        let length = match given(p, "length") {
            None => None,
            Some(text) => {
                let comma = project.session.decimal_comma();
                if let Some(why) = ew_api::output::two_readings(&text, comma) {
                    let message = crate::shell::tools::rejected_words(&why);
                    return self.form_failed(CABLE_FROM_WIRES, message);
                }
                let parsed = project
                    .session
                    .parse_field_input("device", "cable.length", &text)
                    .ok()
                    .map(|parsed| parsed.value)
                    .filter(|v| v.get("manual").is_some() || v == "from_part");
                let Some(value) = parsed else {
                    let message = strings::format(key!("error-bus-cable-length"), &[&text]);
                    return self.form_failed(CABLE_FROM_WIRES, message);
                };
                Some(value)
            }
        };
        let pre_assembled = match p.get("pre_assembled") {
            None => (cable.is_none()).then(|| project.session.maker_made(&row_wires, &type_text)),
            Some(_) => Some(or_return!(crate::shell::bulk::bool_text_param(
                p,
                "pre_assembled",
                false
            ))),
        };
        // One `cable.apply`, the length with it: one undo step, whole or not at all. Checked first so a cable part
        // that cannot take these wires is refused with the same sentence its greyed row shows.
        let command =
            match project
                .session
                .cable_apply(cable, frozen, &type_text, &rows, length, pre_assembled)
            {
                Ok(command) => command,
                Err(refused) => return self.form_failed(CABLE_FROM_WIRES, cable_refused_text(&refused)),
            };
        // Every selected wire becomes a core of a new cable, or nothing is made and the form says which wire cannot.
        if cable.is_none() {
            let cores = project
                .session
                .cable_type(None, &row_wires, &type_text)
                .map(|(c, _)| c)
                .unwrap_or_default();
            let places = project.session.core_places(&row_wires);
            let words: Vec<(String, String, ew_api::window::CorePlace)> = rows
                .iter()
                .zip(places)
                .map(|((w, core), place)| (self.wire_words(*w), core.clone(), place))
                .collect();
            if let Some(message) = coreless(&cores, &words).filter(|_| !cores.is_empty()) {
                return self.form_failed(CABLE_FROM_WIRES, strings::render(&message));
            }
        }
        if let Some(cmd) = &command {
            match self.commit_from_host(cmd) {
                Outcome::Done => {}
                Outcome::Failed { message } => return self.form_failed(CABLE_FROM_WIRES, message),
                other => return other,
            }
        }
        // The cable as it reads after the step (a new one takes its page number from its first core).
        let made = self.project.as_ref().and_then(|p| {
            cable.or_else(|| {
                rows.iter()
                    .find(|(_, c)| !c.is_empty())
                    .and_then(|(w, _)| p.session.cable_of_wire(*w))
            })
        });
        let tag = self
            .project
            .as_ref()
            .and_then(|p| p.session.device_tag(made?))
            .unwrap_or_default();
        let cored = rows.iter().filter(|(_, c)| !c.is_empty()).count();
        let wires = strings::format_count(crate::count_key!("cable-wires-count"), cored);
        let said = if cable.is_some() {
            key!("toast-cable-wires-changed")
        } else {
            key!("toast-cable-wires")
        };
        self.notify(strings::format(said, &[&tag, &wires]), true);
        if self.in_form_of(CABLE_FROM_WIRES) {
            self.dialog = None;
        }
        Outcome::Done
    }

    /// Cable from wires… without a cable type: headless a missing parameter; in the window its form, filled from the
    /// selected wires and the cable they belong to (or the proposed tag), or retyped while it is open.
    fn cable_from_wires_form(
        &mut self,
        wires: Vec<Uuid>,
        form: ew_api::window::CableForm,
        proposed: Option<String>,
    ) -> Outcome {
        let project = or_return!(crate::shell::gated(&self.project));
        match self.mode {
            Mode::Headless => failed(key!("error-missing-param"), &["type"]),
            Mode::Gui if self.in_form_of(CABLE_FROM_WIRES) => {
                let message = self.missing_text("type");
                self.form_failed(CABLE_FROM_WIRES, message)
            }
            Mode::Gui => {
                let text = |name: &'static str, label_key, value: String| FormField {
                    label: None,
                    name: name.into(),
                    label_key,
                    choices: &crate::shell::choices::NONE,
                    options: Vec::new(),
                    value,
                };
                let rows = form
                    .rows
                    .iter()
                    .map(|(w, core)| crate::shell::FormRow {
                        key: self.wire_words(*w),
                        cells: vec![core.clone()],
                    })
                    .collect();
                // A new cable asks for its type first: the cable parts that fit the wires, best first, or none
                // and the size typed. Choosing a part writes its number as the type.
                // One Cable form in two uses: the cable type, the tag, the length, then the cores (here) or
                // the plugs (a bus line's).
                let mut fields = Vec::new();
                let type_text = form.type_text.clone();
                let pre_assembled = form.pre_assembled;
                let mut cable_other = std::collections::BTreeSet::new();
                let mut can_choose = true;
                if form.cable.is_none() {
                    let offers = project.session.cable_type_offers(&wires);
                    can_choose = (offers.iter()).any(|o| !matches!(o.fit, ew_api::window::CableFit::Skip(_)));
                    cable_other = non_fitting_choosable(&offers);
                    let options = from_wires_options(&offers);
                    // One lookup turns the form's proposed type into the list's choice, for leads and other wires alike.
                    let value = cable_part_choice(&options, &type_text);
                    fields.push(FormField {
                        label: None,
                        name: "part".into(),
                        label_key: key!("form-cable-kind"),
                        choices: &crate::shell::choices::NONE,
                        options,
                        value,
                    });
                }
                fields.push(text("tag", key!("form-tag"), proposed.unwrap_or_default()));
                fields.push(text("type", key!("form-cable-type"), type_text));
                fields.push(text("length", key!("form-bus-cable-length"), form.length.clone()));
                fields.push(FormField {
                    label: None,
                    name: "pre_assembled".into(),
                    label_key: key!("field-word-pre-assembled"),
                    choices: &crate::shell::choices::BOOL,
                    options: Vec::new(),
                    value: pre_assembled.to_string(),
                });
                let mut dialog = FormDialog {
                    action: CABLE_FROM_WIRES,
                    title_key: key!("bar-cable"),
                    ok_key: key!("dialog-apply"),
                    fields,
                    error: None,
                    table: Some(crate::shell::FormTable {
                        name: "cores",
                        heading_key: key!("form-cable-cores"),
                        fixed: true,
                        key_label: key!("form-cable-wire"),
                        add_key: key!("form-value-set-add"),
                        columns: vec![(strings::text(key!("form-cable-core")).to_owned(), String::new())],
                        rows,
                        lists: Vec::new(),
                        supply: Default::default(),
                    }),
                };
                let row_wires: Vec<Uuid> = form.rows.iter().map(|r| r.0).collect();
                retype(Some(&project.session), &row_wires, &mut dialog);
                // Why the wires' size is what it is (doc 08 §7.2.1 rule 1), plus a sentence when a shared
                // return is drawn thicker in the cabinet, or rule 5's line when no part fits.
                let show_size_note = form.cable.is_none() && (!form.lead || form.type_text.is_empty());
                let why = form
                    .size_wire
                    .filter(|_| show_size_note)
                    .and_then(|w| self.size_words(w));
                let under = form
                    .under_drawn_wire
                    .filter(|_| show_size_note)
                    .and_then(|w| self.size_under_words(w));
                let why = match (why, under) {
                    (Some(w), Some(u)) => Some(format!("{w} {u}")),
                    (Some(w), None) => Some(w),
                    (None, Some(u)) => Some(u),
                    (None, None) => None,
                };
                let typed = dialog
                    .fields
                    .iter()
                    .find(|f| f.name == "type")
                    .map(|f| f.value.clone())
                    .unwrap_or_default();
                let size_from = if form.cable.is_none() && typed.is_empty() {
                    if !form.written_size.is_empty() {
                        let mut note = strings::format(key!("form-cable-none-fits"), &[&form.written_size]);
                        if let Some(why) = why {
                            note.push(' ');
                            note.push_str(&why);
                        }
                        Some((String::new(), note))
                    } else {
                        let note = if can_choose {
                            key!("form-cable-none-fits-wires")
                        } else {
                            key!("form-cable-none-takes-wires")
                        };
                        Some((String::new(), strings::text(note).to_owned()))
                    }
                } else {
                    why.map(|w| {
                        (
                            typed,
                            format!("{w} {}", strings::text(key!("form-cable-type-note"))),
                        )
                    })
                };
                self.state_mut().cable_other = cable_other;
                self.state_mut().size_from = size_from;
                self.state_mut().shield_ends = row_wires.into_iter().zip(form.shield_ends).collect();
                self.state_mut().tick_set = false;
                self.read_without_gland();
                self.open_dialog(Dialog::Form(dialog))
            }
        }
    }
}

/// New cable…'s list: New cable type… first (in sight), then the cable parts by their number and description,
/// naming shielded cables when their description, in whichever language it is written, does not say so.
fn new_cable_options(session: &ew_api::Session) -> Vec<(String, String)> {
    let shielded_word = strings::text(key!("form-cable-shielded"));
    let says_shielded = |words: &str| {
        let words = words.to_lowercase();
        (strings::shipped_texts("form-cable-shielded").iter()).any(|(_, w)| words.contains(&w.to_lowercase()))
    };
    std::iter::once(new_type_entry())
        .chain(session.layout_part_offers("cable").iter().map(|o| {
            let mut words = if o.description.is_empty() {
                o.name.clone()
            } else {
                format!("{} \u{b7} {}", o.name, o.description)
            };
            let has_shield = session
                .create_cable(o.part)
                .is_some_and(|cmd| cmd.conductors.iter().any(|c| c.shield));
            if has_shield && !says_shielded(&words) {
                words.push_str(" \u{b7} ");
                words.push_str(shielded_word);
            }
            (o.part.to_string(), words)
        }))
        .collect()
}

/// Part numbers of `offers` that can be chosen but do not fit (`ShieldFree`, `Thinner`, `NoSize`).
fn non_fitting_choosable(offers: &[ew_api::window::CableTypeOffer]) -> std::collections::BTreeSet<String> {
    use ew_api::window::CableFit;
    offers
        .iter()
        .filter(|o| matches!(o.fit, CableFit::ShieldFree | CableFit::Thinner | CableFit::NoSize))
        .map(|o| o.number.clone())
        .collect()
}

/// Cable…'s list of cable types from `offers`: no part (the size typed), New cable type… in sight at the top, the
/// choosable cable parts (`Fits`, `ShieldFree`, `Thinner`, `NoSize` in rule-3 order, noting what each is as a fact),
/// and then the skipped cable parts greyed with [`ew_api::window::CableShort::text`].
fn from_wires_options(offers: &[ew_api::window::CableTypeOffer]) -> Vec<(String, String)> {
    use ew_api::window::{CableFit, CableShort};
    let shielded_word = strings::text(key!("form-cable-shielded"));
    let thinner_word = strings::text(key!("form-cable-thinner"));
    let no_csa_word = strings::text(key!("form-cable-no-csa"));
    let shield_free_word = strings::render(&CableShort::ShieldFree.text());
    let mut out = vec![
        (
            String::new(),
            strings::text(key!("form-cable-no-part")).to_owned(),
        ),
        new_type_entry(),
    ];
    for offer in offers {
        let mut words = offer.words.clone();
        match &offer.fit {
            CableFit::ShieldFree => {
                words.push_str(" \u{b7} ");
                words.push_str(&shield_free_word);
            }
            CableFit::Thinner => {
                words.push_str(" \u{b7} ");
                words.push_str(thinner_word);
            }
            CableFit::NoSize => {
                words.push_str(" \u{b7} ");
                words.push_str(no_csa_word);
            }
            CableFit::Fits | CableFit::Skip(_) => {}
        }
        if offer.shielded {
            words.push_str(" \u{b7} ");
            words.push_str(shielded_word);
        }
        match &offer.fit {
            CableFit::Skip(reason) => {
                let why = strings::render(&reason.text());
                out.push((
                    format!("{SKIPPED_CABLE_PREFIX}{}", offer.number),
                    format!("{words} \u{2014} {why}"),
                ));
            }
            CableFit::Fits | CableFit::ShieldFree | CableFit::Thinner | CableFit::NoSize => {
                out.push((offer.number.clone(), words));
            }
        }
    }
    out
}

impl Area<State> {
    /// The three headings of Cable…'s list of cable types (doc 08 §7.2.1): "Fitting (n)" over those that `Fits`,
    /// "Can be chosen, but do not fit (n)" over the rest that can be chosen (`ShieldFree`, `Thinner`, `NoSize`), and
    /// "Cannot be chosen here (n)" over `Skip`.
    pub(in crate::shell) fn cable_option_heading(&self, form: &FormDialog, choice: &str) -> Option<String> {
        let options = &form.fields.iter().find(|f| f.name == "part")?.options;
        let other = &self.state().cable_other;
        let is_skip = |v: &str| v.starts_with(SKIPPED_CABLE_PREFIX);
        let is_other = |v: &str| other.contains(v);
        let is_fit = |v: &str| !v.is_empty() && v != NEW_CABLE_TYPE && !is_skip(v) && !is_other(v);
        let first_fit = options.iter().find(|(v, _)| is_fit(v)).map(|(v, _)| v.as_str());
        if first_fit == Some(choice) {
            let count = options.iter().filter(|(v, _)| is_fit(v)).count();
            return Some(strings::format(
                key!("form-cable-heading-fit"),
                &[&count.to_string()],
            ));
        }
        let first_other = options.iter().find(|(v, _)| is_other(v)).map(|(v, _)| v.as_str());
        if first_other == Some(choice) {
            let count = options.iter().filter(|(v, _)| is_other(v)).count();
            return Some(strings::format(
                key!("form-cable-heading-other"),
                &[&count.to_string()],
            ));
        }
        let first_skip = options.iter().find(|(v, _)| is_skip(v)).map(|(v, _)| v.as_str());
        if first_skip == Some(choice) {
            let count = options.iter().filter(|(v, _)| is_skip(v)).count();
            return Some(strings::format(
                key!("form-cable-heading-unfit"),
                &[&count.to_string()],
            ));
        }
        None
    }

    /// Back in the Cable form `form` after New cable type… saved the cable part `copy`: the form's list again,
    /// the new type in it and chosen (in Cable… from wires also as the type, its cores proposed again; if it cannot
    /// take these wires, kept greyed and refused with the same reason).
    pub(in crate::shell) fn cable_type_made(&mut self, mut form: FormDialog, copy: Option<Uuid>) {
        let Some(project) = &self.project else {
            return;
        };
        let offers = project.session.layout_part_offers("cable");
        let Some(made) = offers.into_iter().find(|o| Some(o.part) == copy) else {
            self.dialog = Some(Dialog::Form(form));
            return;
        };
        if form.action == CABLE_NEW {
            if let Some(f) = form.fields.iter_mut().find(|f| f.name == "part") {
                f.options = new_cable_options(&project.session);
            }
            self.read_without_gland();
            self.dialog = Some(Dialog::Form(form));
            self.set_form_field("part", &made.part.to_string());
            return;
        }
        let wires = self.cable_wires();
        let offers = project.session.cable_type_offers(&wires);
        let cable_other = non_fitting_choosable(&offers);
        let options = from_wires_options(&offers);
        let chosen = cable_part_choice(&options, &made.name);
        if let Some(f) = form.fields.iter_mut().find(|f| f.name == "part") {
            f.options = options;
        }
        self.state_mut().cable_other = cable_other;
        self.read_without_gland();
        self.dialog = Some(Dialog::Form(form));
        if chosen.is_empty() || chosen.starts_with(SKIPPED_CABLE_PREFIX) {
            self.set_form_field("type", &made.name);
        } else {
            self.set_form_field("part", &chosen);
        }
    }
}

/// The value of A new cable, the first entry of a bus line's Cable form's choice of cable.
const NEW_CABLE: &str = "<new cable>";

impl Area<State> {
    /// The selected connections that are bus lines, in the order of [`Self::selected_wires`].
    pub(in crate::shell) fn selected_bus_lines(&self) -> Vec<Uuid> {
        let Some(project) = &self.project else {
            return Vec::new();
        };
        self.selected_wires()
            .into_iter()
            .filter(|w| project.session.is_bus_line(*w))
            .collect()
    }

    /// Whether every selected connection is a bus line (Cable… then opens the bus line's form).
    fn only_bus_lines_selected(&self) -> bool {
        let wires = self.selected_wires();
        !wires.is_empty() && self.selected_bus_lines().len() == wires.len()
    }

    /// `bus.cable {part?, tag?, length?, plug_a?, termination_a?, plug_b?, termination_b?}` (Cable… on a selected bus
    /// line, doc 10 §2.7): the cable of the selected bus lines and, for one line, the plug at each end, in one form and
    /// one undo step. Without `part` the window opens the form: the cable's tag (the lines' cable's, else the tag a new
    /// cable would take), its part (the cable parts made for the line's bus first, the others saying they are not), its
    /// length in metres, and for one line the plug at each end with its termination. With `part` it applies: the lines'
    /// cable keeps its part; a typed tag of another cable links the lines to that cable; else a new cable of the part,
    /// a typed tag other than the proposal frozen. No bus line selected, a part, plug, length or tag the form does not
    /// take: refused in words.
    pub(crate) fn act_bus_cable(&mut self, p: &Map<String, Value>) -> Outcome {
        let lines = self.selected_bus_lines();
        if lines.is_empty() {
            return Outcome::refused(key!("reason-bus-no-lines"));
        }
        let project = or_return!(crate::shell::gated(&self.project));
        let form = project.session.bus_cable_form(&lines);
        if form.cables.is_empty() {
            return Outcome::refused(key!("reason-no-cable-part"));
        }
        let proposed = match form.cable {
            Some(_) => Some(form.tag.clone()),
            None => self.tag_example("cable", "W"),
        };
        let Some(part) = given(p, "part") else {
            return match self.mode {
                Mode::Headless => failed(key!("error-missing-param"), &["part"]),
                Mode::Gui if self.in_form_of(BUS_CABLE) => {
                    let message = self.missing_text("part");
                    self.form_failed(BUS_CABLE, message)
                }
                Mode::Gui => {
                    let dialog = self.bus_cable_dialog(&form, proposed);
                    self.open_dialog(Dialog::Form(dialog))
                }
            };
        };
        // As the form lists it, else by its maker and number.
        let part = match form.cables.iter().find(|o| o.is_named(&part)) {
            Some(listed) => listed.part,
            None => match project.session.cable_part_named(&part) {
                Ok(Some(named)) => named.part,
                Ok(None) => {
                    let message = strings::format(key!("error-no-cable-part"), &[&part]);
                    return self.form_failed(BUS_CABLE, message);
                }
                Err(several) => return self.form_failed(BUS_CABLE, cable_refused_text(&several)),
            },
        };
        // The cable: one of the project's bus cables chosen (a line that runs on), or a new one chosen; else the
        // lines' cable while its tag stands, else an existing one the typed tag names, else a new one.
        let typed = given(p, "tag");
        let named = typed.as_ref().and_then(|t| {
            project
                .session
                .cables()
                .into_iter()
                .find(|(_, tag, _)| tag == t)
                .map(|(id, _, _)| id)
        });
        let chosen = match p.get("cable").and_then(Value::as_str).map(str::trim) {
            None => None,
            Some("" | NEW_CABLE) => Some(None),
            Some(text) => match form.existing.iter().find(|(id, _)| id.to_string() == text) {
                Some((id, _)) => Some(Some(*id)),
                None => {
                    let message = strings::format(key!("error-no-cable"), &[text]);
                    return self.form_failed(BUS_CABLE, message);
                }
            },
        };
        let cable = match (chosen, &typed, form.cable) {
            (Some(Some(c)), _, _) => Some(c),
            // A new cable chosen is new even where its tag is the one the lines' cable gives up.
            (Some(None), _, _) => named.filter(|n| Some(*n) != form.cable),
            (None, None, Some(c)) => Some(c),
            (None, Some(t), Some(c)) if *t == form.tag => Some(c),
            _ => named,
        };
        // A new cable's tag is frozen only when typed other than the next tag the numbering gives.
        let example = self.tag_example_except("cable", "W", form.cable.filter(|_| form.left_unused));
        let frozen = match typed.filter(|t| cable.is_none() && Some(t) != example.as_ref()) {
            None => None,
            Some(tag) => match project.session.parse_field_input("device", "tag.frozen", &tag) {
                Ok(parsed) if !parsed.value.is_null() => Some(parsed.value),
                _ => {
                    let such_as = proposed.unwrap_or_else(|| "-W1".to_owned());
                    let message = strings::format(key!("error-strip-tag"), &[&tag, &such_as]);
                    return self.form_failed(BUS_CABLE, message);
                }
            },
        };
        let length = match given(p, "length") {
            None => None,
            Some(text) => {
                let comma = project.session.decimal_comma();
                if let Some(why) = ew_api::output::two_readings(&text, comma) {
                    let message = crate::shell::tools::rejected_words(&why);
                    return self.form_failed(BUS_CABLE, message);
                }
                let nm = project
                    .session
                    .parse_field_input("device", "cable.length", &text)
                    .ok()
                    .and_then(|parsed| parsed.value.get("manual").and_then(Value::as_i64));
                let Some(nm) = nm else {
                    let message = strings::format(key!("error-bus-cable-length"), &[&text]);
                    return self.form_failed(BUS_CABLE, message);
                };
                Some(nm)
            }
        };
        let mut plugs: Vec<ew_api::window::PlugChoice> = Vec::new();
        for (plug, termination) in [("plug_a", "termination_a"), ("plug_b", "termination_b")]
            .into_iter()
            .take(form.ends.len())
        {
            let on = or_return!(crate::shell::bulk::bool_text_param(p, termination, false));
            let chosen = match given(p, plug) {
                None => None,
                Some(text) => match form.plugs.iter().find(|o| o.is_named(&text)) {
                    Some(o) => Some(o.part),
                    None => {
                        let message = strings::format(key!("error-bus-plug"), &[&text, &form.bus]);
                        return self.form_failed(BUS_CABLE, message);
                    }
                },
            };
            plugs.push((chosen, on));
        }
        // The part goes with the command for a new cable and for the lines' own cable (another part there is the cable's
        // new part); a cable of the project chosen for the lines keeps its part.
        let new_part = (cable.is_none() || cable == form.cable).then_some(part);
        let Some(cmd) = project
            .session
            .bus_cable_apply(&lines, cable, new_part, frozen, length, &plugs)
        else {
            let message = strings::format(key!("error-no-cable-part"), &[&part.to_string()]);
            return self.form_failed(BUS_CABLE, message);
        };
        match self.commit_from_host(&cmd) {
            Outcome::Done => {}
            Outcome::Failed { message } => return self.form_failed(BUS_CABLE, message),
            other => return other,
        }
        let tag = self
            .project
            .as_ref()
            .and_then(|p| {
                let cable = p.session.bus_cable_form(&lines).cable?;
                p.session.device_tag(cable)
            })
            .unwrap_or_default();
        let count = strings::format_count(crate::count_key!("bus-cable-lines-count"), lines.len());
        self.notify(strings::format(key!("toast-bus-cable"), &[&tag, &count]), true);
        if self.in_form_of(BUS_CABLE) {
            self.dialog = None;
        }
        Outcome::Done
    }

    /// Back in the bus line's Cable form `form` after New bus cable… or New plug… saved the part `copy`: the
    /// form's lists again with the new part, chosen in its field `field`; every other field keeps what it held.
    pub(in crate::shell) fn bus_part_made(
        &mut self,
        form: FormDialog,
        copy: Option<Uuid>,
        field: &'static str,
    ) {
        let lines = self.selected_bus_lines();
        let Some(project) = &self.project else {
            return;
        };
        let now = project.session.bus_cable_form(&lines);
        let offers = if field == "part" { &now.cables } else { &now.plugs };
        let made = (offers.iter())
            .find(|o| Some(o.part) == copy)
            .map(|o| o.part.to_string());
        let mut fresh = self.bus_cable_dialog(&now, None);
        for f in &mut fresh.fields {
            if let Some(old) = form.fields.iter().find(|o| o.name == f.name) {
                f.value.clone_from(&old.value);
            }
        }
        self.dialog = Some(Dialog::Form(fresh));
        if let Some(value) = made {
            // A new cable type makes a new cable for the line, under the next tag.
            if field == "part" {
                self.set_form_field("cable", NEW_CABLE);
            }
            self.set_form_field(field, &value);
        }
    }

    /// After the bus line's Cable form's choice of cable changed: the tag field shows the chosen cable's tag, or
    /// the next tag a new cable takes.
    pub(in crate::shell) fn bus_cable_chosen(&mut self, value: &str) {
        let tag = match value.parse::<Uuid>() {
            Ok(c) => self.project.as_ref().and_then(|p| p.session.device_tag(c)),
            Err(_) => {
                let replaced = self.replaced_bus_cable();
                self.tag_example_except("cable", "W", replaced)
            }
        };
        if let Some(Dialog::Form(form)) = &mut self.dialog
            && let Some(f) = form.fields.iter_mut().find(|f| f.name == "tag")
        {
            f.value = tag.unwrap_or_default();
        }
    }

    /// The selected lines' cable when a new cable for them leaves it unused, which the step then removes
    /// (`BusCableForm::left_unused`): its tag is free for the new one.
    fn replaced_bus_cable(&self) -> Option<Uuid> {
        let form = self
            .project
            .as_ref()?
            .session
            .bus_cable_form(&self.selected_bus_lines());
        form.cable.filter(|_| form.left_unused)
    }

    /// The form of [`Self::act_bus_cable`] for `form`, the tag `proposed` for a new cable.
    fn bus_cable_dialog(&self, form: &ew_api::window::BusCableForm, proposed: Option<String>) -> FormDialog {
        let field =
            |name: &'static str, label_key, options: Vec<(String, String)>, value: String| FormField {
                label: None,
                name: name.into(),
                label_key,
                choices: &crate::shell::choices::NONE,
                options,
                value,
            };
        let cables = form
            .cables
            .iter()
            .map(|o| {
                let words = if o.made_for || form.bus.is_empty() {
                    o.words.clone()
                } else {
                    strings::format(key!("form-bus-cable-not-for"), &[&o.words, &form.bus])
                };
                (o.part.to_string(), words)
            })
            .chain([(
                NEW_BUS_PART.to_owned(),
                strings::text(key!("form-bus-cable-new-part")).to_owned(),
            )])
            .collect();
        // A new cable, or one of the project's bus cables the line runs on in.
        let which = std::iter::once((
            NEW_CABLE.to_owned(),
            strings::text(key!("form-bus-cable-new")).to_owned(),
        ))
        .chain(form.existing.iter().map(|(id, w)| (id.to_string(), w.clone())))
        .collect();
        let mut fields = vec![
            field(
                "cable",
                key!("form-cable"),
                which,
                form.cable.map_or_else(|| NEW_CABLE.to_owned(), |c| c.to_string()),
            ),
            // The rows of a wiring page's Cable form, in its order: the cable type, the tag, the length.
            field(
                "part",
                key!("form-cable-kind"),
                cables,
                form.part.map(|u| u.to_string()).unwrap_or_default(),
            ),
            field("tag", key!("form-tag"), Vec::new(), proposed.unwrap_or_default()),
            field(
                "length",
                key!("form-bus-cable-length"),
                Vec::new(),
                form.length.clone(),
            ),
        ];
        let ends = [
            (
                "plug_a",
                "termination_a",
                key!("form-bus-plug-a"),
                key!("form-bus-termination-a"),
            ),
            (
                "plug_b",
                "termination_b",
                key!("form-bus-plug-b"),
                key!("form-bus-termination-b"),
            ),
        ];
        for ((plug, termination, plug_key, termination_key), end) in ends.into_iter().zip(&form.ends) {
            // Every choice names its end, which the label cannot (it is a text of the form).
            let options = std::iter::once((
                String::new(),
                strings::format(key!("form-bus-plug-none"), &[&end.words]),
            ))
            .chain(
                form.plugs
                    .iter()
                    .map(|o| (o.part.to_string(), format!("{}: {}", end.words, o.words))),
            )
            .chain([(
                NEW_BUS_PART.to_owned(),
                strings::format(key!("form-bus-plug-new"), &[&end.words]),
            )])
            .collect();
            let value = end.plug.map(|u| u.to_string()).unwrap_or_default();
            fields.push(field(plug, plug_key, options, value));
            fields.push(FormField {
                label: None,
                name: termination.into(),
                label_key: termination_key,
                choices: &crate::shell::choices::BOOL,
                options: Vec::new(),
                value: (end.termination == Some(true)).to_string(),
            });
        }
        FormDialog {
            action: BUS_CABLE,
            title_key: key!("bar-cable"),
            ok_key: key!("dialog-apply"),
            fields,
            error: None,
            table: None,
        }
    }

    /// The cable device UUID of the current canvas selection (a selected core/bus wire carrying a cable), if all
    /// selected connections belong to the same cable.
    pub(crate) fn selected_cable(&self) -> Option<Uuid> {
        let project = self.project.as_ref()?;
        let c = self.canvas()?;
        let kinds = selection_kinds(&self.tools.selection, &c.page().tables);
        let mut cable: Option<Uuid> = None;
        for (e, k) in kinds {
            if k != EntityKind::Connection {
                return None;
            }
            let found = project.session.connection_cable(e.0)?;
            match cable {
                None => cable = Some(found),
                Some(prev) if prev == found => {}
                Some(_) => return None,
            }
        }
        cable
    }

    /// `cable.delete {cable?}`: removes a cable designation from its wires without deleting the wires.
    pub(crate) fn act_cable_delete(&mut self, p: &Map<String, Value>) -> Outcome {
        let project = or_return!(crate::shell::gated(&self.project));
        let cable = match crate::shell::string_param(p, "cable") {
            Err(e) => return e,
            Ok(Some(s)) => match s.parse::<Uuid>() {
                Ok(id) => id,
                Err(_) => return failed(key!("error-bad-param"), &["cable"]),
            },
            Ok(None) => match self.selected_cable() {
                Some(id) => id,
                None => return Outcome::refused(key!("reason-no-cable-selected")),
            },
        };
        let label = project
            .session
            .cables()
            .into_iter()
            .find(|c| c.0 == cable)
            .map(|c| c.1)
            .unwrap_or_else(|| cable.to_string());
        let cmd = DeleteCable {
            cable: Id::from_uuid(cable),
        };
        let out = self.commit_from_host(&cmd);
        if out == Outcome::Done {
            self.notify(strings::format(key!("toast-cable-deleted"), &[&label]), true);
        }
        out
    }
}
