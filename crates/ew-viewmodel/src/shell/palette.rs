// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The command palette in the shell (FR-UI-012; the matching in [`crate::palette`]): the entries of
//! a query by its prefix, ranked with the aliases of the glossary and the recents, and Enter: an
//! action runs (or opens its parameter form), a page is shown, a cell is gone to, an object is selected and a
//! rule shows Messages filtered to it. The palette is transient widget state: nothing here is persisted.

use ew_api::output::PageRow;
use ew_api::window::{FindField, FindQuery};
use serde_json::{Map, Value, json};

use super::{Outcome, PaletteState};
use crate::actions::{self, ACTIONS, ActionItem, ActionMeta, Menu, PaletteEntry, PaletteRun, ParamSpec};
use crate::glossary;
use crate::key;
use crate::palette::{
    FormPlan, MAX_OBJECTS, PaletteForm, Prefix, RECENT_SHOWN, class, form_plan, order, rank, score,
    split_prefix,
};
use crate::shell::Frame;
use crate::shell::whole::Whole;
use crate::strings;
use crate::strings::Key;

/// A row of Project properties as the command search finds it: its key, its label, the words it is found by (the
/// labels of the rows it stands under, its own and its member's name: "Workshop Rail fixing Maximum hole spacing
/// pitch") and where it is ("Project properties · Workshop · Rail fixing").
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct SettingRow {
    key: String,
    label: String,
    words: String,
    place: String,
}

/// How far below a command of the same match a row of Project properties ranks, in the tenths of [`rank`]: ten
/// points of a match's score.
const SETTING_STEP: i64 = 100;

/// An entry with its class and its rank ([`class`], [`rank`]), before the order is applied.
struct Ranked {
    entry: PaletteEntry,
    class: u8,
    rank: i64,
}

fn sort(ranked: &mut [Ranked]) {
    ranked.sort_by(|a, b| {
        order(
            (a.class, a.entry.enabled, a.rank, &a.entry.label, &a.entry.id),
            (b.class, b.entry.enabled, b.rank, &b.entry.label, &b.entry.id),
        )
    });
}

/// A page as the search lists it, and how well `query` finds it: by its folio or by what its tab reads, its folio and
/// its title ("913 Door"), by its title (weighing 0.9) or its kind in words (0.9: "panel" finds 902 Panel layout,
/// "door" the door's page); `None` where none aligns. The plain search and `#` both read it; its line says that it is
/// a page and of what kind ("Page · Panel layout").
fn page_hit(query: &str, row: &PageRow) -> Option<(i64, PaletteEntry)> {
    let kind = serde_json::to_value(&row.kind)
        .ok()
        .and_then(|v| v.as_str().map(strings::choice_text))
        .unwrap_or_default();
    let label = if row.title.is_empty() {
        row.folio.clone()
    } else {
        format!("{} {}", row.folio, row.title)
    };
    let best = [
        score(query, &row.folio).map(|s| 10 * i64::from(s)),
        score(query, &label).map(|s| 10 * i64::from(s)),
        score(query, &row.title).map(|s| 9 * i64::from(s)),
        score(query, &kind).map(|s| 9 * i64::from(s)),
    ]
    .into_iter()
    .flatten()
    .max()?;
    Some((
        best,
        PaletteEntry {
            run: PaletteRun::Page(row.folio.clone()),
            label,
            id: row.folio.clone(),
            shortcut: String::new(),
            enabled: true,
            reason: None,
            breadcrumb: strings::format(key!("palette-page-of-kind"), &[&kind]),
        },
    ))
}

impl Frame {
    /// Sets the text of the palette's field and selects its first entry (an open parameter form closes).
    pub fn set_palette_query(&mut self, query: &str) {
        if let Some(p) = &mut self.palette {
            p.query = query.to_owned();
            p.selected = 0;
            p.form = None;
        }
    }
}

impl Whole {
    /// Moves the palette's selection by `delta` entries, clamped to the entries of the query.
    pub fn move_palette_selection(&mut self, delta: isize) {
        if self.palette.as_ref().is_some_and(|p| p.form.is_some()) {
            return;
        }
        let count = self.palette_entries().len();
        if let Some(p) = &mut self.palette {
            let last = count.saturating_sub(1);
            p.selected = p.selected.saturating_add_signed(delta).min(last);
        }
    }

    /// Selects the palette entry at `index` (a click), clamped to the entries of the query.
    pub fn select_palette_entry(&mut self, index: usize) {
        let last = self.palette_entries().len().saturating_sub(1);
        if let Some(p) = &mut self.palette {
            p.selected = index.min(last);
        }
    }
}

impl Frame {
    /// Sets the text of row `index` of the palette's open parameter form.
    pub fn set_palette_field(&mut self, index: usize, value: &str) {
        if let Some(form) = self.palette.as_mut().and_then(|p| p.form.as_mut())
            && let Some(field) = form.fields.get_mut(index)
            && field.value != value
        {
            value.clone_into(&mut field.value);
            form.error = None;
        }
    }

    /// Counts a shortcut invocation of `action` for the palette's recents; the window calls it when a
    /// shortcut fires.
    pub fn note_shortcut_use(&mut self, action: &str) {
        if let Some(meta) = actions::find(action) {
            self.recents.note(meta.id);
        }
    }
}

impl Whole {
    /// The palette entries for the current query.
    ///
    /// By the query's prefix: none or `>` the registry actions the window can list, ranked by label, glossary
    /// alias and ID with the recency boost, and with an empty query the eight most recent distinct actions first;
    /// with a query and no `>` the panels of the left rail by their names, the pages by folio, title and kind ("panel",
    /// "door") and the rows of Project properties by their words ("rail fixing") rank among them, each saying what it
    /// is; then, without `>`, the objects whose tag holds the query; `@` the objects of `Session::find` (at most 50, an exact match first); `#` the pages by folio or title;
    /// `:` the cell `Session::resolve_goto` finds; `?` the rules of the shipped catalogue, then the Help menu's
    /// actions. An action that needs parameters is listed: with a form when its signature allows one, disabled with
    /// its reason otherwise. Disabled entries follow the enabled ones; each carries its breadcrumb.
    pub fn palette_entries(&self) -> Vec<PaletteEntry> {
        let query = self.palette.as_ref().map(|p| p.query.as_str()).unwrap_or("");
        let (prefix, rest) = split_prefix(query);
        match prefix {
            Prefix::Actions => {
                let mut entries = self.action_entries(rest, |_| true, true, true);
                // Without a prefix the search ("commands and devices") also finds the devices, terminal
                // strips and cables whose tag holds the query, after the actions.
                if !query.trim_start().starts_with('>') {
                    entries.extend(self.object_entries(rest, &[FindField::Tag]));
                }
                entries
            }
            Prefix::Objects => self.object_entries(rest, &[]),
            Prefix::Pages => self.page_entries(rest),
            Prefix::Cell => self.cell_entries(rest),
            Prefix::Help => {
                let mut entries = self.rule_entries(rest);
                entries.extend(self.action_entries(rest, |m| m.category == Menu::Help, false, false));
                entries
            }
        }
    }
}

impl Frame {
    /// The report kind the palette's query finds Report block… by, when it finds it by a list's name or search words
    /// better than by its own label and aliases ("cable list": the cable overview; "report": none).
    fn report_kind_searched(&self) -> Option<&'static str> {
        let query = self.palette.as_ref().map(|p| p.query.as_str()).unwrap_or("");
        let (_, rest) = split_prefix(query);
        let meta = actions::find("report_block.new")?;
        let label = strings::text(Key::run_time(&meta.label_key()));
        let own = rank(rest, label, glossary::aliases_of(meta.id), meta.id, 0, true);
        let (found, kind) = super::creation::report_kind_found(rest, 0, true)?;
        (own.is_none_or(|own| found > own)).then_some(kind)
    }
}

impl Whole {
    /// The listable actions that pass `keep`, ranked; `recents` puts the recent ones first for an empty query; with
    /// `panels` and a query, the left rail's panels rank among them by their names ("PLC" found nothing, the
    /// panel being reachable only by its icon and View ▸ Navigators).
    fn action_entries(
        &self,
        query: &str,
        keep: impl Fn(&ActionMeta) -> bool,
        recents: bool,
        panels: bool,
    ) -> Vec<PaletteEntry> {
        let mut ranked: Vec<Ranked> = Vec::new();
        // What fits the selection, read once, for the actions whose target it gives.
        let fits = std::cell::OnceCell::new();
        for meta in ACTIONS
            .iter()
            .filter(|a| !a.headless_only && !a.hidden && keep(a))
        {
            let label = strings::text(Key::run_time(&meta.label_key()));
            // The words on its buttons find it too ("check project"), as the glossary's aliases do.
            let mut aliases = glossary::aliases_of(meta.id);
            aliases.extend(
                [meta.placement, meta.also]
                    .into_iter()
                    .flatten()
                    .filter_map(|p| p.bar_label)
                    .map(strings::text),
            );
            let state = match form_plan(meta) {
                FormPlan::Disabled(reason) => Err(reason.into()),
                FormPlan::Direct | FormPlan::Form(_) => meta.enabled_now(self),
            };
            // An action that needs its target runs on the one the selection gives it (Rack… on the selected station),
            // enabled as it is there.
            let (enabled, reason) = match self.aimed_by_selection(&fits, meta) {
                Some(item) => (item.enabled, item.reason),
                None => (state.is_ok(), state.err().map(|k| strings::render(&k))),
            };
            let uses = self.recents.uses(meta.id);
            let own = rank(query, label, aliases.iter().copied(), meta.id, uses, enabled);
            // Report block… is found by the name of each list it makes ("tube list", "PLC card list"), weighed as
            // an ID is, below a label or an alias of the same match (so "PLC" still finds the PLC panel first), and by
            // each list's search words ("cable list").
            let lists = (meta.id == "report_block.new")
                .then(|| super::creation::report_kind_found(query, uses, enabled).map(|(r, _)| r))
                .flatten();
            let Some(rank) = own.max(lists) else {
                continue;
            };
            // A switch says whether it is on and what running it does, after where it lives ("Draw · Connect · Off,
            // Enter switches it on"): a bare "Off" beside "Show wire numbers on the pages" read as what the command does.
            let mut breadcrumb = actions::breadcrumb_of(meta, label);
            if let Some(on) = actions::switch_on(self, meta.id) {
                let word = if on {
                    key!("palette-switch-on")
                } else {
                    key!("palette-switch-off")
                };
                breadcrumb = format!("{breadcrumb} · {}", strings::text(word));
            }
            ranked.push(Ranked {
                entry: PaletteEntry {
                    run: PaletteRun::Action(meta.id),
                    label: label.to_owned(),
                    id: meta.id.to_owned(),
                    shortcut: self.shortcut_text(meta),
                    enabled,
                    reason,
                    breadcrumb,
                },
                class: class(query, std::iter::once(label).chain(aliases.iter().copied())),
                rank,
            });
        }
        if panels && !query.is_empty() {
            let state = actions::find("rail.show").map_or(Ok(()), |m| m.enabled_now(self));
            let breadcrumb = format!(
                "{} · {}",
                strings::text(Menu::View.label_key()),
                strings::text(actions::Submenu::Navigators.label_key())
            );
            for button in crate::rail::rail(self).left {
                // A panel's name weighs as an alias does, so that a command of as good a match ranks first ("part"
                // finds Device from part… before the panel Parts).
                // A panel's glossary aliases too ("network" finds Bus).
                let aliases = crate::glossary::panel_aliases(button.word);
                let names = std::iter::once(button.label.as_str()).chain(aliases.iter().copied());
                // A panel named exactly what was typed weighs as a label, so that it leads the commands named after
                // it ("PLC" shows the PLC panel before PLC grid and PLC workspace); not over a command of that very
                // name, which it is a view beside ("parts" shows Parts, the place, before the Parts panel).
                let exact = button.label.to_lowercase() == query.trim().to_lowercase()
                    && !ranked
                        .iter()
                        .any(|r| r.entry.label.eq_ignore_ascii_case(&button.label));
                let label = if exact { button.label.as_str() } else { "" };
                let Some(rank) = rank(query, label, names, button.word, 0, state.is_ok()) else {
                    continue;
                };
                ranked.push(Ranked {
                    // Read before the entry takes the panel's label.
                    class: class(
                        query,
                        std::iter::once(button.label.as_str()).chain(aliases.iter().copied()),
                    ),
                    entry: PaletteEntry {
                        run: PaletteRun::Panel(button.word),
                        label: button.label,
                        id: button.word.to_owned(),
                        shortcut: button.shortcut,
                        enabled: state.is_ok(),
                        reason: state.as_ref().err().map(strings::render),
                        breadcrumb: breadcrumb.clone(),
                    },
                    rank,
                });
            }
        }
        if panels && !query.is_empty() {
            ranked.extend(self.page_hits(query));
            ranked.extend(self.setting_hits(query));
        }
        sort(&mut ranked);
        let mut entries: Vec<PaletteEntry> = ranked.into_iter().map(|r| r.entry).collect();
        if recents && query.is_empty() {
            // The eight most recent distinct actions first, most recent first; the rest keep their rank order.
            let mut front: Vec<PaletteEntry> = Vec::new();
            for id in self.recents.distinct() {
                if front.len() == RECENT_SHOWN {
                    break;
                }
                if let Some(at) = entries.iter().position(|e| e.id == id) {
                    front.push(entries.remove(at));
                }
            }
            front.append(&mut entries);
            entries = front;
        }
        entries
    }
}

impl Whole {
    /// The entry of `meta` that the selection aims, for an action the palette greys as needing a file or a selection
    /// ([`form_plan`]): the one entry of that action among those that fit the selection's thing, on the page shown or
    /// selected by its record ([`Whole::selection_fits`], read once into `fits`), with its parameters and whether it
    /// can run; `None` for any other action and where no entry or several fit (a fluid line offers each medium), and
    /// the palette says to use its menu.
    fn aimed_by_selection(
        &self,
        fits: &std::cell::OnceCell<Vec<ActionItem>>,
        meta: &ActionMeta,
    ) -> Option<ActionItem> {
        if form_plan(meta) != FormPlan::Disabled(key!("reason-palette-needs-file")) {
            return None;
        }
        let mut of = fits
            .get_or_init(|| self.selection_fits())
            .iter()
            .filter(|i| i.id == meta.id);
        match (of.next(), of.next()) {
            (Some(item), None) => Some(item.clone()),
            _ => None,
        }
    }
}

impl Frame {
    /// The pages the search finds among its hits, ranked as an action is ([`page_hit`]).
    fn page_hits(&self, query: &str) -> Vec<Ranked> {
        self.page_rows()
            .iter()
            .filter_map(|row| page_hit(query, row))
            .map(|(score, entry)| Ranked {
                class: class(query, [entry.label.as_str()]),
                entry,
                rank: score + 100,
            })
            .collect()
    }
}

impl Whole {
    /// The rows of Project properties the search finds by their words ([`SettingRow`]), ranked as an action is.
    fn setting_hits(&self, query: &str) -> Vec<Ranked> {
        self.setting_rows()
            .iter()
            .filter_map(|row| {
                // A row's label weighs as an alias does, a step below a command's: a command found as well ranks
                // first ("form" finds the Company standard wizard before the Formatting rows).
                let rank = rank(
                    query,
                    "",
                    [row.label.as_str(), row.words.as_str()],
                    &row.key,
                    0,
                    true,
                )? - SETTING_STEP;
                Some(Ranked {
                    entry: PaletteEntry {
                        run: PaletteRun::Setting {
                            key: row.key.clone(),
                            label: row.label.clone(),
                        },
                        label: row.label.clone(),
                        id: row.key.clone(),
                        shortcut: String::new(),
                        enabled: true,
                        reason: None,
                        breadcrumb: row.place.clone(),
                    },
                    class: class(query, [row.label.as_str(), row.words.as_str()]),
                    rank,
                })
            })
            .collect()
    }

    /// The settings rows of the project's sheet (its rows under `settings`), read once per project session and
    /// revision; empty without a project.
    fn setting_rows(&self) -> std::sync::Arc<Vec<SettingRow>> {
        let (Some(epoch), Some(rev), Some(p)) = (self.project_epoch(), self.revision(), &self.project) else {
            return std::sync::Arc::default();
        };
        if let Some((k, rows)) = &*self.settings_cache.borrow()
            && *k == (epoch, rev)
        {
            return std::sync::Arc::clone(rows);
        }
        let project = ew_dl::EntityRef(p.session.query().project().id.as_uuid());
        let sheet = self.fetch_sheet(&[project]);
        let home = strings::text(key!("action-props-project"));
        let mut rows = Vec::new();
        for section in &sheet.sections {
            for row in section.rows.iter().filter(|r| r.path.starts_with("settings.")) {
                // The rows it stands under: the Workshop category when flattened, plus any parent rows whose path leads to its own.
                let mut parents: Vec<String> = Vec::new();
                if row.path.starts_with("settings.workshop.") {
                    parents.push(strings::field_label("project", "settings.workshop"));
                }
                parents.extend(
                    section
                        .rows
                        .iter()
                        .filter(|o| {
                            row.path.len() > o.path.len()
                                && row.path.starts_with(&o.path)
                                && row.path.as_bytes()[o.path.len()] == b'.'
                                && o.path.contains('.')
                        })
                        .map(|o| crate::properties::row_label(section, o)),
                );
                let label = crate::properties::row_label(section, row);
                let member = row.path.rsplit('.').next().unwrap_or_default().replace('_', " ");
                rows.push(SettingRow {
                    key: row.key.clone(),
                    words: format!("{} {label} {member}", parents.join(" ")),
                    place: std::iter::once(home.to_owned())
                        .chain(parents)
                        .collect::<Vec<_>>()
                        .join(" · "),
                    label,
                });
            }
        }
        let rows = std::sync::Arc::new(rows);
        *self.settings_cache.borrow_mut() = Some(((epoch, rev), std::sync::Arc::clone(&rows)));
        rows
    }
}

impl Frame {
    /// `@`: the records `Session::find` matches, one entry per record, an exact (case-insensitive) match first, then by
    /// score of the subject, then the subject and the ID; in `fields` only (every field when empty).
    fn object_entries(&self, query: &str, fields: &[FindField]) -> Vec<PaletteEntry> {
        let Some(project) = &self.project else {
            return Vec::new();
        };
        if query.is_empty() {
            return Vec::new();
        }
        let results = project.session.find(&FindQuery {
            text: query.to_owned(),
            fields: fields.to_vec(),
            ..FindQuery::default()
        });
        let lower = query.to_lowercase();
        let mut ranked: Vec<(bool, i32, PaletteEntry)> = Vec::new();
        for hit in &results.hits {
            let id = hit.record.to_string();
            if ranked.iter().any(|(_, _, e)| e.id == id) {
                continue;
            }
            let exact = hit.subject.to_lowercase() == lower;
            let s = score(query, &hit.subject).unwrap_or(i32::MIN / 2);
            ranked.push((
                exact,
                s,
                PaletteEntry {
                    run: PaletteRun::Object {
                        record: id.clone(),
                        target: hit.cell.clone().or_else(|| hit.folio.clone()),
                    },
                    label: hit.subject.clone(),
                    id,
                    shortcut: String::new(),
                    enabled: true,
                    reason: None,
                    breadcrumb: hit.cell.clone().or_else(|| hit.folio.clone()).unwrap_or_default(),
                },
            ));
        }
        ranked.sort_by(|a, b| {
            b.0.cmp(&a.0)
                .then(b.1.cmp(&a.1))
                .then_with(|| a.2.label.to_lowercase().cmp(&b.2.label.to_lowercase()))
                .then_with(|| a.2.id.cmp(&b.2.id))
        });
        ranked.truncate(MAX_OBJECTS);
        ranked.into_iter().map(|(_, _, e)| e).collect()
    }

    /// `#`: the pages the query finds ([`page_hit`], as the plain search finds them), the exact folio first, then by
    /// score, then in page order.
    fn page_entries(&self, query: &str) -> Vec<PaletteEntry> {
        let mut ranked: Vec<(bool, i64, usize, PaletteEntry)> = self
            .page_rows()
            .iter()
            .enumerate()
            .filter_map(|(pos, row)| page_hit(query, row).map(|(best, e)| (row.folio == query, best, pos, e)))
            .collect();
        ranked.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)).then(a.2.cmp(&b.2)));
        ranked.into_iter().map(|(.., e)| e).collect()
    }

    /// `:`: the one cell `Session::resolve_goto` finds for the text, or nothing.
    fn cell_entries(&self, query: &str) -> Vec<PaletteEntry> {
        let Some(project) = &self.project else {
            return Vec::new();
        };
        let Ok(target) = project.session.resolve_goto(query) else {
            return Vec::new();
        };
        // The page's title after the folio ("102" then "Control"), not the folio twice.
        let title = PageRow::by_folio(self.page_rows(), &target.folio)
            .map(|r| r.title.clone())
            .unwrap_or_default();
        let breadcrumb = match (query.trim() == target.folio, title.is_empty()) {
            (true, _) => title,
            (false, true) => target.folio,
            (false, false) => format!("{} {title}", target.folio),
        };
        vec![PaletteEntry {
            run: PaletteRun::Cell(query.to_owned()),
            label: query.to_owned(),
            id: query.to_owned(),
            shortcut: String::new(),
            enabled: true,
            reason: None,
            breadcrumb,
        }]
    }

    /// The palette's line when it lists nothing (M39): for the `:` prefix the page jump's refusal ("No page has the
    /// folio “999”.", "Page 101 has no cell Z9."), else "No matching command".
    pub fn palette_empty_text(&self) -> String {
        let query = self.palette.as_ref().map(|p| p.query.as_str()).unwrap_or("");
        let (prefix, rest) = split_prefix(query);
        let resolved = match (prefix, &self.project) {
            (Prefix::Cell, Some(project)) if !rest.is_empty() => project.session.resolve_goto(rest).err(),
            _ => None,
        };
        match resolved {
            Some(ew_api::output::GotoError::NotFound) if !rest.contains('-') => {
                strings::format(key!("error-no-folio"), &[rest])
            }
            Some(ew_api::output::GotoError::NotFound) => {
                strings::format(key!("error-goto-not-found"), &[rest])
            }
            Some(ew_api::output::GotoError::NoSuchCell { folio, cell }) => {
                strings::format(key!("error-goto-no-cell"), &[&folio, &cell])
            }
            _ => strings::text(key!("palette-no-match")).to_owned(),
        }
    }

    /// `?`: the shipped rules whose ID or title the query aligns with (the title weighs 0.9), by rank, then ID.
    fn rule_entries(&self, query: &str) -> Vec<PaletteEntry> {
        let enabled = self.project.is_some();
        let mut ranked: Vec<Ranked> = Vec::new();
        for rule in ew_api::checks::rules() {
            let meta = rule.meta();
            let rule_title = meta.title();
            let id = score(query, meta.id).map(|s| 10 * i64::from(s));
            let title = score(query, &rule_title).map(|s| 9 * i64::from(s));
            let Some(best) = id.into_iter().chain(title).max() else {
                continue;
            };
            ranked.push(Ranked {
                entry: PaletteEntry {
                    run: PaletteRun::Rule(meta.id.to_owned()),
                    label: format!("{} {rule_title}", meta.id),
                    id: meta.id.to_owned(),
                    shortcut: String::new(),
                    enabled,
                    reason: (!enabled).then(|| strings::text(key!("reason-no-project")).to_owned()),
                    breadcrumb: meta.pack().to_owned(),
                },
                class: class(query, [meta.id, rule_title.as_str()]),
                rank: best,
            });
        }
        // The label starts with the ID, so the label order is the ID order.
        sort(&mut ranked);
        ranked.into_iter().map(|r| r.entry).collect()
    }
}

impl Whole {
    /// Runs the selected palette entry (Enter), or the open parameter form.
    ///
    /// An enabled action closes the palette and runs, counted as a use; one with a form opens the form;
    /// Enter in the form runs the action with its typed parameters and closes the palette, or keeps the form with the
    /// refusal or the error. A page is shown, a cell is gone to, an object is selected and its page shown, a rule
    /// shows Messages filtered to it. A disabled entry refuses with its reason.
    pub fn run_palette_selection(&mut self) -> Outcome {
        if let Some(form) = self.palette.as_ref().and_then(|p| p.form.clone()) {
            return self.run_palette_form(form);
        }
        let entries = self.palette_entries();
        let selected = self.palette.as_ref().map_or(0, |p| p.selected);
        let Some(entry) = entries.get(selected) else {
            return Outcome::Done;
        };
        if !entry.enabled {
            return match &entry.run {
                PaletteRun::Action(id) => match actions::find(id) {
                    // The target the selection gives refuses with its own reason.
                    Some(meta)
                        if let Some(item) = self.aimed_by_selection(&std::cell::OnceCell::new(), meta)
                            && let Value::Object(p) = &item.params =>
                    {
                        Outcome::Refused {
                            reason: actions::enabled_with(meta, self, p)
                                .err()
                                .unwrap_or_else(|| key!("reason-parameters-later").into()),
                        }
                    }
                    Some(meta) => match form_plan(meta) {
                        FormPlan::Disabled(reason_key) => Outcome::Refused {
                            reason: reason_key.into(),
                        },
                        _ => Outcome::Refused {
                            reason: meta
                                .enabled_now(self)
                                .err()
                                .unwrap_or_else(|| key!("reason-parameters-later").into()),
                        },
                    },
                    None => Outcome::refused(key!("reason-parameters-later")),
                },
                PaletteRun::Rule(_) | PaletteRun::Panel(_) => Outcome::refused(key!("reason-no-project")),
                _ => Outcome::refused(key!("reason-parameters-later")),
            };
        }
        match entry.run.clone() {
            PaletteRun::Action(id) => {
                if let Some(meta) = actions::find(id)
                    && let FormPlan::Form(specs) = form_plan(meta)
                {
                    let form = self.palette_form(meta, &specs);
                    if let Some(p) = &mut self.palette {
                        p.form = Some(form);
                    }
                    return Outcome::Done;
                }
                // Report block… found by a list's name rather than by its own opens its form on that list; an action
                // that needs its target runs on the one the selection gives it.
                let aimed = actions::find(id)
                    .and_then(|meta| self.aimed_by_selection(&std::cell::OnceCell::new(), meta));
                let params = (id == "report_block.new")
                    .then(|| self.report_kind_searched())
                    .flatten()
                    .map(|kind| json!({ "kind": kind }))
                    .or(aimed.map(|item| item.params))
                    .unwrap_or(Value::Null);
                self.palette = None;
                self.recents.note(id);
                self.dispatch(id, &params)
            }
            PaletteRun::Page(folio) => {
                self.palette = None;
                self.dispatch("page.goto", &json!({ "folio": folio }))
            }
            PaletteRun::Cell(text) => {
                self.palette = None;
                self.dispatch("nav.goto", &json!({ "text": text }))
            }
            PaletteRun::Object { record, target } => {
                self.palette = None;
                // Its page first, then the selection, made on the page on show as a go-to's is: Properties shows
                // what is selected there (selected first, on the page it was found from, Properties kept the page).
                if let Some(text) = target {
                    let out = self.dispatch("nav.goto", &json!({ "text": text }));
                    if out != Outcome::Done {
                        return out;
                    }
                }
                self.dispatch("select.set", &json!({ "ids": [record] }))
            }
            PaletteRun::Rule(id) => {
                self.palette = None;
                let out = self.dispatch("messages.show", &json!({ "on": true }));
                if out != Outcome::Done {
                    return out;
                }
                self.dispatch("navigator.filter", &json!({ "kind": "messages", "text": id }))
            }
            PaletteRun::Panel(word) => {
                self.palette = None;
                // `rail.show` on the entry shown collapses the column, as a click on its rail button does; a panel
                // chosen by name is shown, never hidden.
                let shown = crate::rail::rail(self)
                    .left
                    .iter()
                    .any(|b| b.word == word && b.active);
                if shown && !self.rail_collapsed() {
                    return Outcome::Done;
                }
                self.dispatch("rail.show", &json!({ "pane": word }))
            }
            PaletteRun::Setting { key, label } => {
                self.palette = None;
                let out = self.dispatch("props.project", &json!({}));
                if out != Outcome::Done {
                    return out;
                }
                let out = self.dispatch("props.filter", &json!({ "text": label }));
                if out != Outcome::Done {
                    return out;
                }
                self.dispatch("props.row", &json!({ "to": key }))
            }
        }
    }

    /// The parameter form of `meta` with the rows `specs`: its `page` rows offer the pages the action takes
    /// ([`actions::page_choices`]).
    fn palette_form(&self, meta: &'static ActionMeta, specs: &[ParamSpec]) -> PaletteForm {
        let pages = if specs.iter().any(|p| p.ty == "page") {
            actions::page_choices(meta, self)
        } else {
            Vec::new()
        };
        PaletteForm::new(meta.id, specs, &pages)
    }

    /// An action started bare in the window (its button, a right-click entry, the command search: no parameter sent)
    /// that cannot run without a parameter asks for it in the window's one way of asking, the palette's form (doc 16
    /// §4.3), opened with the action's name in the search field (Escape goes back to the list, which shows it), or is
    /// refused in words where no form can ask (a file, a selection: "use its menu"). `None` for a call that sends
    /// parameters (a dialog's, the window's own controls': the action reads what it is given) and outside the window: a
    /// script is answered by the action.
    pub(super) fn ask_for_parameters(
        &mut self,
        meta: &'static ActionMeta,
        p: &Map<String, Value>,
    ) -> Option<Outcome> {
        if self.mode != super::Mode::Gui || !p.is_empty() {
            return None;
        }
        match form_plan(meta) {
            FormPlan::Form(specs) => {
                let form = self.palette_form(meta, &specs);
                self.dialog = None;
                self.palette = Some(PaletteState {
                    query: meta.label().to_owned(),
                    selected: 0,
                    form: Some(form),
                });
                Some(Outcome::Done)
            }
            FormPlan::Disabled(reason) => Some(Outcome::refused(reason)),
            FormPlan::Direct => None,
        }
    }
}

impl Whole {
    /// Enter in the palette's parameter form.
    fn run_palette_form(&mut self, form: PaletteForm) -> Outcome {
        let params = match (form.params(), form.refusal()) {
            (Ok(p), _) => p,
            (Err(_), refusal) => {
                let message = refusal
                    .as_ref()
                    .and_then(strings::Kept::words)
                    .unwrap_or_default();
                self.set_palette_form_error(refusal);
                return Outcome::Failed { message };
            }
        };
        let out = self.dispatch(form.action, &Value::Object(params));
        match &out {
            Outcome::Done => {
                self.recents.note(form.action);
                // The action may have opened something else (a dialog); the palette closes either way.
                self.palette = None;
            }
            Outcome::Refused { reason: reason_key } => {
                self.set_palette_form_error(Some(reason_key.clone().into()))
            }
            Outcome::Failed { message } => {
                self.set_palette_form_error(Some(strings::Kept::said(message.clone())))
            }
        }
        out
    }
}

impl Frame {
    fn set_palette_form_error(&mut self, error: Option<strings::Kept>) {
        if let Some(form) = self.palette.as_mut().and_then(|p| p.form.as_mut()) {
            let said = error.is_some();
            form.error = error;
            if said {
                self.said_at(super::said::Said::Form);
            }
        }
    }

    /// Escape in the palette's parameter form: back to the list. `true` when a form was open.
    pub(super) fn close_palette_form(&mut self) -> bool {
        self.palette
            .as_mut()
            .is_some_and(|p: &mut PaletteState| p.form.take().is_some())
    }
}
