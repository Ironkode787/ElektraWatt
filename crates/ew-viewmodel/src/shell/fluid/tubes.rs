// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The tube workshop in the window (doc 11 §2.4, §7): the Tube tool's card and its choices (`tool.fluid_line`), Fluid
//! settings… (`fluid.settings`), the list of a tube table's Fitting cell and Propose fittings…
//! (`fluid.propose_fittings`, its preview a dialog of this area's).

use ew_api::FluidRefusal;
use ew_api::commands::SetProjectSettings;
use ew_api::output::{NavKind, Uuid};
use ew_api::plugs::PortSize;
use ew_api::tubes::{FittingOffer, NotProposed, TubeOffer};
use serde_json::{Map, Value, json};

use super::State;
use super::dialogs::{FluidDialog, ProposeCard, ProposeOffer, ProposeRow};
use crate::key;
use crate::shell::creation::FLUID_SETTINGS;
use crate::shell::forms::{FormRow, FormTable, given_text, text_param};
use crate::shell::whole::Area;
use crate::shell::{Dialog, Mode, Outcome, failed};
use crate::strings;
use crate::tools::{TubeChoice, WireKind, WireTool};

/// The value of Fluid settings…' Default tube that keeps a default of a size without a part ("6/4 mm PU, no part").
const KEEP: &str = "keep";

/// What the Tube tool's card shows (doc 11 §7): its Line kind and its Tube, with the list of tubes (§2.4 rule 2).
#[derive(Clone, PartialEq, Debug)]
pub struct TubeCard {
    /// The line kinds as `(word, words)`, in schema order.
    pub line_kinds: Vec<(&'static str, String)>,
    /// The line kind chosen.
    pub line_kind: &'static str,
    /// The Tube field's words: "6/4 mm PU · EW-GEN-TUB-6", "Default · 6/4 mm PU", "No size".
    pub tube: String,
    /// The value of the tube chosen: `default`, `none` or a part's copy ID.
    pub chosen: String,
    /// The list's Default entry, where the project or a medium names a default tube.
    pub default: Option<String>,
    /// The tube parts the project holds (In this project).
    pub held: Vec<TubeEntry>,
    /// My parts' and the installed libraries' tube parts the project does not hold (Libraries).
    pub libraries: Vec<TubeEntry>,
    /// Whether the list opens by itself under its line, with Make this the project's default (rule 3).
    pub first: bool,
}

/// One tube part of the Tube tool's list.
#[derive(Clone, PartialEq, Debug)]
pub struct TubeEntry {
    /// Its copy ID: the value of `tool.fluid_line`'s `tube`, so that another maker's tube of its number is not taken.
    pub part: String,
    /// Its part number.
    pub number: String,
    /// Its size, material and number ("4/2.5 mm PU · EW-GEN-TUB-4").
    pub words: String,
    /// The name of the library it comes from ("Generic", "My parts"); empty where no installed library names it.
    pub library: String,
}

impl Area<State> {
    /// A tube's diameter `nm` in millimetres with the project's decimal separator (`2.5`, `2,5`).
    fn tube_mm(&self, nm: i64) -> String {
        strings::mm(
            i128::from(nm),
            strings::LengthOf::project(self.project.as_ref().map(|p| &p.session)),
        )
    }

    /// The notes of the table `kind` in the window's language (doc 11 §5.7, §8.4 rule 22): the first under its grid,
    /// every one in its tooltip; none without a project.
    pub fn table_notes(&self, kind: NavKind) -> Vec<String> {
        self.project_session()
            .map(|s| s.table_notes(kind).iter().map(strings::render).collect())
            .unwrap_or_default()
    }

    /// A tube's size and material in words ("6/4 mm PU"); `None` without either.
    fn tube_size(&self, od: Option<i64>, id: Option<i64>, material: Option<&str>) -> Option<String> {
        let size = match (od, id) {
            (Some(od), Some(id)) => Some(format!("{}/{} mm", self.tube_mm(od), self.tube_mm(id))),
            (Some(od), None) => Some(format!("{} mm", self.tube_mm(od))),
            _ => None,
        };
        match (size, material) {
            (Some(s), Some(m)) => Some(format!("{s} {m}")),
            (s, m) => s.or_else(|| m.map(str::to_owned)),
        }
    }

    /// A tube part's words in the list: its size and material, then its number.
    pub(super) fn offer_words(&self, o: &TubeOffer) -> String {
        match self.tube_size(o.od, o.id, o.material) {
            Some(size) => format!("{size} \u{b7} {}", o.number),
            None => o.number.clone(),
        }
    }

    /// The tube parts the Tube tool offers, kept for (session, revision): its card reads them every frame.
    pub(super) fn tube_offers(&self) -> Vec<TubeOffer> {
        let Some(session) = self.project_session() else {
            return Vec::new();
        };
        let key = (self.project_epoch().unwrap_or(0), self.revision().unwrap_or(0));
        if let Some((k, offers)) = self.tools.tube_offers.borrow().as_ref()
            && *k == key
        {
            return offers.clone();
        }
        let offers = session.tube_offers();
        *self.tools.tube_offers.borrow_mut() = Some((key, offers.clone()));
        offers
    }

    /// Whether the project or a medium names a default tube, a size or a part.
    fn default_named(&self) -> bool {
        self.project_session()
            .is_some_and(|s| s.default_tube().is_some() || s.medium_names_tube())
    }

    /// The tube the Tube tool draws with (doc 11 §2.4 rule 1): the choice made in this window while it still stands (a
    /// part still offered, Default while a default tube is named), else Default where one is named, else no size.
    fn tube_choice(&self, offers: &[TubeOffer]) -> TubeChoice {
        let named = self.default_named();
        match self.tools.tube {
            Some(TubeChoice::Part(p)) if offers.iter().any(|o| o.part == p) => TubeChoice::Part(p),
            Some(TubeChoice::NoSize) => TubeChoice::NoSize,
            _ if named => TubeChoice::Default,
            _ => TubeChoice::NoSize,
        }
    }

    /// The Default entry's words: the size the project's default tube gives ("Default · 6/4 mm PU"), or that a medium
    /// gives it; `None` where neither names one.
    pub(super) fn default_words(&self) -> Option<ew_api::Text> {
        let session = self.project_session()?;
        match session.default_tube() {
            Some(d) => {
                let size = self
                    .tube_size(d.od, d.id, d.material)
                    .or(d.number)
                    .unwrap_or_default();
                Some(strings::keyed(key!("tube-default"), vec![size.into()]))
            }
            None => session
                .medium_names_tube()
                .then(|| key!("tube-default-medium").into()),
        }
    }

    /// The Tube tool's card while the Tube tool runs (the Wire tool on a fluid page); `None` otherwise.
    pub fn tube_card(&self) -> Option<TubeCard> {
        if self.tools.tool.name() != "wire" || self.wire_kind() != Ok(Some(WireKind::Fluid)) {
            return None;
        }
        self.project_session()?;
        let offers = self.tube_offers();
        let default = self.default_words().as_ref().map(strings::render);
        let (tube, chosen) = match self.tube_choice(&offers) {
            TubeChoice::Part(p) => {
                let o = offers.iter().find(|o| o.part == p)?;
                (self.offer_words(o), o.part.to_string())
            }
            TubeChoice::Default => (default.clone().unwrap_or_default(), "default".to_owned()),
            TubeChoice::NoSize => (strings::text(key!("tube-no-size")).to_owned(), "none".to_owned()),
        };
        let entry = |o: &TubeOffer| TubeEntry {
            part: o.part.to_string(),
            number: o.number.clone(),
            words: self.offer_words(o),
            library: o.library.as_ref().map(strings::render).unwrap_or_default(),
        };
        Some(TubeCard {
            line_kinds: strings::LINE_KINDS
                .iter()
                .map(|w| (*w, strings::field_choice_text("connection", "line_kind", w)))
                .collect(),
            line_kind: self.tools.tube_kind.unwrap_or("working"),
            tube,
            chosen,
            default,
            held: offers.iter().filter(|o| o.held).map(entry).collect(),
            libraries: offers.iter().filter(|o| !o.held).map(entry).collect(),
            first: self.tools.tube.is_none() && !self.default_named(),
        })
    }

    /// `tool.fluid_line {line_kind?, tube?, make_default?}` (Fluid ▸ Tube, and the Tube tool's card, doc 11 §7): the
    /// Wire tool drawing fluid lines of the line kind and the tube chosen last in this window. `line_kind` is a word of
    /// `strings::LINE_KINDS`; `tube` a tube part's copy ID (as its list and Use it now name it, so that another maker's
    /// tube of the same number is never taken), else its number, `default` or `none`; with `make_default` a part picked is
    /// also the project's default tube (`project.settings.set` of `fluid`, one undo step, rule 3) and the tool draws
    /// with Default. A choice made while the tool runs holds from the next tube on.
    pub(crate) fn act_tool_fluid_line(&mut self, p: &Map<String, Value>) -> Outcome {
        if self.wire_kind() != Ok(Some(WireKind::Fluid)) {
            return Outcome::refused(key!("reason-not-fluid-page"));
        }
        let (kind, tube) = match (text_param(p, "line_kind"), text_param(p, "tube")) {
            (Ok(k), Ok(t)) => (k, t),
            (Err(e), _) | (_, Err(e)) => return e,
        };
        if !kind.is_empty() {
            let Some((word, _)) = strings::line_kind_named(&kind) else {
                return failed(key!("error-bad-param"), &["line_kind"]);
            };
            self.tools.tube_kind = Some(word);
        }
        let offers = self.tube_offers();
        match tube.as_str() {
            "" => {}
            "default" => self.tools.tube = Some(TubeChoice::Default),
            "none" => self.tools.tube = Some(TubeChoice::NoSize),
            named => {
                let by_id = offers.iter().find(|o| o.part.to_string() == named);
                let Some(offer) =
                    by_id.or_else(|| offers.iter().find(|o| o.number.eq_ignore_ascii_case(named)))
                else {
                    return failed(key!("error-bad-param"), &["tube"]);
                };
                if p.get("make_default").and_then(Value::as_bool) == Some(true) {
                    let out = self.make_default_tube(offer);
                    if out != Outcome::Done {
                        return out;
                    }
                    self.tools.tube = Some(TubeChoice::Default);
                } else {
                    self.tools.tube = Some(TubeChoice::Part(offer.part));
                }
            }
        }
        let Some((_, line_kind)) = strings::line_kind_named(self.tools.tube_kind.unwrap_or("working")) else {
            return failed(key!("error-bad-param"), &["line_kind"]);
        };
        // The offers again: a part made the default is the project's now, and embeds nothing more.
        let offers = self.tube_offers();
        let tube = match self.tube_choice(&offers) {
            TubeChoice::Part(part) => offers
                .iter()
                .find(|o| o.part == part)
                .map(|o| (o.part, o.copies.clone())),
            TubeChoice::Default | TubeChoice::NoSize => None,
        };
        // The running Tube tool takes the choice; any other tool gives way to it.
        if self.tools.tool.name() == "wire"
            && let Some(t) = self
                .tools
                .tool
                .as_any_mut()
                .and_then(|a| a.downcast_mut::<WireTool>())
        {
            t.set_fluid(line_kind, tube);
            return Outcome::Done;
        }
        self.activate_tool(Box::new(
            WireTool::new()
                .with_kind(Some(WireKind::Fluid))
                .with_line_kind(line_kind)
                .with_tube(tube),
        ));
        Outcome::Done
    }

    /// The tube part `offer` made the project's default tube: one `project.settings.set` of `fluid` (its other values
    /// kept), the library part embedded in the same step, and the toast that says so (doc 11 §2.4 rule 3).
    fn make_default_tube(&mut self, offer: &TubeOffer) -> Outcome {
        let mut fluid = self
            .settings_member("fluid")
            .as_object()
            .cloned()
            .unwrap_or_default();
        fluid.insert(
            "default_tube".into(),
            json!({ "part": { "copy": offer.part.to_string() } }),
        );
        let out = self.host_create(&SetProjectSettings {
            member: "fluid".to_owned(),
            value: Value::Object(fluid),
            copies: offer.copies.clone(),
        });
        if out == Outcome::Done {
            let size = self
                .tube_size(offer.od, offer.id, offer.material)
                .unwrap_or_default();
            self.notify(
                strings::format(key!("toast-tube-default-made"), &[&offer.number, &size]),
                true,
            );
        }
        out
    }

    /// The list of a tube table's Fitting cell being edited (doc 11 §7): the fitting parts that fit its end, in the
    /// order of §5.4, each as `(number, words)`, then None (`""`); empty for every other cell.
    pub fn fitting_cell_offers(&self) -> Vec<(String, String)> {
        let Some(nav) = self.generic(NavKind::Tubes) else {
            return Vec::new();
        };
        let Some(edit) = nav.table_mode().and_then(|m| m.edit()) else {
            return Vec::new();
        };
        let end = match edit.column.as_str() {
            "fitting_a" => 0,
            "fitting_b" => 1,
            _ => return Vec::new(),
        };
        let (Some(session), Some((_, node))) = (self.project_session(), nav.node_of(&edit.row)) else {
            return Vec::new();
        };
        let Some(tube) = node.records.first() else {
            return Vec::new();
        };
        session
            .tube_end_offers(*tube, end)
            .iter()
            .map(|o| (o.number.clone(), self.fitting_words(o)))
            .chain([(String::new(), strings::choice_text("none"))])
            .collect()
    }

    /// Tube sizes in words: "6, 6, 4 mm".
    fn tube_sizes(&self, ods: &[i64]) -> String {
        let sizes: Vec<String> = ods.iter().map(|od| self.tube_mm(*od)).collect();
        format!("{} mm", sizes.join(", "))
    }

    /// A fitting part's words in a list: "EW-GEN-FIT-6 · straight · G1/8 for 6 mm", its thread as "internal G1/8" where
    /// it is; one for several tubes by their sizes, "EW-GEN-FIT-T-6 · for 6, 6, 6 mm".
    fn fitting_words(&self, o: &FittingOffer) -> String {
        if o.ods.len() > 1 {
            return strings::format(key!("fitting-offer-tee"), &[&o.number, &self.tube_sizes(&o.ods)]);
        }
        let thread = if o.internal {
            strings::format(key!("fitting-internal"), &[&o.thread])
        } else {
            o.thread.clone()
        };
        let od = o.ods.first().copied().unwrap_or_default();
        let form = strings::text(if o.elbow {
            key!("fitting-form-elbow")
        } else {
            key!("fitting-form-straight")
        });
        strings::format(
            key!("fitting-offer"),
            &[&o.number, form, &thread, &self.tube_mm(od)],
        )
    }

    /// `fluid.propose_fittings {group?, part?, apply?}` (the tube table's Propose fittings…, doc 11 §2.4 rule 8): without
    /// parameters its preview of the tubes marked in the tube table, else of every tube and every closed port without a
    /// plug part (§8.4 rule 9); `group` (1-based, a row of the preview) with `part` (a part number of the row's, empty
    /// for none) changes the part of a row; `apply` sets every fitting and plug of the preview (without one open, of
    /// the proposal as it stands), one undo step, and its toast counts them.
    pub(crate) fn act_fluid_propose_fittings(&mut self, p: &Map<String, Value>) -> Outcome {
        let open = match &self.dialog {
            Some(Dialog::Fluid(FluidDialog::ProposeFittings(card))) => Some(card.clone()),
            _ => None,
        };
        if p.get("apply").and_then(Value::as_bool) == Some(true) {
            let card = match open {
                Some(card) => *card,
                None => match self.propose_card() {
                    Ok(card) => card,
                    Err(out) => return out,
                },
            };
            let Some(command) = card.proposal.command(&card.chosen) else {
                return Outcome::refused(key!("reason-propose-nothing"));
            };
            let (set, plugs) = (
                card.proposal.ends_set(&card.chosen),
                card.proposal.plugs_set(&card.chosen),
            );
            let out = self.host_create(&command);
            if out == Outcome::Done {
                self.dialog = None;
                let said: Vec<String> = [
                    (set, crate::count_key!("toast-fittings-set")),
                    (plugs, crate::count_key!("toast-plugs-set")),
                ]
                .into_iter()
                .filter(|(n, _)| *n > 0)
                .map(|(n, key)| strings::format_count(key, n))
                .collect();
                self.notify(said.join(" "), true);
            }
            return out;
        }
        if let Some(group) = p.get("group") {
            let Some(mut card) = open else {
                return Outcome::refused(key!("reason-propose-closed"));
            };
            let Some(i) = group
                .as_u64()
                .and_then(|g| usize::try_from(g).ok()?.checked_sub(1))
            else {
                return failed(key!("error-bad-param"), &["group"]);
            };
            let part = match text_param(p, "part") {
                Ok(t) => t,
                Err(e) => return e,
            };
            let Some(row) = card.rows.get(i) else {
                return failed(key!("error-bad-param"), &["group"]);
            };
            let choice = if part.is_empty() {
                None
            } else {
                match row
                    .offers
                    .iter()
                    .position(|o| o.number.eq_ignore_ascii_case(&part))
                {
                    Some(at) => Some(at),
                    None => return failed(key!("error-bad-param"), &["part"]),
                }
            };
            card.chosen[i] = choice;
            self.dialog = Some(Dialog::Fluid(FluidDialog::ProposeFittings(card)));
            return Outcome::Done;
        }
        match self.propose_card() {
            Ok(card) => self.open_dialog(Dialog::Fluid(FluidDialog::ProposeFittings(Box::new(card)))),
            Err(out) => out,
        }
    }

    /// Propose fittings…' preview of the tubes marked in the tube table, else of every tube and every closed port
    /// without a plug part: each group with the part that wins, the sentences, the rows in words and the ends not
    /// proposed. One marked row is no choice of tubes: a click to read or edit a cell marks its row.
    fn propose_card(&self) -> Result<ProposeCard, Outcome> {
        let session = &crate::shell::gated(&self.project)?.session;
        let mut marked: Vec<Uuid> = self
            .generic(NavKind::Tubes)
            .and_then(|n| {
                let table = n.table()?;
                Some(
                    table
                        .nodes
                        .iter()
                        .filter(|node| n.marked().contains(&node.key))
                        .filter_map(|node| node.records.first().copied())
                        .collect(),
                )
            })
            .unwrap_or_default();
        if marked.len() < 2 {
            marked.clear();
        }
        let proposal = session.propose_fittings(&marked);
        let ends: usize = proposal.groups.iter().map(|g| g.ends.len()).sum();
        let tees: usize = proposal.tees.iter().map(|g| g.tees.len()).sum();
        let external = |g: &ew_api::tubes::FittingGroup| {
            if g.external {
                strings::format(key!("propose-fittings-external"), &[&g.thread])
            } else {
                g.thread.clone()
            }
        };
        let ports: usize = proposal.plugs.iter().map(|g| g.ports.len()).sum();
        let mut not_proposed = not_proposed(&proposal.listed);
        if !proposal.unsized_tubes.is_empty() {
            let names: Vec<String> = proposal.unsized_tubes.iter().map(strings::render).collect();
            not_proposed.push(strings::format_counted(
                crate::count_key!("propose-fittings-tee-no-size"),
                names.len(),
                &[&crate::preview::shortened(&names, NOT_PROPOSED_SHOWN)],
            ));
        }
        if !proposal.unsized_plugs.is_empty() {
            not_proposed.push(strings::format_counted(
                crate::count_key!("propose-fittings-plug-no-size"),
                proposal.unsized_plugs.len(),
                &[&crate::preview::shortened(
                    &proposal.unsized_plugs,
                    NOT_PROPOSED_SHOWN,
                )],
            ));
        }
        let mut said: Vec<String> = Vec::new();
        if ends > 0 {
            let groups: Vec<String> = (proposal.groups.iter())
                .map(|g| {
                    strings::format(
                        key!("propose-fittings-group"),
                        &[&g.ends.len().to_string(), &external(g), &self.tube_mm(g.od)],
                    )
                })
                .collect();
            said.push(strings::format_counted(
                crate::count_key!("propose-fittings-sentence"),
                ends,
                &[&groups.join(", ")],
            ));
        }
        if tees > 0 {
            let groups: Vec<String> = (proposal.tees.iter())
                .map(|g| format!("{} × {}", g.tees.len(), self.tube_sizes(&g.ods)))
                .collect();
            said.push(strings::format_counted(
                crate::count_key!("propose-fittings-tees"),
                tees,
                &[&groups.join(", ")],
            ));
        }
        if ports > 0 {
            let groups: Vec<String> = (proposal.plugs.iter())
                .map(|g| {
                    let n = g.ports.len().to_string();
                    match &g.size {
                        PortSize::Thread(t) => {
                            strings::format(key!("propose-fittings-plug-thread"), &[&n, t])
                        }
                        PortSize::PushIn(od) => {
                            strings::format(key!("propose-fittings-plug-push-in"), &[&n, &self.tube_mm(od.0)])
                        }
                        other => strings::format(
                            key!("propose-fittings-plug-other"),
                            &[&n, &strings::render(&other.words())],
                        ),
                    }
                })
                .collect();
            said.push(strings::format_counted(
                crate::count_key!("propose-fittings-plugs"),
                ports,
                &[&groups.join(", ")],
            ));
        }
        if said.is_empty() {
            let none = if not_proposed.is_empty() {
                key!("propose-fittings-none")
            } else {
                key!("propose-fittings-none-open")
            };
            said.push(strings::text(none).to_owned());
        }
        if !marked.is_empty() {
            said.push(strings::format(
                key!("propose-fittings-marked"),
                &[&marked.len().to_string()],
            ));
        }
        let library = |l: &Option<ew_api::Text>| l.as_ref().map(strings::render).unwrap_or_default();
        let fittings = proposal.groups.iter().map(|g| ProposeRow {
            port: external(g),
            tube: format!("{} mm", self.tube_mm(g.od)),
            ends: g.ends.len(),
            plug: false,
            offers: (g.offers.iter())
                .map(|o| ProposeOffer {
                    words: self.fitting_words(o),
                    library: library(&o.library),
                    number: o.number.clone(),
                })
                .collect(),
        });
        let tees = proposal.tees.iter().map(|g| ProposeRow {
            port: strings::text(key!("propose-fittings-tee")).to_owned(),
            tube: self.tube_sizes(&g.ods),
            ends: g.tees.len(),
            plug: false,
            offers: (g.offers.iter())
                .map(|o| ProposeOffer {
                    words: self.fitting_words(o),
                    library: library(&o.library),
                    number: o.number.clone(),
                })
                .collect(),
        });
        let plugs = proposal.plugs.iter().map(|g| ProposeRow {
            port: match &g.size {
                PortSize::Thread(t) => t.clone(),
                PortSize::PushIn(od) => {
                    strings::format(key!("propose-fittings-push-in"), &[&self.tube_mm(od.0)])
                }
                other => strings::render(&other.words()),
            },
            tube: strings::text(key!("propose-fittings-plug")).to_owned(),
            ends: g.ports.len(),
            plug: true,
            offers: (g.offers.iter())
                .map(|o| ProposeOffer {
                    words: o.number.clone(),
                    library: library(&o.library),
                    number: o.number.clone(),
                })
                .collect(),
        });
        let rows: Vec<ProposeRow> = fittings.chain(tees).chain(plugs).collect();
        Ok(ProposeCard {
            chosen: rows.iter().map(|r| (!r.offers.is_empty()).then_some(0)).collect(),
            proposal,
            sentence: said.join(" "),
            rows,
            not_proposed,
        })
    }

    /// `fluid.settings {tube?, line_tags?, cut_allowance?, leakage?, load_warning?, estimates?}` (Project ▸ and Fluid ▸
    /// Fluid settings…, doc 11 §7): one `project.settings.set` of `fluid`, its other values kept. `tube` is a tube
    /// part's copy ID (as the form's list names it, so that another maker's tube of the same number is never taken),
    /// else its number (a library's embedded in the same step), `none`, or `keep` for a default of a size without a part;
    /// `line_tags` `none` or `page_counter` (the tubes drawn already numbered in the same step); `cut_allowance`
    /// millimetres; `leakage` and `load_warning` per cent, empty for the program's 10 and 70 (§5.7); `estimates` the
    /// rows of its table (`{"name": <from location>, "values": {<To location>: <location or same>, <Length mm>:
    /// <millimetres>}}`, a location by its ID or its code). A value left out keeps the stored one; while the form is
    /// open an empty Cut allowance per end is refused. Without parameters the window opens the form with the project's
    /// values. The toast says what changed: the default tube, the tubes numbered, the estimates, the two shares.
    pub(crate) fn act_fluid_settings(&mut self, p: &Map<String, Value>) -> Outcome {
        let open = self.in_form_of(FLUID_SETTINGS.action);
        if p.is_empty() && !open {
            return self.open_fluid_settings();
        }
        let action = FLUID_SETTINGS.action;
        let current = self.settings_member("fluid");
        let mut fluid = current.as_object().cloned().unwrap_or_default();
        let mut copies = Vec::new();
        let mut said = Vec::new();
        // The default tube.
        let offers = self.tube_offers();
        match given_text(p, "tube") {
            Err(e) => return e,
            Ok(None) => {}
            Ok(Some(t)) if t == KEEP => {}
            Ok(Some(t)) if t.is_empty() || t == "none" => {
                if fluid.remove("default_tube").is_some() {
                    said.push(strings::text(key!("toast-fluid-settings-no-size")).to_owned());
                }
            }
            Ok(Some(named)) => {
                let by_id = offers.iter().find(|o| o.part.to_string() == named);
                let Some(offer) =
                    by_id.or_else(|| offers.iter().find(|o| o.number.eq_ignore_ascii_case(&named)))
                else {
                    return failed(key!("error-bad-param"), &["tube"]);
                };
                let tube = json!({ "part": { "copy": offer.part.to_string() } });
                if fluid.get("default_tube") != Some(&tube) {
                    let size = self.tube_size(offer.od, offer.id, offer.material);
                    let words = size.unwrap_or_else(|| offer.number.clone());
                    said.push(strings::format(key!("toast-fluid-settings"), &[&words]));
                    copies.clone_from(&offer.copies);
                    fluid.insert("default_tube".into(), tube);
                }
            }
        }
        // Numbering: absent reads as none, so a project made before keeps it absent.
        match given_text(p, "line_tags") {
            Err(e) => return e,
            Ok(None) => {}
            Ok(Some(w)) if w == "none" => {
                if fluid.contains_key("line_tags") {
                    fluid.insert("line_tags".into(), json!("none"));
                }
            }
            Ok(Some(w)) if w == "page_counter" => {
                fluid.insert("line_tags".into(), json!("page_counter"));
            }
            Ok(Some(_)) => return failed(key!("error-bad-param"), &["line_tags"]),
        }
        // The cut allowance: an empty field of the open form is no length.
        let cut = match given_text(p, "cut_allowance") {
            Err(e) => return e,
            Ok(None) if open => Some(String::new()),
            Ok(c) => c,
        };
        if let Some(text) = cut {
            let comma = strings::LengthOf::project(self.project_session()).comma();
            match ew_api::output::read_mm(&text, Some(comma)) {
                Err(ew_api::output::TypedRefusal::TwoWays(why)) => {
                    return self.form_failed(action, crate::shell::tools::rejected_words(&why));
                }
                Ok(0) => {
                    fluid.remove("cut_allowance");
                }
                Ok(nm) if nm > 0 => {
                    fluid.insert("cut_allowance".into(), json!(nm));
                }
                _ => return self.form_failed(action, strings::render(&FluidRefusal::CutAllowance.text())),
            }
        }
        // The leakage allowance and the load share warned above (doc 11 §5.7 rule 14): per cent, "%" after the number
        // allowed; an empty field gives the program's value back. A share outside its range is refused here in the
        // command's words, as the cut allowance is (the command's own refusal would name the field by its key).
        for (name, refusal) in [
            ("leakage", FluidRefusal::Leakage),
            ("load_warning", FluidRefusal::LoadWarning),
        ] {
            let text = match given_text(p, name) {
                Err(e) => return e,
                Ok(None) if open => Some(String::new()),
                Ok(t) => t,
            };
            let Some(text) = text else {
                continue;
            };
            let raw = text.trim();
            let body = raw.strip_suffix('%').unwrap_or(raw).trim();
            if body.is_empty() {
                fluid.remove(name);
                continue;
            }
            let Ok(share) = ew_units::Dec3::parse_lenient(body) else {
                return self.form_failed(action, strings::render(&refusal.text()));
            };
            let comma = strings::LengthOf::project(self.project_session()).comma();
            if let Some(why) = ew_api::output::two_readings(raw, comma) {
                return self.form_failed(action, crate::shell::tools::rejected_words(&why));
            }
            if refusal.refuses_share(share) {
                return self.form_failed(action, strings::render(&refusal.text()));
            }
            fluid.insert(name.into(), json!(share.to_string()));
        }
        let shares_before = (
            current.get("leakage").cloned(),
            current.get("load_warning").cloned(),
        );
        // The estimates, in the order of the table's rows; a row with no From location is left out.
        if let Some(rows) = p.get("estimates") {
            let Some(rows) = rows.as_array() else {
                return failed(key!("error-bad-param"), &["estimates"]);
            };
            match self.estimates_of(rows) {
                Ok(estimates) => {
                    if fluid
                        .get("estimates")
                        .map_or(estimates.is_empty(), |e| *e == Value::Array(estimates.clone()))
                    {
                        // Unchanged.
                    } else if estimates.is_empty() {
                        fluid.remove("estimates");
                    } else {
                        fluid.insert("estimates".into(), Value::Array(estimates));
                    }
                }
                Err(out) => return out,
            }
        }
        let value = Value::Object(fluid);
        if value == current || (current.is_null() && value == json!({})) {
            return self.form_done(action, Outcome::Done);
        }
        let before = self
            .project_session()
            .map(|s| s.tube_states())
            .unwrap_or_default();
        let estimates_before = current.get("estimates").cloned();
        let estimates_after = value.get("estimates").cloned();
        let shares_after = (value.get("leakage").cloned(), value.get("load_warning").cloned());
        let out = self.host_create(&SetProjectSettings {
            member: "fluid".to_owned(),
            value,
            copies,
        });
        if out == Outcome::Done {
            let after = self
                .project_session()
                .map(|s| s.tube_states())
                .unwrap_or_default();
            // The tubes that got their tag on this Apply, first and last in natural order.
            let mut numbered: Vec<&str> = after
                .iter()
                .filter(|(id, tag, _)| {
                    !tag.is_empty() && before.iter().any(|(b, was, _)| b == id && was.is_empty())
                })
                .map(|(_, tag, _)| tag.as_str())
                .collect();
            numbered.sort_by(|a, b| crate::shell::natural::natural_cmp(a, b));
            if let (Some(first), Some(last)) = (numbered.first(), numbered.last()) {
                let range = if first == last {
                    (*first).to_owned()
                } else {
                    format!("{first} \u{2026} {last}")
                };
                said.push(strings::format_counted(
                    crate::count_key!("toast-tubes-numbered"),
                    numbered.len(),
                    &[&range],
                ));
            }
            if estimates_before != estimates_after {
                let rows = estimates_after
                    .as_ref()
                    .and_then(Value::as_array)
                    .map_or(0, Vec::len);
                let taking = after.iter().filter(|(_, _, estimate)| *estimate).count();
                said.push(strings::format_counts(
                    crate::count_key!("toast-estimates"),
                    &[rows, taking],
                    &[],
                ));
            }
            // A share changed, as it reads now: the one typed, else the program's.
            let of = strings::LengthOf::project(self.project_session());
            let share = |v: &Option<Value>, absent: ew_units::Dec3| {
                strings::mm_number(
                    &v.as_ref()
                        .and_then(Value::as_str)
                        .map_or_else(|| absent.to_string(), str::to_owned),
                    of,
                )
            };
            if shares_before.0 != shares_after.0 {
                let leakage = share(&shares_after.0, ew_api::AIR_LEAKAGE);
                said.push(strings::format(key!("toast-leakage"), &[&leakage]));
            }
            if shares_before.1 != shares_after.1 {
                let warning = share(&shares_after.1, ew_api::AIR_LOAD_WARNING);
                let above = self.project_session().map_or(0, |s| s.loads_above_share());
                said.push(strings::format_counted(
                    crate::count_key!("toast-load-warning"),
                    above,
                    &[&warning],
                ));
            }
            if !said.is_empty() {
                self.notify(said.join(" "), true);
            }
        }
        self.form_done(action, out)
    }

    /// The location node an estimate's row names, as typed or by its ID (a removed one's too).
    fn estimate_location(&self, text: &str) -> Result<String, String> {
        if let Ok(id) = text.parse::<Uuid>() {
            return Ok(id.to_string());
        }
        self.structure_node("location", text).map(|id| id.to_string())
    }

    /// The estimates of Fluid settings…' table rows as the member `fluid.estimates` stores them; a row with an empty
    /// From location is left out, an empty To location is the same location, a length that is none and a pair held
    /// already are refused in words.
    fn estimates_of(&mut self, rows: &[Value]) -> Result<Vec<Value>, Outcome> {
        let locations = self
            .project_session()
            .map(|s| s.layout_locations())
            .unwrap_or_default();
        let to_column = strings::text(key!("form-estimate-to"));
        let length_column = strings::text(key!("form-estimate-length"));
        let mut out: Vec<Value> = Vec::new();
        // The table's row (from 1) of each estimate of `out`.
        let mut row_of: Vec<usize> = Vec::new();
        for (i, row) in rows.iter().enumerate() {
            let from = row.get("name").and_then(Value::as_str).unwrap_or_default().trim();
            if from.is_empty() {
                continue;
            }
            let values = row.get("values");
            let cell = |name: &str| {
                values
                    .and_then(|v| v.get(name))
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .trim()
                    .to_owned()
            };
            let a = match self.estimate_location(from) {
                Ok(a) => a,
                Err(why) => return Err(self.form_failed(FLUID_SETTINGS.action, why)),
            };
            let to = cell(to_column);
            let b = if to.is_empty() || to == "same" {
                a.clone()
            } else {
                match self.estimate_location(&to) {
                    Ok(b) => b,
                    Err(why) => return Err(self.form_failed(FLUID_SETTINGS.action, why)),
                }
            };
            let typed = cell(length_column);
            let comma = strings::LengthOf::project(self.project_session()).comma();
            let length = match ew_api::output::read_mm(&typed, Some(comma)) {
                Ok(nm) if nm > 0 => nm,
                read => {
                    let why = match read {
                        Err(ew_api::output::TypedRefusal::TwoWays(why)) => {
                            crate::shell::tools::rejected_words(&why)
                        }
                        _ => strings::render(&FluidRefusal::EstimateLength.text()),
                    };
                    return Err(self.form_failed(FLUID_SETTINGS.action, why));
                }
            };
            // A pair held already, in either order: said as the command says it, without the command's name.
            let held = |e: &Value| (e["a"] == a && e["b"] == b) || (e["a"] == b && e["b"] == a);
            if let Some(j) = out.iter().position(held) {
                let code = |id: &str| {
                    (locations.iter().find(|(n, _)| n.to_string() == id))
                        .map_or_else(|| id.to_owned(), |(_, code)| code.clone())
                };
                let pair = FluidRefusal::Pair {
                    a: code(&a),
                    b: code(&b),
                    row: row_of[j],
                };
                let why = strings::render(&pair.text());
                return Err(self.form_failed(FLUID_SETTINGS.action, why));
            }
            out.push(json!({ "a": a, "b": b, "length": length }));
            row_of.push(i + 1);
        }
        Ok(out)
    }

    /// Opens Fluid settings… with the project's values (headless a call without parameters fails, as every settings
    /// form's does).
    fn open_fluid_settings(&mut self) -> Outcome {
        if self.mode == Mode::Headless {
            return failed(key!("error-missing-param"), &["tube"]);
        }
        let Some(session) = self.project_session() else {
            return Outcome::refused(key!("reason-no-project"));
        };
        let current = self.settings_member("fluid");
        let offers = self.tube_offers();
        let default = session.default_tube();
        let locations = session.layout_locations();
        // The Default tube: a part the list offers by its copy's ID, a size without a part kept as it reads.
        let mut options = Vec::new();
        let tube = match &default {
            None => "none".to_owned(),
            Some(d) => match d.part.filter(|_| d.number.is_some()) {
                Some(part) => part.to_string(),
                None => {
                    let size = self.tube_size(d.od, d.id, d.material).unwrap_or_default();
                    options.push((
                        KEEP.to_owned(),
                        strings::format(key!("tube-size-no-part"), &[&size]),
                    ));
                    KEEP.to_owned()
                }
            },
        };
        options.extend(offers.iter().map(|o| (o.part.to_string(), self.offer_words(o))));
        options.push(("none".to_owned(), strings::choice_text("none")));
        let mut prefill = Map::new();
        prefill.insert("tube".into(), Value::String(tube));
        let scheme = current.get("line_tags").and_then(Value::as_str).unwrap_or("none");
        prefill.insert("line_tags".into(), json!(scheme));
        let cut = current.get("cut_allowance").and_then(Value::as_i64).unwrap_or(0);
        prefill.insert("cut_allowance".into(), Value::String(self.tube_mm(cut)));
        // The two shares as typed; an empty field shows the program's value in grey ([`FormDialog::placeholder`]).
        let of = strings::LengthOf::project(self.project_session());
        for name in ["leakage", "load_warning"] {
            let typed = current
                .get(name)
                .and_then(Value::as_str)
                .map(|s| strings::mm_number(s, of));
            prefill.insert(name.into(), Value::String(typed.unwrap_or_default()));
        }
        // The estimates' table: its location lists name a removed location so.
        let estimates: Vec<(String, String, i64)> = current
            .get("estimates")
            .and_then(Value::as_array)
            .map(|rows| {
                rows.iter()
                    .filter_map(|r| {
                        Some((
                            r.get("a")?.as_str()?.to_owned(),
                            r.get("b")?.as_str()?.to_owned(),
                            r.get("length")?.as_i64()?,
                        ))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let mut places: Vec<(String, String)> = locations
            .iter()
            .map(|(id, code)| (id.to_string(), code.clone()))
            .collect();
        for (a, b, _) in &estimates {
            for node in [a, b] {
                if !places.iter().any(|(id, _)| id == node) {
                    let removed = strings::text(key!("form-estimate-removed")).to_owned();
                    places.push((node.clone(), removed));
                }
            }
        }
        let same = (
            "same".to_owned(),
            strings::text(key!("form-estimate-same")).to_owned(),
        );
        let rows = estimates
            .iter()
            .map(|(a, b, length)| FormRow {
                key: a.clone(),
                cells: vec![
                    if a == b { "same".to_owned() } else { b.clone() },
                    self.tube_mm(*length),
                ],
            })
            .collect();
        let table = FormTable {
            name: "estimates",
            heading_key: key!("form-estimates"),
            fixed: false,
            key_label: key!("form-estimate-from"),
            add_key: key!("form-estimate-add"),
            columns: vec![
                (strings::text(key!("form-estimate-to")).to_owned(), String::new()),
                (
                    strings::text(key!("form-estimate-length")).to_owned(),
                    String::new(),
                ),
            ],
            rows,
            lists: vec![
                places.clone(),
                std::iter::once(same).chain(places).collect(),
                Vec::new(),
            ],
            supply: Default::default(),
        };
        let mut dialog = FLUID_SETTINGS.dialog(&prefill);
        dialog.ok_key = key!("dialog-apply");
        if let Some(f) = dialog.fields.iter_mut().find(|f| f.name == "tube") {
            f.options = options;
        }
        dialog.table = Some(table);
        self.open_dialog(Dialog::Form(dialog))
    }
}

/// How many ports a line of Propose fittings…' Not proposed part names before it counts the rest.
const NOT_PROPOSED_SHOWN: usize = 5;

/// The lines of Propose fittings…' Not proposed part (doc 11 §2.4 rule 8, §7), one per reason: the ports in tag order,
/// the first [`NOT_PROPOSED_SHOWN`] and how many more, why they get no fitting and where that is filled in.
pub(crate) fn not_proposed(listed: &[(String, NotProposed)]) -> Vec<String> {
    [
        (
            NotProposed::NoThread,
            crate::count_key!("propose-fittings-no-thread"),
        ),
        (NotProposed::NoPart, crate::count_key!("propose-fittings-no-part")),
        (
            NotProposed::NoTubeSize,
            crate::count_key!("propose-fittings-no-size"),
        ),
        (
            NotProposed::ScrewsIn,
            crate::count_key!("propose-fittings-screws-in"),
        ),
    ]
    .into_iter()
    .filter_map(|(why, key)| {
        let mut ports: Vec<String> = listed
            .iter()
            .filter(|(_, w)| *w == why)
            .map(|(port, _)| port.clone())
            .collect();
        ports.sort_by_cached_key(|p| ew_api::output::nav_natural_key(p));
        (!ports.is_empty()).then(|| {
            strings::format_counted(
                key,
                ports.len(),
                &[&crate::preview::shortened(&ports, NOT_PROPOSED_SHOWN)],
            )
        })
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Not proposed part names the ports in tag order (-201X2 before -201X10), the first five and how many more,
    /// and says where each reason is mended, in either language; a reason without a port has no line.
    #[test]
    fn the_ends_not_proposed_are_sorted_cut_short_and_say_where_to_fill_them_in() {
        let ports = [
            "-201X10:1",
            "-201X2:1",
            "-201X3:1",
            "-201X1:2",
            "-201X1:1",
            "-201X4:1",
            "-201X5:1",
        ];
        let mut listed: Vec<(String, NotProposed)> = ports
            .iter()
            .map(|p| ((*p).to_owned(), NotProposed::NoThread))
            .collect();
        listed.push(("-201M1:A".to_owned(), NotProposed::NoPart));
        listed.push(("-201X6:1".to_owned(), NotProposed::ScrewsIn));
        assert_eq!(
            not_proposed(&listed),
            [
                "-201X1:1, -201X1:2, -201X2:1, -201X3:1, -201X4:1 and 2 more: the parts have no thread for these ports. Enter one in Parts.",
                "-201M1:A: the device has no part. Use Edit ▸ Choose part… to choose one.",
                "-201X6:1: it screws directly into a port. Draw it on that port, or choose a fitting in the Tube table.",
            ]
        );
        assert!(strings::set_locale("nl"));
        assert_eq!(
            not_proposed(&listed[7..]),
            [
                "-201M1:A: het apparaat heeft geen artikel. Kies er een met Bewerken ▸ Artikel kiezen….",
                "-201X6:1: wordt direct in een poort geschroefd. Teken het op die poort, of kies een koppeling in de Slangentabel.",
            ]
        );
    }
}
