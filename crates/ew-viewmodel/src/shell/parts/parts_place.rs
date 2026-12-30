// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Parts, the one place for parts (doc 07 §5): a screen of its own ([`Screen::Parts`](super::Screen::Parts)) with the
//! list, the open part's sheet and its pictures. `parts.open {part?, field?}` opens it on a part (or on the list),
//! from wherever a part is met, at the field an outcome's Edit part… names; `parts.find` changes the list; `parts.new` makes a part (it asks What is it? first,
//! or a form names its start; like another part; for a symbol); `parts.field` and `parts.row` change the open sheet; `parts.save`
//! saves it where it lives (a new part into My parts, a part of My parts as its next version with the card of what
//! changes for the project, a part only in this project in place); `parts.discard` drops the changes; `parts.own`
//! makes a part of one's own from a part that is not; `parts.keep` puts a part only in this project into My parts;
//! `parts.remove` takes a part out of My parts or out of the project; `parts.back` returns to where the person came
//! from. A symbol is drawn in the same place, on its Drawing tab (`shell::parts::symbol_editor`'s `place`; the drawing itself is `shell::symbol_document`); the list's
//! Symbols shelf lists the symbols to open.

use std::collections::{BTreeMap, BTreeSet};

use super::State;
use crate::shell::parts::dialogs::PartsDialog;
use ew_api::output::{Id, NavKind, NavRole, Uuid};
use ew_api::part_fields::{Group, PartLack};
use ew_api::parts::{Lives, PartScope, start_named};
use ew_api::{OfferView, PartDraftError, PartOfferQuery, PartPick, PartSheet, PartTarget};
use serde_json::{Map, Value};

use super::part_dialog::{card_fields, draft_refusal, draft_why, matches_text, plug_description};
use crate::key;
use crate::layout::PaneKind;
use crate::properties::PartCard;
use crate::shell::Frame;
use crate::shell::parts_place_state::{
    Asking, BusPart, LIST_ROWS, ListCounts, OpenSheet, Origin, PartsPlace, SheetRefusal, lives_word,
};
use crate::shell::whole::{Area, run_handler};
use crate::shell::{Dialog, Outcome, Prompt, Screen, failed, flag, string_param};
use crate::strings;
use ew_api::commands::DeletePartCopy;

/// The sentence that part names a part no one holds, by the fields' words (`missing` as
/// `ew_api::Session::names_missing` gives them), with the way; `None` for none.
pub fn missing_words(missing: &[&str]) -> Option<String> {
    if missing.is_empty() {
        return None;
    }
    let words: Vec<String> = (missing.iter())
        .filter_map(|p| ew_api::part_fields::field(p))
        .map(|f| strings::render(&ew_api::part_fields::word(f.word)))
        .collect();
    Some(strings::format(key!("parts-names-missing"), &[&words.join(", ")]))
}

/// Where a part lives in words ([`lives_word`]), and that My parts has it too where the project holds it only on a
/// copy of its own (a Keep taken back).
pub fn lives_words(lives: &Lives, mine_too: bool) -> String {
    let word = lives_word(lives);
    if mine_too {
        strings::format(key!("parts-lives-mine-too"), &[&word])
    } else {
        word
    }
}

/// The one line under a group's heading on the sheet of Parts (doc 16a §6.27), where the group has one.
pub fn group_line(group: Group) -> Option<&'static str> {
    let key = match group {
        Group::Schematic => key!("part-line-schematic"),
        Group::Cabinet => key!("part-line-cabinet"),
        Group::Connections => key!("part-line-connections"),
        Group::Ports => key!("part-line-ports"),
        Group::Plc => key!("part-line-plc"),
        Group::Technical => key!("part-line-technical"),
        Group::GoesWith => key!("part-line-goes-with"),
        Group::Documents => key!("part-line-documents"),
        _ => return None,
    };
    Some(strings::text(key))
}

/// A line under a group of `sheet` that says where a value a person looks for there stands instead: under Technical
/// data of a part with clamps, that its cross-sections and kind of clamp are given per pin under Connection points.
pub fn group_note(group: Group, sheet: &PartSheet) -> Option<&'static str> {
    (group == Group::Technical && sheet.sections().contains(&Group::Connections))
        .then(|| strings::text(key!("part-note-technical-clamps")))
}

/// The hint of a group's heading on the sheet of Parts, where the group has one.
pub fn group_hint(group: Group) -> Option<&'static str> {
    let key = match group {
        Group::Ports => key!("part-hint-ports"),
        Group::Plc => key!("part-hint-plc"),
        Group::Connections => key!("part-hint-connections"),
        Group::Cabinet => key!("part-hint-cabinet"),
        Group::Gland => key!("part-hint-gland"),
        _ => return None,
    };
    Some(strings::text(key))
}

/// The line over a table of the sheet of Parts, by the table's member (`accessories`), where it has one.
pub fn table_hint(path: &str) -> Option<&'static str> {
    let key = match path {
        "accessories" => key!("part-hint-accessories"),
        "variants" => key!("part-hint-variants"),
        "mech.holes" => key!("part-hint-holes"),
        "sections.fluid.ports" => key!("part-hint-fluid-ports"),
        _ => return None,
    };
    Some(strings::text(key))
}

/// The title over a table of the sheet of Parts that shares its group with fields, by the table's member, where it has
/// one: Ports under Pneumatics (doc 07 §5.14.1).
pub fn table_title(path: &str) -> Option<&'static str> {
    (path == "sections.fluid.ports").then(|| strings::text(key!("part-title-fluid-ports")))
}

/// The button that adds a row to a table of the sheet of Parts, by the table's member; `None` for a table whose rows
/// are not added there (the pins' table, whose rows the pins' form makes).
pub fn table_add_word(path: &str) -> Option<&'static str> {
    let key = match path {
        "accessories" => key!("part-table-add-accessories"),
        "variants" => key!("part-table-add-variants"),
        "mech.holes" => key!("part-table-add-mech-holes"),
        "sections.enclosure.doors" => key!("part-table-add-sections-enclosure-doors"),
        "configured.components" => key!("part-table-add-configured-components"),
        "sections.fluid.ports" => key!("part-table-add-sections-fluid-ports"),
        _ => return None,
    };
    Some(strings::text(key))
}

/// Why the devices the open sheet is made for cannot take its part as it is now ([`OpenSheet::not_taken`]).
fn not_taken(session: &ew_api::Session, origin: &Origin, open: &OpenSheet) -> Option<ew_api::Text> {
    match (&open.instead, origin) {
        (Some((from, _)), _) => {
            let devices = session.part_uses(*from).devices;
            let target = PartTarget::Devices {
                devices: devices.into_iter().map(|(d, _)| d).collect(),
                mode: ew_api::AssignMode::ReplaceEverywhere { from: *from },
            };
            session.target_refusal(&target, &open.sheet)
        }
        (None, Origin::Chooser(c)) => session.target_refusal(&c.target, &open.sheet),
        _ => None,
    }
}

/// The symbols each piece of `sheet` can be drawn with, in the window's language ([`ew_api::Session::piece_symbols`]).
fn piece_symbols_of(session: &ew_api::Session, sheet: &PartSheet) -> Vec<Vec<(String, String)>> {
    let lang = strings::rule_language().split('-').next().unwrap_or("en");
    sheet
        .pieces
        .iter()
        .map(|p| session.piece_symbols(&p.what, lang))
        .collect()
}

/// What each field of `sheet`'s part that names another part offers ([`OpenSheet::named`]).
fn named_offers(session: &ew_api::Session, sheet: &PartSheet) -> Vec<(&'static str, Vec<(String, String)>)> {
    let part = session.sheet_part(sheet);
    let fields: Vec<(&'static str, Vec<String>)> = ew_api::part_fields::fields_of(&part, &sheet.fndefs)
        .into_iter()
        .filter_map(|f| ew_api::kinds_named(f.path).map(|k| (f.path, k)))
        .collect();
    if fields.is_empty() {
        return Vec::new();
    }
    let mut found = session.parts_find(
        "",
        PartScope::All,
        None,
        ew_api::parts::Lacking::Off,
        Some(strings::rule_language().to_owned()),
        usize::MAX,
    );
    let mut makers: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for f in &found {
        let of = makers.entry(f.offer.part_number.to_lowercase()).or_default();
        of.insert(f.offer.manufacturer.clone());
    }
    found.retain(|f| f.copy != sheet.copy);
    found.sort_by_key(|f| f.lives != Lives::Mine);
    fields
        .into_iter()
        .map(|(path, kinds)| {
            let offers = (found.iter())
                .filter(|f| kinds.contains(&f.offer.kind))
                .map(|f| {
                    let words = format!(
                        "{} {} \u{b7} {}",
                        f.offer.part_number,
                        f.offer.manufacturer,
                        lives_word(&f.lives)
                    );
                    let number = &f.offer.part_number;
                    // The field takes a number that several makers have with its maker before it alone.
                    let named = match makers[&number.to_lowercase()].len() {
                        1 => number.clone(),
                        _ => format!("{} {number}", f.offer.manufacturer),
                    };
                    (named, words)
                })
                .collect();
            (path, offers)
        })
        .collect()
}

/// How many parts Recently opened keeps.
const RECENT: usize = 5;

/// A part named by `parts.open`'s `part`: a copy the project holds, or a library's part.
pub(in crate::shell) enum Named {
    Held(Uuid),
    Library(Uuid, Uuid),
}

/// A part's right-click menu in the list of Parts ([`Whole::part_menu`](crate::shell::whole::Whole::part_menu)).
#[derive(Clone, PartialEq, Debug)]
pub struct PartMenu {
    /// What the toolbar offers for the part: Another like it, Make my own, Keep in my parts, Remove, each enabled as its
    /// button is, a greyed one with the button's reason.
    pub items: Vec<crate::actions::ActionItem>,
    /// Show where it is used: the devices of the open project that use the part, each by its tag, a click showing it
    /// in the project's window as the heading's chips do; empty where none does.
    pub used_by: Vec<crate::actions::ActionItem>,
    /// Why Show where it is used has nothing to show; `None` where a device uses the part.
    pub unused: Option<String>,
}

impl Area<State> {
    /// The right-click menu of the open part in the list of Parts (doc 07 §5.3): a right-click opens the row's part
    /// first, as a click does, and the menu offers for it what the toolbar offers, and the devices that use it.
    /// `None` without an open part.
    pub fn part_menu(&self) -> Option<PartMenu> {
        let open = self.parts_place.as_deref()?.sheet.as_ref()?;
        let mut items: Vec<crate::actions::ActionItem> = Vec::new();
        items.extend(
            self.aimed(
                "parts.new",
                serde_json::json!({ "like": true }),
                strings::text(key!("parts-like-this")).to_owned(),
            )
            .map(|mut i| {
                i.icon = Some("copy");
                i
            }),
        );
        items.extend(self.menu_item("parts.own"));
        // With no project nothing is kept from one, as the toolbar has no Keep in my parts there.
        if !self.parts_without_project() {
            items.extend(self.menu_item("parts.keep"));
            // Another part for every device of this project that uses it (doc 07 §5.11).
            items.extend(self.aimed(
                "part.replace",
                serde_json::json!({}),
                strings::text(key!("parts-menu-replace")).to_owned(),
            ));
            // Add to a device… (doc 07 §5.11): the part added to a device of the project, its own part kept.
            items.extend(self.menu_item("part.add_to"));
        }
        items.extend(self.menu_item("parts.remove"));
        let used_by: Vec<crate::actions::ActionItem> = open
            .used_by
            .iter()
            .filter_map(|(device, tag)| {
                self.aimed(
                    "parts.back",
                    serde_json::json!({ "show": device.to_string() }),
                    tag.clone(),
                )
                .map(|mut i| {
                    i.icon = Some("current-location");
                    i
                })
            })
            .collect();
        let unused = used_by
            .is_empty()
            .then(|| strings::text(key!("parts-menu-unused")).to_owned());
        Some(PartMenu {
            items,
            used_by,
            unused,
        })
    }

    /// The place, when it is shown.
    pub fn parts_place(&self) -> Option<&PartsPlace> {
        self.parts_place.as_deref()
    }

    /// Whether the place shows the set an import brought ([`PartsPlace::set_shown`]).
    pub(crate) fn set_shown(&self) -> bool {
        self.parts_place.as_deref().is_some_and(PartsPlace::set_shown)
    }

    /// Whether the place works on the libraries alone: it was opened with no project (from the start page), so a new
    /// part is saved into My parts only and nothing is kept in or taken out of a project.
    pub fn parts_without_project(&self) -> bool {
        self.parts_alone.is_some()
    }

    /// The session the place works on: the libraries alone where it was opened with no project, else the project's.
    /// [`Self::parts_session_mut`] is the same, to change.
    pub(in crate::shell) fn parts_session(&self) -> Option<&ew_api::Session> {
        match &self.parts_alone {
            Some(alone) => Some(alone),
            None => self.project.as_ref().map(|p| &p.session),
        }
    }

    /// [`Self::parts_session`] to change, with the place beside it.
    pub(super) fn parts_session_mut(&mut self) -> (Option<&mut ew_api::Session>, Option<&mut PartsPlace>) {
        let frame: &mut Frame = self;
        let session = match &mut frame.parts_alone {
            Some(alone) => Some(&mut **alone),
            None => frame.project.as_mut().map(|p| &mut p.session),
        };
        (session, frame.parts_place.as_deref_mut())
    }

    /// The part `parts.open`'s `part` names: `id:<copy>` or the bare ID (its alias `@n` resolved to `id:` before), which
    /// is a library's part where the project holds no copy; `lib:<library>/<item>`; or a part number: the project's part
    /// of it, else a library's;
    /// without it, the Libraries navigator's part row when it has the focus, else the part of the property grid's one
    /// function where it belongs to an added part (an auxiliary block's contact), else the grid's device's own part,
    /// else that navigator's cursor row.
    pub(super) fn named_part(&self, p: &Map<String, Value>) -> Result<Option<Named>, Outcome> {
        let Some(session) = self.parts_session() else {
            return Ok(None);
        };
        if let Some(text) = string_param(p, "part")? {
            let text = text.trim();
            let by_copy = |id| match session.unheld_part(id) {
                Some((library, item)) => Named::Library(library, item),
                None => Named::Held(id),
            };
            if let Some(id) = text.strip_prefix("id:") {
                return match id.parse() {
                    Ok(id) => Ok(Some(by_copy(id))),
                    Err(_) => Err(failed(key!("error-part-no-id"), &[id])),
                };
            }
            if let Ok(id) = text.parse() {
                return Ok(Some(by_copy(id)));
            }
            if let Some(path) = text.strip_prefix("lib:") {
                return match path.split_once('/').map(|(l, i)| (l.parse(), i.parse())) {
                    Some((Ok(l), Ok(i))) => Ok(Some(Named::Library(l, i))),
                    _ => Err(failed(key!("error-part-no-id"), &[path])),
                };
            }
            let named = |view: OfferView| -> Vec<Named> {
                let offers = session.part_offers(&PartOfferQuery {
                    view,
                    // Every kind, a cable gland too.
                    kinds: ew_api::part_kinds(),
                    include_inactive: true,
                    lang: Some(strings::rule_language().to_owned()),
                    ..PartOfferQuery::default()
                });
                (offers.iter())
                    .filter(|o| matches_text(text, &o.part_number, &o.manufacturer, &o.description))
                    .map(|o| match o.pick {
                        PartPick::Held(c) => Named::Held(c),
                        PartPick::Library { library, item } => Named::Library(library, item),
                    })
                    .collect()
            };
            let mut hits = named(OfferView::Project);
            if hits.is_empty() {
                hits = named(OfferView::All);
            }
            return match hits.len() {
                1 => Ok(hits.pop()),
                0 => Err(failed(key!("error-part-unknown"), &[text])),
                _ => Err(failed(key!("error-accessory-part-ambiguous"), &[text])),
            };
        }
        let lib_row = || {
            self.nav_cursor(NavKind::Libraries).and_then(|k| {
                let nav = self.generic(NavKind::Libraries)?;
                let (_, n) = nav.node_of(&k)?;
                (n.role == NavRole::LibCopy)
                    .then(|| n.records.first().copied())
                    .flatten()
            })
        };
        if self.focused_navigator() == Some(NavKind::Libraries)
            && let Some(c) = lib_row()
        {
            return Ok(Some(Named::Held(c)));
        }
        let grid = self.property_grid.sheet().and_then(|sheet| {
            let added = (sheet.sections.iter())
                .find(|s| s.kind == "function")
                .and_then(|s| match s.targets.as_slice() {
                    [f] => self.project_session()?.added_use_of(*f),
                    _ => None,
                })
                .map(|(_, copy)| copy);
            added.or_else(|| {
                let section = sheet.sections.iter().find(|s| s.kind == "device")?;
                match &section.rows.iter().find(|r| r.ty.is_part_uses())?.value {
                    ew_api::output::RowValue::One { json, .. } => json
                        .as_array()?
                        .iter()
                        .find(|u| u.get("added").is_none())?
                        .get("part")?
                        .get("copy")?
                        .as_str()?
                        .parse::<Uuid>()
                        .ok(),
                    _ => None,
                }
            })
        });
        Ok(grid.or_else(lib_row).map(Named::Held))
    }

    /// The place shown over the project, from where the person is now: the part dialog (the strip names its target)
    /// or a form that needs a part; it keeps its list when it is shown already.
    pub(in crate::shell) fn enter_place(&mut self) {
        self.put_wizard_away();
        if let Some(place) = self.parts_place.as_deref_mut() {
            place.aside = false;
            return;
        }
        let origin = match self.dialog.take() {
            Some(Dialog::Parts(PartsDialog::PartChoose(c))) => Origin::Chooser(c),
            Some(Dialog::Form(f))
                if crate::shell::forms::chooses_cable_type(&f)
                    || [crate::shell::forms::BUS_CABLE, "layout.enclosure_new"].contains(&f.action) =>
            {
                Origin::Form(Box::new(f))
            }
            other => {
                self.dialog = other;
                if self.tools.picker.is_some() {
                    Origin::Browser
                } else if self.station_tab().is_some() {
                    Origin::Station
                } else {
                    Origin::Project
                }
            }
        };
        self.tools.picker = None;
        // With no project the place works on the libraries alone, read anew at each opening, in the window's language.
        self.parts_alone = (!self.has_project()).then(|| self.libraries_alone());
        self.parts_place = Some(Box::new(PartsPlace {
            origin,
            query: String::new(),
            scope: PartScope::All,
            kind: None,
            lacking: ew_api::parts::Lacking::Off,
            maker: None,
            found: Vec::new(),
            counts: ListCounts::default(),
            makers: Vec::new(),
            recent: Vec::new(),
            came_for: None,
            under: Vec::new(),
            sheet: None,
            asking: None,
            asked_at: (None, 0),
            shelf_symbols: false,
            symbols: Vec::new(),
            aside: false,
            set: None,
            many: None,
            folded: std::collections::BTreeSet::new(),
        }));
        self.parts_refresh();
    }

    /// The place steps aside for the page (a test placement of the drawing): the page shows, the place and its drawing
    /// wait.
    pub(in crate::shell) fn step_aside(&mut self) {
        if let Some(place) = self.parts_place.as_deref_mut() {
            place.aside = true;
        }
    }

    /// The list again, from the place's query.
    pub(in crate::shell) fn parts_refresh(&mut self) {
        // The Symbols shelf, while it shows.
        if let Some((query, scope)) = (self.parts_place.as_deref())
            .filter(|p| p.shelf_symbols)
            .map(|p| (p.query.clone(), p.scope))
        {
            let found = self.symbols_found(&query, scope);
            if let Some(place) = self.parts_place.as_deref_mut() {
                place.symbols = found;
            }
        }
        let (Some(session), Some(place)) = self.parts_session_mut() else {
            return;
        };
        let session = &*session;
        // The Workshop stock shows the stock as it is, every kind in its order: the list's search, Kind, Maker and Lacks
        // something do not narrow it (they stay for the other scopes, and the window does not show them here).
        let stock = place.scope == PartScope::Stock;
        let mut found = if stock {
            session.parts_find(
                "",
                place.scope,
                None,
                ew_api::parts::Lacking::Off,
                Some(strings::rule_language().to_owned()),
                usize::MAX,
            )
        } else {
            session.parts_find(
                &place.query,
                place.scope,
                place.kind.as_deref(),
                place.lacking,
                Some(strings::rule_language().to_owned()),
                usize::MAX,
            )
        };
        // The set's makers on This import, whose rows are the set's.
        let set_makers = (place.scope == PartScope::Import)
            .then(|| place.set.as_deref().and_then(|s| s.set.as_ref()))
            .flatten()
            .map(|s| {
                s.rows
                    .iter()
                    .filter(|r| !r.maker.is_empty())
                    .map(|r| r.maker.clone())
            });
        let mut makers: Vec<String> = match set_makers {
            Some(m) => m.collect(),
            None => found.iter().map(|f| f.offer.manufacturer.clone()).collect(),
        };
        makers.sort_by_key(|m| m.to_lowercase());
        makers.dedup();
        place.makers = makers;
        if let Some(m) = place.maker.as_ref().filter(|_| !stock) {
            found.retain(|f| &f.offer.manufacturer == m);
        }
        // In use as the Parts panel counts it: on the parts list, not every copy the project holds.
        let in_use = session.parts_in_use();
        place.counts = ListCounts {
            all: found.len(),
            mine: found.iter().filter(|f| f.lives == Lives::Mine).count(),
            project: found
                .iter()
                .filter(|f| matches!(f.offer.pick, PartPick::Held(c) if in_use.contains(&c)))
                .count(),
        };
        found.truncate(LIST_ROWS);
        place.found = found;
        read_again(session, place);
        if let Some(open) = &mut place.sheet
            && session.sheet_reads(&open.sheet)
        {
            open.lacks = session.sheet_lacks(&open.sheet);
            open.ready = session.sheet_ready(&open.sheet);
        }
    }

    /// Opens `sheet` in the place, where it lives.
    pub(crate) fn open_sheet(&mut self, mut sheet: PartSheet, bus_part: Option<BusPart>) {
        let Some(session) = self.parts_session() else {
            return;
        };
        session.reread(&mut sheet);
        let lives = session.sheet_lives(&sheet);
        let mine_too = is_mine_too(session, &sheet, &lives);
        let missing = missing_words(&session.names_missing(sheet.read()));
        let lacks = session.sheet_lacks(&sheet);
        let ready = session.sheet_ready(&sheet);
        let used_by = if sheet.new {
            Vec::new()
        } else {
            session.part_users(sheet.copy)
        };
        let manufacturers = session.part_manufacturers();
        let piece_symbols = piece_symbols_of(session, &sheet);
        let named = named_offers(session, &sheet);
        let proposed_category = session.proposed_category(&sheet);
        // The libraries alone are his to write; a project only where it can be written.
        let read_only = !self.parts_without_project() && !self.is_writable();
        self.state_mut().parts_opened = self.state().parts_opened.wrapping_add(1);
        let opened = self.state().parts_opened;
        if let Some(place) = self.parts_place.as_deref_mut() {
            place.asking = None;
            place.many = None;
            if !sheet.new {
                place.recent.retain(|r| *r != sheet.copy);
                place.recent.insert(0, sheet.copy);
                place.recent.truncate(RECENT);
            }
            place.sheet = Some(OpenSheet {
                opened,
                sheet,
                lives,
                mine_too,
                missing,
                lacks,
                ready,
                used_by,
                instead: None,
                use_first: false,
                not_taken: None,
                manufacturers,
                piece_symbols,
                outline_notes: Vec::new(),
                error: None,
                step_message: None,
                refused: (0, None),
                piece_filter: None,
                bus_part,
                group: None,
                field: None,
                changed: false,
                saved: false,
                read_only,
                named,
                proposed_category,
            });
        }
        self.ask_devices();
    }

    /// Whether the devices the open sheet is made for can take its part, asked again.
    fn ask_devices(&mut self) {
        if let (Some(session), Some(place)) = self.parts_session_mut()
            && let Some(open) = place.sheet.as_mut()
        {
            open.not_taken = not_taken(session, &place.origin, open);
        }
    }

    /// `parts.open {part?, field?}` (Parts, Edit part…, Open part): shows the place, on the part named (see
    /// [`Self::named_part`]) when there is one, else on its list; with `field` (a field's path, as an outcome's
    /// part lack names it), at that field, ringed.
    pub(crate) fn act_parts_open(&mut self, p: &Map<String, Value>) -> Outcome {
        // A row of the set an import brought, shown as it will be.
        if let Some(v) = p.get("row") {
            let Some(row) = v.as_u64().and_then(|r| usize::try_from(r).ok()) else {
                return failed(key!("error-bad-param"), &["row"]);
            };
            let Some(shown) = self.parts_place.as_deref_mut().and_then(|p| p.set.as_deref_mut()) else {
                return Outcome::refused(key!("reason-no-import-set"));
            };
            if shown.set.as_ref().is_none_or(|s| row >= s.rows.len()) {
                return failed(key!("error-bad-param"), &["row"]);
            }
            shown.row = Some(row);
            self.set_row_shown();
            return Outcome::Done;
        }
        // A row taken into or out of a selection of several (Ctrl), or the rows up to it (Shift).
        if (flag(p, "add") || flag(p, "range")) && self.parts_place.is_some() && p.contains_key("part") {
            // The part as the list names it, a number the project holds too.
            let part = match self.named_part(p) {
                Ok(Some(Named::Held(c))) => format!("id:{c}"),
                Ok(Some(Named::Library(l, i))) => format!("lib:{l}/{i}"),
                Ok(None) => return failed(key!("error-bad-param"), &["part"]),
                Err(out) => return out,
            };
            return self.select_many(&part, flag(p, "range"), p);
        }
        if self.parts_session().is_none() {
            // No project and no place: the place over the libraries alone (one a closed project left goes).
            self.parts_place = None;
            self.enter_place();
        }
        // A symbol of the Symbols shelf, in the drawing.
        if let Some(address) = or_return!(string_param(p, "symbol")).map(str::to_owned) {
            if let Some(out) = self.in_hand_asks("parts.open", p) {
                return out;
            }
            return self.open_symbol(&address);
        }
        let named = match self.named_part(p) {
            Ok(n) => n,
            Err(e) => return e,
        };
        let field = match string_param(p, "field") {
            Ok(Some(path)) => match ew_api::part_fields::field(path) {
                Some(f) => Some(f.path),
                None => return failed(key!("error-bad-param"), &["field"]),
            },
            Ok(None) => None,
            Err(e) => return e,
        };
        let sheet = match (self.parts_session(), named) {
            (Some(session), Some(Named::Held(c))) => match session.part_draft(c) {
                Ok(s) => Some(s),
                // An ID given that is no part's (a device's alias): what it names, not what to select.
                Err(_) if p.contains_key("part") => {
                    return failed(key!("error-part-id-unknown"), &[]);
                }
                Err(_) => return Outcome::refused(key!("reason-part-edit-target")),
            },
            (Some(session), Some(Named::Library(l, i))) => match session.library_part_draft(l, i) {
                Ok(s) => Some(s),
                Err(_) => return Outcome::refused(key!("reason-part-edit-target")),
            },
            _ => None,
        };
        // The part that is open with changes stays as it is typed; another is opened in its place after the question.
        let stays = sheet.as_ref().is_some_and(|s| {
            let open = self.parts_place.as_deref().and_then(|p| p.sheet.as_ref());
            open.is_some_and(|o| o.changed && o.sheet.copy == s.copy)
        });
        if sheet.is_some()
            && !stays
            && let Some(out) = self.parts_ask("parts.open", p, false)
        {
            return out;
        }
        // The package dialog's Edit part… of a lack line leads away from it, as its Workshop stock… does.
        if sheet.is_some() {
            self.leave_for_parts();
        }
        let came = self.parts_place.is_none();
        self.enter_place();
        if came && let Some(place) = self.parts_place.as_deref_mut() {
            place.came_for = sheet.as_ref().map(|s| s.copy);
        }
        let like = self.parts_place.as_deref().and_then(|p| p.asking) == Some(Asking::LikeWhich);
        if let Some(sheet) = sheet {
            if like && let Some(session) = self.parts_session() {
                return match session.new_part_draft_copying(&sheet) {
                    Ok(mut new) => {
                        let _ = session.set_draft_field(&mut new, "part_number", "");
                        new.messages.clear();
                        self.open_sheet(new, None);
                        Outcome::Done
                    }
                    Err(e) => draft_refusal(e),
                };
            }
            if !stays {
                self.open_sheet(sheet, None);
            }
            if let Some(open) = self.parts_place.as_deref_mut().and_then(|p| p.sheet.as_mut()) {
                open.group = field.and_then(Group::of);
                open.field = field;
            }
        }
        Outcome::Done
    }

    /// Edit part… of an outcome that comes from a part's missing datum (a finding, a refusal): Parts on the part at the
    /// field, ringed; opened from a finding in Messages (`origin`), its strip says so and Back returns there.
    pub(in crate::shell) fn open_at_lack(&mut self, lack: PartLack, origin: Option<Origin>) -> Outcome {
        let shown = self.parts_place.is_some();
        let out = self.dispatch(
            "parts.open",
            &serde_json::json!({"part": format!("id:{}", lack.copy), "field": lack.field}),
        );
        if out == Outcome::Done
            && !shown
            && let (Some(origin), Some(place)) = (origin, self.parts_place.as_deref_mut())
        {
            place.origin = origin;
        }
        out
    }

    /// The outcome `out` of a commit that command error `e` refused: a refusal for a part's missing datum is said in a
    /// toast that offers Edit part… ([`Self::say_lacking`]).
    pub(in crate::shell) fn command_refused(&mut self, e: &ew_api::CmdError, out: Outcome) -> Outcome {
        if let (Some(lack), Outcome::Failed { message }) = (e.part_lack(), &out) {
            self.say_lacking(message.clone(), lack);
        }
        out
    }

    /// A command refused for a part's missing datum `lack` (doc 07 §5.7): its `message` in a toast that offers Edit
    /// part…, which then is where the refusal is said (no banner beside it).
    fn say_lacking(&mut self, message: String, lack: PartLack) {
        let Some(epoch) = self.project.as_ref().map(|p| p.epoch) else {
            return;
        };
        let offer = crate::notifications::Offer::new(
            "edit_part",
            ew_api::checks::messages::lack_label(strings::rule_language()),
            crate::notifications::Validity::Session { epoch },
            crate::notifications::Run::Steps {
                steps: vec![(
                    "parts.open",
                    serde_json::json!({"part": format!("id:{}", lack.copy), "field": lack.field}),
                )],
                once: false,
                keeps: false,
            },
        );
        self.notes.push(
            crate::notifications::Note::new("refusal", message)
                .offering([Some(offer)])
                .toned(crate::notifications::NoteTone::Warning),
        );
        self.said_at(crate::shell::said::Said::Toast);
    }

    /// Page `page` in words as the page list names it: its folio and its title ("904 Door").
    pub(in crate::shell) fn page_words(&self, page: Uuid) -> Option<String> {
        let row = self.page_rows().iter().find(|r| r.id == page)?;
        Some(format!("{} {}", row.folio, row.title).trim().to_owned())
    }

    /// Before `action`, called with `p`, puts something else in place of the open part or parts, and with `set` in place
    /// of all that Parts holds: asks about the texts its fields refused (T10), then about what [`Self::part_unsaved`]
    /// names, as a way out does (its answer then runs `action` again, [`crate::shell::Whole::answer_confirm`]); a script
    /// is refused in words. `None` where `action` goes on.
    pub(super) fn parts_ask(
        &mut self,
        action: &'static str,
        p: &Map<String, Value>,
        set: bool,
    ) -> Option<Outcome> {
        if let Some(out) = self.leave_parts_typed(action) {
            return Some(out);
        }
        let number = self.part_unsaved()?;
        // The set of an import, and a part that waits under one made in passing, stay where a part opens over them.
        if !set && self.parts_place.as_deref().and_then(unsaved).is_none() {
            return None;
        }
        Some(match self.mode {
            crate::shell::Mode::Headless => Outcome::refused(key!("reason-parts-unsaved")),
            crate::shell::Mode::Gui => self.ask_leave_part(
                number,
                crate::shell::Pending {
                    action,
                    params: Value::Object(p.clone()),
                    cancelled: None,
                },
            ),
        })
    }

    /// Whether a Save of the sheet that was done leaves something in front that what comes next would drop: its question
    /// over the sheet, the form that took the part it made, or a new part not saved.
    fn save_waits(&self) -> bool {
        matches!(
            self.dialog,
            Some(Dialog::Parts(PartsDialog::SavePart(_)) | Dialog::Form(_))
        ) || (self.parts_place.as_deref().and_then(|p| p.sheet.as_ref()))
            .is_some_and(|o| o.changed && o.sheet.new)
    }

    /// What Parts holds and has not saved, as its question names it: the sheet's part or parts, else one that waits under
    /// a part made in passing, else the file of the set an import brought.
    pub(in crate::shell) fn part_unsaved(&self) -> Option<String> {
        let place = self.parts_place.as_deref()?;
        unsaved(place).or_else(|| {
            let waits = place.under.iter().rev().find(|(open, _)| open.changed);
            waits.map(|(open, _)| open.title()).or_else(|| set_unsaved(place))
        })
    }

    /// The form Parts was opened from for a part, with what was typed in it.
    pub(in crate::shell) fn form_under_parts(&self) -> Option<crate::shell::forms::FormDialog> {
        match &self.parts_place.as_deref()?.origin {
            Origin::Form(form) => Some((**form).clone()),
            _ => None,
        }
    }

    /// The question of a way out about the part `number` (doc 16 §4.9.2), the part on screen behind it: a sheet with
    /// nothing to save over one that waits with changes gives way to it.
    pub(in crate::shell) fn ask_leave_part(
        &mut self,
        number: String,
        pending: crate::shell::Pending,
    ) -> Outcome {
        self.show_part_typed();
        if let Some(editor) = &mut self.symbol_editor {
            editor.shown = false;
        }
        self.enter_place();
        let set = self.set_shown();
        self.ask(Dialog::Parts(PartsDialog::ConfirmLeavePart {
            number,
            set,
            next: Some(pending),
        }))
    }

    /// Brings what has changes to the front: the sheet that waits under one without, else the set of an import.
    fn show_part_typed(&mut self) {
        while self.parts_place.as_deref().is_some_and(|p| unsaved(p).is_none())
            && let Some((waiting, field)) = self.parts_place.as_deref_mut().and_then(|p| p.under.pop())
        {
            let _ = self.back_to_waiting(waiting, &field, None);
        }
        self.show_set_unsaved();
    }

    /// Where the set of an import is all that is not saved, it shows in place of the part that was looked at.
    fn show_set_unsaved(&mut self) {
        if let Some(place) = self.parts_place.as_deref_mut()
            && unsaved(place).is_none()
            && set_unsaved(place).is_some()
        {
            place.sheet = None;
            place.many = None;
        }
    }

    /// Save of a way out's question about the part: the Save that Ctrl+S runs for it. `Some` where the way out ends: its
    /// refusal stands on the sheet, or its own question is open.
    pub(in crate::shell) fn save_part_typed(&mut self) -> Option<Outcome> {
        let out = self.act_parts_save(&Map::new());
        (out != Outcome::Done || self.save_waits()).then_some(out)
    }

    /// Discard of a way out's question about the part: its changes go, the sheet as it was opened.
    pub(in crate::shell) fn drop_part_typed(&mut self) {
        let _ = self.act_parts_discard();
    }

    /// Parts after the project it was opened over closed: it stays, on the libraries alone. What it showed of the project
    /// (the sheet of a part that no library has, the dialog or form it was opened from) goes with the project; every way
    /// out has asked about what was typed there.
    pub(in crate::shell) fn parts_follow_project(&mut self) {
        if self.parts_place.is_none() {
            return;
        }
        let alone = match self.parts_alone.take() {
            Some(alone) => alone,
            None => self.libraries_alone(),
        };
        if let Some(place) = self.parts_place.as_deref_mut() {
            place.sheet.take_if(|open| {
                (open.sheet.source)
                    .is_none_or(|(library, item)| alone.library_part_draft(library, item).is_err())
            });
            place.many = None;
            place.under.clear();
            place.origin = Origin::Project;
        }
        self.parts_alone = Some(alone);
        self.parts_refresh();
    }

    /// The libraries alone, read anew, in the window's language: the session of the place with no project.
    fn libraries_alone(&self) -> Box<ew_api::Session> {
        Box::new(ew_api::Session::libraries_only(
            self.session_options(),
            strings::rule_language().parse().ok(),
        ))
    }

    /// `parts.find {text?, scope?, kind?, maker?, lacking?, shelf?}`: the list's search, scope (`all`, `project`,
    /// `mine`), kind filter (`all` for none), maker, Incomplete (`true`, `false`, or a field's path, as
    /// `order_number`: the parts that lack that one), and the shelf it shows (`parts`, `symbols`).
    pub(crate) fn act_parts_find(&mut self, p: &Map<String, Value>) -> Outcome {
        let text = or_return!(string_param(p, "text")).map(str::to_owned);
        let scope = match or_return!(string_param(p, "scope")) {
            None => None,
            Some(w) => match PartScope::ALL.into_iter().find(|s| s.word() == w) {
                Some(s) => Some(s),
                None => return failed(key!("error-bad-param"), &["scope"]),
            },
        };
        let kind = or_return!(string_param(p, "kind")).map(str::to_owned);
        let maker = or_return!(string_param(p, "maker")).map(str::to_owned);
        let fold = or_return!(string_param(p, "fold")).map(str::to_owned);
        let lacking = match p.get("lacking") {
            None => None,
            Some(Value::Bool(false)) => Some(ew_api::parts::Lacking::Off),
            Some(Value::Bool(true)) => Some(ew_api::parts::Lacking::Something),
            Some(Value::String(path)) => match ew_api::part_fields::field(path) {
                Some(f) => Some(ew_api::parts::Lacking::Field(f)),
                None => return failed(key!("error-bad-param"), &["lacking"]),
            },
            Some(_) => return failed(key!("error-bad-param"), &["lacking"]),
        };
        let shelf = match or_return!(string_param(p, "shelf")) {
            None => None,
            Some("parts") => Some(false),
            Some("symbols") => Some(true),
            Some(_) => return failed(key!("error-bad-param"), &["shelf"]),
        };
        // The Symbols shelf keeps the scope he used last.
        if (shelf == Some(true) || self.parts_place.as_deref().is_some_and(|p| p.shelf_symbols))
            && let Some(s) = scope
        {
            self.settings.symbols_scope = Some(s.word().to_owned());
            self.save_settings();
        }
        let last_scope = (self.settings.symbols_scope.as_deref())
            .and_then(|w| PartScope::ALL.into_iter().find(|s| s.word() == w));
        if scope == Some(PartScope::Import)
            && self.import_set().is_some()
            && let Some(out) = self.parts_ask("parts.find", p, false)
        {
            return out;
        }
        let Some(place) = self.parts_place.as_deref_mut() else {
            return Outcome::refused(key!("reason-no-parts-place"));
        };
        if let Some(symbols) = shelf
            && symbols != place.shelf_symbols
        {
            place.shelf_symbols = symbols;
            if symbols && let Some(s) = last_scope {
                place.scope = s;
            }
        }
        if let Some(t) = text {
            place.query = t;
        }
        if let Some(s) = scope {
            // This import shows the set and its first step in the middle, in place of the open part or parts.
            if s == PartScope::Import {
                if place.set.is_none() {
                    return Outcome::refused(key!("reason-no-import-set"));
                }
                place.sheet = None;
                place.many = None;
                place.shelf_symbols = false;
            }
            place.scope = s;
        }
        if let Some(k) = kind {
            place.kind = (k != "all").then_some(k);
        }
        if let Some(m) = maker {
            place.maker = (m != "all").then_some(m);
        }
        if let Some(l) = lacking {
            place.lacking = l;
        }
        // A group of the list folded shut, or opened again.
        if let Some(id) = fold
            && !place.folded.remove(&id)
        {
            place.folded.insert(id);
        }
        self.parts_refresh();
        Outcome::Done
    }

    /// New part… with What is it? brought into view at its group `group` (Fluid ▸ New pneumatic part…).
    pub(crate) fn act_discipline_part_new(&mut self, group: ew_api::parts::StartGroup) -> Outcome {
        self.act_parts_new(&Map::from_iter([("group".to_owned(), Value::from(group.name()))]))
    }

    /// `parts.new {start?, like?, group?, symbol?, bus?, field?}` (New part…, a card of What is it?, Another like it, A part
    /// like it…, New cable type…, New bus cable…, New plug…, a station's New part…): a new part's sheet in the place.
    /// Without a start it asks What is it? first, brought into view at its group `group` (`pneumatics`, doc 07 §5.14
    /// rule 10; another name is refused); `start` begins the sheet as that start of [`ew_api::parts::STARTS`]
    /// presets it; `like` starts it as the open part but for its number, with no part open it asks for the part to
    /// start from; `symbol` draws it with a saved symbol; `bus` makes the cable or the plug (start `plug`) for that bus,
    /// and Save returns to the bus line's form's field `field`. From Choose part… for a device whose function a
    /// pneumatic card is for, that card's sheet opens at once with the device's function and symbol (doc 07 §5.14 rule
    /// 11).
    pub(crate) fn act_parts_new(&mut self, p: &Map<String, Value>) -> Outcome {
        let symbol = or_return!(string_param(p, "symbol")).map(str::to_owned);
        let start = match or_return!(string_param(p, "start")) {
            None => None,
            Some(name) => match start_named(name) {
                Some(s) => Some(s),
                None => return failed(key!("error-bad-param"), &["start"]),
            },
        };
        let group = match or_return!(string_param(p, "group")) {
            None => None,
            Some(name) => match ew_api::parts::StartGroup::named(name) {
                Some(g) => Some(g),
                None => return failed(key!("error-bad-param"), &["group"]),
            },
        };
        let like = flag(p, "like");
        let for_field = or_return!(string_param(p, "for_field")).map(str::to_owned);
        // A part made in passing opens over the sheet, which waits; another takes the place of what is shown.
        if for_field.is_none() {
            let set = self.set_shown();
            if let Some(out) = self.parts_ask("parts.new", p, set) {
                return out;
            }
            if set {
                let _ = self.discard_set();
            }
        }
        let Some(session) = self.parts_session() else {
            return Outcome::refused(key!("reason-no-project"));
        };
        let open = self.parts_place.as_deref().and_then(|p| p.sheet.as_ref());
        // Choose part…'s New part… for a device: the card its function is for, where a pneumatic card is.
        let device = match &self.dialog {
            Some(Dialog::Parts(PartsDialog::PartChoose(c)))
                if matches!(c.target, PartTarget::Devices { .. }) =>
            {
                c.query.function
            }
            _ => None,
        };
        let for_device = device
            .filter(|_| symbol.is_none() && start.is_none() && !like)
            .and_then(|f| session.new_part_for_function(f));
        let made = match (&symbol, start, like) {
            _ if for_device.is_some() => for_device.expect("checked"),
            (Some(address), _, _) => session.new_part_draft_for_symbol(address),
            (None, Some(start), _) => session.start_sheet(start),
            (None, None, true) if open.is_some() => {
                let held = &open.expect("checked").sheet;
                session.new_part_draft_copying(held).map(|mut d| {
                    let _ = session.set_draft_field(&mut d, "part_number", "");
                    d.messages.clear();
                    d
                })
            }
            (None, None, _) => {
                // What is it?, or the part to start from: the place asks before a sheet opens.
                self.enter_place();
                if let Some(place) = self.parts_place.as_deref_mut() {
                    place.sheet = None;
                    place.asking = Some(if like { Asking::LikeWhich } else { Asking::WhatIsIt });
                    place.asked_at = (group, place.asked_at.1 + 1);
                }
                return Outcome::Done;
            }
        };
        let mut sheet = match made {
            Ok(d) => d,
            Err(e) => return draft_refusal(e),
        };
        let set = |sheet: &mut PartSheet, f: &str, v: &str| {
            let _ = session.set_draft_field(sheet, f, v);
        };
        let bus_part = match or_return!(string_param(p, "bus")) {
            None => None,
            Some(bus) => {
                let plug = start.is_some_and(|s| s.name == "plug");
                let field = match or_return!(string_param(p, "field")) {
                    Some("plug_a") => "plug_a",
                    Some("plug_b") => "plug_b",
                    _ if plug => "plug_a",
                    _ => "part",
                };
                if plug {
                    for (f, v) in [("bus.0.bus", bus), ("bus.0.termination", "")] {
                        set(&mut sheet, f, v);
                    }
                } else {
                    set(&mut sheet, "cable.bus", bus);
                }
                let made = BusPart {
                    plug,
                    field,
                    angled: false,
                    socket: false,
                };
                if plug {
                    let words = plug_description(&sheet, made);
                    set(&mut sheet, "description", &words);
                }
                Some(made)
            }
        };
        // A part made in passing: the open sheet waits under it with the field that takes it.
        if let Some(field) = for_field
            && let Some(place) = self.parts_place.as_deref_mut()
            && let Some(waiting) = place.sheet.take()
        {
            place.under.push((waiting, field));
        }
        // From the symbol editor, its view is left with its draft kept (as Close editor does).
        if symbol.is_some()
            && let Some(editor) = &mut self.symbol_editor
        {
            editor.shown = false;
        }
        self.enter_place();
        self.open_sheet(sheet, bus_part);
        Outcome::Done
    }

    /// The open sheet, mutably.
    pub(super) fn open_mut(&mut self) -> Option<&mut OpenSheet> {
        self.parts_place.as_deref_mut()?.sheet.as_mut()
    }

    /// After a text of the open sheet changed: changed, and what it lacks again.
    pub(super) fn sheet_changed(&mut self) {
        let (Some(session), Some(place)) = self.parts_session_mut() else {
            return;
        };
        if let Some(open) = place.sheet.as_mut() {
            open.changed = true;
            open.saved = false;
            open.error = None;
            // While a field's text does not read, or a table row is not filled in yet, Ready for stays as it was: it
            // says what the part lacks, not what the part as it was opened lacks (and the sheet does not jump).
            if session.sheet_reads(&open.sheet) {
                session.reread(&mut open.sheet);
                open.lacks = session.sheet_lacks(&open.sheet);
                open.ready = session.sheet_ready(&open.sheet);
                open.missing = missing_words(&session.names_missing(open.sheet.read()));
                open.proposed_category = session.proposed_category(&open.sheet);
            }
            open.not_taken = not_taken(session, &place.origin, open);
            open.piece_symbols = piece_symbols_of(session, &open.sheet);
        }
    }

    /// `parts.piece_filter {piece, text}`: what is typed at the top of What it is of piece `piece` (from 1) narrows its
    /// list ([`OpenSheet::piece_choices`]), as the picker's filter narrows the picker; an empty text makes it whole.
    pub(crate) fn act_parts_piece_filter(&mut self, p: &Map<String, Value>) -> Outcome {
        let piece = match crate::shell::bulk::uint_param(p, "piece") {
            Ok(Some(n)) if n >= 1 => usize::try_from(n - 1).unwrap_or(usize::MAX),
            Ok(_) => return failed(key!("error-bad-param"), &["piece"]),
            Err(e) => return e,
        };
        let text = match string_param(p, "text") {
            Ok(t) => t.unwrap_or_default().to_owned(),
            Err(e) => return e,
        };
        let Some(open) = self.open_mut() else {
            return Outcome::refused(key!("reason-no-part-open"));
        };
        if piece >= open.sheet.pieces.len() {
            return failed(key!("error-bad-param"), &["piece"]);
        }
        open.piece_filter = (!text.is_empty()).then_some((piece, text));
        Outcome::Done
    }

    /// `parts.field {field, value}`: sets one field of the open sheet; a message shows under the field. A part that is
    /// not the person's own refuses in words: he makes his own from it.
    pub(crate) fn act_parts_field(&mut self, p: &Map<String, Value>) -> Outcome {
        let (field, value) = match (string_param(p, "field"), string_param(p, "value")) {
            (Ok(Some(f)), Ok(Some(v))) => (f.to_owned(), v.to_owned()),
            (Ok(None), _) => return failed(key!("error-missing-param"), &["field"]),
            (_, Ok(None)) => return failed(key!("error-missing-param"), &["value"]),
            (Err(e), _) | (_, Err(e)) => return e,
        };
        // Several parts selected: the value goes to all of them.
        if self.many_sheet().is_some() {
            return self.many_field(&field, &value);
        }
        // The drawing's short sheet: its name and what it is.
        if let Some(key) = field.strip_prefix("symbol.")
            && self.symbol_editor().is_some()
        {
            return match self.set_symbol_field(key, &value) {
                Ok(()) => Outcome::Done,
                Err(why) => Outcome::Failed {
                    message: strings::render(&why),
                },
            };
        }
        let (Some(session), Some(place)) = self.parts_session_mut() else {
            return Outcome::refused(key!("reason-no-parts-place"));
        };
        let session = &*session;
        let Some(open) = place.sheet.as_mut() else {
            return Outcome::refused(key!("reason-no-part-open"));
        };
        if !open.editable() {
            return Outcome::refused(key!("reason-part-not-yours"));
        }
        // A part is no project's: what is typed into its sheet goes by the window's decimal mark.
        open.sheet.comma = Some(crate::strings::LengthOf::Library.comma());
        // A piece's What it is chosen: its list is whole again.
        if field.starts_with("pieces[") && field.ends_with("].what") {
            open.piece_filter = None;
        }
        // A new plug's cable outlet and programming socket are words of its description, which follows them, its
        // bus and its terminating resistor.
        if let Some(mut plug) = open.bus_part.filter(|b| b.plug) {
            match field.as_str() {
                "plug.angled" => plug.angled = value == "true",
                "plug.socket" => plug.socket = value == "true",
                _ => {}
            }
            open.bus_part = Some(plug);
            if !field.starts_with("plug.")
                && let Err(PartDraftError::Refused(_)) =
                    session.set_draft_field(&mut open.sheet, &field, &value)
            {
                return failed(key!("error-part-field"), &[&field]);
            }
            if field.starts_with("plug.") || field.starts_with("bus.") {
                let words = plug_description(&open.sheet, plug);
                let _ = session.set_draft_field(&mut open.sheet, "description", &words);
            }
            self.sheet_changed();
            return Outcome::Done;
        }
        // A module starts without a bus interface: the port a station's start put in goes when the role is made
        // Module, while it is as the start made it.
        if field == "plc.role" && value == "module" && open.sheet.new && open.sheet.port_as_started() {
            open.sheet.remove_bus_row(0);
        }
        // The front's imported outline is removed by an empty text.
        if field == "mech.front_2d" {
            if !value.is_empty() || !open.sheet.remove_outline() {
                return failed(key!("error-part-field"), &[&field]);
            }
            self.sheet_changed();
            return Outcome::Done;
        }
        let out = match session.set_draft_field(&mut open.sheet, &field, &value) {
            Err(PartDraftError::Refused("error-part-field")) => failed(key!("error-part-field"), &[&field]),
            // A refusal that says what is the matter (a section a part held already keeps, FT-2546).
            Err(e @ PartDraftError::Refused(_)) => super::part_dialog::draft_refusal(e),
            Err(PartDraftError::Command(e)) => Outcome::Failed {
                message: crate::shell::tools::command_error_words(&e),
            },
            Ok(()) | Err(PartDraftError::Field(_)) => Outcome::Done,
        };
        if out == Outcome::Done {
            self.sheet_changed();
        }
        out
    }

    /// `parts.row {table, remove?}`: adds a row to the open sheet's table `table` (`accessories`, `variants`,
    /// `mech.holes`, `sections.enclosure.doors`, …, `bus` the network ports), or removes row `remove` (1-based).
    /// `parts.row {group}` adds a group of the contents list's offer (`ports`, `plc`: `PartSheet::groups_to_add`),
    /// which the sheet then shows empty.
    pub(crate) fn act_parts_row(&mut self, p: &Map<String, Value>) -> Outcome {
        if let Some(name) = or_return!(string_param(p, "group")) {
            let Some(open) = self.open_mut() else {
                return Outcome::refused(key!("reason-no-part-open"));
            };
            if !open.editable() {
                return Outcome::refused(key!("reason-part-not-yours"));
            }
            let Some(group) =
                ew_api::part_fields::Group::named(name).filter(|g| open.sheet.groups_to_add().contains(g))
            else {
                return failed(key!("error-bad-param"), &["group"]);
            };
            open.sheet.added.push(group);
            return Outcome::Done;
        }
        let table = match string_param(p, "table") {
            Ok(Some(t)) => t.to_owned(),
            Ok(None) => return failed(key!("error-missing-param"), &["table"]),
            Err(e) => return e,
        };
        let remove = match p.get("remove") {
            None => None,
            Some(v) => match v
                .as_u64()
                .and_then(|i| usize::try_from(i).ok())
                .filter(|i| *i >= 1)
            {
                Some(i) => Some(i - 1),
                None => return failed(key!("error-bad-param"), &["remove"]),
            },
        };
        let Some(open) = self.open_mut() else {
            return Outcome::refused(key!("reason-no-part-open"));
        };
        if !open.editable() {
            return Outcome::refused(key!("reason-part-not-yours"));
        }
        let changed = open.changed;
        let done = if table == "documents" {
            if !open.sheet.section_editable(Group::Documents) {
                return Outcome::refused(key!("reason-part-not-yours"));
            }
            match remove {
                None => {
                    open.sheet.add_web_document();
                    true
                }
                Some(i) => open.sheet.remove_document(i),
            }
        } else if table == "bus" {
            match remove {
                None => {
                    open.sheet.add_bus_row();
                    true
                }
                Some(i) => open.sheet.remove_bus_row(i),
            }
        } else if table == "pieces" {
            match remove {
                None => {
                    open.sheet.add_piece();
                    true
                }
                Some(i) => open.sheet.remove_piece(i),
            }
        } else {
            let editable = open
                .sheet
                .table(&table)
                .is_some_and(|t| open.sheet.section_editable(t.group));
            if !editable {
                return failed(key!("error-part-field"), &[&table]);
            }
            match remove {
                None => open.sheet.add_table_row(&table),
                Some(i) => open.sheet.remove_table_row(&table, i),
            }
        };
        if !done {
            return failed(
                key!("error-bad-param"),
                &[if remove.is_some() { "remove" } else { "table" }],
            );
        }
        self.sheet_changed();
        // A row nothing is typed in yet, added or taken away again, leaves nothing to save.
        if let (Some(session), Some(place)) = self.parts_session_mut()
            && let Some(open) = place.sheet.as_mut()
        {
            open.changed = changed || !session.sheet_unchanged(&open.sheet);
        }
        Outcome::Done
    }

    /// `parts.outline {path?}` (Import outline… of In the cabinet, doc 07 §5.4): the front outline of the DXF drawing at
    /// `path` into the open sheet, drawn instead of the front's shape; without `path` the file dialog asks. Refused in
    /// words where the part is not the person's to change, the file cannot be read or holds no line; Save writes it.
    /// What the import left out stands in the section's Import report ([`OpenSheet::outline_report`]).
    pub(crate) fn act_parts_outline(&mut self, p: &Map<String, Value>) -> Outcome {
        let path = match string_param(p, "path") {
            Err(e) => return e,
            Ok(Some(path)) => std::path::PathBuf::from(path),
            Ok(None) => return self.need_path("parts.outline", Prompt::OpenOutline, "path", p),
        };
        let (Some(session), Some(place)) = self.parts_session_mut() else {
            return Outcome::refused(key!("reason-no-parts-place"));
        };
        let Some(open) = place.sheet.as_mut() else {
            return Outcome::refused(key!("reason-no-part-open"));
        };
        match session.draft_outline_import(&mut open.sheet, &path) {
            Ok(notes) => {
                open.outline_notes = notes;
                self.sheet_changed();
                Outcome::Done
            }
            Err(why) => {
                let message = strings::render(&why);
                open.error = Some(SheetRefusal { field: None, why });
                self.said_at(crate::shell::said::Said::Sheet);
                Outcome::Failed { message }
            }
        }
    }

    /// `parts.discard`: the open part as it was opened (a new part's sheet closes), and what its fields hold.
    pub(crate) fn act_parts_discard(&mut self) -> Outcome {
        let dropped = self.parts_typed();
        self.forget_typed(crate::shell::typed::Field::in_parts);
        if self.symbol_editor().is_some() {
            let out = self.discard_drawing();
            // A text dropped is a change discarded, also where the drawing stands as it was saved.
            return if dropped { Outcome::Done } else { out };
        }
        if self.set_shown() {
            return self.discard_set();
        }
        if self.many_sheet().is_some() {
            return self.reopen_many();
        }
        let Some(open) = self.parts_place.as_deref().and_then(|p| p.sheet.as_ref()) else {
            return Outcome::refused(key!("reason-no-part-open"));
        };
        if open.sheet.new {
            if let Some(place) = self.parts_place.as_deref_mut() {
                place.sheet = None;
            }
            return Outcome::Done;
        }
        let copy = open.sheet.copy;
        let source = open.sheet.source;
        let Some(session) = self.parts_session() else {
            return Outcome::Done;
        };
        let again = match source {
            Some((l, i)) => session.library_part_draft(l, i),
            None => session.part_draft(copy),
        };
        match again {
            Ok(sheet) => {
                self.open_sheet(sheet, None);
                Outcome::Done
            }
            Err(_) => Outcome::refused(key!("reason-part-edit-target")),
        }
    }

    /// `parts.own` (Make my own from it): a new part's sheet with everything the open part has but its number and
    /// maker, which are his to give; Save makes it a part of My parts, and Save and use for gives it to everything of
    /// the project that uses the part it was made from (`Session::part_uses`): its devices, the strips it stands in, a
    /// rail, the workshop stock. Opened for another purpose (a chooser, a form, a part made in passing) it goes where
    /// that purpose says.
    pub(crate) fn act_parts_own(&mut self) -> Outcome {
        if self.symbol_editor().is_some() {
            return self.own_drawing();
        }
        let Some((place, open)) = (self.parts_place.as_deref()).and_then(|p| Some((p, p.sheet.as_ref()?)))
        else {
            return Outcome::refused(key!("reason-no-part-open"));
        };
        let Some(session) = self.parts_session() else {
            return Outcome::Done;
        };
        let to_the_project =
            place.under.is_empty() && matches!(place.origin, Origin::Project | Origin::Finding { .. });
        let instead = (to_the_project && !open.read_only)
            .then(|| used_words(&session.part_uses(open.sheet.copy)))
            .flatten()
            .map(|words| (open.sheet.copy, words));
        let use_first = instead.is_some() && place.came_for == Some(open.sheet.copy);
        let mut sheet = match session.new_part_draft_copying(&open.sheet) {
            Ok(s) => s,
            Err(e) => return draft_refusal(e),
        };
        for field in ["part_number", "manufacturer"] {
            let _ = session.set_draft_field(&mut sheet, field, "");
        }
        sheet.messages.clear();
        self.open_sheet(sheet, None);
        if let Some(open) = self.open_mut() {
            open.instead = instead;
            open.use_first = use_first;
        }
        self.ask_devices();
        Outcome::Done
    }

    /// `parts.keep` (Keep in my parts): the open part, only in this project, written into My parts with the parts only
    /// in this project that it names, and the project's devices given those parts of his (one undo step); the toast
    /// names the parts kept with it.
    pub(crate) fn act_parts_keep(&mut self) -> Outcome {
        if let Some(out) = self.parts_ask("parts.keep", &Map::new(), false) {
            return out;
        }
        self.forget_refusal();
        let Some((copy, title)) = self
            .parts_place
            .as_deref()
            .and_then(|p| p.sheet.as_ref())
            .filter(|o| o.lives == Lives::OnlyHere)
            .map(|o| (o.sheet.copy, o.title()))
        else {
            return Outcome::refused(key!("reason-part-keep"));
        };
        let (Some(session), _) = self.parts_session_mut() else {
            return Outcome::refused(key!("reason-no-project"));
        };
        let kept = match session.keep_in_my_parts(&[copy]) {
            Ok(k) => k,
            Err(e) => return self.save_refused(e),
        };
        let out = (kept.command.as_ref()).map_or(Outcome::Done, |command| self.run_commit(command));
        if out == Outcome::Done {
            self.libraries_changed();
            if let (Some(session), Some(to)) = (self.parts_session(), kept.copies.first())
                && let Ok(sheet) = session.part_draft(*to)
            {
                self.open_sheet(sheet, None);
            }
            self.parts_refresh();
            let mut toast = if kept.with.is_empty() {
                strings::format(key!("toast-part-kept"), &[&title])
            } else {
                strings::format(key!("toast-part-kept-with"), &[&title, &kept.with.join(", ")])
            };
            // My parts held it already, otherwise: nothing was written there, and the devices have what it says.
            for there in &kept.as_there {
                let fields: Vec<String> = (card_fields(self.parts_session(), &there.fields).iter())
                    .map(super::dialogs::field_changed)
                    .collect();
                let said = if there.newer {
                    key!("toast-part-kept-newer")
                } else {
                    key!("toast-part-kept-there")
                };
                if fields.is_empty() {
                    continue;
                }
                let line = strings::format(said, &[&there.part, &fields.join("; ")]);
                if there.part == title && kept.with.is_empty() {
                    toast = line;
                } else {
                    toast = format!("{toast} {line}");
                }
            }
            self.notify(toast, kept.command.is_some());
        }
        out
    }

    /// What the project's window shows that Parts hides while it shows its list and sheet: the panes in front (each
    /// pane the layout holds that is shown in its place, not the tabs behind it nor their order), the tool and the
    /// page; `None` while Parts does not show, or shows a drawing (which refuses the window's other commands itself).
    pub(in crate::shell) fn behind_parts(&self) -> Option<(Vec<PaneKind>, &'static str, usize)> {
        (self.screen() == Screen::Parts && self.symbol_editor().is_none()).then(|| {
            let layout = &self.panes.layout;
            let mut shown: Vec<PaneKind> = (layout.panes().into_iter())
                .filter(|p| layout.shown_in_place_of(*p) == Some(*p))
                .collect();
            shown.sort_by_key(|p| p.key());
            (shown, self.tool().name(), self.page_index())
        })
    }

    /// Closing step of a dispatch: Parts gives way when the command that ran, one of the project's window, changed what
    /// the window shows behind it. `behind` is what it showed before the command ([`Self::behind_parts`]); with
    /// changes not saved, Back asks first.
    pub(in crate::shell) fn give_way(
        &mut self,
        outcome: &Outcome,
        behind: Option<(Vec<crate::layout::PaneKind>, &'static str, usize)>,
    ) {
        if *outcome == Outcome::Done
            && let Some(before) = behind
            && self.has_project()
            && self.behind_parts().is_some_and(|now| now != before)
        {
            let _ = self.act_parts_back(&Map::new());
        }
    }
}

/// What was typed in Parts and not saved: the open part's heading, or the numbers of the parts selected together.
fn unsaved(place: &crate::shell::parts_place_state::PartsPlace) -> Option<String> {
    match (place.sheet.as_ref(), place.many.as_deref()) {
        (Some(open), _) if open.changed => Some(open.title()),
        (_, Some(many)) if many.changed => {
            let numbers: Vec<String> = many.numbers().into_iter().map(|(n, _)| n).collect();
            Some(numbers.join(", "))
        }
        _ => None,
    }
}

/// The file of the set an import brought whose parts are not in My parts yet: some are to save, or its columns do not
/// read yet.
fn set_unsaved(place: &crate::shell::parts_place_state::PartsPlace) -> Option<String> {
    let set = place.set.as_deref()?;
    (set.set.is_none() || set.to_save() > 0).then(|| set.heading())
}

/// Whether My parts holds the item of `sheet` too, a part that `lives` only in this project.
fn is_mine_too(session: &ew_api::Session, sheet: &PartSheet, lives: &Lives) -> bool {
    *lives == Lives::OnlyHere && sheet.source.is_some_and(|(_, item)| session.in_my_parts(item))
}

/// The open sheet, or the sheets of several, with nothing typed on them, read again where the part they show is
/// otherwise now (after a Save, an Undo, an update; doc 07 §5.8), where they are scrolled to.
fn read_again(session: &ew_api::Session, place: &mut PartsPlace) {
    if let Some(open) = place.sheet.as_mut().filter(|o| !o.changed && !o.sheet.new)
        && let Some(sheet) = session.draft_read_again(&open.sheet)
    {
        open.missing = missing_words(&session.names_missing(sheet.read()));
        open.piece_symbols = piece_symbols_of(session, &sheet);
        open.named = named_offers(session, &sheet);
        open.proposed_category = session.proposed_category(&sheet);
        open.lives = session.sheet_lives(&sheet);
        open.mine_too = is_mine_too(session, &sheet, &open.lives);
        open.used_by = session.part_users(sheet.copy);
        open.saved = false;
        open.sheet = sheet;
    }
    if let Some(many) = place.many.as_deref_mut().filter(|m| !m.changed) {
        for (sheet, _) in &mut many.sheets {
            if let Some(now) = session.draft_read_again(sheet) {
                *sheet = now;
            }
        }
        let plain: Vec<PartSheet> = many.sheets.iter().map(|(s, _)| s.clone()).collect();
        many.fields = ew_api::parts_many::shared_fields(&plain);
    }
}

/// What uses a part, in words, for Save and use for ("-101W1", "3 devices", "-X1 and the workshop stock"): one device or
/// strip by its tag, several counted; `None` where nothing uses it.
fn used_words(uses: &ew_api::parts::PartUses) -> Option<String> {
    let counted = |of: &[(Uuid, String)], key: strings::Key<'static>| match of {
        [] => None,
        [(_, tag)] => Some(tag.clone()),
        many => Some(strings::format(key, &[&many.len().to_string()])),
    };
    let words: Vec<String> = counted(&uses.devices, key!("part-choose-target-devices"))
        .into_iter()
        .chain(counted(&uses.strips, key!("part-choose-target-strips")))
        .chain(uses.others.iter().map(strings::render))
        .collect();
    (!words.is_empty()).then(|| strings::and_list(&words))
}

/// Whether the action `id` is one of the Parts place's own, by its namespace: the place's (`parts.*`) and its card's
/// (`preview.*`, the card of a Save stands beside the sheet). Such a command stays in Parts whatever it changes in the
/// project's window ([`ShellModel::dispatch`](crate::shell::ShellModel::dispatch)).
pub(in crate::shell) fn belongs_to_parts(id: &str) -> bool {
    id.starts_with("parts.") || id.starts_with("preview.")
}

impl Area<State> {
    /// `parts.back {save?, discard?, show?}`: returns to where the person came from: the part dialog with the open part
    /// under its cursor, the form that asked for a part, else the project's window; with `show`, that device on its page
    /// (the heading's "-102Q1 uses it"). While the open part has changes not saved the window asks Save, Discard or
    /// Stay first (a script is refused in words); `save` saves and then leaves, `discard` leaves without them.
    pub(crate) fn act_parts_back(&mut self, p: &Map<String, Value>) -> Outcome {
        if !flag(p, "discard")
            && let Some(out) = self.leave_parts_typed("parts.back")
        {
            return out;
        }
        if self.symbol_editor().is_some() {
            return self.back_from_drawing();
        }
        let Some(place) = self.parts_place.as_deref() else {
            return Outcome::refused(key!("reason-no-parts-place"));
        };
        // The set of an import goes with the place, not with a part made in passing.
        let set = || set_unsaved(place).filter(|_| place.under.is_empty());
        let sheet = unsaved(place);
        let then_set = sheet.is_some() && set().is_some();
        if let Some(number) = sheet.or_else(set) {
            self.show_set_unsaved();
            if flag(p, "save") {
                // Save, then leave once it saved; a refusal stays on the sheet, said under it.
                self.dialog = None;
                let out = self.act_parts_save(&Map::new());
                // A Save that asks first stays: its question is open over the sheet.
                if out != Outcome::Done || self.save_waits() {
                    return out;
                }
                if self.parts_place.is_none() {
                    // Save and use for, or a form's part: the place gave way already.
                    return Outcome::Done;
                }
                if then_set {
                    return self.act_parts_back(&Map::new());
                }
            } else if flag(p, "discard") {
                if then_set && self.mode == crate::shell::Mode::Gui {
                    self.dialog = None;
                    let _ = self.act_parts_discard();
                    return self.act_parts_back(&Map::new());
                }
            } else {
                return match self.mode {
                    crate::shell::Mode::Headless => Outcome::refused(key!("reason-parts-unsaved")),
                    crate::shell::Mode::Gui => {
                        let set = self.set_shown();
                        self.open_dialog(Dialog::Parts(PartsDialog::ConfirmLeavePart {
                            number,
                            set,
                            next: None,
                        }))
                    }
                };
            }
        }
        self.dialog = None;
        if let Some((waiting, field)) = self.parts_place.as_deref_mut().and_then(|p| p.under.pop()) {
            return self.back_to_waiting(waiting, &field, None);
        }
        let show = string_param(p, "show").ok().flatten().map(str::to_owned);
        let place = *self.parts_place.take().expect("checked");
        self.parts_alone = None;
        // A drawing in hand stays in hand, not shown.
        if let Some(editor) = &mut self.symbol_editor {
            editor.shown = false;
        }
        match place.origin {
            Origin::Project
            | Origin::Station
            | Origin::Browser
            | Origin::Finding { .. }
            | Origin::Drive { .. } => {}
            Origin::Chooser(c) => {
                let _ = self.open_dialog(Dialog::Parts(PartsDialog::PartChoose(c)));
                self.part_refresh();
            }
            Origin::Form(f) => {
                let _ = self.return_dialog(Dialog::Form(*f));
            }
        }
        // The heading's "-102Q1 uses it": the device on its page.
        if let Some(device) = show {
            return run_handler!(
                self,
                "nav.show",
                &Map::from_iter([("record".to_owned(), Value::String(device))])
            );
        }
        Outcome::Done
    }

    /// `parts.remove {confirm?}` (Remove…): takes the open part out of My parts (the project keeps its copy, the toast
    /// names its devices), or the project's copy out of the project when no device uses it: a part that is only there
    /// (one taken out of My parts before is), or one of a library, which still offers it. Undo does not bring a part
    /// of My parts back, so without `confirm` the window asks first and a script is refused in words. A part that is
    /// not his and not in the project is refused in words.
    pub(crate) fn act_parts_remove(&mut self, p: &Map<String, Value>) -> Outcome {
        let Some(open) = self.parts_place.as_deref().and_then(|p| p.sheet.as_ref()) else {
            return Outcome::refused(key!("reason-no-part-open"));
        };
        let (copy, number, lives) = (
            open.sheet.copy,
            open.sheet.text("part_number").to_owned(),
            open.lives.clone(),
        );
        let from_project = match lives {
            Lives::OnlyHere | Lives::NotMine { .. } => true,
            Lives::Mine | Lives::New => false,
        };
        match lives {
            _ if from_project => {
                let cmd = DeletePartCopy {
                    copy: Id::from_uuid(copy),
                };
                let out = self.run_commit(&cmd);
                if out == Outcome::Done {
                    if let Some(place) = self.parts_place.as_deref_mut() {
                        place.sheet = None;
                    }
                    self.parts_refresh();
                    let said = match lives {
                        Lives::NotMine { .. } => key!("part-removed-project"),
                        _ => key!("part-deleted"),
                    };
                    self.notify(strings::format(said, &[&number]), false);
                }
                out
            }
            Lives::Mine => {
                let Some((library, item)) = self.mine_item(copy) else {
                    return Outcome::refused(key!("reason-part-not-own"));
                };
                if !flag(p, "confirm") {
                    return match self.mode {
                        crate::shell::Mode::Headless => failed(key!("error-part-remove-confirm"), &[]),
                        crate::shell::Mode::Gui => {
                            self.open_dialog(Dialog::Parts(PartsDialog::ConfirmRemovePart { number }))
                        }
                    };
                }
                let (Some(session), _) = self.parts_session_mut() else {
                    return Outcome::refused(key!("reason-no-parts-place"));
                };
                let removed = match session.remove_own_part(library, item) {
                    Ok(r) => r,
                    Err(e) => return draft_refusal(e),
                };
                if matches!(
                    &self.dialog,
                    Some(Dialog::Parts(PartsDialog::ConfirmRemovePart { .. }))
                ) {
                    self.dialog = None;
                }
                if let Some(place) = self.parts_place.as_deref_mut() {
                    place.sheet = None;
                }
                self.libraries_changed();
                self.parts_refresh();
                let text = if removed.devices.is_empty() {
                    strings::format(key!("part-removed-own"), &[&removed.number])
                } else {
                    strings::format(
                        key!("part-removed-own-kept"),
                        &[&removed.number, &removed.devices.join(", ")],
                    )
                };
                self.notify(text, false);
                Outcome::Done
            }
            _ => Outcome::refused(key!("reason-part-not-own")),
        }
    }

    /// The library and item of the open part of My parts `copy` (held, or a library part opened from the list).
    fn mine_item(&self, copy: Uuid) -> Option<(Uuid, Uuid)> {
        let session = self.parts_session()?;
        let open = self.parts_place.as_deref()?.sheet.as_ref()?;
        let held = {
            let q = session.query();
            copy.to_string().parse().ok().and_then(|id| {
                q.parts()
                    .get(id)
                    .map(|c| (c.library_id.as_uuid(), c.item_id.as_uuid()))
            })
        };
        let (library, item) = held.or(open.sheet.source)?;
        session.own_part_number(library, item)?;
        Some((library, item))
    }

    /// `parts.save {another?, confirm?, use?}` (Save, Save and use for): saves the open part where it lives, in one step
    /// (doc 07 §5.4). A new part goes into My parts and the project at once (with `use`, one made from a part that devices
    /// use is then given to them, as Replace gives it, and the place gives way; from the part dialog it is given to the
    /// devices it was chosen for; from a form, the form is back with it chosen; with `another`, a new cable type's next
    /// size opens; `use` where those devices cannot take it is refused in the words the part dialog greys it with, and
    /// nothing is saved); a part of My parts writes its next version there and brings the project's copy to it; a part only in
    /// this project is corrected in place. Where that changes what is drawn or connected, Save asks first: a dialog in
    /// the window, a refusal in words to a script, which `confirm` answers. A field that does not parse refuses at its
    /// field; a part that is not his is refused in words.
    pub(crate) fn act_parts_save(&mut self, p: &Map<String, Value>) -> Outcome {
        if self.symbol_editor().is_some() {
            return self.save_drawing();
        }
        if self.set_shown() {
            return self.save_set();
        }
        let confirm = flag(p, "confirm");
        if confirm {
            self.dialog = None;
        }
        if self.many_sheet().is_some() {
            return self.save_many(confirm);
        }
        self.forget_refusal();
        let Some(open) = self.parts_place.as_deref().and_then(|p| p.sheet.as_ref()) else {
            return Outcome::refused(key!("reason-no-part-open"));
        };
        if flag(p, "use")
            && let Some(why) = &open.not_taken
        {
            return Outcome::Refused { reason: why.clone() };
        }
        let out = match open.lives {
            Lives::New => self.parts_save_new(flag(p, "another"), flag(p, "use")),
            Lives::Mine => self.parts_save_mine(confirm),
            Lives::OnlyHere => self.parts_save_here(confirm),
            Lives::NotMine { .. } => Outcome::refused(key!("reason-part-not-yours")),
        };
        // Saved: the heading says so until the sheet changes (a question still open saved nothing).
        if out == Outcome::Done
            && self.dialog.is_none()
            && let Some(open) = self.open_mut()
            && !open.changed
        {
            open.saved = true;
            self.box_too_wide();
        }
        out
    }

    /// After a Save: a device box wider than every drawing area of the project's schematic pages stands whole on none of
    /// them, which a toast says with its width and the widest area's, and the way (Arrange…).
    fn box_too_wide(&mut self) {
        let Some(session) = self.parts_session() else {
            return;
        };
        let Some(open) = self.parts_place.as_deref().and_then(|p| p.sheet.as_ref()) else {
            return;
        };
        let part = session.sheet_part(&open.sheet);
        let (Some(width), Some(area)) = (
            part.box_.as_ref().map(|b| b.width.0),
            session.widest_drawing_area(),
        ) else {
            return;
        };
        if width <= area {
            return;
        }
        // Each length as a sheet shows one, two decimals at most, in the window's mark.
        let mm = |nm: i64| ew_api::output::mm_sheet(i128::from(nm), strings::LengthOf::Library.comma());
        // A card is drawn in shares, a page each (doc 10 §3.6): the toast says how.
        let text = match open.sheet.wide_card(area) {
            Some((boxes, most, _)) => strings::format(
                key!("parts-box-too-wide-card"),
                &[
                    part.part_number.as_str(),
                    &mm(width),
                    &mm(area),
                    &boxes.to_string(),
                    &most.to_string(),
                ],
            ),
            None => strings::format(
                key!("parts-box-too-wide"),
                &[part.part_number.as_str(), &mm(width), &mm(area)],
            ),
        };
        self.notify(text, false);
    }

    /// Takes what the last refused Save or Keep said off the sheet, before the next one: where it still holds, that one
    /// finds it again. What the sheet itself says of a typed value stays.
    fn forget_refusal(&mut self) {
        if let Some(open) = self.open_mut()
            && let Some(said) = open.step_message.take()
        {
            open.sheet.messages.retain(|m| *m != said);
        }
    }

    /// Puts a refusal of Save under the open sheet, at its field when it names one, and returns it.
    fn save_refused(&mut self, e: PartDraftError) -> Outcome {
        let Some(open) = self.open_mut() else {
            return draft_refusal(e);
        };
        if let PartDraftError::Field(m) = &e
            && !open.sheet.messages.contains(m)
        {
            open.sheet.messages.retain(|x| x.field != m.field);
            open.sheet.messages.push(m.clone());
            open.step_message = Some(m.clone());
        }
        // A row's cell left empty is named by its column's word ("Name: Row 1 needs a value here…").
        let column = match &e {
            PartDraftError::Field(m) if m.text.key() == "error-part-cell-needed" => Some(m.field.clone()),
            _ => None,
        };
        // Where Save finds nothing to save on an already saved part, the sheet is no longer marked changed.
        if matches!(&e, PartDraftError::Refused("reason-part-unchanged")) && open.lives != Lives::New {
            open.changed = false;
        }
        open.error = Some(SheetRefusal {
            field: column,
            why: draft_why(&e),
        });
        // The window brings the cell the refusal names into view, once for this refusal.
        let at = match &e {
            PartDraftError::Field(m) => Some(m.field.clone()),
            _ => None,
        };
        open.refused = (open.refused.0 + 1, at);
        self.said_at(crate::shell::said::Said::Sheet);
        draft_refusal(e)
    }

    /// Save of a part of My parts ([`Self::save_own`]): its next version written and the project's copy brought to
    /// it in one step, or the question first where that changes what is drawn or connected.
    fn parts_save_mine(&mut self, confirm: bool) -> Outcome {
        let Some(open) = self.parts_place.as_deref().and_then(|p| p.sheet.as_ref()) else {
            return Outcome::Done;
        };
        let (title, sheet) = (open.title_text(), open.sheet.clone());
        let said = strings::format(key!("parts-saved-mine"), &[&strings::render(&title)]);
        match self.save_own(&[sheet], (&title, said), confirm) {
            Ok(out) => out,
            Err((_, e)) => self.save_refused(e),
        }
    }

    /// Save of a part only in this project: its correction (`part.edit_copy`, in place) committed at once, the toast
    /// naming the devices that use it; or the question first where it changes what is drawn or connected.
    fn parts_save_here(&mut self, confirm: bool) -> Outcome {
        let Some(session) = self.parts_session() else {
            return Outcome::Done;
        };
        let Some(open) = self.parts_place.as_deref().and_then(|p| p.sheet.as_ref()) else {
            return Outcome::Done;
        };
        let (title, title_text) = (open.title(), open.title_text());
        let plan = match session.part_edit_plan(&open.sheet) {
            Ok(plan) => plan,
            Err(e) => return self.save_refused(e),
        };
        // A correction the project refuses asks whatever `confirm` says: the question says why, and nothing is done.
        if plan.asks_first() && (!confirm || plan.refused.is_some()) {
            let card = PartCard {
                blocked: plan.refused.clone(),
                title: title_text,
                fields: card_fields(Some(session), &plan.fields),
                replaces: Vec::new(),
                devices: self.device_words(plan.devices.iter().map(|d| d.as_uuid())),
                pins: self.pin_lines(plan.pins.iter().map(|(d, c)| (d.as_uuid(), c))),
                removed: plan.bom_removed.clone(),
                added: plan.bom_added.clone(),
                changed: plan.bom_changed.clone(),
                lost: plan.lost.clone(),
                drawn: self.drawing_lines(plan.drawn.iter().map(|(d, c)| (d.as_uuid(), c)), &plan.kept),
                boxes: [
                    self.box_words(&plan.boxes, plan.undrawn.iter().map(|(d, n)| (d.as_uuid(), *n))),
                    self.symbol_words(&plan.symbols),
                    self.own_symbol_words(&plan.own_symbols),
                ]
                .concat(),
                cabinet: (plan.cabinet.clone(), plan.rail.clone()),
                keeps_only: plan.keeps_only(),
                kept: Vec::new(),
                stays: [plan.stays.clone(), plan.added_kept.clone()].concat(),
                saves: Vec::new(),
                held: Vec::new(),
            };
            return self.ask_save(card, confirm);
        }
        let looks = self.wire_looks();
        let out = self.run_commit(&plan.command);
        if out != Outcome::Done {
            return out;
        }
        let devices = self.device_words(plan.devices.iter().map(|d| d.as_uuid()));
        let said = if devices.is_empty() {
            strings::format(key!("parts-saved-here-unused"), &[&title])
        } else {
            strings::render(&strings::counted(
                crate::count_key!("parts-saved-here"),
                devices.len(),
                vec![
                    ew_api::TextArg::Plain(title.clone()),
                    ew_api::TextArg::Plain(devices.join(", ")),
                ],
            ))
        };
        // What the change did to the wires and to the devices, any contact kept without a piece, and an added part the
        // part no longer names, which stays on the devices that carry it: the toast says so.
        let said = std::iter::once(said)
            .chain(self.wires_changed(&looks, &[]))
            .chain(plan.kept.iter().map(strings::render))
            .chain(plan.added_kept.iter().map(strings::render))
            .collect::<Vec<_>>()
            .join(" ");
        self.notify(said, true);
        if let Some(open) = self.open_mut() {
            open.changed = false;
        }
        self.parts_refresh();
        Outcome::Done
    }

    /// Save of a new part: into My parts and the project (`Session::new_part_command`), in one undo step. From the part
    /// dialog the part is given to its devices and the place gives way to the page; from a form, the form is back with
    /// the part chosen; with `another` a new part like this one but for its number and its cross-section opens (the
    /// next size of a series); else the place shows the saved part.
    fn parts_save_new(&mut self, another: bool, for_devices: bool) -> Outcome {
        let alone = self.parts_without_project();
        let (Some(session), Some(place)) = self.parts_session_mut() else {
            return Outcome::Done;
        };
        let Some(open) = place.sheet.as_ref() else {
            return Outcome::Done;
        };
        let item = open.sheet.copy;
        // With no project the part goes into My parts alone (the library's ID kept to show it from there); else into
        // My parts and the project by the command.
        let made = if alone {
            (session.new_part_in_my_parts(&open.sheet))
                .map(|(lib, name)| (None, Some(name), Some(lib), Vec::new()))
        } else {
            (session.new_part_command(&open.sheet))
                .map(|made| (Some(made.command), made.library, None, made.with))
        };
        let (command, library, mine, with) = match made {
            Ok(made) => made,
            Err(e) => return self.save_refused(e),
        };
        let out = command.as_ref().map_or(Outcome::Done, |c| self.run_commit(c));
        if out != Outcome::Done {
            if let Some(open) = self.open_mut() {
                open.error = Some(SheetRefusal::of(&out, None));
                self.said_at(crate::shell::said::Said::Sheet);
            }
            return out;
        }
        let open = self
            .parts_place
            .as_deref_mut()
            .and_then(|p| p.sheet.take())
            .expect("checked");
        let number = open.sheet.text("part_number").trim().to_owned();
        let toast = match &library {
            // With no project open it is in My parts alone.
            Some(_) if alone => strings::format(key!("parts-saved-mine"), &[&number]),
            // The library as the window names it (My parts in its words).
            Some(name) if !with.is_empty() => strings::format(
                key!("toast-part-new-library-with"),
                &[&number, &strings::render(name), &with.join(", ")],
            ),
            Some(name) => strings::format(key!("toast-part-new-library"), &[&number, &strings::render(name)]),
            None => strings::format(key!("toast-part-new"), &[&number]),
        };
        // Use it now (doc 07 §5.14 rule 12): a pneumatic part a page places by itself, made in Parts itself (not in
        // passing for a form, the part dialog or a station's view, nor as one of a series), is placed from the toast.
        use ew_api::part_fields::PneuKind as K;
        let placed_by_itself = matches!(
            open.sheet.pneumatic_kind(),
            Some(
                K::Valve
                    | K::ValveTerminal
                    | K::Cylinder
                    | K::Gripper
                    | K::AirPreparation
                    | K::Flow
                    | K::Other
                    | K::Tube
            )
        );
        let in_place = self.parts_place.as_deref().is_some_and(|p| {
            p.under.is_empty()
                && matches!(
                    p.origin,
                    Origin::Project | Origin::Finding { .. } | Origin::Browser
                )
        });
        let use_now = (placed_by_itself && in_place && !another && !alone)
            .then(|| {
                self.session_offer(
                    "use_now",
                    key!("note-action-use-now"),
                    // By its item: another maker's part of the same number is not this one.
                    vec![("fluid.use_part", serde_json::json!({ "part": item.to_string() }))],
                )
            })
            .flatten();
        // Made from a part that devices or strips use and saved by itself: they can still be given it, in Replace, which
        // says what follows; it reaches no other use.
        let replaces = |from: &Uuid| {
            (self.parts_session()).is_some_and(|s| {
                let uses = s.part_uses(*from);
                uses.others.is_empty() && uses.devices.is_empty() != uses.strips.is_empty()
            })
        };
        let use_for = (open.instead.as_ref())
            .filter(|(from, _)| open.not_taken.is_none() && !for_devices && !another && replaces(from))
            .and_then(|(from, devices)| {
                let offer = self.session_offer(
                    "use_for",
                    key!("note-action-use-for"),
                    vec![
                        ("parts.open", serde_json::json!({ "part": format!("id:{from}") })),
                        ("part.replace", serde_json::json!({})),
                        ("part.search", serde_json::json!({ "text": number })),
                    ],
                )?;
                Some(offer.labelled(strings::format(key!("note-action-use-for"), &[devices])))
            });
        self.notify_undo_and(toast, use_now.or(use_for));
        self.libraries_changed();
        if another {
            return self.parts_new_like(open);
        }
        if let Some((waiting, field)) = self.parts_place.as_deref_mut().and_then(|p| p.under.pop()) {
            return self.back_to_waiting(waiting, &field, Some(&number));
        }
        let origin = self
            .parts_place
            .as_deref()
            .map(|p| p.origin.clone())
            .unwrap_or(Origin::Project);
        match origin {
            Origin::Form(form) => {
                self.parts_place = None;
                match open.bus_part {
                    Some(b) => {
                        let copy = self.saved_copy(item);
                        self.bus_part_made(*form, copy, b.field);
                    }
                    None if form.action == "layout.enclosure_new" => {
                        let copy = self.saved_copy(item);
                        self.enclosure_part_made(*form, copy);
                    }
                    None => {
                        let copy = self.saved_copy(item);
                        self.cable_type_made(*form, copy);
                    }
                }
                Outcome::Done
            }
            Origin::Chooser(mut chooser) => {
                // Save and use for: the part goes to the devices it was chosen for, and the place gives way.
                self.parts_place = None;
                if open.not_taken.is_some() {
                    // One they cannot take: saved, and back in the part dialog as it was.
                    let _ = self.open_dialog(Dialog::Parts(PartsDialog::PartChoose(chooser)));
                    self.part_refresh();
                    return Outcome::Done;
                }
                chooser.query.text = number.clone();
                chooser.cursor = None;
                let _ = self.open_dialog(Dialog::Parts(PartsDialog::PartChoose(chooser)));
                self.part_refresh();
                let part = self.saved_copy(item).map_or(number, |c| c.to_string());
                let pick = Map::from_iter([("part".to_owned(), Value::String(part))]);
                self.act_part_pick(&pick)
            }
            Origin::Browser => {
                // Made from a page's device browser: back to the page, where Device from part offers it.
                self.parts_place = None;
                Outcome::Done
            }
            Origin::Drive { field, .. } => {
                // Made from a list of the Drive card: back to the card with it chosen in that list, by its copy.
                self.parts_place = None;
                match self.saved_copy(item) {
                    Some(copy) => run_handler!(
                        self,
                        "fluid.drive_set",
                        &Map::from_iter([(field.to_owned(), Value::String(copy.to_string()))])
                    ),
                    None => Outcome::Done,
                }
            }
            Origin::Station => {
                // Made from the view of a station not made yet with its empty head chosen, a part that can head a
                // station is its head; else the part stands in the view's catalogue, offered.
                self.parts_place = None;
                let from_head = self
                    .station_tab()
                    .is_some_and(|t| t.cursor == Some(crate::area::StationCursor::Head));
                if from_head && self.station_draft().is_some_and(|d| d.head.is_none()) {
                    let part = self.saved_copy(item).map_or(number, |c| c.to_string());
                    let head = Map::from_iter([("head".to_owned(), Value::String(part))]);
                    let _ = run_handler!(self, "plc.rack_set", &head);
                }
                Outcome::Done
            }
            Origin::Project | Origin::Finding { .. }
                if for_devices && open.not_taken.is_none() && open.instead.is_some() =>
            {
                // Save and use for: what uses the part it was made from gets it.
                self.parts_place = None;
                match (open.instead, self.saved_copy(item)) {
                    (Some((from, words)), Some(to)) => self.use_instead(from, to, &words, &number),
                    _ => Outcome::Done,
                }
            }
            Origin::Project | Origin::Finding { .. } => {
                let saved = match mine {
                    Some(lib) => (self.parts_session()).and_then(|s| s.library_part_draft(lib, item).ok()),
                    None => {
                        (self.saved_copy(item)).and_then(|copy| self.parts_session()?.part_draft(copy).ok())
                    }
                };
                if let Some(sheet) = saved {
                    self.open_sheet(sheet, None);
                }
                self.parts_refresh();
                Outcome::Done
            }
        }
    }

    /// The held part `to`, numbered `number`, given to everything that uses the held part `from` (`words`), in one step
    /// of the history: its devices as Replace gives it (a part they cannot take is refused as there), each place it
    /// stands on a strip, then its other uses (a rail, a wire, the workshop stock).
    fn use_instead(&mut self, from: Uuid, to: Uuid, words: &str, number: &str) -> Outcome {
        let Some(uses) = self.project_session().map(|s| s.part_uses(from)) else {
            return Outcome::Done;
        };
        if !uses.devices.is_empty() {
            let part = |copy: Uuid| Map::from_iter([("part".to_owned(), Value::String(copy.to_string()))]);
            let mut out = self.act_part_replace(&part(from));
            if out == Outcome::Done {
                out = self.act_part_pick(&part(to));
            }
            if out != Outcome::Done {
                return out;
            }
        }
        let Some(session) = self.project_session() else {
            return Outcome::Done;
        };
        let mut commands = Vec::new();
        if !uses.strips.is_empty() {
            let every = ew_api::PartTarget::StripAccessories { from };
            commands.push(session.part_pick_command(&every, &ew_api::PartPick::Held(to)));
        }
        if !uses.others.is_empty() {
            commands.push(session.move_uses_command(from, to));
        }
        let mut first = uses.devices.is_empty();
        let several = !commands.is_empty();
        for cmd in commands {
            let cmd = match cmd {
                Ok(cmd) => cmd,
                Err(e) => return crate::shell::refusals::api_refusal(e),
            };
            let (mark, before, rev) = (self.step_mark(), self.history_cursor(), self.revision());
            let out = self.run_commit(&cmd);
            if out != Outcome::Done {
                return out;
            }
            if self.revision() != rev {
                if first {
                    self.name_step(before, Some(key!("action-part-replace")));
                } else {
                    self.fold_since(&mark);
                }
                first = false;
            }
        }
        if several {
            let mut said = vec![strings::format(key!("toast-part-used-for"), &[number, words])];
            said.extend(self.notice_sentences());
            self.notify(said.join(" "), true);
        }
        Outcome::Done
    }

    /// The project's copy of the part item `item` just saved, by its ID: another maker's part of the same number is not
    /// this one. The way back after Save opens it, the part dialog picks it, a station's empty head takes it and the
    /// Drive card chooses it so.
    fn saved_copy(&self, item: Uuid) -> Option<Uuid> {
        let q = self.parts_session()?.query();
        (q.parts().iter())
            .find(|(_, c)| c.item_id.as_uuid() == item)
            .map(|(id, _)| id.as_uuid())
    }

    /// The sheet that waited under a part made in passing, open again: its field `field` takes the part numbered
    /// `number` when it was saved.
    fn back_to_waiting(&mut self, waiting: OpenSheet, field: &str, number: Option<&str>) -> Outcome {
        if let Some(place) = self.parts_place.as_deref_mut() {
            place.sheet = Some(waiting);
        }
        if let Some(number) = number {
            let _ = self.act_parts_field(&Map::from_iter([
                ("field".to_owned(), Value::String(field.to_owned())),
                ("value".to_owned(), Value::String(number.to_owned())),
            ]));
        }
        self.parts_refresh();
        Outcome::Done
    }

    /// A new part like the saved `saved` but for its number and its cross-section (Save and add another size): its own
    /// item ID, the form's way back kept.
    fn parts_new_like(&mut self, saved: OpenSheet) -> Outcome {
        let Some(session) = self.parts_session() else {
            return Outcome::Done;
        };
        let mut sheet = saved.sheet.clone();
        sheet.copy = match session.new_part_draft() {
            Ok(d) => d.copy,
            Err(e) => return draft_refusal(e),
        };
        for field in ["part_number", "cable.csa"] {
            let _ = session.set_draft_field(&mut sheet, field, "");
        }
        sheet.messages.clear();
        self.open_sheet(sheet, saved.bus_part);
        Outcome::Done
    }
}

impl Area<State> {
    /// The schematic picture of the open sheet's part as its texts give it now (doc 07 §5.6): its pieces drawn by
    /// their functions' symbols, the piece `mark` names in its colour; while the texts do not read, as they last read.
    pub fn part_schematic(
        &self,
        sheet: &PartSheet,
        mark: Option<(usize, ew_dl::Color)>,
    ) -> Option<(ew_dl::DisplayList, (ew_units::Nm, ew_units::Nm))> {
        let session = self.parts_session()?;
        let last = (self.parts_place.as_deref())
            .and_then(|p| p.sheet.as_ref())
            .filter(|o| o.sheet.copy == sheet.copy && !session.sheet_reads(sheet))
            .map(|o| o.sheet.read());
        // A part drawn as a box: its box with its pins, as the page lays it out; else its pieces' symbols.
        sheet.box_picture().or_else(|| match last {
            Some(part) => session.part_schematic(part, mark),
            None => session.part_schematic(&session.sheet_part(sheet), mark),
        })
    }

    /// The open sheet's part "On a bus page" as its texts give it now (doc 10 §2.7): the bus symbol a bus page draws its
    /// devices with, his own or the program's; `None` for a part without network ports.
    pub fn part_bus_symbol(&self, sheet: &PartSheet) -> Option<ew_api::output::PartBusSymbol> {
        let session = self.parts_session()?;
        session.part_bus_symbol(&session.sheet_part(sheet))
    }
}
